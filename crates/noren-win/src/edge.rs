//! How Windows draws the edge of a window: the thin line around it and its corners. The
//! compositor does that by itself, so none of this waits on the program.

use crate::sys::{self, Hwnd, raw};
use noren_core::{Outline, Trim};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE,
    DWMWA_TEXT_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SystemParametersInfoW, WS_CAPTION, WS_THICKFRAME,
};

thread_local! {
    // The ear and the desk share a thread. Re-read on a settings broadcast only.
    static CONTRAST: Cell<Option<bool>> = const { Cell::new(None) };
}

pub(crate) fn settings_changed() {
    CONTRAST.set(None);
}

pub(crate) fn high_contrast() -> bool {
    if let Some(on) = CONTRAST.get() {
        return on;
    }
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut setting = HIGHCONTRASTW {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: the output points to a writable HIGHCONTRASTW of the stated size.
    let ok =
        unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut setting).cast(), 0) };
    let on = ok == 0 || setting.dwFlags & HCF_HIGHCONTRASTON != 0;
    CONTRAST.set(Some(on));
    on
}

fn colour([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

/// Err with the HRESULT when Windows does not do it.
pub(crate) fn trim(hwnd: Hwnd, trim: Trim) -> Result<(), i32> {
    let (which, value) = match trim {
        Trim::Outline(Outline::Own) => (DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT),
        Trim::Outline(Outline::Without) => (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
        Trim::Outline(Outline::Of(rgb)) => (DWMWA_BORDER_COLOR, colour(rgb)),
        Trim::Caption(pair) => {
            let bg = pair.map_or(DWMWA_COLOR_DEFAULT, |c| colour(c.background));
            let text = pair.map_or(DWMWA_COLOR_DEFAULT, |c| colour(c.text));
            let first = write(hwnd, DWMWA_CAPTION_COLOR, bg);
            let second = write(hwnd, DWMWA_TEXT_COLOR, text);
            // Never leave one new colour against an old colour after a partial write.
            if pair.is_some() && first.is_ok() != second.is_ok() {
                let _ = write(hwnd, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT);
                let _ = write(hwnd, DWMWA_TEXT_COLOR, DWMWA_COLOR_DEFAULT);
            }
            return first.and(second);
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
    write(hwnd, which, value)
}

fn write(hwnd: Hwnd, which: i32, value: u32) -> Result<(), i32> {
    let value: *const u32 = &raw const value;
    // SAFETY: reads the four bytes that both of these take. A handle that is no window
    // makes it fail.
    let result = unsafe { DwmSetWindowAttribute(raw(hwnd), which as u32, value.cast(), 4) };
    if result < 0 { Err(result) } else { Ok(()) }
}

// Explorer accepts the background alone and leaves a black tab button on a dark bar.
pub(crate) fn accepts_caption(class: &str) -> bool {
    class != "CabinetWClass"
}

/// Explicit recovery after a forced exit. No record of touched windows survives,
/// so even a program's own custom colours may be reset to Windows defaults.
pub fn give_back() -> usize {
    let framed = |hwnd: &Hwnd| sys::styles(*hwnd).0 & (WS_CAPTION | WS_THICKFRAME) != 0;
    let mut stack = sys::stack();
    stack.retain(framed);
    stack
        .into_iter()
        .filter(|&hwnd| {
            let line = trim(hwnd, Trim::Outline(Outline::Own));
            let corners = trim(hwnd, Trim::Square(false));
            if accepts_caption(&sys::class(hwnd)) {
                // The public count is still of lines and corners, even on a custom bar.
                let _ = trim(hwnd, Trim::Caption(None));
            }
            line.is_ok() && corners.is_ok()
        })
        .count()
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
