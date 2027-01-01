//! Processes, each known by its id, the moment it started and its file.
//!
//! Windows gives ids out again, so an id alone may be somebody else's by now.
//! Nothing here finds a process by its name.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::io::{self, Read};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows_sys::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessInformation,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, STATUS_INFO_LENGTH_MISMATCH, STILL_ACTIVE, UNICODE_STRING,
    WAIT_FAILED, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::Pipes::PeekNamedPipe;
use windows_sys::Win32::System::ProcessStatus::{
    EnumProcesses, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    GetCurrentProcess, GetExitCodeProcess, GetProcessIoCounters, GetProcessTimes, IO_COUNTERS,
    OpenProcess, OpenProcessToken, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, STARTUPINFOW,
    TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;

use crate::patience::Work;
use crate::place::Place;
use crate::wide;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pub role: String,
    pub id: u32,
    /// In Windows' own count, 100 ns each.
    pub started: u64,
    pub path: PathBuf,
}

/// An open handle. Its process keeps its id and its exit code while we have it.
pub struct Held(HANDLE);

// SAFETY: a process handle may be used and closed from any thread.
unsafe impl Send for Held {}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

impl AsRawHandle for Held {
    fn as_raw_handle(&self) -> HANDLE {
        self.0
    }
}

impl Held {
    pub fn end(&self) {
        // SAFETY: only used with a retained launch or verified recovery handle.
        unsafe { TerminateProcess(self.0, 1) };
    }

    pub fn wait(&self, seconds: u32) -> bool {
        self.wait_for(Duration::from_secs(seconds.into()))
    }

