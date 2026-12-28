//! The consoles in a terminal's tabs: nobody says when a tab has its own.

use crate::native;
use std::cell::RefCell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    static TELL: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn heard(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object == OBJID_WINDOW && child == 0 && native::hosts_a_console(window as u64) {
        TELL.with(|tell| {
            if let Ok(tell) = tell.try_borrow()
                && let Some(tell) = tell.as_ref()
            {
                tell();
            }
        });
    }
}

/// Tells of every new console and of each that has another owner, on a thread of its own.
pub fn watch(tell: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        TELL.with(|told| *told.borrow_mut() = Some(Box::new(tell)));
        // SAFETY: the callback is a plain function; the loop is what calls it.
        unsafe {
            for event in [EVENT_OBJECT_CREATE, EVENT_OBJECT_PARENTCHANGE] {
                SetWinEventHook(
                    event,
                    event,
                    null_mut(),
                    Some(heard),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
            }
            let mut message = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    });
}
