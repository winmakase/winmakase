//! How a running session is asked to end, in ways that owe nothing to the program
//! that handles the keys.
//!
//! One event with a name that `winmakase stop` knows, one key that Windows itself
//! gives us, and Windows' own word that the user is signing out.

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, ResetEvent, SetEvent,
    SetProcessShutdownParameters, WaitForMultipleObjects, WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, VK_BACK,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, ENDSESSION_CLOSEAPP, GetMessageW,
    GetSystemMetrics, RegisterClassW, RegisterWindowMessageW, SM_SHUTTINGDOWN, WM_DISPLAYCHANGE,
    WM_ENDSESSION, WM_HOTKEY, WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};

use crate::process::Process;
use crate::taskbar;
use crate::wide;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// `winmakase stop`, or "Stop Winmakase" in the Start menu.
    Command,
    /// Ctrl+Alt+Shift+Backspace.
    Key,
    /// The window manager's own.
    ItsKey,
    SignOut,
}

pub const KEY: &str = "Ctrl+Alt+Shift+Backspace";
pub const ITS_KEY: &str = "Left Ctrl+Space+Escape";

/// How long to try for the key: a keeper that was just ended may have it for a moment.
const PATIENCE: Duration = Duration::from_secs(2);

/// Windows gives a program about five seconds to end at sign-out.
const GRACE: Duration = Duration::from_millis(4000);

/// At a restart or a sign-out Windows ends one program after another, the highest level
/// first, and the user can call it off when one says no. Ordinary programs are at 0x280.
/// Each of ours goes after those that still need it: the clipboard's watchers at 0x120, the
/// shell 0x110, the stand-in 0x10C, the keeper, and `omarchy-system`,
/// which asked for it, at 0x100.
const LAST_OF_OURS: u32 = 0x104;

/// Whoever is asked last can bring the others back.
pub fn be_asked_last() {
    // SAFETY: takes no pointers.
    unsafe { SetProcessShutdownParameters(LAST_OF_OURS, 0) };
}

/// Whether Windows is ending programs now, for a restart or a sign-out.
pub fn windows_is_ending() -> bool {
    // SAFETY: takes no pointers.
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

static WHY: AtomicU8 = AtomicU8::new(0);
static ASKED: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static DONE: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static NEW_BAR: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static BAR_SETTLED: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static ROOMS_READY: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static CARDS: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

/// The names of what a keeper is asked, and of its answer.
const STOP: &str = "stop";
const RESTART_BAR: &str = "restart-bar";
const SETTLED: &str = "bar-settled";

/// The shell sets it once it shows each notification that comes to Windows.
const CARDS_COME: &str = r"Local\WinmakaseCardsCome";

/// Known on every desktop of this PC: somebody who comes in over SSH has one of their own.
fn event_name(what: &str, keeper: &Process) -> String {
    format!(r"Global\winmakase-{what}-{}-{}", keeper.id, keeper.started)
}

fn name(what: &str, keeper: &Process) -> Vec<u16> {
    wide(event_name(what, keeper))
}

pub(crate) fn stop_event(keeper: &Process) -> String {
    event_name(STOP, keeper)
}

fn ask(why: u8) {
    WHY.store(why, Ordering::SeqCst);
    // SAFETY: the event lives as long as the process.
    unsafe { SetEvent(ASKED.load(Ordering::SeqCst)) };
}

/// What the shell before the next one has said does not count for that one.
pub fn no_cards_yet() {
    // SAFETY: the event lives as long as the process.
    unsafe { ResetEvent(CARDS.load(Ordering::SeqCst)) };
}

/// Ask a keeper to put everything back. False when it doesn't listen.
pub fn ask_keeper(keeper: &Process) -> bool {
    // SAFETY: the name is NUL-terminated and the handle is closed once.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, name(STOP, keeper).as_ptr());
        !event.is_null() && {
            let set = SetEvent(event) != 0;
            CloseHandle(event);
            set
        }
    }
}

