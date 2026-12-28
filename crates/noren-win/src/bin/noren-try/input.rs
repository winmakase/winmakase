//! Keys and mouse, as a user would use them. For the Sandbox only: `play.rs` refuses
//! these on a real desktop.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::{
    CreateWellKnownSid, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel, WinMediumLabelSid,
};
use windows_sys::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos;

pub const ALT: u16 = VK_MENU;
pub const TAB: u16 = VK_TAB;

fn send(input: INPUT) {
    // SAFETY: reads one struct, whose size it is told.
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
}

pub fn key(code: u16, down: bool) {
    send(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: if down { 0 } else { KEYEVENTF_KEYUP },
                ..Default::default()
            },
        },
    });
}

fn button(flags: MOUSE_EVENT_FLAGS) {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    });
}

fn move_to(x: i32, y: i32) {
    // SAFETY: takes numbers.
    unsafe { SetCursorPos(x, y) };
    // The window under it hears of a move only when there is one.
    button(MOUSEEVENTF_MOVE);
}

fn pause(time: u64) {
    std::thread::sleep(Duration::from_millis(time));
}

pub fn click(x: i32, y: i32) {
    move_to(x, y);
    pause(30);
    button(MOUSEEVENTF_LEFTDOWN);
    button(MOUSEEVENTF_LEFTUP);
}

/// Takes hold at a point, calls back halfway, and lets go.
pub fn drag(from: (i32, i32), by: (i32, i32), halfway: impl FnOnce()) {
    move_to(from.0, from.1);
    pause(30);
    button(MOUSEEVENTF_LEFTDOWN);
    pause(50);
    for part in 1..=5 {
        move_to(from.0 + by.0 * part / 10, from.1 + by.1 * part / 10);
        pause(20);
    }
    halfway();
    for part in 6..=10 {
        move_to(from.0 + by.0 * part / 10, from.1 + by.1 * part / 10);
        pause(20);
    }
    button(MOUSEEVENTF_LEFTUP);
}

/// Gives up the administrator's rights the Sandbox runs everything with, so that what
/// was started before is out of our reach, as an elevated program is on a real desk.
pub fn lower_ourselves() {
    let mut sid = [0u64; 9];
    let mut size = size_of_val(&sid) as u32;
    // SAFETY: the token is closed by its owner, and the label points at a SID that
    // lives as long as the call.
    let lowered = unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        let rights = TOKEN_QUERY | TOKEN_ADJUST_DEFAULT;
        assert_ne!(OpenProcessToken(GetCurrentProcess(), rights, &mut token), 0);
        let token = OwnedHandle::from_raw_handle(token);
        let to = sid.as_mut_ptr().cast();
        CreateWellKnownSid(WinMediumLabelSid, std::ptr::null_mut(), to, &mut size);
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: to,
                Attributes: SE_GROUP_INTEGRITY as u32,
            },
        };
        SetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            (&raw const label).cast(),
            size_of_val(&label) as u32,
        )
    };
    assert_ne!(lowered, 0, "we keep our rights");
}
