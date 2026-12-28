//! Starting Omarchy's shell, and starting it again.

use std::fs;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};

use crate::{Outcome, account, history, ipc, launch, out, plugins, session};

fn shell_config() -> Result<String, String> {
    let config = session::omarchy_path().ok_or("OMARCHY_PATH is not set")? + "/shell";
    if session::to_windows(&config).join("shell.qml").is_file() {
        Ok(config)
    } else {
        Err(format!("Omarchy shell config not found: {config}"))
    }
}

/// Where the shell works, and with it whatever is opened from the desktop: in the user's own
/// folder, as in Omarchy. Never in one of ours, because Windows can't delete a folder that
/// some program still works in. Qt reads a session path on the drive the shell runs from, so
/// a home on another drive won't do.
fn starts_in(omarchy: &Path, home: Option<PathBuf>) -> PathBuf {
    let drive = omarchy.ancestors().last().unwrap_or(omarchy);
    home.filter(|home| home.starts_with(drive))
        .unwrap_or_else(|| drive.to_owned())
}

fn quickshell(args: &[&str]) -> io::Result<Option<OwnedHandle>> {
    if let Some(omarchy) = session::omarchy_dir() {
        std::env::set_current_dir(starts_in(&omarchy, std::env::home_dir()))?;
    }
    let words: Vec<String> = std::iter::once("quickshell")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    launch::session_command(&words)
}

/// `omarchy-launch-shell`: start the shell in this session and leave it to run.
pub fn start(_: &[String]) -> Outcome {
    start_one().map(|_| 0)
}

/// The shell passes its rights on to whatever it starts, and to every plugin.
fn has_ordinary_rights() -> Result<(), String> {
    if account::is_raised() {
        return Err("This terminal runs as administrator, and the shell would then do so too, with everything it opens. Run this in an ordinary terminal.".into());
    }
    Ok(())
}

fn start_one() -> Result<Option<OwnedHandle>, String> {
    has_ordinary_rights()?;
    let config = shell_config()?;
    let background: Option<PathBuf> =
        session::read_link(&session::state_dir().join("current/background"));
    let background = background.map_or(String::new(), |path| session::posix(&path));
    // SAFETY: this process has one thread at this point.
    unsafe {
        // In a terminal they may be written the Windows way, and with such a home no plugin
        // that somebody has added loads.
        for name in session::FOLDERS {
            if let Some(folder) = session::folder(name) {
                std::env::set_var(name, folder);
            }
        }
        std::env::set_var("OMARCHY_STARTUP_BACKGROUND", background);
        for name in [
            "OMARCHY_STARTUP_NO_INTRO",
            "QS_DISABLE_FILE_WATCHER",
            "QS_NO_RELOAD_POPUP",
            "QS_DISABLE_CRASH_HANDLER",
        ] {
            std::env::set_var(name, "1");
        }
    }
    // Its detailed log has every window title, notification and typed reply in it. The keeper
    // says so when somebody has asked for that one, with full_logs in session.toml.
    // Said either way, as builds of the shell differ in what they do unasked.
    let detailed = if std::env::var_os("WINMAKASE_FULL_LOGS").is_some() {
        "--no-detailed-logs=false"
    } else {
        "--no-detailed-logs"
    };
    quickshell(&[detailed, "-n", "-p", &config])
        .map_err(|error| format!("could not start the shell: {error}"))
}

/// Have the keeper of the session do it, as it starts the shell whenever that ends. `None`
/// where no keeper runs.
fn by_the_keeper() -> Option<Outcome> {
    // The commands have a folder of their own beside it.
    let program = std::env::current_exe().ok()?;
    let keeper = program.parent()?.with_file_name("winmakase-session.exe");
    let asked = winmakase_start::quiet(keeper)
        .arg("restart-bar")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    if !ended(&asked, SILENT_FOR) {
        say_why_it_takes_long();
    }
    let answer = asked.wait_with_output().ok()?;
    match answer.status.code() {
        Some(0) => Some(Ok(0)),
        Some(3) => None,
        _ => Some(Err(String::from_utf8_lossy(&answer.stderr).trim().into())),
    }
}

