//! Windows reads both Explorer values to colour modern controls. Let Windows
//! derive DWM's accent. Leave Start, taskbar and caption visibility alone.

use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_BINARY, REG_DWORD, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::core::{PCWSTR, w};

use crate::{Changes, WriteWhole};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "invalid or ambiguous settings";
const BUSY: &str = "settings changed or are busy";
const SAVE: &str = "could not save settings";

const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
const PALETTE: PCWSTR = w!("AccentPalette");
const MENU: PCWSTR = w!("AccentColorMenu");

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Accent {
    palette: [u8; 32],
    menu: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct Held {
    found: Accent,
    ours: Accent,
    // A crash can leave the previous pair, or one field of either pair.
    // Drop this marker as soon as both writes succeed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    switching_from: Option<Accent>,
}

impl Held {
    fn next(previous: Option<Self>, now: Accent, rgb: [u8; 3]) -> Result<Self> {
        let found = match previous {
            Some(p) if !p.owns_palette(now) || !p.owns_menu(now) => {
                return Err("accent changed by user");
            }
            Some(p) => p.found,
            None => now,
        };
        let mut ours = now;
        // Seven RGB triplets with the accent at index 3. The fourth bytes
        // and the trailing slot belong to Windows.
        for (i, slot) in ours.palette[..28]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            for (channel, value) in slot.iter_mut().zip(rgb) {
                let n = f64::from(value);
                let shade = if i < 3 {
                    n + (255.0 - n) * (3 - i) as f64 * 0.19
                } else {
                    n * (1.0 - (i - 3) as f64 * 0.12)
                };
                *channel = shade.round_ties_even() as u8;
            }
        }
        let [r, g, b] = rgb;
        ours.menu = Some(u32::from_le_bytes([r, g, b, 255]));
        Ok(Self {
            found,
            ours,
            switching_from: (now != ours).then_some(now),
        })
    }

    fn owns_palette(&self, now: Accent) -> bool {
        now.palette == self.ours.palette
            || self
                .switching_from
                .is_some_and(|old| old.palette == now.palette)
    }

    fn owns_menu(&self, now: Accent) -> bool {
        now.menu == self.ours.menu || self.switching_from.is_some_and(|old| old.menu == now.menu)
    }

    fn save(&self, file: &Path, write: WriteWhole) -> Result<()> {
        write(file, &serde_json::to_vec(self).map_err(|_| SAVE)?).map_err(|_| SAVE)
    }

    fn returned(&self, mut now: Accent) -> Accent {
        if self.owns_palette(now) {
            now.palette = self.found.palette;
        }
        if self.owns_menu(now) {
            now.menu = self.found.menu;
        }
        now
    }
}

fn read() -> Result<Accent> {
    let mut palette = [0u8; 32];
    let mut size = palette.len() as u32;
    let mut menu = 0u32;
    // SAFETY: the names are terminated and sizes bound writes to the two buffers.
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            PALETTE,
            RRF_RT_REG_BINARY,
            null_mut(),
            palette.as_mut_ptr().cast(),
            &mut size,
        ) != ERROR_SUCCESS
            || size != 32
        {
            return Err("unrecognised accent palette");
        }
        size = 4;
        let menu = match RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            MENU,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut menu).cast(),
            &mut size,
        ) {
            ERROR_SUCCESS if size == 4 => Some(menu),
            ERROR_FILE_NOT_FOUND => None,
            _ => return Err("unrecognised accent colour"),
        };
        Ok(Accent { palette, menu })
    }
}

fn put(name: PCWSTR, kind: u32, value: Option<&[u8]>) -> Result<()> {
    // SAFETY: fixed, terminated names and a buffer alive through the call.
    let status = unsafe {
        match value {
            Some(bytes) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                name,
                kind,
                bytes.as_ptr().cast(),
                bytes.len() as u32,
            ),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, name),
        }
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(SAVE)
    }
}

pub fn file(state: &Path) -> PathBuf {
    state.join("winmakase/theme-apps/accent.json")
}

fn saved(file: &Path) -> Result<Option<Held>> {
    match fs::read(file) {
        Ok(data) => serde_json::from_slice(&data).map(Some).map_err(|_| INVALID),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(BUSY),
    }
}

fn change(now: Accent, target: Accent, changes: &mut Changes) -> Result<()> {
    if read()? != now {
        return Err(BUSY);
    }
    if now.palette != target.palette {
        put(PALETTE, REG_BINARY, Some(&target.palette))?;
    }
    if now.menu != target.menu {
        let menu = target.menu.map(u32::to_le_bytes);
        put(MENU, REG_DWORD, menu.as_ref().map(|m| m.as_slice()))?;
    }
    changes.accent = true;
    Ok(())
}

pub fn take(
    state: &Path,
    changes: &mut Changes,
    write: WriteWhole,
    normal_contrast: fn() -> bool,
    colour: impl FnOnce() -> Result<[u8; 3]>,
) -> Result<()> {
    let file = file(state);
    let previous = saved(&file)?;
    if !normal_contrast() {
        return Ok(());
    }
    let now = read()?;
    let rgb = colour()?;
    let mut held = Held::next(previous, now, rgb)?;
    held.save(&file, write)?;
    if now != held.ours {
        change(now, held.ours, changes)?;
        held.switching_from = None;
        held.save(&file, write)?;
    }
    Ok(())
}

pub fn give_back(state: &Path, changes: &mut Changes) -> Result<()> {
    let file = file(state);
    let Some(held) = saved(&file)? else {
        return Ok(());
    };
    let now = read()?;
    let target = held.returned(now);
    if now != target {
        change(now, target, changes)?;
    }
    fs::remove_file(file).map_err(|_| SAVE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stopping_during_a_second_switch_returns_only_owned_fields() {
        let first = Accent {
            palette: [33; 32],
            menu: Some(0xffd47800),
        };
        for between in [false, true] {
            let blue = Held::next(None, first, [0x7a, 0xa2, 0xf7]).unwrap();
            let mut current = blue.ours;
            let change = Held::next(Some(blue), current, [0x7d, 0xae, 0xa3]).unwrap();
            if between {
                current.palette = change.ours.palette;
            }
            let saved = serde_json::to_vec(&change).unwrap();
            let read = || serde_json::from_slice::<Held>(&saved).unwrap();
            assert!(read().returned(current) == first);
            assert!(Held::next(Some(read()), current, [1, 2, 3]).is_ok());
            current.menu = Some(0xff123456);
            assert!(
                read().returned(current)
                    == Accent {
                        menu: current.menu,
                        ..first
                    }
            );
            assert!(Held::next(Some(read()), current, [1, 2, 3]).is_err());
        }
    }
    #[test]
    fn windows_shades_and_later_choices_survive_a_round_trip() {
        let first = Accent {
            palette: [17; 32],
            menu: None,
        };
        let blue = Held::next(None, first, [0x7a, 0xa2, 0xf7]).unwrap();
        // Exact light-mode toggle from the Tokyo Night guest picture.
        assert_eq!(blue.ours.palette[16..20], [0x6b, 0x8f, 0xd9, 17]);
        assert_eq!(blue.ours.palette[28..], [17; 4]);
        assert_eq!(blue.ours.menu, Some(0xfff7a27a));
        let current = blue.ours;
        let next = Held::next(Some(blue), current, [0x1e, 0x66, 0xf5]).unwrap();
        assert!(next.returned(next.ours) == first);
        let mut user = next.ours;
        user.menu = Some(0xff123456);
        assert_eq!(next.returned(user).menu, user.menu);
        assert!(Held::next(Some(next), user, [0; 3]).is_err());
    }
}