/// Ask a keeper to end the bar and menu and start them again, and wait until it has or gives
/// up, or ends. Two who ask at once get one new one, and both its answer. False when it doesn't
/// listen.
pub fn ask_for_new_bar(keeper: &Process) -> bool {
    let Some(held) = keeper.hold() else {
        return false;
    };
    // SAFETY: the names are NUL-terminated, and each handle is closed once.
    unsafe {
        let open = |what| {
            let rights = EVENT_MODIFY_STATE | SYNCHRONIZE;
            OpenEventW(rights, 0, name(what, keeper).as_ptr())
        };
        let (ask, settled) = (open(RESTART_BAR), open(SETTLED));
        let listens = !ask.is_null() && !settled.is_null();
        if listens {
            ResetEvent(settled);
            SetEvent(ask);
            let either = [settled, held.raw()];
            WaitForMultipleObjects(2, either.as_ptr(), 0, INFINITE);
        }
        for event in [ask, settled] {
            if !event.is_null() {
                CloseHandle(event);
            }
        }
        listens
    }
}

/// Whether it was set. A wait on it together with others would not say which one it was.
fn taken(event: HANDLE) -> bool {
    // SAFETY: each of them lives as long as the process.
    unsafe { WaitForSingleObject(event, 0) == WAIT_OBJECT_0 && ResetEvent(event) != 0 }
}

/// What the keeper waits on.
pub struct Watch;

impl Watch {
    /// Listen for all of them. The answer says whether the key is ours; another
    /// program may have it.
    pub fn begin(keeper: &Process) -> Result<(Self, bool), String> {
        Self::make_events(keeper).map_err(|error| error.to_string())?;
        let (send, ready) = std::sync::mpsc::channel();
        std::thread::spawn(move || listen(&send));
        let key = ready.recv().map_err(|error| error.to_string())??;
        Ok((Self, key))
    }

    fn make_events(keeper: &Process) -> std::io::Result<()> {
        // SAFETY: the names are NUL-terminated, and the events are kept for good.
        unsafe {
            let new = |what| CreateEventW(null(), 1, 0, name(what, keeper).as_ptr());
            let done = CreateEventW(null(), 1, 0, null());
            let cards = CreateEventW(null(), 1, 0, wide(CARDS_COME).as_ptr());
            let rooms = wide(winmakase_start::rooms_ready(&stop_event(keeper)));
            let all = [
                (&ASKED, new(STOP)),
                (&DONE, done),
                (&NEW_BAR, new(RESTART_BAR)),
                (&BAR_SETTLED, new(SETTLED)),
                (&ROOMS_READY, CreateEventW(null(), 1, 0, rooms.as_ptr())),
                (&CARDS, cards),
            ];
            if all.iter().any(|(_, event)| event.is_null()) {
                return Err(std::io::Error::last_os_error());
            }
            for (ours, event) in all {
                ours.store(event, Ordering::SeqCst);
            }
        }
        Ok(())
    }

    pub fn event(&self) -> HANDLE {
        ASKED.load(Ordering::SeqCst)
    }

    /// Whether somebody has asked, after waiting for it this long.
    pub fn asked(&self, wait: Duration) -> Option<Why> {
        // SAFETY: the event lives as long as the process.
        let set = unsafe { WaitForSingleObject(self.event(), wait.as_millis() as u32) } == 0;
        set.then(|| match WHY.load(Ordering::SeqCst) {
            1 => Why::Key,
            2 => Why::SignOut,
            _ => Why::Command,
        })
    }

    /// Set when somebody wants a new bar and menu.
    pub fn new_bar_event(&self) -> HANDLE {
        NEW_BAR.load(Ordering::SeqCst)
    }

    /// Whether somebody does. It is told once.
    pub fn wants_new_bar(&self) -> bool {
        taken(self.new_bar_event())
    }

    /// Set when the shell shows what comes.
    pub fn cards_event(&self) -> HANDLE {
        CARDS.load(Ordering::SeqCst)
    }

    /// Whether it has said so since the last time that this was asked.
    pub fn cards_come(&self) -> bool {
        taken(self.cards_event())
    }

    /// End the startup prediction once. Restarting the bar resets only BAR_SETTLED.
    pub fn rooms_ready(&self) {
        // SAFETY: the event lives as long as the process.
        unsafe { SetEvent(ROOMS_READY.load(Ordering::SeqCst)) };
    }

    /// There is a new one, or there won't be. The record says which.
    pub fn bar_has_settled(&self) {
        // SAFETY: the event lives as long as the process.
        unsafe { SetEvent(BAR_SETTLED.load(Ordering::SeqCst)) };
    }