    pub fn wait_for(&self, limit: Duration) -> bool {
        // SAFETY: we own the process handle for the whole wait.
        unsafe { WaitForSingleObject(self.0, limit.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    pub(crate) fn open(id: u32, access: u32) -> Option<Self> {
        // SAFETY: no pointers; a null handle is a failure.
        let handle = unsafe { OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
        (!handle.is_null()).then_some(Self(handle))
    }

    pub fn raw(&self) -> HANDLE {
        self.0
    }

    /// Whether it has ended and its files are closed. Its exit code is known before that, and
    /// for one that we only look at that has to do: we may not wait for it.
    pub fn ended(&self) -> bool {
        // SAFETY: a valid handle, and Windows says so when it isn't for waiting.
        match unsafe { WaitForSingleObject(self.0, 0) } {
            WAIT_FAILED => self.exit_code().is_some(),
            answer => answer == WAIT_OBJECT_0,
        }
    }

    pub fn exit_code(&self) -> Option<u32> {
        let mut code = 0;
        // SAFETY: a valid handle and out-pointer.
        let known = unsafe { GetExitCodeProcess(self.0, &mut code) } != 0;
        (known && code != STILL_ACTIVE as u32).then_some(code)
    }

    /// When it began, when it ended, and its time in Windows and in its own code.
    fn times(&self) -> Option<[u64; 4]> {
        // SAFETY: a valid handle and four out-pointers.
        let times = unsafe {
            let mut times: [FILETIME; 4] = zeroed();
            let [started, ended, kernel, user] = &mut times;
            (GetProcessTimes(self.0, started, ended, kernel, user) != 0).then_some(times)
        };
        times.map(|all| all.map(|t| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)))
    }

    fn started(&self) -> Option<u64> {
        self.times().map(|[started, ..]| started)
    }

    /// What it has done so far. What Windows doesn't say counts as nothing.
    pub fn work(&self) -> Work {
        // SAFETY: a valid handle, and structures as long as they say.
        let (memory, io) = unsafe {
            let mut memory: PROCESS_MEMORY_COUNTERS = zeroed();
            let mut io: IO_COUNTERS = zeroed();
            GetProcessMemoryInfo(self.0, &mut memory, size_of_val(&memory) as u32);
            GetProcessIoCounters(self.0, &mut io);
            (memory, io)
        };
        Work {
            cpu: self
                .times()
                .map_or(0, |[.., kernel, user]| (kernel + user) / 10_000),
            pages: memory.PageFaultCount.into(),
            read: io.ReadTransferCount,
            operations: io.ReadOperationCount + io.WriteOperationCount + io.OtherOperationCount,
        }
    }

    fn path(&self) -> PathBuf {
        let mut text = [0u16; 1024];
        let mut length = text.len() as u32;
        // SAFETY: the buffer is as long as it says.
        let known =
            unsafe { QueryFullProcessImageNameW(self.0, 0, text.as_mut_ptr(), &mut length) } != 0;
        let length = if known { length as usize } else { 0 };
        OsString::from_wide(&text[..length]).into()
    }
}

impl Process {
    /// Any program there is, so with the right to ask its name and age and with no other.
    pub fn look(id: u32, role: &str) -> Option<Self> {
        let held = Held::open(id, 0)?;
        if held.ended() {
            return None;
        }
        Some(Self {
            role: role.to_owned(),
            id,
            started: held.started()?,
            path: held.path(),
        })
    }

    pub fn this(role: &str) -> Option<Self> {
        Self::look(std::process::id(), role)
    }

    /// This process and no other, if it still is there.
    fn same(&self, access: u32) -> Option<Held> {
        let held = Held::open(self.id, access)?;
        (!held.ended() && held.started() == Some(self.started) && held.path() == self.path)
            .then_some(held)
    }

    /// Only after matching the recorded launch to our installed program.
    pub(crate) fn reclaim(&self) -> Option<Held> {
        self.watch()?;
        self.same(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE)
    }

    /// One of ours, to be waited for.
    pub fn hold(&self) -> Option<Held> {
        self.same(PROCESS_SYNCHRONIZE)
    }

    /// One that is not ours: only to see whether it is still there.
    pub fn watch(&self) -> Option<Held> {
        self.same(0)
    }

    pub fn alive(&self) -> bool {
        self.hold().is_some()
    }

    /// Whether it is gone within this time.
    pub fn goes_within(&self, seconds: u64) -> bool {
        all_go_within(std::slice::from_ref(self), seconds)
    }

    /// Whether we may end it. Another user's or an administrator's we may not.
    pub fn may_be_ended(&self) -> bool {
        self.same(PROCESS_TERMINATE).is_some()
    }

    /// End this one and no other.
    pub fn end(&self) {
        if let Some(held) = self.same(PROCESS_TERMINATE) {
            // SAFETY: a valid handle, opened to be ended.
            unsafe { TerminateProcess(held.0, 1) };
        }
    }
}

impl std::fmt::Display for Process {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.role, self.id)
    }
}

/// Whether they are all gone within this time.
pub fn all_go_within(processes: &[Process], seconds: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    processes.iter().all(|process| {
        process.hold().is_none_or(|held| {
            let left = end.saturating_duration_since(Instant::now());
            // SAFETY: a valid handle, opened to be waited for.
            unsafe { WaitForSingleObject(held.0, left.as_millis() as u32) == WAIT_OBJECT_0 }
        })
    })
}

pub fn list(processes: &[Process]) -> String {
    let words: Vec<String> = processes.iter().map(ToString::to_string).collect();
    words.join(", ")
}

/// Every process there is, as far as we may look at it. Its role is its file's name.
pub fn all() -> Vec<Process> {
    let mut ids = vec![0u32; 8192];
    let mut used = 0;
    // SAFETY: the buffer is as long as it says.
    unsafe { EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut used) };
    ids.truncate(used as usize / 4);
    ids.into_iter()
        .filter_map(|id| {
            let mut process = Process::look(id, "")?;
            process.role = process
                .path
                .file_stem()?
                .to_string_lossy()
                .to_ascii_lowercase();
            Some(process)
        })
        .collect()
}

/// The names that a program of ours can have, as the list of processes gives
/// them: what was packed, the commands' other names, and what setup copied
/// from Git, bash among it, which no package lists.
pub(crate) fn script_names(app: &Path) -> Option<HashSet<String>> {
    let mut names = HashSet::new();
    for path in crate::files::packed(app)
        .into_iter()
        .chain(crate::files::commands(app)?)
        .chain(crate::git::files(app))
    {
        let name = Path::new(&path).file_name()?.to_str()?.to_ascii_lowercase();
        if let Some(stem) = name.strip_suffix(".exe") {
            names.insert(stem.to_owned());
        }
    }
    Some(names)
}

