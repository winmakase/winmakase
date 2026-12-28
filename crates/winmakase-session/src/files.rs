//! Whether a file is still what it was, and still there.

use std::fs;
use std::path::Path;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FindCloseChangeNotification, FindFirstChangeNotificationW,
    FindNextChangeNotification,
};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

use crate::{git, wide};

pub fn sha256(bytes: &[u8]) -> String {
    let mut hash = [0u8; 32];
    // SAFETY: the input is as long as it says, up to 4 GB, and the output has the
    // size of this hash.
    unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            bytes.as_ptr(),
            bytes.len() as u32,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Written by `installer/v2/pack.ps1`: a hash and a path on each line.
const LIST: &str = "files.sha256";

/// The names of the package's files, the list among them. Nothing when there is no list.
pub fn packed(app: &Path) -> Vec<String> {
    let Ok(list) = fs::read_to_string(app.join(LIST)) else {
        return Vec::new();
    };
    let names = list.lines().filter_map(|line| line.split_once("  "));
    let names = names.map(|(_, name)| name.to_owned());
    names.chain([LIST.to_owned()]).collect()
}

/// Every name that setup gives to the program for Omarchy's commands. Nothing when the package
/// doesn't list them.
pub fn commands(app: &Path) -> Option<Vec<String>> {
    let list = fs::read_to_string(app.join(r"cmds\names.txt")).ok()?;
    let names = list.lines().filter(|name| !name.is_empty());
    let mut files: Vec<String> = names.map(|name| format!(r"cmds\{name}.exe")).collect();
    // Bash looks here for a script whose first line is `#!/usr/bin/python3`, and nowhere else.
    if files.iter().any(|file| file == r"cmds\python3.exe") {
        files.push(r"git\usr\bin\python3.exe".into());
    }
    Some(files)
}

/// What to say when programs of ours have gone, as when a virus scanner takes one. Without the
/// full stop at its end. Nothing when all are there.
pub fn gone(app: &Path) -> Option<String> {
    let is_program = |name: &String| name.ends_with(".exe") || name.ends_with(".dll");
    let ours = packed(app).into_iter().filter(is_program);
    let all = ours.chain(commands(app).unwrap_or_default());
    let all = all.chain(git::files(app));
    let gone: Vec<String> = all.filter(|name| !app.join(name).exists()).collect();
    let first = gone.first()?.replace('/', r"\");
    let (more, it) = match gone.len() {
        1 => (String::new(), "it"),
        some => (format!(", and {} more with it", some - 1), "them"),
    };
    Some(format!(
        "{first} is gone from Winmakase's folder{more}. Most likely a virus scanner removed {it}: look in Windows Security, under Protection history. Installing this version again brings {it} back"
    ))
}

/// Windows' word that a file in a folder, or in one below it, came, went or has a new name.
pub struct Changes(HANDLE);

impl Changes {
    pub fn of(folder: &Path) -> Option<Self> {
        let folder = wide(folder);
        // SAFETY: the path is NUL-terminated.
        let handle = unsafe {
            FindFirstChangeNotificationW(folder.as_ptr(), 1, FILE_NOTIFY_CHANGE_FILE_NAME)
        };
        (handle != INVALID_HANDLE_VALUE).then_some(Self(handle))
    }

    /// To be waited for.
    pub fn raw(&self) -> HANDLE {
        self.0
    }

    /// Whether there was one since the last time.
    pub fn any(&self) -> bool {
        // SAFETY: the handle is open.
        unsafe {
            WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0
                && FindNextChangeNotification(self.0) != 0
        }
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        // SAFETY: closed once.
        unsafe { FindCloseChangeNotification(self.0) };
    }
}

/// The files that are not what was packed, and why. Nothing when there is no list, as in
/// a folder somebody built by hand.
pub fn changed(app: &Path) -> Option<Vec<String>> {
    let list = fs::read_to_string(app.join(LIST)).ok()?;
    let lines: Vec<(&str, &str)> = list.lines().filter_map(|l| l.split_once("  ")).collect();
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let some = lines.len().div_ceil(threads).max(1);
    let wrong = |hash: &str, name: &str| match fs::read(app.join(name)) {
        Ok(bytes) if sha256(&bytes) == hash => None,
        Ok(_) => Some(format!("{name} (other content)")),
        Err(error) => Some(format!("{name} ({error})")),
    };
    let mut changed: Vec<String> = std::thread::scope(|scope| {
        let parts: Vec<_> = lines
            .chunks(some)
            .map(|part| {
                scope.spawn(move || {
                    let bad = part.iter().filter_map(|(hash, name)| wrong(hash, name));
                    bad.collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    changed.sort();
    Some(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_goes_is_heard_of_and_named() {
        let app = std::env::temp_dir().join(format!("winmakase-gone-{}", std::process::id()));
        fs::create_dir_all(app.join("cmds")).unwrap();
        fs::write(app.join(LIST), "00  hypr.exe\n00  cmds/names.txt\n").unwrap();
        fs::write(app.join(r"cmds\names.txt"), "omarchy-menu\nomarchy-theme\n").unwrap();
        for name in [
            "hypr.exe",
            r"cmds\omarchy-menu.exe",
            r"cmds\omarchy-theme.exe",
        ] {
            fs::write(app.join(name), "").unwrap();
        }
        let changes = Changes::of(&app).unwrap();
        assert!(!changes.any() && gone(&app).is_none());

        fs::remove_file(app.join(r"cmds\omarchy-menu.exe")).unwrap();
        // SAFETY: the handle is open.
        assert_eq!(
            unsafe { WaitForSingleObject(changes.raw(), 5000) },
            WAIT_OBJECT_0
        );
        assert!(changes.any());
        let said = gone(&app).unwrap();
        assert!(said.starts_with(r"cmds\omarchy-menu.exe is gone"), "{said}");

        fs::remove_file(app.join("hypr.exe")).unwrap();
        let said = gone(&app).unwrap();
        assert!(
            said.starts_with("hypr.exe is gone from Winmakase's folder, and 1 more with it."),
            "{said}"
        );
        drop(changes);
        fs::remove_dir_all(&app).unwrap();
    }

    #[test]
    fn the_hash_is_the_one_everybody_else_gets() {
        // From FIPS 180-2, appendix B.1.
        let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc"), known);
    }
}
