//! What the PC is doing, in numbers: one source for everything that shows them.
//!
//! Nothing here is guessed. What Windows doesn't say is `None`, and stays empty on the
//! screen.

pub mod actions;
pub mod battery;
pub mod brightness;
mod counters;
pub mod cpu;
mod device;
pub mod disk;
pub mod gpu;
pub mod hardware;
pub mod memory;
pub mod net;
mod nt;
pub mod omastats;
pub mod power_mode;
pub mod process;
pub mod report;

/// The text in a buffer that Windows filled, up to the zero that ends it.
fn text(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// # Safety
/// It has to point to text that ends in a zero, or to nothing.
unsafe fn text_at(start: *const u16) -> String {
    if start.is_null() {
        return String::new();
    }
    // SAFETY: the caller promises the zero.
    unsafe {
        let length = (0..).take_while(|at| *start.add(*at) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(start, length))
    }
}
