//! How Windows draws the edge of a window: the thin line around it and its corners. The
//! compositor does that by itself, so none of this waits on the program.

use crate::sys::{self, Hwnd, raw};
use noren_core::{Outline, Trim};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DEFAULT, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{WS_CAPTION, WS_THICKFRAME};

/// Err with the HRESULT when Windows does not do it.
pub(crate) fn trim(hwnd: Hwnd, trim: Trim) -> Result<(), i32> {
    let (which, value) = match trim {
        Trim::Outline(Outline::Own) => (DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT),
        Trim::Outline(Outline::Without) => (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
        Trim::Outline(Outline::Of([r, g, b])) => {
            // A COLORREF: red is the lowest.
            (DWMWA_BORDER_COLOR, u32::from_le_bytes([r, g, b, 0]))
        }
        Trim::Square(square) => {
            let corners = if square {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_DEFAULT
            };
            (DWMWA_WINDOW_CORNER_PREFERENCE, corners as u32)
        }
    };
    let value: *const u32 = &raw const value;
    // SAFETY: reads the four bytes that both of these take. A handle that is no window
    // makes it fail.
    let result = unsafe { DwmSetWindowAttribute(raw(hwnd), which as u32, value.cast(), 4) };
    if result < 0 { Err(result) } else { Ok(()) }
}

/// Gives every window of the session the edge that Windows gives it, and says how many. For
/// after a Noren that was killed. Nothing says which windows had ours, so one whose program
/// has set a line of its own loses that, too.
pub fn give_back() -> usize {
    let framed = |hwnd: &Hwnd| sys::styles(*hwnd).0 & (WS_CAPTION | WS_THICKFRAME) != 0;
    let mut stack = sys::stack();
    stack.retain(framed);
    let own = [Trim::Outline(Outline::Own), Trim::Square(false)];
    let given = |hwnd: &&Hwnd| own.iter().all(|to| trim(**hwnd, *to).is_ok());
    stack.iter().filter(given).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::with_a_window_that_hangs;
    use std::time::{Duration, Instant};

    #[test]
    fn a_window_that_hangs_keeps_nobody() {
        let gone = with_a_window_that_hangs(|hwnd| {
            let start = Instant::now();
            for to in [
                Trim::Outline(Outline::Of([51, 204, 255])),
                Trim::Outline(Outline::Without),
                Trim::Outline(Outline::Own),
                Trim::Square(true),
                Trim::Square(false),
            ] {
                assert_eq!(trim(hwnd, to), Ok(()), "{to:?}");
            }
            assert!(start.elapsed() < Duration::from_secs(1));
        });
        assert!(trim(gone, Trim::Square(false)).is_err());
    }
}
