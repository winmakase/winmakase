//! Where the mouse goes, for a focus that follows it and for a window that the user takes along
//! with it, and when its button is let go, for a window that its program moves along with it.
//! Windows tells of both (raw input), so nothing here runs while the mouse is still.

use crate::hooks;
use crate::sys::{self, Hwnd, raw};
use noren_core::Millis;
use std::cell::Cell;
use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A mouse can move a thousand times a second. What it is on is of use this often.
const PACE: Millis = 8;

thread_local! {
    static MOVED: Cell<bool> = const { Cell::new(false) };
    /// When it did first since that was last seen to, in microseconds.
    static SINCE: Cell<u64> = const { Cell::new(0) };
    /// A button has gone down since that was last seen to.
    static DOWN: Cell<bool> = const { Cell::new(false) };
    /// Someone waits for the button to be let go.
    static WAITS: Cell<bool> = const { Cell::new(false) };
    /// The buttons that we have heard being let go, a bit for each of `BUTTONS`, until
    /// `GetAsyncKeyState` says so too. Nobody promises that it knows by then.
    static UP: Cell<u8> = const { Cell::new(0) };
}

/// What Windows calls each button, and says when it goes down and up.
const BUTTONS: [(VIRTUAL_KEY, u32, u32); 3] = [
    (
        VK_LBUTTON,
        RI_MOUSE_LEFT_BUTTON_DOWN,
        RI_MOUSE_LEFT_BUTTON_UP,
    ),
    (
        VK_RBUTTON,
        RI_MOUSE_RIGHT_BUTTON_DOWN,
        RI_MOUSE_RIGHT_BUTTON_UP,
    ),
    (
        VK_MBUTTON,
        RI_MOUSE_MIDDLE_BUTTON_DOWN,
        RI_MOUSE_MIDDLE_BUTTON_UP,
    ),
];

#[derive(Default)]
pub(crate) struct Mouse {
    /// Windows tells this window, as long as it is asked to.
    ear: Hwnd,
    hears: bool,
    follows: bool,
    /// When that was last seen to.
    read: Millis,
}

impl Mouse {
    /// To be used on the thread of this window.
    pub fn new(ear: Hwnd) -> Self {
        Self {
            ear,
            ..Self::default()
        }
    }

    /// Whether anyone may know where it goes, and whether anyone waits for its button
    /// to be let go. That one is told by [`hooks::tell`].
    pub fn hear(&mut self, follows: bool, waits: bool) {
        if self.follows != follows {
            self.follows = follows;
            MOVED.set(false);
        }
        WAITS.set(waits);
        let on = follows || waits;
        if self.hears == on {
            return;
        }
        let device = RAWINPUTDEVICE {
            usUsagePage: 1, // Generic desktop
            usUsage: 2,     // Mouse
            dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: raw(if on { self.ear } else { 0 }),
        };
        // SAFETY: one struct, whose size it is told.
        unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) };
        self.hears = on;
        UP.set(0);
        if waits && !is_down() {
            // It was let go before we could hear it.
            hooks::tell();
        }
    }

    /// When to see where it is, if it has moved since the last time. At once when it takes a window
    /// along.
    pub fn due(&self, carries: bool) -> Option<Millis> {
        let pace = if carries { 0 } else { PACE };
        (self.follows && MOVED.get()).then(|| self.read + pace)
    }

    /// True once after a button has gone down.
    pub fn pressed(&self) -> bool {
        DOWN.take()
    }

    /// How many microseconds ago it moved, if that has not been seen to.
    pub fn since(&self) -> u64 {
        sys::micros().saturating_sub(SINCE.get())
    }

    /// That is seen to now. False while a button is down: then it drags something, and that
    /// is no wish to be elsewhere.
    pub fn counts(&mut self, now: Millis) -> bool {
        MOVED.set(false);
        self.read = now;
        !is_down()
    }
}

/// Whether a button is down.
pub(crate) fn is_down() -> bool {
    let mut down = 0;
    for (at, (key, ..)) in BUTTONS.iter().enumerate() {
        // SAFETY: takes a number.
        down |= u8::from(unsafe { GetAsyncKeyState(i32::from(*key)) } < 0) << at;
    }
    UP.set(UP.get() & down);
    down & !UP.get() != 0
}

