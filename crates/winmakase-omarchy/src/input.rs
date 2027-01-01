//! Typing for the user, into whatever has the keyboard.

use std::io;
use std::mem::size_of;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput, VK_INSERT, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOTOWNER, GetAncestor, GetForegroundWindow};

use crate::{Outcome, ipc, launch, notify};

fn key(virtual_key: u16, unit: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: virtual_key,
                wScan: unit,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(keys: &[INPUT]) -> usize {
    // SAFETY: the slice describes itself, and every entry is a keyboard one.
    unsafe { SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32) as usize }
}

/// The keys that enter `text`: a press and a release for each half of a
/// surrogate pair, which is how Windows takes characters no key has.
fn typing(text: &str) -> Vec<INPUT> {
    text.encode_utf16()
        .flat_map(|unit| {
            [
                key(0, unit, KEYEVENTF_UNICODE),
                key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]
        })
        .collect()
}

/// `omarchy-menu-emoji-insert <emoji>`
pub fn emoji(args: &[String]) -> Outcome {
    let Some(emoji) = args.first().filter(|emoji| !emoji.is_empty()) else {
        return Ok(0);
    };
    if launch::dry_run(&format!("type {emoji}")) {
        return Ok(0);
    }
    let keys = typing(emoji);
    there_or_nowhere(Meant::Before, "", || keys)
}

/// Who has the keyboard, by the window manager's own word. Windows are numbers as in `j/clients`,
/// and empty where there is none.
#[derive(Debug, Deserialize)]
struct Holder {
    /// Empty also while the keyboard is on its way to somebody.
    window: String,
    /// It is a panel or a menu of the shell.
    surface: bool,
    /// A panel is to have it, and Windows has said no so far.
    refused: bool,
    /// Who had it when the shell's panel took it, also after the panel has gone. Empty when that
    /// window has gone.
    before: String,
}

fn holder() -> io::Result<Holder> {
    let answer = ipc::hyprland("winmakase/typing")?;
    serde_json::from_str(&answer).map_err(|_| io::Error::other(answer))
}

/// Where something is to be typed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Meant {
    /// The window the user was in when he opened the list he has picked from. The list starts
    /// us as it closes, so by now somebody else may have come to the front.
    Before,
    /// The one he is in now, or was in when it is a panel of the shell that asks.
    Now,
}

const GONE: &str = "The window it was meant for is not there any more.";
const ANOTHER: &str = "Another window came to the front first.";
const NOBODY: &str = "The window it was meant for did not get the keyboard back.";
const UNKNOWN: &str = "Winmakase could not find out which window has the keyboard.";

fn unknown(error: io::Error) -> String {
    eprintln!("who has the keyboard: {error}");
    UNKNOWN.into()
}

#[derive(Debug, PartialEq, Eq)]
enum Next {
    Type,
    Wait,
    GiveUp(&'static str),
}

/// Where it goes, once and for all: the number of the window, that of the panel which was open
/// when we came, and whether the window is the one from before a panel.
struct Aim {
    window: String,
    panel: String,
    before: bool,
}

impl Aim {
    fn at(whom: Meant, now: &Holder) -> Self {
        let before = whom == Meant::Before || now.surface;
        let window = if before { &now.before } else { &now.window };
        let panel = if now.surface { &now.window } else { "" };
        Self {
            window: window.clone(),
            panel: panel.to_owned(),
            before,
        }
    }

    /// What to do when `now` has the keyboard. The panel closes, and that is waited for. Another
    /// one is something the user has opened since.
    fn next(&self, now: &Holder) -> Next {
        if self.window.is_empty() || (self.before && now.before.is_empty()) {
            Next::GiveUp(GONE)
        } else if now.refused {
            Next::GiveUp(ANOTHER)
        } else if now.window == self.window {
            Next::Type
        } else if now.window.is_empty() || (now.surface && now.window == self.panel) {
            Next::Wait
        } else {
            Next::GiveUp(ANOTHER)
        }
    }
}

/// Whether Windows has it in front too, or a menu or box of its own.
fn in_front(window: HWND) -> bool {
    // SAFETY: both take any window, one that is gone too.
    unsafe {
        let front = GetForegroundWindow();
        front == window || GetAncestor(front, GA_ROOTOWNER) == window
    }
}

/// The panel that asks is closing. Come back when the window that was meant has the keyboard,
/// and say why not when it won't have it. Keep that destination for the last check.
fn give_way(whom: Meant) -> Result<HWND, String> {
    /// Nothing is typed because this has passed. It only ends a wait for a panel that hangs.
    const PATIENCE: Duration = Duration::from_secs(10);
    let until = Instant::now() + PATIENCE;
    let events = ipc::hyprland_events().map_err(unknown)?;
    let mut aim: Option<Aim> = None;
    // The first line says that we are heard of, and each later one that somebody else has it.
    while let Ok(event) = events.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if aim.is_some() && !event.starts_with("winmakasetyping>>") {
            continue;
        }
        let now = holder().map_err(unknown)?;
        let aim = aim.get_or_insert_with(|| Aim::at(whom, &now));
        match aim.next(&now) {
            // When Windows has another one in front, the window manager is about to hear of it.
            Next::Type => {
                let digits = aim.window.trim_start_matches("0x");
                let window = usize::from_str_radix(digits, 16).map_err(|_| UNKNOWN)? as HWND;
                if window.is_null() {
                    return Err(GONE.into());
                }
                if in_front(window) {
                    return Ok(window);
                }
            }
            Next::Wait => {}
            Next::GiveUp(why) => return Err(why.into()),
        }
    }
    Err(NOBODY.into())
}

