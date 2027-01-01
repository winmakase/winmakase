//! The two ways a path is written in the session.
//!
//! Omarchy builds `file://` addresses out of its paths, so they look like Linux ones.
//! Three readers have to take one for the same file, and each has its own habit:
//!
//! - **Qt** reads `/Users/x` as `\Users\x` on the drive the shell runs from.
//! - **Bash** reads it below its own folder, unless its `fstab` mounts `C:/Users` there.
//! - **Our programs** read it as this crate says.
//!
//! So a session path is the Windows path without its drive, below the one folder
//! that bash mounts. `WINMAKASE_MOUNT` names that folder. Without it only the older
//! form is known, `/c/x` for `C:/x`, which Qt reads wrongly.

/// MSYS stores a link as a small file with a UTF-16 target.
pub const LINK_MARK: &[u8] = b"!<symlink>\xff\xfe";

pub fn msys_target(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes
        .strip_prefix(LINK_MARK)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// The folder the session's bash mounts under its own name, without the drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    /// `C:`
    pub drive: String,
    /// `/Users`
    pub name: String,
}

impl Mount {
    /// From `C:/Users`.
    pub fn parse(folder: &str) -> Option<Self> {
        let folder = folder.replace('\\', "/");
        let (drive, name) = folder.trim_end_matches('/').split_at_checked(2)?;
        let whole = drive.as_bytes()[0].is_ascii_alphabetic()
            && drive.ends_with(':')
            && name.len() > 1
            && name.starts_with('/')
            && !name[1..].contains('/');
        whole.then(|| Self {
            drive: drive.to_owned(),
            name: name.to_owned(),
        })
    }

    fn of_session() -> Option<Self> {
        Self::parse(&std::env::var("WINMAKASE_MOUNT").ok()?)
    }

    /// `/Users/x` is `C:/Users/x`.
    pub fn to_windows(&self, path: &str) -> Option<String> {
        let rest = below(path, &self.name)?;
        Some(format!("{}{}{rest}", self.drive, self.name))
    }

    /// `C:\Users\x` is `/Users/x`.
    pub fn to_posix(&self, path: &str) -> Option<String> {
        let path = path.replace('\\', "/");
        let rest = below(&path, &format!("{}{}", self.drive, self.name))?;
        Some(format!("{}{rest}", self.name))
    }
}

/// What follows `folder` in `path`, if it is that folder or something in it.
/// Windows doesn't tell capitals apart, and a home is written both ways.
fn below<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let (head, rest) = path.split_at_checked(folder.len())?;
    (head.to_lowercase() == folder.to_lowercase() && (rest.is_empty() || rest.starts_with('/')))
        .then_some(rest)
}

/// A session path as Windows opens it, or nothing if it isn't one.
pub fn to_windows(path: &str) -> Option<String> {
    let mounted = Mount::of_session().and_then(|mount| mount.to_windows(path));
    mounted.or_else(|| {
        let bytes = path.as_bytes();
        let drive = *bytes.get(1).filter(|_| bytes[0] == b'/')?;
        if !drive.is_ascii_alphabetic() || !matches!(bytes.get(2), None | Some(b'/')) {
            return None;
        }
        let rest = path.get(3..).unwrap_or("");
        Some(format!("{}:/{rest}", drive.to_ascii_uppercase() as char))
    })
}

/// The same path as the session writes it. One without a drive only gets its
/// slashes turned.
pub fn to_posix(path: &str) -> String {
    if let Some(mounted) = Mount::of_session().and_then(|mount| mount.to_posix(path)) {
        return mounted;
    }
    let path = path.replace('\\', "/");
    let bytes = path.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return path;
    }
    let drive = bytes[0].to_ascii_lowercase() as char;
    match path[2..].trim_start_matches('/') {
        "" => format!("/{drive}"),
        rest => format!("/{drive}/{rest}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mounted_folder_is_the_windows_path_without_its_drive() {
        let users = Mount::parse(r"C:\Users").unwrap();
        let (windows, session) = ("C:/Users/José Ünal/x", "/Users/José Ünal/x");
        assert_eq!(users.to_windows(session).as_deref(), Some(windows));
        assert_eq!(users.to_posix(windows).as_deref(), Some(session));
        assert_eq!(
            users.to_posix(r"c:\users\Pat").as_deref(),
            Some("/Users/Pat")
        );
        // A neighbour whose name begins the same is another folder.
        assert_eq!(users.to_windows("/Users2/x"), None);
        assert_eq!(users.to_posix("D:/Users/x"), None);
    }

    #[test]
    fn only_a_folder_at_the_top_of_a_drive_can_be_mounted() {
        assert!(Mount::parse("D:/My Profiles/").is_some());
        for wrong in ["C:/", "C:", "", "/Users", "C:/Users/Pat", r"\\server\share"] {
            assert_eq!(Mount::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn without_a_mount_a_drive_is_a_letter() {
        assert_eq!(
            to_windows("/t/home/.config").as_deref(),
            Some("T:/home/.config")
        );
        assert_eq!(to_windows("/t").as_deref(), Some("T:/"));
        for other in ["/etc/omarchy/region", "C:/x", "x", ""] {
            assert_eq!(to_windows(other), None, "{other}");
        }
        assert_eq!(to_posix(r"C:\Program Files\Git"), "/c/Program Files/Git");
        assert_eq!(to_posix("T:/"), "/t");
        assert_eq!(to_posix("wayland-1"), "wayland-1");
    }
}