/// One look, after the bar, its helpers and the window manager have ended.
/// Only a program with one of our names can be ours. Keep every other parent
/// in the snapshot without opening it: it can be the user's terminal, even
/// when its child runs our copy of bash.
pub(crate) fn scripts(
    names: &HashSet<String>,
    app: &Path,
    keeper: &Process,
    exclude: &[u32],
) -> Option<Vec<(Process, Held)>> {
    let mut tree = BTreeMap::new();
    let ok = each(&mut |item| {
        if !item.here {
            return;
        }
        let part = if names.contains(item.name) {
            Process::look(item.id, item.name)
                .filter(|p| p.started == item.started && is_below(&p.path, app))
        } else {
            None
        };
        tree.insert(item.id, (item.parent, item.started, part));
    });
    if !ok || tree.get(&keeper.id)?.1 != keeper.started {
        return None;
    }
    let mut scripts = Vec::new();
    'part: for (&id, &(mut parent, mut birth, ref candidate)) in &tree {
        let Some(process) = candidate else { continue };
        if birth < keeper.started || exclude.contains(&id) || process.path.parent() == Some(app) {
            continue;
        }
        while let Some(&(above, started, ref owner)) = tree.get(&parent) {
            // A later birth means the parent is gone and its number reused.
            if started > birth || parent == keeper.id {
                break;
            }
            if started == birth || owner.is_none() {
                continue 'part;
            }
            (parent, birth) = (above, started);
        }
        if let Some(held) = process.reclaim() {
            scripts.push((process.clone(), held));
        }
    }
    Some(scripts)
}

/// Those with one of these file names, without looking at every other process.
/// The keeper asks this once a second.
pub fn named(names: &[&str]) -> Vec<Process> {
    let mut found = Vec::new();
    each(&mut |listed| {
        if names.contains(&listed.name) {
            found.extend(Process::look(listed.id, listed.name));
        }
    });
    found
}

/// Who started whom, by number. One that has ended is still named by what it started, and
/// Windows gives its number out again.
pub struct Parents(BTreeMap<u32, u32>);

impl Parents {
    pub fn now() -> Self {
        let mut all = BTreeMap::new();
        each(&mut |listed| all.extend([(listed.id, listed.parent)]));
        Self(all)
    }

    /// The one that started it, if that still runs.
    pub fn of(&self, process: &Process) -> Option<Process> {
        let parent = Process::look(*self.0.get(&process.id)?, "")?;
        (parent.started < process.started).then_some(parent)
    }
}

/// Whether it is on our desktop: each account that is signed in has its own, by the number
/// of its session. True as well when Windows doesn't say.
pub fn is_here(id: u32) -> bool {
    let mut is = None;
    each(&mut |listed| {
        if listed.id == id {
            is = Some(listed.here);
        }
    });
    is.unwrap_or(true)
}

/// Those with this file name on our desktop, by number, whoever they belong to. None when Windows
/// doesn't say.
pub fn here(name: &str) -> Option<Vec<u32>> {
    let mut ids = Vec::new();
    let is_known = each(&mut |listed| {
        if listed.here && listed.name == name {
            ids.push(listed.id);
        }
    });
    is_known.then_some(ids)
}

struct Listed<'a> {
    id: u32,
    /// Which one started it, whether or not that still runs.
    parent: u32,
    started: u64,
    /// Its file's name in small letters and without `.exe`.
    name: &'a str,
    /// Whether it is on our desktop.
    here: bool,
}

