//! `session.toml`: the few things about a session that are a matter of taste.
//!
//! `config.toml` beside it says which app does which job. Its reader refuses a table
//! it doesn't know, so these can't be in there.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::place::claim;

/// What becomes of something of Windows' own while a session runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theirs {
    Leave,
    Hide,
}

/// What somebody gets who never said. Omarchy has the whole screen, with its dock at the edge. Beside
/// a taskbar that stays the dock is above it.
const TASKBAR: Theirs = Theirs::Hide;

/// Each notification comes once, as Omarchy's card.
const BANNERS: Theirs = Theirs::Hide;

impl Theirs {
    pub fn word(self) -> &'static str {
        match self {
            Self::Leave => "leave",
            Self::Hide => "hide",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub taskbar: Theirs,
    /// Windows' own notification banners, which come beside Omarchy's cards.
    pub banners: Theirs,
    /// Whether the session's theme also colours applications.
    pub theme_apps: bool,
    /// Whether every piece writes down how long it takes. See PRIVACY.md.
    pub profile: bool,
    /// The shell's own log with everything in it: window titles, notifications, typed
    /// replies. For whoever works on this, by hand and never by any command of ours, and it
    /// isn't in the first file.
    pub full_logs: bool,
    /// What this version can't use, as it is written. The file may be a newer
    /// version's, and somebody who went back still has to get a desktop.
    pub unknown: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            taskbar: TASKBAR,
            banners: BANNERS,
            theme_apps: true,
            profile: false,
            full_logs: false,
            unknown: Vec::new(),
        }
    }
}

/// The file as it is written first.
fn first() -> String {
    let defaults = Settings::default();
    format!(
        "\
# How Winmakase starts. A change counts from the next start.
# These examples show the defaults. Remove the # before a setting to choose it yourself.

# The Windows taskbar while Winmakase runs: \"hide\" it, or \"leave\" it, with Omarchy's dock
# above it. Ctrl+Esc opens Start either way.
# taskbar = \"{}\"

# Windows' own notification banners, which would come beside Omarchy's cards: \"hide\" them, which has
# Windows' Do Not Disturb on while Winmakase runs, or \"leave\" them.
# banners = \"{}\"

# Follow the desk theme in apps. Set to false to leave app colours alone.
# theme_apps = {}

# Set this to true to log timings, key bindings and program names. See PRIVACY.md.
# profile = {}
",
        defaults.taskbar.word(),
        defaults.banners.word(),
        defaults.theme_apps,
        defaults.profile
    )
}

/// The same text with one setting changed. Everything else stays as it is written.
fn with(text: &str, name: &str, value: &str) -> String {
    let line = format!("{name} = \"{value}\"");
    let is_it = |old: &str| {
        old.split_once('=')
            .is_some_and(|(left, _)| left.trim() == name)
    };
    if !text.lines().any(is_it) {
        // In front, where no table has begun yet.
        return format!("{line}\n{text}");
    }
    let lines: Vec<&str> = text
        .lines()
        .map(|old| if is_it(old) { &*line } else { old })
        .collect();
    lines.join("\n") + "\n"
}

fn take<T: DeserializeOwned>(slot: &mut T, value: toml::Value) -> bool {
    value.try_into().map(|value| *slot = value).is_ok()
}

fn parse(text: &str) -> Result<Settings, toml::de::Error> {
    let mut settings = Settings::default();
    for (name, value) in toml::from_str::<toml::Table>(text)? {
        let written = format!("{name} = {value}");
        let known = match &*name {
            // Every home until 2026-12-24 has this one. Noren is the only tiler since then, so
            // whoever had chosen the other one is told.
            "tiler" => value.as_str() == Some("noren"),
            "taskbar" => take(&mut settings.taskbar, value),
            // The main key was a choice once: the Windows key, Caps Lock or both. It is the Windows
            // key now, and whoever had Caps Lock is told.
            "super" => value.as_str() == Some("win"),
            "banners" => take(&mut settings.banners, value),
            "theme_apps" => take(&mut settings.theme_apps, value),
            "profile" => take(&mut settings.profile, value),
            "full_logs" => take(&mut settings.full_logs, value),
            _ => false,
        };
        if !known {
            settings.unknown.push(written);
        }
    }
    Ok(settings)
}