/// Which buttons are up now, of those that were, and whether one went down with this, and one up.
fn changes(up: u8, flags: u16) -> (u8, bool, bool) {
    let has = |flag: u32| u32::from(flags) & flag != 0;
    let bits = |which: fn(&(VIRTUAL_KEY, u32, u32)) -> u32| {
        let buttons = BUTTONS.iter().enumerate();
        buttons.fold(0, |all, (at, button)| {
            all | u8::from(has(which(button))) << at
        })
    };
    let (pressed, released) = (bits(|button| button.1), bits(|button| button.2));
    (up & !pressed | released, pressed != 0, released != 0)
}

/// Whether the mouse went anywhere. A click does not take it anywhere, nor does an empty event that
/// a program made up.
fn moves(mouse: &RAWMOUSE) -> bool {
    let far = (mouse.lLastX, mouse.lLastY) != (0, 0);
    let placed = mouse.usFlags & MOUSE_MOVE_ABSOLUTE != 0;
    far || placed
}

/// What WM_INPUT says comes before the pointer has moved: who looks at once may see it where it was,
/// and after the last step there is no other. So a window that goes along would stand a step short of
/// it, and for that one the pointer's own event counts too.
pub(crate) fn moved() {
    if !MOVED.replace(true) {
        SINCE.set(sys::micros());
    }
}

/// To be called with what WM_INPUT carries.
pub(crate) fn on_input(what: LPARAM) {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let head = size_of::<RAWINPUTHEADER>() as u32;
    // SAFETY: writes at most as much as there is room for. The mouse is all we have asked
    // to hear of, and every bit pattern is one.
    let mouse = unsafe {
        let to = (&raw mut input).cast();
        let read = GetRawInputData(what as HRAWINPUT, RID_INPUT, to, &mut size, head);
        let whole = read != u32::MAX && input.header.dwType == RIM_TYPEMOUSE;
        whole.then_some(input.data.mouse)
    };
    let Some(mouse) = mouse else {
        return;
    };
    if moves(&mouse) {
        moved();
    }
    // SAFETY: the flags and the wheel, or one number of both.
    let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
    let (up, pressed, let_go) = changes(UP.get(), flags);
    UP.set(up);
    if pressed {
        DOWN.set(true);
    }
    if let_go && WAITS.get() {
        hooks::tell();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_going_somewhere_counts() {
        let input = |flags, x| RAWMOUSE {
            usFlags: flags,
            lLastX: x,
            ..Default::default()
        };
        assert!(moves(&input(MOUSE_MOVE_RELATIVE, -3)));
        assert!(moves(&input(MOUSE_MOVE_ABSOLUTE, 0)), "to the left edge");
        assert!(!moves(&input(MOUSE_MOVE_RELATIVE, 0)), "a click");
    }

    #[test]
    fn where_a_window_goes_is_seen_to_at_once() {
        let mouse = Mouse {
            follows: true,
            read: 1000,
            ..Mouse::default()
        };
        assert_eq!(mouse.due(true), None, "it has not moved");
        MOVED.set(true);
        assert_eq!(
            [true, false].map(|on| mouse.due(on)),
            [Some(1000), Some(1008)]
        );
        MOVED.set(false);
    }

    #[test]
    fn each_button_is_let_go_by_itself() {
        // Left down, right up, left up, left down, the wheel. The numbers are from
        // Microsoft's page on RAWMOUSE.
        let said = [(0x1, 0, 0), (0x8, 0b10, 1), (0x2, 0b11, 1)];
        let then = [(0x1, 0b10, 0), (0x400, 0b10, 2), (0x20, 0b110, 1)];
        let mut up = 0;
        // Which of the two it was, or neither.
        for (flags, there, what) in said.into_iter().chain(then) {
            assert_eq!(
                changes(up, flags),
                (there, what == 0, what == 1),
                "{flags:#x}"
            );
            up = there;
        }
    }
}
