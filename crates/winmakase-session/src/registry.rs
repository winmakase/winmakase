//! The little we read and write in the registry, and all we write is the user's own.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
    RRF_NOEXPAND, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegDeleteKeyValueW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
};

use crate::wide;

pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";

/// As long as Windows lets a variable be, with the zero at its end.
const LONGEST: usize = 32 * 1024 - 1;

/// A text, with its `%NAMES%` as they are written, and whether Windows puts values
/// in their place. A value that is there and can't be read is an error: whoever takes
/// that for nothing, and writes, has lost it.
fn read(root: HKEY, key: &str, name: &str) -> Result<Option<(String, bool)>, String> {
    let (key, name) = (wide(key), wide(name));
    let mut units = vec![0u16; LONGEST];
    let (mut bytes, mut kind) = ((units.len() * 2) as u32, 0);
    // SAFETY: the names are NUL-terminated and the buffer is as long as it says.
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
            &mut kind,
            units.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != ERROR_SUCCESS {
        return Err(std::io::Error::from_raw_os_error(status as i32).to_string());
    }
    let length = (bytes as usize / 2).saturating_sub(1);
    match String::from_utf16(&units[..length]) {
        Ok(text) if !text.contains('\0') => Ok(Some((text, kind == REG_EXPAND_SZ))),
        _ => Err("it isn't plain text".into()),
    }
}

/// A text the machine's administrator has set.
pub fn machine_text(key: &str, name: &str) -> Option<String> {
    Some(read(HKEY_LOCAL_MACHINE, key, name).ok()??.0)
}

pub fn bytes(key: &str, name: &str) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(name));
    let mut bytes = vec![0u8; 4096];
    let mut length = bytes.len() as u32;
    // SAFETY: the names are NUL-terminated and the buffer is as long as it says.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            bytes.as_mut_ptr().cast(),
            &mut length,
        )
    };
    bytes.truncate(length as usize);
    (status == ERROR_SUCCESS).then_some(bytes)
}

pub fn text(key: &str, name: &str) -> Option<String> {
    Some(read(HKEY_CURRENT_USER, key, name).ok()??.0)
}

pub fn set(key: &str, name: &str, value: &str) -> Result<(), String> {
    write(key, name, value, REG_SZ)
}

/// Nothing when it isn't there or is no number.
pub fn number(key: &str, name: &str) -> Option<u32> {
    read_number(key, name).ok().flatten()
}

/// When keeping a setting to put it back, only a missing value counts as absent.
pub fn read_number(key: &str, name: &str) -> Result<Option<u32>, String> {
    let (path, title) = (wide(key), wide(name));
    let (mut value, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: the names are NUL-terminated and the value is as long as it says.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            title.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS if size == size_of::<u32>() as u32 => Ok(Some(value)),
        ERROR_SUCCESS => Err(format!(r"HKCU\{key}\{name} isn't a DWORD")),
        _ => Err(format!(
            r"HKCU\{key}\{name}: {}",
            std::io::Error::from_raw_os_error(status as i32)
        )),
    }
}

pub fn set_number(key: &str, name: &str, value: u32) -> Result<(), String> {
    write_bytes(key, name, &value.to_le_bytes(), REG_DWORD)
}

fn write(key: &str, name: &str, value: &str, kind: u32) -> Result<(), String> {
    let units = wide(value);
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    write_bytes(key, name, &bytes, kind)
}

fn write_bytes(key: &str, name: &str, value: &[u8], kind: u32) -> Result<(), String> {
    let (path, title) = (wide(key), wide(name));
    // SAFETY: both names are NUL-terminated and the value is as long as it says.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            title.as_ptr(),
            kind,
            value.as_ptr().cast(),
            value.len() as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!(
            "HKCU\\{key}\\{name}: {}",
            std::io::Error::from_raw_os_error(status as i32)
        ))
    }
}

/// Whether or not it was there.
pub fn remove(key: &str, name: &str) {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: both strings are NUL-terminated.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
}

/// The names of the values in a key, sorted.
pub fn names(key: &str) -> Vec<String> {
    list(HKEY_CURRENT_USER, key)
}

pub const FONTS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

/// The files, without their folders, of every font that Windows loads at each sign-in.
pub fn font_files() -> Vec<String> {
    let of = |root| {
        let read = move |name: String| Some(read(root, FONTS, &name).ok()??.0);
        list(root, FONTS).into_iter().filter_map(read)
    };
    of(HKEY_LOCAL_MACHINE)
        .chain(of(HKEY_CURRENT_USER))
        .filter_map(|file| Some(file.rsplit('\\').next()?.to_owned()))
        .collect()
}