/// Calls `tell` with every process. False when there is no list. Windows' other lists leave
/// out which desktop it is, and asked about another account's process it says no.
fn each(tell: &mut dyn FnMut(Listed)) -> bool {
    let mut list = vec![0u64; 1 << 17];
    loop {
        let size = (list.len() * 8) as u32;
        let mut needed = 0;
        // SAFETY: the list is as long as it says.
        let status = unsafe {
            let to = list.as_mut_ptr().cast();
            NtQuerySystemInformation(SystemProcessInformation, to, size, &mut needed)
        };
        match status {
            // Some more, for those that start in between.
            STATUS_INFO_LENGTH_MISMATCH => list = vec![0; needed as usize / 8 + (1 << 14)],
            0.. => break,
            _ => return false,
        }
    }
    let mut ours = 0;
    // SAFETY: a valid out-pointer.
    let known = unsafe { ProcessIdToSessionId(std::process::id(), &mut ours) } != 0;
    let mut at: *const u8 = list.as_ptr().cast();
    loop {
        // SAFETY: Windows filled the list: each entry says how far the next one is, the last
        // one 0, and a name lies in the list as well. Entries are aligned for their pointers.
        let (entry, name) = unsafe {
            let entry = &*at.cast::<SYSTEM_PROCESS_INFORMATION>();
            let UNICODE_STRING { Length, Buffer, .. } = entry.ImageName;
            let name = match Buffer.is_null() {
                true => &[],
                false => std::slice::from_raw_parts(Buffer, Length as usize / 2),
            };
            (entry, String::from_utf16_lossy(name).to_ascii_lowercase())
        };
        tell(Listed {
            id: entry.UniqueProcessId as usize as u32,
            // Windows' own header calls it `InheritedFromUniqueProcessId`.
            parent: entry.Reserved2 as usize as u32,
            // CreateTime, 32 bytes into SYSTEM_PROCESS_INFORMATION. Check
            // against the keeper's own GetProcessTimes before using this list.
            started: u64::from_le_bytes(entry.Reserved1[24..32].try_into().unwrap()),
            name: name.trim_end_matches(".exe"),
            here: !known || entry.SessionId == ours,
        });
        if entry.NextEntryOffset == 0 {
            return true;
        }
        // SAFETY: as above.
        at = unsafe { at.add(entry.NextEntryOffset as usize) };
    }
}

/// As Windows takes them, for which big and small letters are the same.
fn lower(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

pub fn is_below(path: &Path, folder: &Path) -> bool {
    lower(path).starts_with(&(lower(folder) + "\\"))
}

/// Windows Sandbox may write a folder with other letters the second time it is asked.
pub fn is_same(one: &Path, other: &Path) -> bool {
    lower(one) == lower(other)
}

pub type Environment = BTreeMap<String, String>;

/// What Windows gives this user's programs at a sign-in.
pub fn users_environment() -> Result<Environment, String> {
    let failed = || io::Error::last_os_error().to_string();
    let mut all = Environment::new();
    // SAFETY: the token is closed once, and the block is a list of texts that each end in a
    // zero, with an empty one at the end, and is given back once.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY | TOKEN_DUPLICATE,
            &mut token,
        ) == 0
        {
            return Err(failed());
        }
        let mut block = std::ptr::null_mut();
        let made = CreateEnvironmentBlock(&mut block, token, 0);
        let error = failed();
        CloseHandle(token);
        if made == 0 {
            return Err(error);
        }
        let mut at = block.cast::<u16>().cast_const();
        while *at != 0 {
            let length = (0..).take_while(|unit| *at.add(*unit) != 0).count();
            let line = String::from_utf16_lossy(std::slice::from_raw_parts(at, length));
            if let Some((name, value)) = line.split_once('=')
                && !name.is_empty()
            {
                all.insert(name.to_owned(), value.to_owned());
            }
            at = at.add(length + 1);
        }
        DestroyEnvironmentBlock(block);
    }
    Ok(all)
}

/// One argument, as `CommandLineToArgvW` and the C runtime undo it.
fn quote(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        return argument.to_owned();
    }
    let mut out = String::from('"');
    let mut slashes = 0;
    for c in argument.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        out.extend(std::iter::repeat_n(
            '\\',
            if c == '"' { slashes * 2 + 1 } else { slashes },
        ));
        slashes = 0;
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

/// Start a program that owes nothing to whoever started us: exactly this
/// environment, no window, none of our open files, and out of the terminal's job
/// where that is allowed. Closing the terminal or piping our output does nothing to it.
pub fn start(
    role: &str,
    program: &Path,
    arguments: &[&str],
    folder: &Path,
    environment: &Environment,
) -> Result<Process, String> {
    start_held(role, program, arguments, folder, environment).map(|(process, _)| process)
}

