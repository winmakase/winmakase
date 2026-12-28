//! Speaking in a terminal, for a program that Windows starts without one.
//!
//! This program is a windowless one, so it isn't connected to the terminal somebody
//! typed it in: what it prints is lost, and a program it starts gets a window.

use std::fs::OpenOptions;
use std::io::{self, IsTerminal as _, Write as _};
use std::os::windows::io::IntoRawHandle as _;
use std::ptr::null_mut;

use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, FreeConsole, GetConsoleWindow, GetStdHandle,
    STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
};

/// Connect to the terminal this was started in, if there is one. Files and pipes stay
/// what they are.
pub fn connect() {
    // A handle to a terminal says nothing as long as this isn't connected to it.
    // SAFETY: neither call takes a pointer, and a handle that is none is no error.
    let lost = |which| unsafe { GetFileType(GetStdHandle(which)) } == FILE_TYPE_UNKNOWN;
    let ways = [
        (STD_OUTPUT_HANDLE, "CONOUT$"),
        (STD_ERROR_HANDLE, "CONOUT$"),
        (STD_INPUT_HANDLE, "CONIN$"),
    ];
    let ways: Vec<_> = ways.into_iter().filter(|(which, _)| lost(*which)).collect();
    // One that leads nowhere is still a number, and the next file that is opened may get it.
    // An error would be written into that file, and no program could be started with it.
    let forget = || {
        for (which, _) in &ways {
            // SAFETY: a plain number and no handle.
            unsafe { SetStdHandle(*which, null_mut()) };
        }
    };
    forget();
    if !ways.iter().any(|(which, _)| *which != STD_INPUT_HANDLE) {
        return;
    }
    // SAFETY: none of the calls takes a pointer, and each handle that is set belongs to
    // the process from then on.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        // The shell's scripts run in a terminal nobody sees. A watcher they start would
        // keep that open.
        if GetConsoleWindow().is_null() {
            FreeConsole();
            // Windows had set them to that terminal.
            forget();
            return;
        }
        for (which, name) in &ways {
            if let Ok(file) = OpenOptions::new().read(true).write(true).open(name) {
                SetStdHandle(*which, file.into_raw_handle());
            }
        }
    }
}

/// Whether somebody can read a question and answer it.
pub fn is_here() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// How to start a program for a terminal so that it uses this one, and no window of its
/// own when there is none.
pub fn flags() -> u32 {
    // SAFETY: takes nothing.
    if winmakase_start::under_cargo() || unsafe { GetConsoleWindow() }.is_null() {
        winmakase_start::HIDDEN
    } else {
        0
    }
}

/// What somebody types, if anything.
pub fn ask(question: &str) -> Option<String> {
    print!("{question}");
    let _ = io::stdout().flush();
    let mut line = String::new();
    io::stdin().read_line(&mut line).ok()?;
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// Yes or no, and no unless somebody says yes. `sure` is for `--yes`.
pub fn confirm(question: &str, sure: bool) -> Result<bool, String> {
    if sure {
        return Ok(true);
    }
    if !is_here() {
        return Err("refusing to continue without confirmation; pass --yes".into());
    }
    let answer = ask(&format!("{question} [y/N] ")).unwrap_or_default();
    Ok(matches!(&*answer.to_lowercase(), "y" | "yes"))
}
