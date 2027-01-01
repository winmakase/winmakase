//! Light and dark apps. The taskbar and Start have their own setting.

use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::{fs, io};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows_sys::core::{PCWSTR, w};

use crate::{Changes, WriteWhole};

const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
/// 1 is light, 0 is dark. Without it programs are light.
const NAME: PCWSTR = w!("AppsUseLightTheme");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    /// What the user had, if anything.
    found: Option<u32>,
    /// What we have put in its place.
    ours: u32,
}

impl Taken {
    fn next(before: Option<Self>, now: Option<u32>, ours: u32) -> Self {
        let still_ours = before.filter(|before| now == Some(before.ours));
        let found = still_ours.map_or(now, |before| before.found);
        Self { found, ours }
    }

    /// What it has to be when we go.
    fn after(self, now: Option<u32>) -> Option<u32> {
        if now == Some(self.ours) {
            self.found
        } else {
            now
        }
    }
}

pub fn file(state: &Path) -> PathBuf {
    state.join("winmakase/apps-look.json")
}

pub fn taken(state: &Path) -> Result<Option<Taken>, String> {
    let file = file(state);
    let fail = |error: String| format!("{}: {error}", file.display());
    match fs::read(&file) {
        Ok(text) => serde_json::from_slice(&text)
            .map(Some)
            .map_err(|error| fail(error.to_string())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(fail(error.to_string())),
    }
}

fn fine(status: u32) -> Result<(), String> {
    if status == ERROR_SUCCESS {
        return Ok(());
    }
    let error = io::Error::from_raw_os_error(status as i32);
    Err(format!("Windows' setting for light and dark apps: {error}"))
}

fn setting() -> Result<Option<u32>, String> {
    let (mut value, mut size) = (0_u32, size_of::<u32>() as u32);
    // SAFETY: the names end in a zero, and the value is as long as Windows is told.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            NAME,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    fine(status).map(|()| Some(value))
}

/// Set it, or take it away.
fn set(value: Option<u32>) -> Result<(), String> {
    // Cargo's tests set themes on the PC that somebody works at.
    if cfg!(debug_assertions) {
        return Ok(());
    }
    // SAFETY: the names end in a zero, and the value is as long as Windows is told.
    unsafe {
        fine(match &value {
            Some(value) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                REG_DWORD,
                std::ptr::from_ref(value).cast(),
                size_of::<u32>() as u32,
            ),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME),
        })
    }
}

pub fn take(
    state: &Path,
    before: Option<Taken>,
    ours: u32,
    changes: &mut Changes,
    write: WriteWhole,
) -> Result<(), String> {
    let now = setting()?;
    let next = Taken::next(before, now, ours);
    let text = serde_json::to_vec(&next).map_err(|error| error.to_string())?;
    write(&file(state), &text)?;
    if now == Some(ours) {
        return Ok(());
    }
    set(Some(ours))?;
    changes.mode = true;
    Ok(())
}

pub fn give_back(state: &Path, changes: &mut Changes) -> Result<(), String> {
    let Some(taken) = taken(state)? else {
        return Ok(());
    };
    let now = setting()?;
    let then = taken.after(now);
    if then != now {
        set(then)?;
        changes.mode = true;
    }
    let file = file(state);
    fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::Taken;

    const LIGHT: u32 = 1;
    const DARK: u32 = 0;

    #[test]
    fn the_first_one_found_goes_back_however_often_the_theme_changes() {
        for found in [None, Some(LIGHT), Some(DARK)] {
            let mut taken = Taken::next(None, found, DARK);
            for ours in [LIGHT, LIGHT, DARK] {
                taken = Taken::next(Some(taken), Some(taken.ours), ours);
            }
            assert_eq!(taken.after(Some(taken.ours)), found);
        }
    }

    #[test]
    fn what_the_user_sets_meanwhile_is_his() {
        // He had light, a light theme came, and then he chose dark.
        let taken = Taken::next(None, Some(LIGHT), LIGHT);
        assert_eq!(taken.after(Some(DARK)), Some(DARK));
        // The next theme changes it once more, and his choice is what goes back.
        let taken = Taken::next(Some(taken), Some(DARK), LIGHT);
        assert_eq!(taken.after(Some(LIGHT)), Some(DARK));
        // He took the setting away.
        assert_eq!(taken.after(None), None);
    }
}
