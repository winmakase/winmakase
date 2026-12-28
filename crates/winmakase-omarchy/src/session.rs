//! The session Omarchy's shell runs in, seen from a native program.
//!
//! Inside the session every path is written the Unix way (`/t/home`), because
//! Omarchy builds `file://` addresses out of them. Windows opens `T:/home`. A
//! command started by the shell sees the first form; one started from bash sees
//! the second, because MSYS rewrites the environment it hands to native programs.
//! Everything here accepts both.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use winmakase_paths::to_posix;

/// `/t/home/x` or `T:\\home\\x` as Windows opens it.
pub fn to_windows(path: &str) -> PathBuf {
    if let Some(windows) = winmakase_paths::to_windows(path) {
        return PathBuf::from(windows);
    }
    if path.starts_with('/') {
        // Git mounts the user's own temporary folder as /tmp, and keeps /usr and
        // the rest under its root.
        if let Some(rest) = path.strip_prefix("/tmp")
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return env::temp_dir().join(rest.trim_start_matches('/'));
        }
        if let Some(root) = msys_root() {
            return root.join(path.trim_start_matches('/'));
        }
    }
    PathBuf::from(path)
}

pub fn posix(path: &Path) -> String {
    to_posix(&path.to_string_lossy())
}

/// Git's root, from the bash the session names in `QS_BASH`.
fn msys_root() -> Option<PathBuf> {
    let bash = bash()?;
    let bin = bash.parent()?;
    let above = bin.parent()?;
    Some(if above.file_name().is_some_and(|name| name == "usr") {
        above.parent()?.to_path_buf()
    } else {
        above.to_path_buf()
    })
}

/// The `/usr` of the session's own Git, where what it lacks can be added.
pub fn git_usr() -> Option<PathBuf> {
    let usr = bash()?.parent()?.parent()?.to_owned();
    usr.ends_with("usr").then_some(usr)
}

pub fn bash() -> Option<PathBuf> {
    env::var_os("QS_BASH").map(PathBuf::from)
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

pub fn home() -> PathBuf {
    let home = var("HOME").or_else(|| var("USERPROFILE"));
    to_windows(&home.unwrap_or_default())
}

/// Set for Omarchy's script that starts an agent, in the terminal that is there for it. What
/// the script opens then runs in that one.
pub const HERE: &str = "WINMAKASE_HERE";

/// Whether a file is in the Git that comes with the session.
pub fn is_gits(file: &Path) -> bool {
    msys_root().is_some_and(|root| file.starts_with(root))
}

/// The folders that the shell reads from its environment and makes addresses of.
pub const FOLDERS: [&str; 7] = [
    "HOME",
    "OMARCHY_PATH",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_RUNTIME_DIR",
    "XDG_STATE_HOME",
];

/// One of them as the shell spells it. Bash hands `HOME` to every Windows program as
/// `T:\home`, and the others too where nobody has told it not to.
pub fn folder(name: &str) -> Option<String> {
    var(name).map(|path| to_posix(&path))
}

/// Where Omarchy lives, as the shell itself spells it.
pub fn omarchy_path() -> Option<String> {
    var("OMARCHY_PATH").map(|path| to_posix(&path))
}

pub fn omarchy_dir() -> Option<PathBuf> {
    omarchy_path().map(|path| to_windows(&path))
}

pub fn runtime_dir() -> Option<String> {
    var("XDG_RUNTIME_DIR").map(|path| to_posix(&path))
}

pub fn display() -> Option<String> {
    var("WAYLAND_DISPLAY").map(|name| to_posix(&name))
}

pub fn hyprland_instance() -> Option<String> {
    var("HYPRLAND_INSTANCE_SIGNATURE")
}

/// `~/.config/omarchy`. Omarchy's own commands ignore `XDG_CONFIG_HOME` here.
pub fn config_dir() -> PathBuf {
    home().join(".config/omarchy")
}

/// `~/.local/state/omarchy`. Omarchy's own commands ignore `XDG_STATE_HOME` here.
pub fn state_dir() -> PathBuf {
    home().join(".local/state/omarchy")
}

/// Where Hyprland's own files go, which does follow `XDG_STATE_HOME`.
pub fn state_home() -> PathBuf {
    var("XDG_STATE_HOME").map_or_else(|| home().join(".local/state"), |path| to_windows(&path))
}

/// Replace a file in one step, so a reader sees the old one or the new one.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let fail = |error: io::Error| format!("{}: {error}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(fail)?;
    }
    let staged = path.with_added_extension(format!("{}.tmp", std::process::id()));
    fs::write(&staged, bytes).map_err(fail)?;
    put(&staged, path, PATIENCE).map_err(|error| {
        let _ = fs::remove_file(&staged);
        fail(error)
    })
}