pub(crate) fn start_held(
    role: &str,
    program: &Path,
    arguments: &[&str],
    folder: &Path,
    environment: &Environment,
) -> Result<(Process, Held), String> {
    let words = std::iter::once(program.to_string_lossy().into_owned())
        .chain(arguments.iter().map(|a| (*a).to_owned()));
    let line: Vec<String> = words.map(|word| quote(&word)).collect();
    let mut sorted: Vec<_> = environment.iter().collect();
    sorted.sort_by_key(|(name, _)| name.to_uppercase());
    let mut block: Vec<u16> = Vec::new();
    for (name, value) in sorted {
        block.extend(wide(format!("{name}={value}")));
    }
    block.push(0);
    // Not in a process group of its own: that would switch Ctrl+C off, for everything it
    // starts as well. Without a window it isn't in the terminal's console anyway.
    let flags = CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT;
    for flags in [flags | CREATE_BREAKAWAY_FROM_JOB, flags] {
        let mut line = wide(line.join(" "));
        // SAFETY: every string is NUL-terminated and outlives the call, the block
        // ends in an empty string, and both handles are closed once.
        unsafe {
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                ..zeroed()
            };
            let mut made: PROCESS_INFORMATION = zeroed();
            if CreateProcessW(
                wide(program).as_ptr(),
                line.as_mut_ptr(),
                null(),
                null(),
                0,
                flags,
                block.as_ptr().cast(),
                wide(folder).as_ptr(),
                &startup,
                &mut made,
            ) != 0
            {
                CloseHandle(made.hThread);
                let held = Held(made.hProcess);
                if let Some(process) = Process::look(made.dwProcessId, role)
                    && !process.path.as_os_str().is_empty()
                {
                    return Ok((process, held));
                }
                if !held.ended() {
                    held.end();
                }
                return Err(format!("{} ended at once", program.display()));
            }
        }
    }
    Err(format!(
        "{} did not start: {}",
        program.display(),
        io::Error::last_os_error()
    ))
}

#[derive(Default)]
pub struct Ran {
    /// Nothing when it was still running at the end of its time, and was ended.
    pub code: Option<i32>,
    pub said: String,
}

impl Ran {
    pub fn well(&self) -> bool {
        self.code == Some(0)
    }

    /// A command that answers a question owes us more than a successful exit.
    pub fn into_answer(self, what: impl std::fmt::Display) -> Result<String, String> {
        if !self.well() {
            Err(format!("{what}: {}", self.why()))
        } else if self.said.is_empty() {
            Err(format!("{what} gave no answer"))
        } else {
            Ok(self.said)
        }
    }

    pub fn why(&self) -> String {
        match self.code {
            Some(code) => format!("exit {code} {}", self.said).trim().to_owned(),
            None => "no answer in time".into(),
        }
    }
}

/// For a program that goes on in the terminal this one was started in, with its input and
/// output. Nothing that has no terminal may use it: the program would get a window.
#[expect(clippy::disallowed_methods, reason = "it has this very terminal")]
pub fn in_this_terminal(program: &Path) -> Command {
    Command::new(program)
}

/// Windows' own tar, which reads and writes zip files. No path is told to it: it can't open one
/// with letters that the code page of this Windows lacks, as below a Japanese name on an English
/// one. So it works in the folder, and gets what it reads as its input.
pub fn tar(arguments: &[&str], input: Stdio, folder: &Path, limit: Duration) -> Ran {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let tar = Path::new(&windows).join(r"System32\tar.exe");
    run(&tar, arguments, input, folder, &Place::plain(), limit)
}

/// Read only what is already in the pipe. A descendant can keep the write end open
/// indefinitely, even after the program we asked has given its whole answer.
fn drain(pipe: &mut (impl Read + AsRawHandle), bytes: &mut Vec<u8>) -> io::Result<bool> {
    let mut count = 0;
    // SAFETY: the pipe stays open for the call. Only the byte count is requested.
    let ok = unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut count,
            null_mut(),
        )
    };
    if ok == 0 {
        let error = io::Error::last_os_error();
        return match error.kind() {
            io::ErrorKind::BrokenPipe => Ok(false),
            _ => Err(error),
        };
    }
    // We are the only reader. A writer can add bytes but cannot take these back.
    let start = bytes.len();
    bytes.resize(start + count as usize, 0);
    pipe.read_exact(&mut bytes[start..])?;
    Ok(count != 0)
}