/// Then somebody who waits in a terminal is told what for.
const SILENT_FOR: Duration = Duration::from_secs(10);

fn say_why_it_takes_long() {
    // A slow PC and a plugin that hangs look the same from here.
    out::tell("The bar and menu aren't back yet. On a slow PC that can take a minute.");
    if plugins::some_are_on().unwrap_or(false) {
        out::tell(
            "If they aren't back by then, the plugins you have added are switched off and they are started again.",
        );
    }
}

/// `omarchy-restart-shell`
pub fn restart(_: &[String]) -> Outcome {
    has_ordinary_rights()?;
    if let Some(done) = by_the_keeper() {
        return done;
    }
    if start_again()? {
        return Ok(0);
    }
    // A plugin may be what keeps it from coming up. Without one it is left alone, as it may
    // only be slow.
    if plugins::some_are_on()? {
        // Asked to end, it wouldn't answer either. And if it woke up now, it could write its
        // settings over what is switched off here.
        for shell in running(&shell_config()?) {
            stop(shell, Duration::ZERO);
        }
        let (off, names) = out::capture(|| plugins::aside(&[]));
        if off? == 0 {
            out::tell(format!(
                "They didn't come up, so these plugins are off now: {names}."
            ));
            if start_again()? {
                return Ok(0);
            }
        }
    }
    Err("Omarchy shell did not become ready after restart.".into())
}

/// The same for a command that goes on afterwards, and whether there is a shell again.
pub fn and_wait() -> bool {
    let program = std::env::current_exe().map(|this| this.with_file_name("winmakase-omarchy.exe"));
    let ended = program.and_then(|program| {
        winmakase_start::quiet(program)
            .arg("omarchy-restart-shell")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
    });
    ended.is_ok_and(|status| status.success())
}

fn quickshell_command(args: &[&str]) -> Option<Command> {
    let mut command = winmakase_start::quiet(launch::find_command("quickshell")?);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    Some(command)
}

/// The processes that run this shell. Quickshell knows them from its own files, so one
/// that is stuck is among them.
fn running(config: &str) -> Vec<u32> {
    let listed = quickshell_command(&["list", "-a", "-j"]).and_then(|mut list| list.output().ok());
    listed.map_or_else(Vec::new, |listed| shells(&listed.stdout, config))
}

fn shells(listed: &[u8], config: &str) -> Vec<u32> {
    // Quickshell has it by its drive, the session without, and a drive can stand for a
    // folder on another. So it is the file that counts and not how it is written.
    let file = |path: &str| fs::canonicalize(session::to_windows(path)).ok();
    let Some(ours) = file(&format!("{config}/shell.qml")) else {
        return Vec::new();
    };
    let all: Vec<Value> = serde_json::from_slice(listed).unwrap_or_default();
    all.iter()
        .filter(|one| one["config_path"].as_str().and_then(file).as_ref() == Some(&ours))
        .filter_map(|one| one["pid"].as_u64()?.try_into().ok())
        .collect()
}

/// Wait for a process to end, for as long as this at most.
fn ended(process: &impl AsRawHandle, limit: Duration) -> bool {
    // SAFETY: the handle is open.
    unsafe { WaitForSingleObject(process.as_raw_handle(), limit.as_millis() as u32) == 0 }
}

