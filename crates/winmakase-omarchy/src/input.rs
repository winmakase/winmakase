//! Typing for the user, into whatever has the keyboard.

use std::io;
use std::mem::size_of;
use std::time::{Duration, Instant};

use serde::Deserialize;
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

fn send(keys: &[INPUT]) -> Outcome {
    // SAFETY: the slice describes itself, and every entry is a keyboard one.
    let sent = unsafe { SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32) };
    if sent as usize == keys.len() {
        Ok(0)
    } else {
        Err(format!("could not type: {}", io::Error::last_os_error()))
    }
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
    there_or_nowhere(Meant::Before, "", || send(&typing(emoji)))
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
fn in_front(window: &str) -> bool {
    let digits = window.trim_start_matches("0x");
    let Ok(window) = usize::from_str_radix(digits, 16) else {
        return false;
    };
    // SAFETY: both take any window, one that is gone too.
    let (front, owner) = unsafe {
        let front = GetForegroundWindow();
        (front, GetAncestor(front, GA_ROOTOWNER))
    };
    [front, owner].iter().any(|front| *front as usize == window)
}

/// The panel that asks is closing. Come back when the window that was meant has the keyboard,
/// and say why not when it won't have it. Whoever else has it gets nothing.
fn give_way(whom: Meant) -> Result<(), String> {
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
            Next::Type if in_front(&aim.window) => return Ok(()),
            Next::Type | Next::Wait => {}
            Next::GiveUp(why) => return Err(why.into()),
        }
    }
    Err(NOBODY.into())
}

/// Type or say on a card that nothing was typed. `rest` is what the user can do about it.
fn there_or_nowhere(whom: Meant, rest: &str, keys: impl FnOnce() -> Outcome) -> Outcome {
    if let Err(why) = give_way(whom) {
        let body = format!("{why} {rest}");
        let _ = notify::deliver("󰌌", "Nothing was typed", body.trim_end(), "normal");
        return Err(why);
    }
    keys()
}

const COPIED: &str = "It is on the clipboard, so you can paste it yourself.";

/// Type a text that is on the clipboard too.
pub fn text(text: &str) -> Outcome {
    there_or_nowhere(Meant::Now, COPIED, || send(&typing(text)))
}

/// Shift+Insert, which pastes in terminals too.
pub fn paste(whom: Meant) -> Outcome {
    there_or_nowhere(whom, COPIED, shift_insert)
}

fn shift_insert() -> Outcome {
    let insert = [
        key(VK_INSERT, 0, KEYEVENTF_EXTENDEDKEY),
        key(VK_INSERT, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
    ];
    // SAFETY: a plain number.
    if unsafe { GetAsyncKeyState(i32::from(VK_SHIFT)) } < 0 {
        // The user holds it, and a release from here would end that.
        return send(&insert);
    }
    let [press, release] = insert;
    send(&[
        key(VK_SHIFT, 0, 0),
        press,
        release,
        key(VK_SHIFT, 0, KEYEVENTF_KEYUP),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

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