/// Run a program to its end, out of sight.
pub fn run(
    program: &Path,
    arguments: &[&str],
    input: Stdio,
    folder: &Path,
    environment: &Environment,
    limit: Duration,
) -> Ran {
    let failed = |error: io::Error| Ran {
        code: Some(-1),
        said: format!("{}: {error}", program.display()),
    };
    let mut child = match winmakase_start::quiet(program)
        .args(arguments)
        .current_dir(folder)
        .env_clear()
        .envs(environment)
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return failed(error),
    };
    let mut stdout = child.stdout.take().expect("stdout was piped");
    let mut stderr = child.stderr.take().expect("stderr was piped");
    let mut out = Vec::new();
    let mut err = Vec::new();
    let end = Instant::now() + limit;
    let code = loop {
        // Check for exit first so the last read includes everything the child wrote.
        let status = match child.try_wait() {
            Ok(status) => status,
            Err(error) => return failed(error),
        };
        let read = match (drain(&mut stdout, &mut out), drain(&mut stderr, &mut err)) {
            (Ok(a), Ok(b)) => a || b,
            (Err(error), _) | (_, Err(error)) => {
                let _ = child.kill();
                return failed(error);
            }
        };
        if let Some(status) = status {
            break status.code().or(Some(-1));
        }
        if Instant::now() >= end {
            let _ = child.kill();
            break None;
        }
        if !read {
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let out = String::from_utf8_lossy(&out);
    let err = String::from_utf8_lossy(&err);
    let said = match (out.trim(), err.trim()) {
        ("", text) | (text, "") => text.to_owned(),
        (out, err) => format!("{out} {err}"),
    };
    Ran { code, said }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_answers_before_its_descendant_closes_the_pipe() {
        use std::io::Write as _;
        use std::time::{SystemTime, UNIX_EPOCH};

        const ROLE: &str = "WINMAKASE_PIPE_TEST";
        let now = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis()
        };
        let this = std::env::current_exe().unwrap();
        let only = [
            "--exact",
            "process::tests::a_child_answers_before_its_descendant_closes_the_pipe",
        ];
        match std::env::var(ROLE).as_deref() {
            Ok("holder") => {
                // Keep stdout open until the test lets go of stdin.
                let _ = io::stdin().read(&mut [0]);
                std::process::exit(0);
            }
            Ok("child") => {
                writeln!(io::stdout(), "\noff").unwrap();
                let holder = winmakase_start::quiet(&this)
                    .args(only)
                    .env(ROLE, "holder")
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap();
                drop(holder);
                // Measure the wait for the pipes, not how long the two programs took to start.
                writeln!(io::stderr(), "{}", now()).unwrap();
                std::process::exit(0);
            }
            _ => {}
        }
        let (input, release) = io::pipe().unwrap();
        let mut environment = Place::plain();
        environment.insert(ROLE.into(), "child".into());
        let answer = run(
            &this,
            &only,
            input.into(),
            &std::env::temp_dir(),
            &environment,
            Duration::from_secs(10),
        );
        drop(release);
        assert!(answer.well(), "{}", answer.why());
        assert!(
            answer.said.split_whitespace().any(|word| word == "off"),
            "{:?}",
            answer.said
        );
        let ended: u128 = answer
            .said
            .split_whitespace()
            .next_back()
            .unwrap()
            .parse()
            .unwrap();
        assert!(now().saturating_sub(ended) < 2000);
    }

    #[test]
    fn another_process_with_the_same_id_is_not_the_one_written_down() {
        let this = Process::this("test").unwrap();
        assert!(this.alive());
        let earlier = Process {
            started: this.started - 1,
            ..this.clone()
        };
        // Would end this very test if the id were enough.
        earlier.end();
        assert!(!earlier.alive());
        let elsewhere = Process {
            path: PathBuf::from(r"C:\elsewhere\test.exe"),
            ..this
        };
        elsewhere.end();
        assert!(!elsewhere.alive());
    }

    /// Whether a program ignores Ctrl+C is handed on to everything it starts, and so to every
    /// terminal that is opened from the session. This test starts itself, that one starts
    /// itself once more, and the last presses Ctrl+C in a console of its own.
    #[test]
    fn ctrl_c_works_in_what_is_started_from_a_program_we_started() {
        use windows_sys::Win32::System::Console::{
            CTRL_C_EVENT, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler,
        };
        const STAGE: &str = "WINMAKASE_TEST_STAGE";
        const PRESSED: u32 = 0xC000_013A;
        let this = std::env::current_exe().unwrap();
        let only = [
            "--exact",
            "process::tests::ctrl_c_works_in_what_is_started_from_a_program_we_started",
        ];
        match std::env::var(STAGE).as_deref() {
            Ok("1") => {
                let next = winmakase_start::quiet(&this)
                    .args(only)
                    .env(STAGE, "2")
                    .status();
                std::process::exit(next.unwrap().code().unwrap());
            }
            Ok(_) => {
                // SAFETY: no pointers. 0 means whoever has this console, which is only us.
                unsafe { GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0) };
                std::thread::sleep(Duration::from_secs(3));
                std::process::exit(7);
            }
            Err(_) => {}
        }
        // Whatever ran this test may have it switched off already.
        // SAFETY: no handler, only the switch.
        unsafe { SetConsoleCtrlHandler(None, 0) };
        let mut environment: Environment = std::env::vars()
            .filter(|(name, _)| !name.starts_with('='))
            .collect();
        environment.insert(STAGE.into(), "1".into());
        let first = start("test", &this, &only, &std::env::temp_dir(), &environment).unwrap();
        let held = first.hold().unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        while !held.ended() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(held.exit_code(), Some(PRESSED));
    }

    #[test]
    fn what_runs_on_another_desktop_is_not_here() {
        let mut names = BTreeMap::new();
        assert!(each(&mut |listed| drop(
            names.insert(listed.id, (listed.name.to_owned(), listed.here))
        )));
        let this = std::env::current_exe().unwrap();
        let this = this.file_stem().unwrap().to_string_lossy().to_lowercase();
        assert_eq!(names[&std::process::id()], (this.clone(), true));
        let none = Some(Vec::new());
        assert!(is_here(std::process::id()) && here("no such program") == none);
        assert!(here(&this).unwrap().contains(&std::process::id()));
        // Windows' own services are on the one that nobody sees, and don't let us ask them.
        let (_, services) = names.values().find(|(name, _)| name == "services").unwrap();
        assert!(!services && here("services") == none);
    }

    #[test]
    fn a_snapshot_distinguishes_the_keeper_from_a_reused_number() {
        let keeper = Process::this("keeper").unwrap();
        let mut found = None;
        assert!(each(&mut |p| if p.id == keeper.id {
            found = Some(p.started)
        }));
        assert_eq!(found, Some(keeper.started));
    }

    #[test]
    fn a_folder_whose_name_begins_the_same_is_another() {
        let app = Path::new(r"C:\Users\Pat\Winmakase\0.2.0");
        assert!(is_below(
            Path::new(r"c:\users\pat\winmakase\0.2.0\qs\qs.exe"),
            app
        ));
        assert!(!is_below(
            Path::new(r"C:\Users\Pat\Winmakase\0.2.01\qs.exe"),
            app
        ));
    }

    /// Windows knows the exit code first, closes the files after it, and only then says that a
    /// process has ended: 0.2, 2 to 11 and 3 to 12 ms after the end of a cmd.exe, twelve times
    /// of twelve. A bar that is started in between finds the lock of the one before and leaves.
    #[test]
    fn a_process_with_an_exit_code_has_not_ended_yet() {
        use std::os::windows::process::CommandExt as _;
        use windows_sys::Win32::Foundation::DBG_CONTINUE;
        use windows_sys::Win32::System::Diagnostics::Debug::{
            ContinueDebugEvent, EXIT_PROCESS_DEBUG_EVENT, WaitForDebugEvent,
        };
        use windows_sys::Win32::System::Threading::DEBUG_ONLY_THIS_PROCESS;

        // Between the two Windows waits for whoever debugs the process.
        let mut child = winmakase_start::quiet("cmd.exe")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .creation_flags(DEBUG_ONLY_THIS_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let held = Held::open(child.id(), PROCESS_SYNCHRONIZE).unwrap();
        let seen = Held::open(child.id(), 0).unwrap();
        assert!(!seen.ended());
        child.kill().unwrap();
        let mut last = false;
        while !last {
            // SAFETY: a structure for the answer, and the ids that came in it.
            unsafe {
                let mut event = zeroed();
                assert_ne!(WaitForDebugEvent(&mut event, 20_000), 0, "it never ended");
                last = event.dwDebugEventCode == EXIT_PROCESS_DEBUG_EVENT;
                if last {
                    assert_eq!(held.exit_code(), Some(1));
                    assert!(!held.ended());
                }
                ContinueDebugEvent(event.dwProcessId, event.dwThreadId, DBG_CONTINUE);
            }
        }
        child.wait().unwrap();
        assert!(held.ended() && seen.ended());
    }
}
