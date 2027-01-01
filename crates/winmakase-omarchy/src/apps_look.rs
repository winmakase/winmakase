//! Whether Windows' programs are light or dark, which follows the theme.
//!
//! Omarchy sets GNOME's `color-scheme`, which programs ask how they are to look. Windows'
//! setting for that is the one for apps. The one beside it, for the taskbar and Start, has
//! no counterpart in Omarchy and stays the user's.
//!
//! The setting outlives us, so what was there is written down when the session starts and goes
//! back when it stops. In between that file is there, and only then does a new theme change
//! anything: setup sets one too, long before anybody has started us. If the setting isn't what
//! we have set, the user has changed it, and then his is the one that stays.

use std::ptr::null_mut;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SendNotifyMessageW, WM_SETTINGCHANGE,
    WM_THEMECHANGED,
};
use windows_sys::core::w;
pub use winmakase_colours::Changes;
use winmakase_colours::mode;

use crate::{Outcome, history, launch, out, session, theme};

/// Setup changes the theme before a session has taken the Windows app mode.
pub fn active() -> bool {
    mode::file(&session::state_home()).is_file()
}

/// Finish both writes and their records before telling programs to read them.
pub fn together<T>(change: impl FnOnce(&mut Changes) -> T) -> T {
    let mut changed = Changes::default();
    let result = change(&mut changed);
    if cfg!(debug_assertions) {
        return result;
    }
    if changed.accent {
        // Windows sends ImmersiveColorSet itself on the accent writes. Do
        // those last. Settings also needs this pointer-free refresh.
        // SAFETY: neither parameter refers to memory in this process.
        unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_THEMECHANGED, 0, 0) };
    } else if changed.mode && launch::beside("winmakase-tell-mode.exe", &[]).is_err() {
        history::log("Could not tell programs about light and dark");
    }
    result
}

/// Windows sends no notice for mode alone. The text cannot be posted. Only
/// this short-lived command waits for replies, up to 5 ms per window.
pub fn tell_mode(_: &[String]) -> Outcome {
    // SAFETY: the string lives until the last window has answered or timed out.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            w!("ImmersiveColorSet") as isize,
            SMTO_ABORTIFHUNG,
            5,
            null_mut(),
        );
    }
    Ok(0)
}

fn take(before: Option<mode::Taken>, changes: &mut Changes) -> Result<(), String> {
    mode::take(
        &session::state_home(),
        before,
        u32::from(theme::is_light()),
        changes,
        session::write_whole,
    )
}

/// After a change of the theme, if the session has taken the setting.
pub fn follow(changes: &mut Changes) -> Result<(), String> {
    if !session::theme_apps() {
        return Ok(());
    }
    match mode::taken(&session::state_home())? {
        None => Ok(()),
        before => take(before, changes),
    }
}

/// Before the shell starts. After a sign-out ours is still there, or what he has set since.
pub fn settle(changes: &mut Changes) -> Result<(), String> {
    // An earlier session may have ended at sign-out with the setting still taken.
    if !session::theme_apps() {
        return give_back(changes).map(|_| ());
    }
    match mode::taken(&session::state_home())? {
        None => take(None, changes),
        Some(_) => Ok(()),
    }
}

/// `winmakase-omarchy give-back`: what outlives the session goes back to what it was. For
/// whoever ends it.
pub fn give_back(changes: &mut Changes) -> Outcome {
    mode::give_back(&session::state_home(), changes)?;
    if changes.mode {
        out::say("Windows' setting for light and dark apps is as it was");
    }
    Ok(0)
}