/// Do something to files that Windows refuses while anybody, a virus scanner or the shell
/// itself, has one of them open, which is over in a moment.
fn patiently<T>(patience: Duration, act: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let until = Instant::now() + patience;
    loop {
        match act() {
            // Access denied, and a sharing violation.
            Err(error)
                if matches!(error.raw_os_error(), Some(5 | 32)) && Instant::now() < until =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            other => return other,
        }
    }
}

/// Move a finished file or folder into place.
pub fn put(staged: &Path, path: &Path, patience: Duration) -> io::Result<()> {
    patiently(patience, || fs::rename(staged, path))
}

/// Read what somebody else writes. A file that is not there has nothing in it, and one that
/// cannot be read is an error, not empty.
pub fn read(path: &Path) -> io::Result<String> {
    match patiently(PATIENCE, || fs::read_to_string(path)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Delete a folder of ours with all that is in it.
pub fn delete(folder: &Path) -> io::Result<()> {
    patiently(Duration::from_secs(5), || fs::remove_dir_all(folder))
}

const PATIENCE: Duration = Duration::from_millis(500);

const LINK_MARK: &[u8] = b"!<symlink>\xff\xfe";

/// Point `path` at `target`, written the shell's way.
///
/// A real symbolic link needs a privilege most Windows accounts lack. This is
/// the form MSYS has always used instead: a small system file with the target
/// inside. `readlink`, which is how the shell reads it, follows it as usual.
pub fn link(path: &Path, target: &str) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_SYSTEM;

    let fail = |error: io::Error| format!("{}: {error}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(fail)?;
    }
    let mut bytes = LINK_MARK.to_vec();
    bytes.extend(target.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    let staged = path.with_added_extension(format!("{}.tmp", std::process::id()));
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .attributes(FILE_ATTRIBUTE_SYSTEM)
        .open(&staged)
        .and_then(|mut file| io::Write::write_all(&mut file, &bytes))
        .and_then(|()| put(&staged, path, PATIENCE))
        .map_err(|error| {
            let _ = fs::remove_file(&staged);
            fail(error)
        })
}

/// The file a link from [`link`], or a real one, points at.
pub fn read_link(path: &Path) -> Option<PathBuf> {
    if let Ok(target) = fs::read_link(path) {
        return Some(target);
    }
    let bytes = fs::read(path).ok()?;
    let units: Vec<u16> = bytes
        .strip_prefix(LINK_MARK)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    Some(to_windows(&String::from_utf16_lossy(&units)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_somebody_has_open_is_read_when_he_lets_go_of_it() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let file = std::env::temp_dir().join(format!("winmakase-read-{}", std::process::id()));
        assert_eq!(read(&file).unwrap(), "");
        fs::write(&file, "on").unwrap();
        let alone = || fs::OpenOptions::new().read(true).share_mode(0).open(&file);
        let held = alone().unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap_err().raw_os_error(),
            Some(32)
        );
        let reads = std::thread::spawn({
            let file = file.clone();
            move || read(&file)
        });
        std::thread::sleep(Duration::from_millis(50));
        drop(held);
        assert_eq!(reads.join().unwrap().unwrap(), "on");
        let held = alone().unwrap();
        assert_eq!(read(&file).unwrap_err().raw_os_error(), Some(32));
        drop(held);
        fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_path_reads_the_same_from_the_shell_and_from_bash() {
        assert_eq!(
            to_windows("/t/home/.config"),
            PathBuf::from("T:/home/.config")
        );
        assert_eq!(to_windows("/t"), PathBuf::from("T:/"));
        assert_eq!(to_windows(r"T:\home"), PathBuf::from(r"T:\home"));
        assert_eq!(to_posix(r"T:\run"), "/t/run");
        assert_eq!(to_posix("T:/run"), "/t/run");
        assert_eq!(to_posix("/t/run"), "/t/run");
        assert_eq!(to_posix("wayland-1"), "wayland-1");
    }
}
