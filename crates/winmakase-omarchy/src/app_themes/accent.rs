//! Choose the accent only when Windows is not using high contrast.
use super::*;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};
use winmakase_colours::accent;

fn normal_contrast() -> bool {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut mode = HIGHCONTRASTW {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: the output is an initialized HIGHCONTRASTW of the specified size.
    unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut mode).cast(), 0) != 0
            && mode.dwFlags & HCF_HIGHCONTRASTON == 0
    }
}

fn apply(colours: Option<&Colors>, changes: &mut apps_look::Changes) -> Result<()> {
    let state = session::state_home();
    let Some(c) = colours else {
        return accent::give_back(&state, changes);
    };
    accent::take(
        &state,
        changes,
        session::write_whole,
        normal_contrast,
        || {
            let hex = rgb(c, "accent")?;
            let bytes = u32::from_str_radix(&hex[1..], 16)
                .map_err(|_| INVALID)?
                .to_be_bytes();
            Ok([bytes[1], bytes[2], bytes[3]])
        },
    )
}

pub(super) fn follow(colours: Option<&Colors>, changes: &mut apps_look::Changes) {
    if !cfg!(any(test, debug_assertions))
        && !launch::dry_run("Windows accent")
        && let Err(reason) = apply(colours, changes)
    {
        history::log(&format!("Windows accent skipped: {reason}"));
    }
}
