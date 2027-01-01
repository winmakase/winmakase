//! Starting programs the way the desktop would, not the way a Unix shell would.
//!
//! The session these commands run in is dressed up for Omarchy: `HOME` is
//! `/t/home`, `PATH` starts with bash and coreutils. An app opened from the dock
//! must not inherit that, or its git finds no config and its terminal finds the
//! wrong `find`. Apps get the environment Windows gives a fresh sign-in; only
//! Omarchy's own scripts keep the session's.

use std::ffi::{OsStr, OsString};
use std::io;
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ELEVATION_REQUIRED, ERROR_FILE_NOT_FOUND, HANDLE,
};
use windows_sys::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetCurrentProcess, GetExitCodeProcess, INFINITE,
    OpenProcessToken, PROCESS_INFORMATION, STARTUPINFOW, WaitForMultipleObjects,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC,
    SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL,
};

use crate::{agents, session, terminal};

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// Only tests set this. It names the file that lists what would have been started, and
/// nothing is: that is how every row and key can be pressed, the power entries too.
pub const DRY_RUN: &str = "WINMAKASE_OMARCHY_DRY_RUN";

/// In a dry run, note the action and say it is dealt with.
pub fn dry_run(action: &str) -> bool {
    let Some(path) = std::env::var_os(DRY_RUN) else {
        return false;
    };
    use io::Write as _;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(session::to_windows(&path.to_string_lossy()));
    if let Ok(mut log) = log {
        let _ = writeln!(log, "{action}");
    }
    true
}

fn command_line<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let words = words.into_iter().map(winmakase_start::quote);
    words.collect::<Vec<_>>().join(" ")
}

/// The environment of a fresh sign-in, as `CreateProcess` takes it.
struct UserEnvironment(*mut core::ffi::c_void);

impl UserEnvironment {
    fn read() -> Option<Self> {
        let mut token: HANDLE = null_mut();
        let mut block = null_mut();
        // SAFETY: both out-pointers are valid for the calls, and the token is
        // closed on the only path that opened it.
        unsafe {
            if OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_QUERY | TOKEN_DUPLICATE,
                &mut token,
            ) == 0
            {
                return None;
            }
            let made = CreateEnvironmentBlock(&mut block, token, 0);
            CloseHandle(token);
            (made != 0).then_some(Self(block))
        }
    }

    fn variables(&self) -> Vec<(OsString, OsString)> {
        let mut variables = Vec::new();
        let mut at = self.0.cast::<u16>().cast_const();
        // SAFETY: the block is a run of NUL-terminated strings ended by an empty
        // one, and it stays allocated for as long as `self` does.
        unsafe {
            while *at != 0 {
                let length = (0..).take_while(|&i| *at.add(i) != 0).count();
                let entry = std::slice::from_raw_parts(at, length);
                // Skip the hidden "=C:" entries, whose name starts with '='.
                if let Some(split) = entry.iter().skip(1).position(|c| *c == u16::from(b'=')) {
                    variables.push((
                        OsString::from_wide(&entry[..=split]),
                        OsString::from_wide(&entry[split + 2..]),
                    ));
                }
                at = at.add(length + 1);
            }
        }
        variables
    }
}

impl Drop for UserEnvironment {
    fn drop(&mut self) {
        // SAFETY: the pointer came from CreateEnvironmentBlock and is freed once.
        unsafe { DestroyEnvironmentBlock(self.0) };
    }
}

/// The environment of a fresh sign-in, for a program that has to find the user's own
/// settings and not the session's.
pub fn user_environment() -> Vec<(OsString, OsString)> {
    UserEnvironment::read().map_or_else(
        || std::env::vars_os().collect(),
        |environment| environment.variables(),
    )
}

/// The `PATH` of a fresh sign-in, as it is now.
pub fn user_path() -> OsString {
    user_environment()
        .into_iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("path"))
        .map(|(_, value)| value)
        .or_else(|| std::env::var_os("PATH"))
        .unwrap_or_default()
}

fn find_in(path: &OsStr, program: &str) -> Option<PathBuf> {
    // Store apps put a link on PATH that only CreateProcess can follow, so look
    // at the entry itself and not at what it points to.
    let present = |file: &Path| std::fs::symlink_metadata(file).is_ok_and(|found| !found.is_dir());
    let given = session::to_windows(program);
    if given.components().count() > 1 {
        return [given.clone(), given.with_added_extension("exe")]
            .into_iter()
            .find(|file| present(file));
    }
    std::env::split_paths(path).find_map(|dir| {
        [
            dir.join(program),
            dir.join(format!("{program}.exe")),
            dir.join(format!("{program}.cmd")),
            dir.join(format!("{program}.bat")),
        ]
        .into_iter()
        .find(|file| present(file))
    })
}