    /// Everything is put back, so nobody need wait any longer.
    pub fn done(&self) {
        // SAFETY: the event lives as long as the process.
        unsafe { SetEvent(DONE.load(Ordering::SeqCst)) };
        self.bar_has_settled();
    }
}

type Ready = Result<bool, String>;

/// What Explorer says to every window when it has a new taskbar.
static NEW_TASKBAR: AtomicU32 = AtomicU32::new(u32::MAX);

/// A window nobody sees, because only a window hears that the user signs out, or that there is
/// a new Explorer.
fn listen(ready: &std::sync::mpsc::Sender<Ready>) {
    unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match message {
            WM_HOTKEY => ask(1),
            WM_QUERYENDSESSION => return 1,
            // It really happens now; before this another program could still say no.
            WM_ENDSESSION if w != 0 => {
                // An installer that wants our files ends programs in this way, too, and not
                // the user's session. Then everything has to be put back.
                let only_us = l as u32 & ENDSESSION_CLOSEAPP != 0;
                ask(if only_us { 3 } else { 2 });
                // SAFETY: the event lives as long as the process.
                unsafe {
                    WaitForSingleObject(DONE.load(Ordering::SeqCst), GRACE.as_millis() as u32)
                };
            }
            WM_DISPLAYCHANGE => taskbar::screens_changed(),
            _ if message == NEW_TASKBAR.load(Ordering::SeqCst) => taskbar::is_new(),
            // SAFETY: these are the arguments we were given.
            _ => return unsafe { DefWindowProcW(window, message, w, l) },
        }
        0
    }
    // SAFETY: the strings are NUL-terminated and outlive the calls, the procedure
    // matches, and the message is ours.
    unsafe {
        let class = wide("WinmakaseKeeper");
        let this = GetModuleHandleW(null());
        let described = WNDCLASSW {
            lpfnWndProc: Some(heard),
            hInstance: this,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&described);
        let new_taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        NEW_TASKBAR.store(new_taskbar, Ordering::SeqCst);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            this,
            null(),
        );
        if window.is_null() {
            let _ = ready.send(Err(std::io::Error::last_os_error().to_string()));
            return;
        }
        let keys = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        let begin = Instant::now();
        let mut ours = RegisterHotKey(window, 1, keys, u32::from(VK_BACK)) != 0;
        while !ours && begin.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(50));
            ours = RegisterHotKey(window, 1, keys, u32::from(VK_BACK)) != 0;
        }
        let _ = ready.send(Ok(ours));
        let mut message = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This process is the keeper here, without its window and its key.
    #[test]
    fn whoever_asks_for_a_new_bar_waits_until_it_has_settled() {
        let keeper = Process::this("keeper").unwrap();
        assert!(!ask_for_new_bar(&keeper), "nobody listens yet");

        Watch::make_events(&keeper).unwrap();
        assert!(!Watch.wants_new_bar());
        let rooms = ROOMS_READY.load(Ordering::SeqCst);
        // SAFETY: the event lives as long as the process.
        let ready = || unsafe { WaitForSingleObject(rooms, 0) == WAIT_OBJECT_0 };
        Watch.bar_has_settled();
        assert!(!ready());
        Watch.rooms_ready();
        let asks = || ask_for_new_bar(&keeper);
        std::thread::scope(|scope| {
            let two = [scope.spawn(asks), scope.spawn(asks)];
            // SAFETY: the event lives as long as the process.
            unsafe { WaitForSingleObject(Watch.new_bar_event(), 20_000) };
            // SAFETY: as above.
            let settled = unsafe { WaitForSingleObject(BAR_SETTLED.load(Ordering::SeqCst), 0) };
            assert_ne!(
                settled, WAIT_OBJECT_0,
                "one that came up before is no answer"
            );
            assert!(Watch.wants_new_bar());
            // The other may ask only now, and gets the same answer.
            while !two.iter().all(|one| one.is_finished()) {
                Watch.bar_has_settled();
                std::thread::yield_now();
            }
            assert_eq!(two.map(|one| one.join().unwrap()), [true; 2]);
        });
        Watch.wants_new_bar();
        assert!(!Watch.wants_new_bar(), "it is told once");
        assert!(ready(), "a restart must not cancel the first room reading");
        // Asked to stop is another event.
        assert_eq!(Watch.asked(Duration::ZERO), None);
    }
}
