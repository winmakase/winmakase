//! Stay awake: Omarchy's switch against idling, which Windows has to be asked for.
//!
//! On Linux the shell itself locks an idle session, and a file tells it not to. Here
//! Windows does that. The menu and the bar both write the file, the bar without telling
//! anyone, so one program follows it for as long as the shell runs. It has the menu's rows
//! written anew too, as those say what the switch would do now, and the same for the one
//! that silences notifications.

use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FindFirstChangeNotificationW, FindNextChangeNotification,
    SYNCHRONIZE,
};
use windows_sys::Win32::System::Power::{
    PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired,
    PowerSetRequest,
};
use windows_sys::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, INFINITE, OpenMutexW, OpenProcess, POWER_REQUEST_CONTEXT_SIMPLE_STRING,
    REASON_CONTEXT, REASON_CONTEXT_0, WaitForMultipleObjects,
};

use crate::wallpaper::wide;
use crate::{Outcome, history, ipc, launch, md5, menu, session, system, toggles};

/// What `powercfg /requests` says to somebody who wonders why the PC doesn't sleep.
const REASON: &str = "Stay Awake is on, in Omarchy's menu under Trigger and Toggle";

pub fn switch() -> PathBuf {
    session::state_dir().join("indicators/stay-awake")
}

/// One for each home. The trial and an installed Winmakase have their own.
fn name() -> Vec<u16> {
    let home = session::posix(&session::state_dir()).to_lowercase();
    let id = md5::hex(home.as_bytes());
    wide(Path::new(&format!(r"Local\winmakase-stay-awake-{id}")))
}

/// Have the switch followed, unless somebody does already.
pub fn follow() {
    // SAFETY: the name ends in a NUL, and the handle is closed once.
    let followed = unsafe {
        let other = OpenMutexW(SYNCHRONIZE, 0, name().as_ptr());
        !other.is_null() && CloseHandle(other) != 0
    };
    if followed || launch::dry_run("stay-awake") {
        return;
    }
    if let Err(error) = launch::ourselves(&["stay-awake"]) {
        history::log(&format!("Stay Awake does nothing: {error}"));
    }
}

/// `winmakase-omarchy stay-awake`: follow the switch until the shell ends, whose bar
/// shows it.
pub fn keep(_: &[String]) -> Outcome {
    system::ask_after_the_apps(system::Asked::BeforeTheShell);
    // SAFETY: the name ends in a NUL. Windows closes the handle when we end.
    let only = unsafe {
        let mutex = CreateMutexW(null(), 0, name().as_ptr());
        !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    };
    if !only {
        return Ok(0);
    }
    let Some(shell) = shell() else {
        return Ok(0);
    };
    until_it_ends(shell).map(|()| 0).map_err(|error| {
        history::log(&format!("Stay Awake does nothing: {error}"));
        error.to_string()
    })
}

/// The shell, to be waited for. One that has only just started doesn't answer yet.
fn shell() -> Option<HANDLE> {
    for _ in 0..20 {
        if let Some(id) = ipc::shell_process() {
            // SAFETY: takes no pointers.
            let shell = unsafe { OpenProcess(SYNCHRONIZE, 0, id) };
            if !shell.is_null() {
                return Some(shell);
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    None
}

fn until_it_ends(shell: HANDLE) -> io::Result<()> {
    let (switch, silence) = (switch(), toggles::silence_file());
    let mut folders = Vec::new();
    for file in [&switch, &silence] {
        let folder = file.parent().unwrap_or(file);
        std::fs::create_dir_all(folder)?;
        folders.push(wide(folder));
    }
    let mut reason = wide(Path::new(REASON));
    let why = REASON_CONTEXT {
        Version: POWER_REQUEST_CONTEXT_VERSION,
        Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
        Reason: REASON_CONTEXT_0 {
            SimpleReasonString: reason.as_mut_ptr(),
        },
    };
    // SAFETY: the strings end in a NUL and outlive the calls. Windows closes the
    // handles when we end, and drops the request with that.
    unsafe {
        let changes = |folder: &[u16]| {
            FindFirstChangeNotificationW(folder.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME)
        };
        let waits = [shell, changes(&folders[0]), changes(&folders[1])];
        let request = PowerCreateRequest(&why);
        if waits.contains(&INVALID_HANDLE_VALUE)
            || request == INVALID_HANDLE_VALUE
            || request.is_null()
        {
            return Err(io::Error::last_os_error());
        }
        let mut awake = false;
        // The menu was built before the shell started, from the same two files.
        let mut said = toggles::silent().ok().map(|off| (switch.is_file(), off));
        let mut told = Ok(());
        loop {
            if awake != switch.is_file() {
                awake = !awake;
                let ask = if awake {
                    PowerSetRequest
                } else {
                    PowerClearRequest
                };
                // The screen too: Windows locks behind a dark one.
                for what in [PowerRequestSystemRequired, PowerRequestDisplayRequired] {
                    if ask(request, what) == 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
            }
            let renewed = toggles::silent().and_then(|silent| {
                let now = Some((awake, silent));
                if said != now {
                    menu::renew()?;
                    said = now;
                }
                Ok(())
            });
            // A file that somebody else has open: nobody tells when it is free again.
            let patience = if renewed.is_ok() { INFINITE } else { 1000 };
            if let Err(error) = &renewed
                && told != renewed
            {
                history::log(&format!(
                    "The menu's rows for Stay Awake and silence wait: {error}"
                ));
            }
            told = renewed;
            let which = WaitForMultipleObjects(3, waits.as_ptr(), 0, patience);
            if which == WAIT_TIMEOUT {
                continue;
            }
            let which = which - WAIT_OBJECT_0;
            let Some(changes) = waits.get(which as usize).filter(|_| which > 0) else {
                return Ok(());
            };
            // Asked for before the next look, so that no change falls in between.
            if FindNextChangeNotification(*changes) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
}