/// Find a program on the `PATH` a normal Windows app has.
pub fn find_program(program: &str) -> Option<PathBuf> {
    find_in(&user_path(), program)
}

/// A program of the user's own that is asked for in the session.
///
/// On Omarchy a terminal has the user's environment, because there is only one. Here the
/// session has its own home, in which Git finds no name and ssh no key.
#[derive(Debug, PartialEq)]
pub struct UsersOwn {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// What it is to find besides its environment, or is not to find.
    pub set: Vec<(String, Option<String>)>,
}

/// The program in `words` when it is on the user's own `PATH`. Omarchy's commands, ours and
/// what is written for bash are the session's.
pub fn users_own(words: &[String]) -> Option<UsersOwn> {
    let (set, words) = behind_env(words);
    let (name, args) = words.split_first()?;
    let the_sessions = ["bash", "sh"].contains(&&**name)
        || ["omarchy", "winmakase"]
            .iter()
            .any(|ours| name.starts_with(ours));
    let program = if the_sessions {
        None
    } else if name.contains(['/', '\\']) {
        find_program(name).filter(|file| is_exe(file) && !session::is_gits(file))
    } else {
        agents::find(name)
    }?;
    let npms = (!is_exe(&program))
        .then(|| std::fs::read_to_string(&program).ok())
        .flatten()
        .and_then(|script| behind_npm(&script, program.parent()?));
    let (program, mut all) = npms.unwrap_or((program, Vec::new()));
    all.extend_from_slice(args);
    Some(UsersOwn {
        program,
        args: all,
        set,
    })
}

/// Omarchy starts an agent as `env -u NAME NAME=value program`.
#[allow(clippy::type_complexity)]
fn behind_env(mut words: &[String]) -> (Vec<(String, Option<String>)>, &[String]) {
    let mut set = Vec::new();
    while let [first, rest @ ..] = words
        && first == "env"
    {
        words = rest;
        loop {
            words = match words {
                [option, name, rest @ ..] if option == "-u" => {
                    set.push((name.clone(), None));
                    rest
                }
                [word, rest @ ..] if let Some((name, value)) = word.split_once('=') => {
                    set.push((name.to_owned(), Some(value.to_owned())));
                    rest
                }
                _ => break,
            }
        }
    }
    (set, words)
}

