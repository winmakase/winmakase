//! The commands the config, a bind or a script gives, as text. What runs them is the
//! [`Machine`](crate::machine::Machine).

use crate::paths;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The environment children get: ours, with what the config set on top.
#[derive(Debug, Default)]
pub struct Environment {
    set: HashMap<String, String>,
}

impl Environment {
    /// What the config reads. PATH looks the way it does to bash.
    pub fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.set.get(name) {
            return Some(value.clone());
        }
        let value = std::env::var(name).ok()?;
        Some(if name == "PATH" {
            paths::list_to_posix(&value)
        } else {
            value
        })
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.set.insert(name.to_owned(), value.to_owned());
    }

    /// All it has set.
    pub fn all(&self) -> &HashMap<String, String> {
        &self.set
    }
}

/// The program's name for the logs, and nothing it was given. The first word of a shell
/// command can be a setting with its value.
pub fn program_name(line: &str) -> &str {
    let first = line.split_whitespace().next().unwrap_or("");
    let first = match first.split_once(':') {
        Some((drive, path)) if drive.len() == 1 && path.starts_with('/') => path,
        _ => first,
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || "/_.-".contains(c);
    if first.is_empty() || !first.chars().all(plain) {
        return "bash";
    }
    first.rsplit('/').next().unwrap_or("bash")
}

/// What two commands of Omarchy's config print, without a shell. The config waits for them at
/// every load, they start nothing but bash, and that was most of the time a load took. Anything
/// that is written otherwise is for the shell.
pub fn known(line: &str) -> Option<(Vec<u8>, i32)> {
    static DETECTS: OnceLock<regex::Regex> = OnceLock::new();
    static LISTS: OnceLock<regex::Regex> = OnceLock::new();
    // These look into Linux' /sys and /proc, and find nothing on any Windows.
    let detects = DETECTS.get_or_init(|| {
        let name = r"omarchy-hw-(nvidia[a-z-]*|aarch64-apple)";
        let text = format!(r"^\( '[^']*/bin/{name}' \) >/dev/null 2>&1 && echo OK$");
        regex::Regex::new(&text).expect("fixed")
    });
    if detects.is_match(line) {
        return Some((Vec::new(), 1));
    }
    let lists = LISTS.get_or_init(|| {
        let rest = r#"/*.lua; do [ -f "$f" ] && [ ! -L "$f" ] && printf '%s\n' "${f##*/}"; done 2>/dev/null"#;
        let text = format!("^for f in '([^']*)'{}$", regex::escape(rest));
        regex::Regex::new(&text).expect("fixed")
    });
    let folder = paths::to_windows(lists.captures(line)?.get(1)?.as_str());
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let files = files.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    let names = files.filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<String> = names
        .filter(|name| name.ends_with(".lua") && !name.starts_with('.'))
        .map(|name| name + "\n")
        .collect();
    names.sort();
    Some((names.concat().into_bytes(), 0))
}