fn list(root: HKEY, key: &str) -> Vec<String> {
    let path = wide(key);
    let mut found = Vec::new();
    // SAFETY: the name is NUL-terminated, the buffer is as long as it says, and the
    // key is closed once.
    unsafe {
        let mut open = null_mut();
        if RegOpenKeyExW(root, path.as_ptr(), 0, KEY_READ, &mut open) != ERROR_SUCCESS {
            return found;
        }
        let mut name = vec![0u16; 16 * 1024];
        for at in 0.. {
            let mut length = name.len() as u32;
            let (buffer, size) = (name.as_mut_ptr(), &mut length);
            // What isn't the name is left out.
            let (kind, value, long) = (null_mut(), null_mut(), null_mut());
            let status = RegEnumValueW(open, at, buffer, size, null(), kind, value, long);
            if status != ERROR_SUCCESS {
                break;
            }
            found.push(String::from_utf16_lossy(&name[..length as usize]));
        }
        RegCloseKey(open);
    }
    found.sort();
    found
}

const ENVIRONMENT: &str = "Environment";

fn same_folder(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches('\\').to_lowercase() == b.trim().trim_end_matches('\\').to_lowercase()
}

fn with_folder(path: &str, folder: &str) -> Option<String> {
    if path.split(';').any(|entry| same_folder(entry, folder)) {
        return None;
    }
    // Windows ends it with a semicolon itself, and it has to be the same again after us.
    Some(match path {
        "" => folder.to_owned(),
        _ if path.ends_with(';') => format!("{path}{folder};"),
        _ => format!("{path};{folder}"),
    })
}

fn without_folder(path: &str, folder: &str) -> Option<String> {
    let kept: Vec<&str> = path
        .split(';')
        .filter(|e| !same_folder(e, folder))
        .collect();
    let kept = kept.join(";");
    (kept != path).then_some(kept)
}

/// The folders where this user's terminals look for programs, and whether names in
/// there stand for values.
pub fn path() -> Result<(String, bool), String> {
    let path = read(HKEY_CURRENT_USER, ENVIRONMENT, "Path");
    // Windows' own editor makes it one with names, so a new one is that too.
    path.map(|path| path.unwrap_or((String::new(), true)))
}

pub fn is_in_path(folder: &str) -> Result<bool, String> {
    let (path, _) = path()?;
    Ok(path.split(';').any(|entry| same_folder(entry, folder)))
}

/// Puts a folder at the end of them, or takes it out, and leaves the rest as it is
/// written. New terminals see it at once.
pub fn change_path(folder: &str, add: bool) -> Result<bool, String> {
    let (path, expands) = path()?;
    let changed = if add {
        with_folder(&path, folder)
    } else {
        without_folder(&path, folder)
    };
    let Some(changed) = changed else {
        return Ok(false);
    };
    if changed.is_empty() {
        remove(ENVIRONMENT, "Path");
    } else if changed.encode_utf16().count() >= LONGEST {
        return Err("your PATH has no room for another folder".into());
    } else {
        let kind = if expands { REG_EXPAND_SZ } else { REG_SZ };
        write(ENVIRONMENT, "Path", &changed, kind)?;
    }
    crate::desk::announce_environment();
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_folder_goes_into_the_path_and_out_again_without_a_trace() {
        let ours = r"C:\Users\Pat\Winmakase";
        for path in [
            "",
            r"%USERPROFILE%\bin",
            r"C:\a;;C:\b c\",
            r"C:\a;",
            r"C:\a;;",
            ";",
            r#""C:\a;b";%JAVA_HOME%\bin;"#,
        ] {
            let with = with_folder(path, ours).unwrap();
            assert!(with.trim_end_matches(';').ends_with(ours) && with.starts_with(path));
            assert_eq!(with_folder(&with, ours), None);
            assert_eq!(without_folder(&with, ours).as_deref(), Some(path));
        }
        // Somebody wrote it in another way.
        assert_eq!(
            without_folder(r"C:\a;c:\users\pat\winmakase\;C:\b", ours).as_deref(),
            Some(r"C:\a;C:\b")
        );
        assert_eq!(without_folder(r"C:\a", ours), None);
    }
}
