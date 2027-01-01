//! What Winmakase's own config says about the desktop: `config.toml` in
//! `WINMAKASE_HOME`, or in `~/.winmakase`. Omarchy's config has no word for these, and
//! its Lua reads them as `winmakase.alt_tab` and `winmakase.agents`.

use crate::keys::{self, Chord, SUPER};
use std::path::PathBuf;
use toml::{Table, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Windows,
    Omarchy,
}

/// The two surface colours come from the same palette that supplies the theme.
/// An incomplete theme must never leave just one half of the pair in force.
pub(crate) fn caption(text: &str) -> Option<noren_core::Caption> {
    let palette = text.parse::<Table>().ok()?;
    let colour = |role: &str| {
        let hex = palette.get(role)?.as_str()?.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
        Some([r, g, b])
    };
    Some(noren_core::Caption {
        background: colour("background")?,
        text: colour("foreground")?,
    })
}

#[derive(Clone, Debug)]
pub struct Settings {
    /// Use the theme's full border rather than Windows' one-pixel line.
    pub frame: bool,
    pub caption: Option<noren_core::Caption>,
    /// Whose Alt+Tab it is, `windows` or `omarchy`, if it says. Otherwise it is Omarchy's.
    pub alt_tab: Option<String>,
    /// What the console opens with, `terminal` or `agent`, if it says. Otherwise the terminal.
    pub console: Option<String>,
    /// Which chords do what Windows has on them, and which what Omarchy has, where it says.
    pub chords: Vec<(Chord, Whose)>,
    /// The coding agents' programs. What one of them opens is an agent's.
    pub agents: Vec<String>,
    /// What they put in the environment of the programs they start. If one started us, what a
    /// key starts is still not the agent's.
    pub agent_marks: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            frame: true,
            caption: None,
            alt_tab: None,
            console: None,
            chords: Vec::new(),
            agents: vec!["claude".into(), "codex".into()],
            agent_marks: vec!["CLAUDECODE".into(), "CODEX_THREAD_ID".into()],
        }
    }
}

/// Where the config is, whether or not there is one.
pub fn path() -> Option<PathBuf> {
    let from = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let home = from("WINMAKASE_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(PathBuf::from(from("USERPROFILE")?).join(".winmakase")));
    Some(home?.join("config.toml"))
}

/// Reads the config's text. What is wrong in it leaves that setting as it was, and is
/// said.
pub fn parse(text: &str) -> (Settings, Vec<String>) {
    let mut settings = Settings::default();
    let mut errors = Vec::new();
    let table: Table = match text.parse() {
        Ok(table) => table,
        Err(error) => {
            let what: toml::de::Error = error;
            return (settings, vec![what.message().to_owned()]);
        }
    };
    let value = |section: &str, name: &str| table.get(section)?.get(name);
    match value("windows", "frame") {
        None => {}
        Some(Value::Boolean(on)) => settings.frame = *on,
        Some(_) => errors.push("[windows] frame is true or false".into()),
    }
    match value("keys", "alt_tab").map(Value::as_str) {
        None => {}
        Some(Some(whose @ ("windows" | "omarchy"))) => settings.alt_tab = Some(whose.into()),
        Some(_) => errors.push("[keys] alt_tab is \"windows\" or \"omarchy\"".into()),
    }
    match value("keys", "console").map(Value::as_str) {
        None => {}
        Some(Some(what @ ("terminal" | "agent"))) => settings.console = Some(what.into()),
        Some(_) => errors.push("[keys] console is \"terminal\" or \"agent\"".into()),
    }
    if let Some(chords) = value("keys", "chords") {
        let none = Table::new();
        if !chords.is_table() {
            errors.push("[keys.chords] is a list of chords".into());
        }
        for (name, whose) in chords.as_table().unwrap_or(&none) {
            let chord = keys::parse(name);
            let whose = match whose.as_str() {
                Some("windows") => Some(Whose::Windows),
                Some("omarchy") => Some(Whose::Omarchy),
                _ => None,
            };
            match whose.filter(|_| chord.key.is_some() && chord.mods & SUPER != 0) {
                Some(whose) => settings.chords.push((chord, whose)),
                None => errors.push(format!(
                    "[keys.chords] {name}: this takes a chord with Super, and \"windows\" or \"omarchy\""
                )),
            }
        }
    }
    let mut names = |name: &str, bad: &[char], into: &mut Vec<String>| {
        let Some(names) = value("agents", name) else {
            return;
        };
        let names = names
            .as_array()
            .map(|names| names.iter().map(Value::as_str));
        let good = |name: &&str| !name.is_empty() && !name.contains(bad);
        let names = names.and_then(|names| names.collect::<Option<Vec<_>>>());
        match names.filter(|names| names.iter().all(good)) {
            Some(names) => *into = names.into_iter().map(str::to_owned).collect(),
            None => errors.push(format!("[agents] {name} is a list of names")),
        }
    };
    names("programs", &['/', '\\', '\0'], &mut settings.agents);
    names("env", &['=', '\0'], &mut settings.agent_marks);
    for name in &mut settings.agents {
        let stem = name.len().saturating_sub(4);
        if name
            .get(stem..)
            .is_some_and(|end| end.eq_ignore_ascii_case(".exe"))
        {
            name.truncate(stem);
        }
    }
    (settings, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_that_makes_no_sense_changes_nothing_and_is_said() {
        assert!(parse("").0.frame);
        assert!(!parse("[windows]\nframe = false").0.frame);
        let (settings, errors) = parse("[windows]\nframe = 2");
        assert!(settings.frame && errors.len() == 1);
        let (settings, errors) = parse("[keys]\nalt_tab = \"omarchy\"\n[bar]\nbackend = 1");
        assert_eq!(
            (settings.alt_tab.as_deref(), errors.len()),
            (Some("omarchy"), 0)
        );
        let agents = "[agents]\nenv = [\"X\"]\nprograms = [\"Y.exe\", \"z\"]";
        let (settings, errors) = parse(&format!("[keys]\nalt_tab = \"mac\"\n{agents}"));
        assert_eq!((settings.alt_tab, errors.len()), (None, 1));
        assert_eq!(settings.agent_marks, ["X"]);
        assert_eq!(settings.agents, ["Y", "z"]);
        let (settings, errors) = parse("[agents]\nprograms = [\"C:/y.exe\"]");
        assert_eq!((settings.agents.len(), errors.len()), (2, 1));
        let chords = "[keys.chords]\n\"Super+D\" = \"omarchy\"\nD = \"windows\"\n\"Super+E\" = 1";
        let (settings, errors) = parse(chords);
        assert_eq!((settings.chords.len(), errors.len()), (1, 2));
        let (settings, errors) = parse("[keys]\nconsole = \"pwsh\"");
        assert_eq!((settings.console, errors.len()), (None, 1));
        assert_eq!(parse("alt_tab = ").1.len(), 1);
    }
}
