//! The session's keeper: it started us, and it stops and tidies up when something goes wrong.
//! Nobody watches the keeper itself, so we do. Without it the shell stays gone after a crash,
//! and its way out, a hotkey of its own, does nothing.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

/// None when it is gone already.
pub struct Keeper(Option<OwnedHandle>);

static GONE: AtomicBool = AtomicBool::new(false);

/// Whether the session ends because the keeper did.
pub fn is_gone() -> bool {
    GONE.load(Ordering::Relaxed)
}

impl Keeper {
    /// To be called before anything else is: as long as we have not opened it, Windows may give
    /// its number to another process.
    pub fn open(id: u32) -> Self {
        // SAFETY: no pointers. A handle that is not null is ours alone.
        Self(unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
            (!process.is_null()).then(|| OwnedHandle::from_raw_handle(process.cast()))
        })
    }

    /// Does this when it has ended, on a thread of its own.
    pub fn watch(self, gone: impl FnOnce() + Send + 'static) {
        std::thread::spawn(move || {
            if let Some(process) = self.0 {
                // SAFETY: the handle is open.
                unsafe { WaitForSingleObject(process.as_raw_handle().cast(), INFINITE) };
            }
            GONE.store(true, Ordering::Relaxed);
            gone();
        });
    }
}

/// Stops the session, by the keeper's program: it has a word for just this, which does nothing
/// when somebody else has stopped or started the session meanwhile, and says on the screen what
/// happened. Ours is the program in `hypr` beside that one.
pub fn stop_the_session() -> Result<(), String> {
    tell("keeper-gone")
}

/// The rest of our own way out: the bar and Windows' taskbar. We decide nothing about those and
/// undo nothing of them. That is the keeper's, which sees us end, and for one that hangs its
/// program does it here, by the one routine that every stop goes through.
pub fn finish_the_way_out() -> Result<(), String> {
    tell("let-go")
}

fn tell(word: &str) -> Result<(), String> {
    let ours = std::env::current_exe().map_err(|error| error.to_string())?;
    let folder = ours.parent().and_then(Path::parent).unwrap_or(&ours);
    let start = |name| {
        let program = folder.join(name);
        let started = winmakase_start::quiet(&program).arg(word).spawn();
        let said = |error| format!("{}: {error}", program.display());
        started.map(drop).map_err(said)
    };
    // The one for the terminal knows them too, for when a virus scanner has taken the first.
    start("winmakase-session.exe")
        .or_else(|first| start("winmakase.exe").map_err(|second| format!("{first}. {second}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;

    #[test]
    fn it_hears_when_the_keeper_ends_and_not_before() {
        let (send, gone) = channel();
        // Waits for its input.
        let mut program = winmakase_start::quiet("cmd.exe");
        program.stdin(Stdio::piped()).stdout(Stdio::null());
        let mut keeper = program.spawn().unwrap();
        Keeper::open(keeper.id()).watch(move || send.send(()).unwrap());
        let early = gone.recv_timeout(Duration::from_millis(300));
        assert_eq!(early, Err(RecvTimeoutError::Timeout));
        drop(keeper.stdin.take());
        keeper.wait().unwrap();
        assert_eq!(gone.recv_timeout(Duration::from_secs(20)), Ok(()));
    }
}