fn refused(why: String, rest: &str) -> Outcome {
    let body = format!("{why} {rest}");
    let _ = notify::deliver("󰌌", "Nothing was typed", body.trim_end(), "normal");
    Err(why)
}

#[derive(Debug, PartialEq, Eq)]
enum Delivery {
    Moved,
    Blocked,
    Partial,
    Complete,
}

/// Windows reports events accepted, not which window got them. Never repeat
/// the batch or infer failure from a change of focus after the call.
fn send_if_ready(
    keys: &[INPUT],
    ready: impl FnOnce() -> bool,
    write: impl FnOnce(&[INPUT]) -> usize,
) -> Delivery {
    if !ready() {
        return Delivery::Moved;
    }
    match write(keys) {
        n if n == keys.len() => Delivery::Complete,
        0 => Delivery::Blocked,
        _ => Delivery::Partial,
    }
}

fn there_or_nowhere(whom: Meant, rest: &str, prepare: impl FnOnce() -> Vec<INPUT>) -> Outcome {
    let window = match give_way(whom) {
        Ok(window) => window,
        Err(why) => return refused(why, rest),
    };
    let keys = prepare();
    match send_if_ready(&keys, || in_front(window), send) {
        Delivery::Moved => refused(ANOTHER.into(), rest),
        Delivery::Complete => Ok(0),
        Delivery::Blocked => refused("Windows did not accept the input.".into(), rest),
        Delivery::Partial => {
            let why =
                "Windows accepted only part of the input. Check the text before typing again.";
            let _ = notify::deliver("󰌌", "Typing was interrupted", why, "normal");
            Err(why.into())
        }
    }
}

const COPIED: &str = "It is on the clipboard, so you can paste it yourself.";

/// Type a text that is on the clipboard too.
pub fn text(text: &str) -> Outcome {
    let keys = typing(text);
    there_or_nowhere(Meant::Now, COPIED, || keys)
}

/// Shift+Insert, which pastes in terminals too.
pub fn paste(whom: Meant) -> Outcome {
    there_or_nowhere(whom, COPIED, shift_insert)
}

fn shift_insert() -> Vec<INPUT> {
    let insert = [
        key(VK_INSERT, 0, KEYEVENTF_EXTENDEDKEY),
        key(VK_INSERT, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
    ];
    // SAFETY: a plain number.
    if unsafe { GetAsyncKeyState(i32::from(VK_SHIFT)) } < 0 {
        // The user holds it, and a release from here would end that.
        return insert.into();
    }
    let [press, release] = insert;
    vec![
        key(VK_SHIFT, 0, 0),
        press,
        release,
        key(VK_SHIFT, 0, KEYEVENTF_KEYUP),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_can_lose_the_keyboard_after_the_list_has_closed() {
        let keys = typing("🙂");
        let moved = send_if_ready(&keys, || false, |_| panic!("typed into another window"));
        assert_eq!(moved, Delivery::Moved);
        // One surrogate accepted is neither a refusal nor a complete emoji.
        let partial = send_if_ready(
            &keys,
            || true,
            |batch| {
                assert_eq!(batch.len(), 4);
                2
            },
        );
        assert_eq!(partial, Delivery::Partial);
    }

    fn now(window: &str, surface: bool, before: &str) -> Holder {
        Holder {
            window: window.into(),
            surface,
            refused: false,
            before: before.into(),
        }
    }

    /// 0xa is where the user was, 0x1 the list he picks from.
    #[test]
    fn what_is_picked_goes_into_the_window_from_before_the_list_or_nowhere() {
        let aim = Aim::at(Meant::Before, &now("0x1", true, "0xa"));
        assert_eq!(aim.next(&now("0x1", true, "0xa")), Next::Wait);
        assert_eq!(aim.next(&now("", false, "0xa")), Next::Wait);
        assert_eq!(aim.next(&now("0xa", false, "0xa")), Next::Type);
        let another = Next::GiveUp(ANOTHER);
        assert_eq!(aim.next(&now("0xb", false, "0xa")), another);
        // A menu that he has opened since, and one that Windows keeps the keyboard from.
        assert_eq!(aim.next(&now("0x2", true, "0xa")), another);
        let refused = Holder {
            refused: true,
            ..now("0xa", false, "0xa")
        };
        assert_eq!(aim.next(&refused), another);
        assert_eq!(aim.next(&now("0xb", false, "")), Next::GiveUp(GONE));

        // The list had closed already when we came, and another window was there first.
        let late = Aim::at(Meant::Before, &now("0xb", false, "0xa"));
        assert_eq!(late.next(&now("0xb", false, "0xa")), another);
        // It was opened over an empty workspace.
        let none = Aim::at(Meant::Before, &now("0x1", true, ""));
        assert_eq!(none.next(&now("0x1", true, "")), Next::GiveUp(GONE));
    }

    #[test]
    fn what_no_list_asks_for_goes_into_the_window_he_is_in() {
        // Another window was there before some list that has closed long ago.
        let aim = Aim::at(Meant::Now, &now("0xa", false, "0xb"));
        assert_eq!(aim.next(&now("0xa", false, "0xb")), Next::Type);
        assert_eq!(aim.next(&now("0xa", false, "")), Next::Type);
        assert_eq!(aim.next(&now("0xb", false, "0xb")), Next::GiveUp(ANOTHER));
    }
}