/// Ask a shell to end, and end it when it is stuck: a new one doesn't start beside it.
fn stop(id: u32, patience: Duration) {
    const RIGHTS: u32 = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
    // SAFETY: plain numbers.
    let process = unsafe { OpenProcess(RIGHTS, 0, id) };
    if process.is_null() {
        return;
    }
    // SAFETY: just opened, and nobody else's.
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    let asking = quickshell_command(&["kill", "--pid", &id.to_string()])
        .and_then(|mut kill| kill.stdout(Stdio::null()).spawn().ok());
    if !ended(&process, patience) {
        history::log("the shell didn't answer and was ended");
        // SAFETY: the handle is open, with the right for this.
        unsafe { TerminateProcess(process.as_raw_handle(), 1) };
        ended(&process, Duration::from_secs(5));
    }
    // It may still wait for an answer.
    if let Some(mut asking) = asking {
        let _ = asking.kill();
        let _ = asking.wait();
    }
}

/// End the shell and start it, and say whether it is there to stay. It answers before it
/// loads what somebody has added, and that can still end it or keep it from ever answering
/// again.
fn start_again() -> Result<bool, String> {
    let config = shell_config()?;
    for shell in running(&config) {
        stop(shell, Duration::from_secs(10));
    }
    let shell = start_one()?;
    let ask = |what| ipc::call_within(&["shell", what], Duration::from_millis(500));
    let pause = Duration::from_millis(100);
    let gone = || match &shell {
        // It gives way to one that somebody else has started meanwhile.
        Some(shell) => ended(shell, pause) && running(&config).is_empty(),
        None => {
            thread::sleep(pause);
            false
        }
    };
    let started = Instant::now();
    let mut told = false;
    let mut answers_since = None;
    while started.elapsed() < Duration::from_secs(60) {
        if !told && started.elapsed() > SILENT_FOR {
            say_why_it_takes_long();
            told = true;
        }
        let mut loaded = false;
        if ask("ping").is_ok() {
            let since = *answers_since.get_or_insert_with(Instant::now);
            // A bar that doesn't say so is waited for as long as Omarchy's own restart does.
            loaded = since.elapsed() > Duration::from_secs(3)
                || ask("desktopReady").is_ok_and(|ready| ready.trim() == "true");
        } else {
            answers_since = None;
        }
        if gone() {
            return Ok(false);
        }
        // A plugin that ends the shell has done it by now.
        if loaded && ask("ping").is_ok() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_works_in_the_users_folder_or_on_our_drive() {
        let home = PathBuf::from(r"C:\Users\Pat");
        for (omarchy, there) in [
            ("C:/Users/Pat/AppData/omarchy", &*home),
            ("Q:/x/y", Path::new(r"Q:\")),
        ] {
            assert_eq!(starts_in(Path::new(omarchy), Some(home.clone())), there);
        }
    }

    #[test]
    fn only_the_shells_of_this_omarchy_are_ended() {
        let dir = std::env::temp_dir().join(format!("winmakase-restart-{}", std::process::id()));
        for other in ["omarchy/shell", "other/shell"] {
            fs::create_dir_all(dir.join(other)).unwrap();
            fs::write(dir.join(other).join("shell.qml"), "").unwrap();
        }
        fs::write(dir.join("omarchy/shell/restart-cover.qml"), "").unwrap();
        let at = dir.to_string_lossy().replace('\\', "/");
        let listed = serde_json::json!([
            {"id": "a", "pid": 11, "config_path": format!("{at}/omarchy/shell/shell.qml")},
            {"id": "b", "pid": 12, "config_path": format!("{at}/other/../Omarchy/shell/shell.qml")},
            {"id": "c", "pid": 13, "config_path": format!("{at}/omarchy/shell/restart-cover.qml")},
            {"id": "d", "pid": 14, "config_path": format!("{at}/other/shell/shell.qml")},
            {"id": "e", "pid": 15, "config_path": format!("{at}/gone/shell/shell.qml")},
        ]);
        let listed = listed.to_string();
        let config = session::posix(&dir.join("omarchy/shell"));
        assert_eq!(shells(listed.as_bytes(), &config), [11, 12], "{config}");
        assert!(shells(b"No running instances", &config).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
