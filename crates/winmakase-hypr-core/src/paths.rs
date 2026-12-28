//! Omarchy's paths look POSIX (`/t/home`), as bash on Windows writes them. The
//! Windows side needs `T:/home`.

pub use winmakase_paths::to_posix;

/// `/t/home` is `T:/home`. Anything else is left alone.
pub fn to_windows(path: &str) -> String {
    winmakase_paths::to_windows(path).unwrap_or_else(|| path.to_owned())
}

/// A Windows PATH as the config reads it: `:` between entries.
pub fn list_to_posix(list: &str) -> String {
    let entries: Vec<String> = list
        .split(';')
        .filter(|entry| !entry.is_empty())
        .map(|entry| to_posix(entry.trim_end_matches(['\\', '/'])))
        .collect();
    entries.join(":")
}

pub fn list_to_windows(list: &str) -> String {
    let entries: Vec<String> = list
        .split(':')
        .filter(|entry| !entry.is_empty())
        .map(|entry| to_windows(entry).replace('/', "\\"))
        .collect();
    entries.join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_cross_over_and_back() {
        assert_eq!(to_windows("/t/home/.config"), "T:/home/.config");
        assert_eq!(to_windows("/t"), "T:/");
        assert_eq!(to_windows("/etc/omarchy/region"), "/etc/omarchy/region");
        assert_eq!(to_windows(r"C:\x"), r"C:\x");
        assert_eq!(to_posix(r"C:\Program Files\Git"), "/c/Program Files/Git");
    }

    #[test]
    fn a_path_list_survives_the_config_editing_it() {
        let posix = list_to_posix(r"C:\t\winbin;T:\omarchy\bin;C:\Windows\");
        assert_eq!(posix, "/c/t/winbin:/t/omarchy/bin:/c/Windows");
        assert_eq!(
            list_to_windows(&posix),
            r"C:\t\winbin;T:\omarchy\bin;C:\Windows"
        );
    }
}
