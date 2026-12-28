//! What we leave on a window of where it belongs: one number, as a property. Windows keeps it
//! with the window, so it outlives us and is gone when the window is, and it tells the
//! program nothing.
//!
//! The number's lowest 16 bits are an atom that stands for the workspace's name, and the rest
//! is [`Spot::bits`]. Atoms outlive us, too. Windows takes capitals and small letters in one
//! for the same and has its own idea of "#12", so the name is in there as hexadecimal digits.
//!
//! A second number is [`Plate::bits`], for the monitor it lay on.

use crate::sys::{self, Hwnd, raw};
use noren_core::{Berth, Plate, Spot};
use std::collections::HashMap;
use windows_sys::Win32::Foundation::{GetLastError, HANDLE};
use windows_sys::Win32::System::DataExchange::{GlobalAddAtomW, GlobalGetAtomNameW};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetPropW, RemovePropW, SetPropW};
use windows_sys::core::{PCWSTR, w};

const PROPERTY: PCWSTR = w!("noren-place");
const MONITOR: PCWSTR = w!("noren-monitor");
const PREFIX: &str = "noren:";
/// The most that an atom can hold.
const LONGEST: usize = 255;

/// The atoms of the names there have been. They are never given back, as they have to be there
/// for the next one of us.
#[derive(Default)]
pub(crate) struct Names(HashMap<String, u16>);

impl Names {
    fn atom(&mut self, name: &str) -> Result<u16, i32> {
        if let Some(atom) = self.0.get(name) {
            return Ok(*atom);
        }
        let digits = name.bytes().map(|byte| format!("{byte:02x}"));
        let text: String = [PREFIX.to_owned()].into_iter().chain(digits).collect();
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: the text ends with a zero. One that is too long makes it fail.
        let atom = unsafe { GlobalAddAtomW(wide.as_ptr()) };
        if atom == 0 {
            return Err(error());
        }
        self.0.insert(name.to_owned(), atom);
        Ok(atom)
    }
}

/// The name that an atom of ours stands for.
fn name(atom: u16) -> Option<String> {
    let mut wide = [0; LONGEST + 1];
    // SAFETY: writes no more than there is room for.
    let length = unsafe { GlobalGetAtomNameW(atom, wide.as_mut_ptr(), wide.len() as i32) };
    let text = String::from_utf16(&wide[..length as usize]).ok()?;
    let digits = text.strip_prefix(PREFIX).filter(|d| !d.is_empty())?;
    let pairs = digits.as_bytes().chunks(2);
    let byte = |pair: &[u8]| {
        let pair = std::str::from_utf8(pair).ok().filter(|p| p.len() == 2)?;
        u8::from_str_radix(pair, 16).ok()
    };
    let name = String::from_utf8(pairs.map(byte).collect::<Option<_>>()?).ok()?;
    // Any program can leave a number here, and names go into lines of text.
    (!name.contains(char::is_control)).then_some(name)
}

fn error() -> i32 {
    // SAFETY: only reads a number of this thread.
    unsafe { GetLastError() as i32 }
}

/// Err with Windows' number for the reason when it does not let us, as on a window of an
/// administrator's program.
pub(crate) fn keep(hwnd: Hwnd, berth: &Berth, names: &mut Names) -> Result<(), i32> {
    let atom = names.atom(&berth.workspace)?;
    let number = berth.spot.bits() << 16 | u64::from(atom);
    let on = berth.on.map_or(0, Plate::bits);
    // SAFETY: Windows only keeps the numbers. A handle that is no window makes it fail.
    let done = unsafe {
        match on {
            0 => _ = RemovePropW(raw(hwnd), MONITOR),
            on => _ = SetPropW(raw(hwnd), MONITOR, on as HANDLE),
        }
        SetPropW(raw(hwnd), PROPERTY, number as HANDLE) != 0
    };
    if done { Ok(()) } else { Err(error()) }
}

/// Err with the number when it is none of ours.
pub(crate) fn kept(hwnd: Hwnd) -> Option<Result<Berth, u64>> {
    // SAFETY: only reads a number.
    let read = |property| unsafe { GetPropW(raw(hwnd), property) } as u64;
    let number = read(PROPERTY);
    let berth = || {
        let (workspace, spot) = (name(number as u16)?, Spot::of(number >> 16)?);
        let on = Plate::from_bits(read(MONITOR));
        Some(Berth {
            workspace,
            spot,
            on,
        })
    };
    (number != 0).then(|| berth().ok_or(number))
}

/// Takes it off every window of the session, and says how many had it. For an uninstall.
pub fn forget() -> usize {
    // SAFETY: gives back the number that was there, which nobody has to free.
    let had = |hwnd: &Hwnd| unsafe {
        RemovePropW(raw(*hwnd), MONITOR);
        !RemovePropW(raw(*hwnd), PROPERTY).is_null()
    };
    sys::stack().into_iter().filter(had).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::with_a_window_that_hangs;
    use std::time::{Duration, Instant};

    /// As another one of us reads it, which has none of our names. The program is told
    /// nothing, so one that takes no message keeps nobody.
    #[test]
    fn a_window_has_the_same_on_it_for_the_next_one() {
        let gone = with_a_window_that_hangs(|hwnd| {
            assert_eq!(kept(hwnd), None);
            let mut names = Names::default();
            // The top of a tree, and the longest way there is with all that can come with it.
            let both = [1, 0b11110 << 43 | ((1 << 43) - 1)];
            let start = Instant::now();
            for workspace in ["1", "special:agent", "#12", "Äöü ß", "a", "A"] {
                for (at, bits) in both.into_iter().enumerate() {
                    let berth = Berth {
                        workspace: workspace.to_owned(),
                        spot: Spot::of(bits).unwrap(),
                        // One after the other, so the first has to go again.
                        on: Plate::from_bits([0, u64::MAX][at]),
                    };
                    keep(hwnd, &berth, &mut names).unwrap();
                    assert_eq!(kept(hwnd), Some(Ok(berth)));
                }
            }
            assert!(start.elapsed() < Duration::from_secs(1));

            let workspace = "x".repeat(200);
            let spot = Spot::of(1).unwrap();
            let word = |workspace| Berth {
                workspace,
                spot,
                on: None,
            };
            let berth = word(workspace);
            assert!(
                keep(hwnd, &berth, &mut names).is_err(),
                "no atom is that long"
            );
            for workspace in ["1\nclosewindow>>1", "\r", "2\u{7f}", "\u{85}"].map(str::to_owned) {
                keep(hwnd, &word(workspace), &mut names).unwrap();
                assert!(kept(hwnd).is_some_and(|berth| berth.is_err()));
            }
            for number in [7, 1 << 16, u64::MAX] {
                // SAFETY: as above.
                unsafe { SetPropW(raw(hwnd), PROPERTY, number as HANDLE) };
                assert_eq!(kept(hwnd), Some(Err(number)));
            }
        });
        assert_eq!(kept(gone), None);
    }
}
