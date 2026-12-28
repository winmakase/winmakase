// Makes one program answer late, in the Sandbox only. Load.cs puts this library into the threads of a program that have windows (WH_CALLWNDPROC),
// and it takes the place of each top window's own procedure. Every message that somebody else sends then waits there first, also the empty one that
// asks whether a program still answers, which no hook sees; and so does the one that tells a window its new size, as with a program that lays itself
// out. A message that comes of another one doesn't wait again. How long is said by a message of our own, 0 for no longer.
use std::{cell::Cell, sync::atomic::{AtomicU32, Ordering::Relaxed}, time::Duration};

#[repr(C)]
pub struct Sent { lparam: isize, wparam: usize, message: u32, window: isize }
#[link(name = "user32")]
unsafe extern "system" {
    fn CallNextHookEx(hook: isize, code: i32, wparam: usize, lparam: *const Sent) -> isize;
    fn CallWindowProcW(own: isize, window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    fn DefWindowProcW(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    fn GetAncestor(window: isize, which: u32) -> isize;
    fn GetPropW(window: isize, name: *const u16) -> isize;
    fn InSendMessageEx(reserved: isize) -> u32;
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn SetPropW(window: isize, name: *const u16, value: isize) -> i32;
    fn SetWindowLongPtrW(window: isize, index: i32, value: isize) -> isize;
}
#[link(name = "kernel32")]
unsafe extern "system" { fn GetModuleHandleExW(flags: u32, inside: *const u16, module: *mut isize) -> i32; }

const TOOK: isize = 7351;
static MS: AtomicU32 = AtomicU32::new(0);
thread_local! { static INSIDE: Cell<bool> = const { Cell::new(false) }; }

fn name() -> *const u16 {
    static NAME: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| "winmakase slow\0".encode_utf16().collect()).as_ptr()
}
fn word() -> u32 {
    static WORD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *WORD.get_or_init(|| unsafe { RegisterWindowMessageW(name()) })
}

unsafe extern "system" fn procedure(window: isize, message: u32, wparam: usize, lparam: isize) -> isize {
    const WM_SIZE: u32 = 5;
    if message == word() { MS.store(wparam as u32, Relaxed); return TOOK; }
    let own = unsafe { GetPropW(window, name()) };
    let first = !INSIDE.replace(true);
    if first && (message == WM_SIZE || unsafe { InSendMessageEx(0) } != 0) { std::thread::sleep(Duration::from_millis(MS.load(Relaxed).into())); }
    // The window drops its properties while it goes.
    let said = unsafe { if own == 0 { DefWindowProcW(window, message, wparam, lparam) } else { CallWindowProcW(own, window, message, wparam, lparam) } };
    if first { INSIDE.set(false); }
    said
}

#[unsafe(no_mangle)]
pub extern "system" fn slow(code: i32, by_itself: usize, sent: *const Sent) -> isize {
    const WM_SHOWWINDOW: u32 = 0x18;
    unsafe {
        let (window, message) = ((*sent).window, (*sent).message);
        if code == 0 && (message == word() || message == WM_SHOWWINDOW) && GetAncestor(window, 2) == window && GetPropW(window, name()) == 0 {
            // It stays in the program for good, as its windows need it from now on: 1 is that, 4 is "whose code is at this address".
            let mut me = 0;
            GetModuleHandleExW(4 | 1, slow as *const () as *const u16, &mut me);
            let own = SetWindowLongPtrW(window, -4, procedure as *const () as isize);
            SetPropW(window, name(), own);
        }
        CallNextHookEx(0, code, by_itself, sent)
    }
}
