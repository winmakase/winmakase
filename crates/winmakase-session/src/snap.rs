//! Windows' own snapping, off while a session runs. It would show its picker when a window is dragged
//! to an edge of the screen, and lay the window out itself where Noren has a tile for it.
//!
//! The user's profile is never written to. So after a crash of everything Windows has it as before from
//! the next sign-in on, whatever becomes of us.

use std::ptr::{from_mut, null_mut};

use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETDOCKMOVING, SPI_SETDOCKMOVING, SystemParametersInfoW,
};

use crate::registry;

fn is_on() -> Result<bool, String> {
    let mut on = 0i32;
    // SAFETY: Windows writes one BOOL, and `on` has room for it.
    let told = unsafe { SystemParametersInfoW(SPI_GETDOCKMOVING, 0, from_mut(&mut on).cast(), 0) };
    if told == 0 {
        return Err("Windows does not say whether it snaps".into());
    }
    Ok(on != 0)
}

/// True when this changed it. Windows' page has the value as the last pointer. There it is taken and
/// changes nothing, and in the first number it counts (tmp-switch-1227-075444). So nobody believes the
/// answer to the call.
fn set(on: bool) -> Result<bool, String> {
    if is_on()? == on {
        return Ok(false);
    }
    // SAFETY: no pointer goes in, and with no flag it stays out of the profile.
    unsafe { SystemParametersInfoW(SPI_SETDOCKMOVING, on.into(), null_mut(), 0) };
    if is_on()? != on {
        return Err("Windows did not change it".into());
    }
    Ok(true)
}

pub fn off() -> Result<bool, String> {
    set(false)
}

/// As the user has it, which is on where nobody has said a word.
pub fn give_back() -> Result<bool, String> {
    let theirs = registry::text(r"Control Panel\Desktop", "DockMoving");
    set(theirs.as_deref() != Some("0"))
}