impl Settings {
    pub fn timing_note(&self) -> Option<&'static str> {
        (!self.profile).then_some(
            "Timing log is off. Set profile = true in session.toml and restart Winmakase to record timings.",
        )
    }

    fn file(data: &Path) -> PathBuf {
        data.join("session.toml")
    }

    /// With every setting and what it does, unless there is one already.
    pub fn write_first(data: &Path) -> Result<(), String> {
        let file = Self::file(data);
        if file.exists() {
            return Ok(());
        }
        // Setup asks for the mark. Here a folder without one is only used.
        let _ = claim(data);
        fs::create_dir_all(data)
            .and_then(|()| fs::write(&file, first()))
            .map_err(|error| format!("{}: {error}", file.display()))
    }

    pub fn change(data: &Path, name: &str, value: &str) -> Result<Self, String> {
        Self::write_first(data)?;
        let file = Self::file(data);
        let failed = |error: std::io::Error| format!("{}: {error}", file.display());
        let text = with(&fs::read_to_string(&file).map_err(failed)?, name, value);
        // Refused before it is written.
        let changed = parse(&text).map_err(|error| error.message().to_owned())?;
        let refused = format!("{name} = \"{value}\"");
        if changed.unknown.contains(&refused) {
            return Err(format!(
                "{name} can't be {value}. winmakase help says what it can be"
            ));
        }
        fs::write(&file, text).map_err(failed)?;
        Ok(changed)
    }

    pub fn read(data: &Path) -> Result<Self, String> {
        let file = Self::file(data);
        match fs::read_to_string(&file) {
            Ok(text) => {
                parse(&text).map_err(|error| format!("{} can't be read: {error}", file.display()))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("{}: {error}", file.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_versions_settings_still_give_a_desktop() {
        let settings = parse("taskbar = \"later\"\nprofile = false\n[edges]\nleft = 4").unwrap();
        assert_eq!(settings.taskbar, TASKBAR);
        assert!(!settings.profile);
        assert_eq!(settings.unknown.len(), 2);
    }

    #[test]
    fn a_new_home_leaves_every_choice_to_the_defaults() {
        let file = first();
        assert!(toml::from_str::<toml::Table>(&file).unwrap().is_empty());
        for example in [
            "# taskbar = \"hide\"",
            "# banners = \"hide\"",
            "# theme_apps = true",
            "# profile = false",
        ] {
            assert!(file.lines().any(|line| line == example), "{example}");
        }
        assert_eq!(parse(&file), Ok(Settings::default()));
    }

    #[test]
    fn opting_out_of_app_colours_survives_other_session_choices() {
        let old = "banners = \"leave\"\n";
        let off = parse(&format!("{old}theme_apps = false")).unwrap();
        assert!(off.unknown.is_empty());
        assert_eq!(off.banners, Theirs::Leave);
        assert!(parse(old).unwrap().theme_apps);
        assert!(!off.theme_apps);
    }

    #[test]
    fn timing_requires_an_explicit_choice_even_in_an_older_home() {
        let old = "taskbar = \"leave\"\nbanners = \"hide\"\n# profile = false\n";
        assert!(!parse("").unwrap().profile);
        assert!(!parse(old).unwrap().profile);
        let chosen = parse(&format!("{old}profile = true")).unwrap();
        assert!(chosen.profile);
        assert_eq!(chosen.taskbar, Theirs::Leave);
        assert_eq!(chosen.banners, Theirs::Hide);
    }

    #[test]
    fn one_setting_changes_and_the_rest_stays_as_it_is_written() {
        let text = with(&first(), "taskbar", "leave");
        assert_eq!(text, format!("taskbar = \"leave\"\n{}", first()));
        assert_eq!(
            with(&text, "taskbar", "hide"),
            format!("taskbar = \"hide\"\n{}", first())
        );
        let text = with("# mine\nprofile = true", "taskbar", "leave");
        assert_eq!(text, "taskbar = \"leave\"\n# mine\nprofile = true");
    }

    #[test]
    fn a_home_from_when_there_were_two_tilers_is_told_only_if_it_had_the_other_one() {
        let before = parse("tiler = \"noren\"\ntaskbar = \"leave\"").unwrap();
        assert_eq!((before.taskbar, before.unknown.len()), (Theirs::Leave, 0));
        let before = parse("tiler = \"glazewm\"").unwrap();
        assert_eq!(before.unknown, ["tiler = \"glazewm\""]);
    }

    #[test]
    fn a_home_from_when_super_was_a_choice_is_told_only_if_it_had_caps_lock() {
        assert_eq!(parse("super = \"win\""), Ok(Settings::default()));
        let before = parse("super = \"caps,win\"").unwrap();
        assert_eq!(before.unknown, ["super = \"caps,win\""]);
    }
}