/// What npm's script for Windows starts. A script for cmd can't be given a text of more
/// than one line, and an agent's first message often is one.
fn behind_npm(script: &str, folder: &Path) -> Option<(PathBuf, Vec<String>)> {
    let line = script.trim_end().lines().last()?.strip_suffix("%*")?;
    let line = line.rsplit_once('&').map_or(line, |(_, line)| line);
    let folder = folder.to_str()?;
    let mut words = Vec::new();
    for (at, part) in line.split('"').enumerate() {
        if at % 2 == 1 {
            words.push(
                part.replace(r"%dp0%", folder)
                    .replace("%~dp0", &format!(r"{folder}\")),
            );
        } else {
            words.extend(part.split_whitespace().map(str::to_owned));
        }
    }
    let mut words = words.into_iter();
    let program = words.next()?;
    let program = if program == "%_prog%" {
        let beside = Path::new(folder).join("node.exe");
        if beside.is_file() {
            beside
        } else {
            find_program("node")?
        }
    } else {
        PathBuf::from(program)
    };
    is_exe(&program).then(|| (program, words.collect()))
}

/// Run it in this terminal, for as long as it takes, with the user's own environment.
pub fn here(own: &UsersOwn) -> io::Result<i32> {
    use std::os::windows::process::CommandExt as _;

    // What the terminal says of itself. Bash adds one where the terminal says nothing.
    let terminals = ["TERM", "COLORTERM", "TERM_PROGRAM", "TERM_PROGRAM_VERSION"]
        .into_iter()
        .filter_map(|name| Some((name, std::env::var(name).ok()?)))
        .filter(|(_, value)| value != "cygwin");
    let mut command = winmakase_start::quiet(&own.program);
    in_the_users(&mut command)
        .args(&own.args)
        .envs(terminals)
        .creation_flags(terminal::flags());
    for (name, value) in &own.set {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    with_us(&mut command)
}

/// Give a program the environment of a fresh sign-in, and nothing of the session's.
pub fn in_the_users(command: &mut std::process::Command) -> &mut std::process::Command {
    command.env_clear().envs(user_environment())
}

/// Find a command on the session's `PATH`, scripts included, as bash would.
pub fn find_command(command: &str) -> Option<PathBuf> {
    find_in(&std::env::var_os("PATH").unwrap_or_default(), command)
}

fn is_exe(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

/// Where a console program that is started can be seen.
enum Console {
    Own,
    Hidden,
}

/// Nothing that somebody would see is opened by a test.
fn not_in_a_test(target: &str) {
    if cfg!(test) {
        let thread = std::thread::current();
        let test = thread.name().unwrap_or("without a name");
        panic!("the test {test} would have opened {target}");
    }
}

fn create(
    program: &Path,
    args: &[String],
    dir: Option<&Path>,
    environment: Option<&UserEnvironment>,
    console: Console,
) -> io::Result<OwnedHandle> {
    let name = program.to_string_lossy();
    let flags = match console {
        Console::Own => {
            not_in_a_test(&name);
            winmakase_start::own_console()
        }
        Console::Hidden => winmakase_start::HIDDEN,
    };
    let words = std::iter::once(&*name).chain(args.iter().map(String::as_str));
    let mut line = wide(command_line(words));
    let program = wide(program);
    let dir = dir.map(wide);
    // SAFETY: an all-zero STARTUPINFOW and PROCESS_INFORMATION are valid values.
    let (mut startup, mut process): (STARTUPINFOW, PROCESS_INFORMATION) =
        unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    startup.cb = size_of::<STARTUPINFOW>() as u32;
    // SAFETY: every pointer is to a live NUL-terminated buffer or null. Handles
    // are not inherited. Windows still gives a console program its parent's
    // output, unless it gets a console of its own.
    unsafe {
        let made = CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            0,
            flags | CREATE_UNICODE_ENVIRONMENT,
            environment.map_or(null(), |block| block.0.cast_const()),
            dir.as_ref().map_or(null(), |dir| dir.as_ptr()),
            &startup,
            &mut process,
        );
        if made == 0 {
            return Err(io::Error::last_os_error());
        }
        CloseHandle(process.hThread);
        Ok(OwnedHandle::from_raw_handle(process.hProcess))
    }
}

/// Wait for a program to end, for its exit code.
fn exit_code(process: &OwnedHandle) -> i32 {
    let mut code = 0;
    // SAFETY: the handle is open.
    unsafe {
        WaitForSingleObject(process.as_raw_handle(), INFINITE);
        GetExitCodeProcess(process.as_raw_handle(), &mut code);
    }
    code as i32
}

/// Hand something to Windows to open: an app id, an address, a document, or a
/// program only the registry knows how to find.
fn shell_execute(target: &str, args: &[String], dir: Option<&Path>) -> io::Result<()> {
    not_in_a_test(target);
    // ShellExecute has no environment argument. The new program gets ours, so
    // ours becomes the user's first. This process does nothing else after.
    if let Some(environment) = UserEnvironment::read() {
        let names: Vec<OsString> = std::env::vars_os().map(|(name, _)| name).collect();
        // SAFETY: nothing else in this process reads the environment by now; the
        // only other thread these commands start waits on a pipe.
        unsafe {
            for name in names {
                std::env::remove_var(name);
            }
            for (name, value) in environment.variables() {
                std::env::set_var(name, value);
            }
        }
    }
    let target = wide(target);
    let parameters = wide(command_line(args.iter().map(String::as_str)));
    let dir = dir.map(wide);
    // SAFETY: an all-zero SHELLEXECUTEINFOW is valid, and the buffers it points
    // to outlive the call, which NOASYNC keeps from returning early.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpFile = target.as_ptr();
        info.lpParameters = if args.is_empty() {
            null()
        } else {
            parameters.as_ptr()
        };
        info.lpDirectory = dir.as_ref().map_or(null(), |dir| dir.as_ptr());
        info.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn allow_foreground() {
    // The key press or click that started this gave it the right to bring a
    // window forward. Pass that on to the app, or it opens behind the others.
    // SAFETY: takes no pointers; failing only loses the courtesy.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// Paths in arguments come from the session as `/t/home/x`. An app only
/// understands them the Windows way.
fn for_windows(args: &[String]) -> Vec<String> {
    args.iter()
        .map(|arg| {
            let file = match arg.strip_prefix("~/") {
                Some(rest) => session::home().join(rest),
                None => session::to_windows(arg),
            };
            if arg.starts_with(['/', '~']) && file.exists() {
                file.to_string_lossy().replace('/', "\\")
            } else {
                arg.clone()
            }
        })
        .collect()
}

/// Start a Windows app with a normal Windows environment.
pub fn app(program: &str, args: &[String], dir: Option<&Path>) -> io::Result<()> {
    run_app(program, args, dir, UserEnvironment::read(), false).map(drop)
}

/// The same, and wait for it to close.
pub fn app_and_wait(program: &str, args: &[String], dir: Option<&Path>) -> io::Result<i32> {
    run_app(program, args, dir, UserEnvironment::read(), true)
}

/// The same, until somebody closes it, `over` is set or this program ends.
pub fn app_until(program: &str, args: &[String], over: &OwnedHandle) -> io::Result<()> {
    let words = std::iter::once(program).chain(args.iter().map(String::as_str));
    if dry_run(&format!("app {}", command_line(words))) {
        return Ok(());
    }
    let program = find_program(program).ok_or(io::ErrorKind::NotFound)?;
    allow_foreground();
    let environment = UserEnvironment::read();
    let app = create(&program, args, None, environment.as_ref(), Console::Own)?;
    let job = job();
    let either = [app.as_raw_handle(), over.as_raw_handle()];
    // SAFETY: every handle is open for as long as the calls take. The program goes with its
    // job, which is dropped in between.
    unsafe {
        if let Some(job) = &job {
            AssignProcessToJobObject(job.as_raw_handle(), app.as_raw_handle());
        }
        WaitForMultipleObjects(2, either.as_ptr(), 0, INFINITE);
        drop(job);
        WaitForSingleObject(app.as_raw_handle(), INFINITE);
    }
    Ok(())
}

/// Start a terminal that runs one of the session's commands, which needs the session's
/// environment.
pub fn terminal(program: &str, args: &[String], dir: Option<&Path>) -> io::Result<()> {
    run_app(program, args, dir, None, false).map(drop)
}

fn run_app(
    program: &str,
    args: &[String],
    dir: Option<&Path>,
    environment: Option<UserEnvironment>,
    wait: bool,
) -> io::Result<i32> {
    let args = for_windows(args);
    let words = std::iter::once(program).chain(args.iter().map(String::as_str));
    if dry_run(&format!("app {}", command_line(words))) {
        return Ok(0);
    }
    allow_foreground();
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let dir = dir.or(home.as_deref());
    if let Some(found) = find_program(program).filter(|path| is_exe(path)) {
        // A console of its own, or a terminal would hold the caller's output
        // open and whoever reads that would wait until it is closed.
        match create(&found, &args, dir, environment.as_ref(), Console::Own) {
            Err(error) if error.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED as i32) => {}
            Ok(process) if wait => return Ok(exit_code(&process)),
            other => return other.map(|_| 0),
        }
    }
    shell_execute(program, &args, dir).map(|()| 0)
}

/// Open an installed app by the id the dock and launcher list it under.
pub fn app_id(id: &str) -> io::Result<()> {
    let target = if id.contains("://") {
        id.to_owned()
    } else {
        format!(r"shell:AppsFolder\{id}")
    };
    open(&target)
}

/// Open an address, a document or a settings page with whatever Windows uses.
pub fn open(target: &str) -> io::Result<()> {
    if dry_run(&format!("open {target}")) {
        return Ok(());
    }
    allow_foreground();
    shell_execute(target, &[], None)
}

/// A job that ends with this process, however that ends. Only the program put into it is
/// in there, and none that it starts itself, such as a browser.
fn job() -> Option<OwnedHandle> {
    // SAFETY: an all-zero information block is valid, the pointers are to live values
    // of the size given, and the handle is owned from here on.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let job = OwnedHandle::from_raw_handle(job);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        let set = SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        );
        (set != 0).then_some(job)
    }
}

/// Pass on what a program prints, with Linux' line ends. With Windows' own a carriage
/// return stays on every value that bash reads from it.
fn pass_on(mut from: impl io::Read, mut to: impl io::Write) -> io::Result<()> {
    let mut bytes = [0; 8192];
    let mut held = false;
    loop {
        let read = from.read(&mut bytes)?;
        let mut text = Vec::with_capacity(read + 1);
        for &byte in &bytes[..read] {
            if held && byte != b'\n' {
                text.push(b'\r');
            }
            held = byte == b'\r';
            if !held {
                text.push(byte);
            }
        }
        if read == 0 && held {
            text.push(b'\r');
        }
        to.write_all(&text)?;
        to.flush()?;
        if read == 0 {
            return Ok(());
        }
    }
}

/// Ctrl+C in a terminal goes to every program in it, and what it means is for the one that
/// is run to say. A program that is told to ignore it would hand that on.
unsafe extern "system" fn leave_it_to_the_other(event: u32) -> i32 {
    i32::from([CTRL_C_EVENT, CTRL_BREAK_EVENT].contains(&event))
}

/// Start a program that ends when this one does, or when what comes with it is dropped.
/// Whoever ends this one without a word means the other.
pub fn tied(command: &mut std::process::Command) -> io::Result<(Child, Option<OwnedHandle>)> {
    let child = command.spawn()?;
    let job = job();
    if let Some(job) = &job {
        // SAFETY: both handles are open for as long as the call takes.
        unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) };
    }
    Ok((child, job))
}

/// Run a program for as long as this one runs, and give its exit code. What it prints into
/// a pipe to us is passed on.
pub fn with_us(command: &mut std::process::Command) -> io::Result<i32> {
    // SAFETY: the handler is a function of ours, and touches nothing.
    unsafe { SetConsoleCtrlHandler(Some(leave_it_to_the_other), 1) };
    let (mut child, _job) = tied(command)?;
    if let Some(printed) = child.stdout.take() {
        // Nobody may be reading any more. Then the program hears that from its own pipe.
        let _ = pass_on(printed, io::stdout());
    }
    Ok(child.wait()?.code().unwrap_or(1))
}

/// Run this program once more, beside whoever asks and without anything it has open.
/// By its own name: the one that asks may go by a command's.
pub fn ourselves(args: &[&str]) -> io::Result<()> {
    beside("winmakase-omarchy.exe", args)
}

pub fn beside(name: &str, args: &[&str]) -> io::Result<()> {
    let program = std::env::current_exe()?.with_file_name(name);
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    create(&program, &args, program.parent(), None, Console::Hidden).map(drop)
}

/// Start one of Omarchy's own commands, in the session and out of sight. Nothing comes
/// back when it was only to be said.
pub fn session_command(words: &[String]) -> io::Result<Option<OwnedHandle>> {
    if dry_run(&format!(
        "session {}",
        command_line(words.iter().map(String::as_str))
    )) {
        return Ok(None);
    }
    let (program, args) = in_session(words)?;
    create(&program, &args, None, None, Console::Hidden).map(Some)
}

/// The program and arguments that run `words` with the session's own PATH: the
/// program itself, or bash when it is a script.
pub fn in_session(words: &[String]) -> io::Result<(PathBuf, Vec<String>)> {
    let missing = || io::Error::from_raw_os_error(ERROR_FILE_NOT_FOUND as i32);
    let (command, args) = words.split_first().ok_or_else(missing)?;
    let found = find_command(command).ok_or_else(missing)?;
    if is_exe(&found) {
        return Ok((found, args.to_vec()));
    }
    let bash = session::bash().ok_or_else(missing)?;
    let mut all = vec![session::posix(&found)];
    all.extend_from_slice(args);
    Ok((bash, all))
}

/// Run one of the session's commands in the terminal this was started in.
pub fn session_here(words: &[String]) -> io::Result<i32> {
    use std::os::windows::process::CommandExt as _;

    let (program, args) = in_session(words)?;
    let mut command = winmakase_start::quiet(program);
    with_us(winmakase_start::say(&mut command, args).creation_flags(terminal::flags()))
}

/// Run Omarchy's own script of this name, for the ways of calling a command that
/// are not worth writing twice. It reads and prints where this program would.
pub fn original(name: &str, args: &[String]) -> crate::Outcome {
    use std::os::windows::process::CommandExt as _;

    let script = session::omarchy_path().ok_or("OMARCHY_PATH is not set")?;
    let bash = session::bash().ok_or("QS_BASH does not name a bash")?;
    let mut command = winmakase_start::quiet(bash);
    winmakase_start::say(&mut command, [format!("{script}/bin/{name}")]);
    let status = winmakase_start::say(&mut command, args)
        .creation_flags(terminal::flags())
        .status()
        .map_err(|error| format!("{name}: {error}"))?;
    Ok(status.code().unwrap_or(1))
}

/// Run `words` in a new terminal window of its own, in the session. Windows
/// puts it in the user's default terminal.
pub fn console(words: &[String], dir: Option<&Path>) -> io::Result<()> {
    if dry_run(&format!(
        "console {}",
        command_line(words.iter().map(String::as_str))
    )) {
        return Ok(());
    }
    allow_foreground();
    let (program, args) = in_session(words)?;
    create(&program, &args, dir, None, Console::Own).map(drop)
}

/// The program Windows opens web addresses with.
pub fn default_browser() -> Option<String> {
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    let scheme = wide("https");
    // SAFETY: the buffer and its length describe each other, and the strings are
    // NUL-terminated or null.
    let result = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            scheme.as_ptr(),
            null(),
            path.as_mut_ptr(),
            &mut length,
        )
    };
    (result == 0 && length > 1)
        .then(|| String::from_utf16_lossy(&path[..length as usize - 1]))
        .filter(|path| is_exe(Path::new(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_ends_become_linuxs_wherever_the_reading_stops() {
        /// One byte at a time.
        struct Slow<'a>(&'a [u8]);
        impl io::Read for Slow<'_> {
            fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
                let length = self.0.len().min(1);
                into[..length].copy_from_slice(&self.0[..length]);
                self.0 = &self.0[length..];
                Ok(length)
            }
        }
        let printed = b"one\r\n\r\r\ntwo\rthree\nend\r";
        for reader in [&mut Slow(printed) as &mut dyn io::Read, &mut &printed[..]] {
            let mut passed = Vec::new();
            pass_on(reader, &mut passed).unwrap();
            assert_eq!(passed, b"one\n\r\ntwo\rthree\nend\r");
        }
    }

    #[test]
    fn an_agent_comes_behind_env_with_what_it_is_to_find() {
        // As Omarchy's script puts it: `env -u CLAUDE_CONFIG_DIR OMARCHY_AGENT_CLAUDE_HOME= claude`.
        let words = "env -u A B= env C=x=y -- z=1".split(' ').map(str::to_owned);
        let words: Vec<String> = words.collect();
        let (set, rest) = behind_env(&words);
        let set: Vec<_> = set.iter().map(|(n, v)| (&**n, v.as_deref())).collect();
        assert_eq!(set, [("A", None), ("B", Some("")), ("C", Some("x=y"))]);
        assert_eq!(rest, ["--", "z=1"]);
        assert_eq!(behind_env(&words[3..4]).1, ["B="]);
    }

    #[test]
    fn npms_script_says_what_it_starts() {
        // The last lines of codex.cmd and agent-browser.cmd, as npm 11 wrote them.
        let folder = crate::git::made_up::folder("npm");
        std::fs::write(folder.join("node.exe"), "").unwrap();
        let of = |script: &str| behind_npm(script, &folder).unwrap();
        let (program, words) = of(
            "SETLOCAL\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% \
             & \"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n",
        );
        assert_eq!(program, folder.join("node.exe"));
        assert_eq!(
            words.iter().map(PathBuf::from).collect::<Vec<_>>(),
            [folder.join(r"node_modules\@openai\codex\bin\codex.js")]
        );
        let (program, words) =
            of("@ECHO off\r\n\"%~dp0node_modules\\agent-browser\\a.exe\" %*\r\n");
        assert_eq!(program, folder.join(r"node_modules\agent-browser\a.exe"));
        assert!(words.is_empty());
        for other in ["@echo off\r\nnode x.js %1\r\n", "%*", ""] {
            assert_eq!(behind_npm(other, &folder), None);
        }
        crate::git::discard(&folder);
    }

    #[test]
    #[should_panic(expected = "would have opened")]
    fn a_test_cannot_open_a_terminal() {
        let _ = terminal("cmd.exe", &["/c".into(), "exit".into()], None);
    }

    #[test]
    fn a_fresh_environment_does_not_carry_the_session() {
        // SAFETY: the variable is this test's own.
        unsafe { std::env::set_var("WINMAKASE_TEST_SESSION_ONLY", "1") };
        let environment = UserEnvironment::read().expect("this user's environment");
        let names: Vec<String> = environment
            .variables()
            .into_iter()
            .map(|(name, _)| name.to_string_lossy().to_ascii_uppercase())
            .collect();
        assert!(names.iter().any(|name| name == "PATH"));
        assert!(names.iter().any(|name| name == "SYSTEMROOT"));
        assert!(
            !names
                .iter()
                .any(|name| name == "WINMAKASE_TEST_SESSION_ONLY")
        );
    }
}
