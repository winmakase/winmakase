//! Which program does each of Omarchy's jobs on this machine.
//!
//! The choices are the user's: `[apps.<name>]` in Winmakase's config says how an
//! app starts and `[omarchy.roles]` says which job it has. A job nobody chose an
//! app for goes to whatever Windows itself would use.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{defaults, launch};

/// The two sections these commands read. A mistake in the rest of the file, or a word
/// that is new to this one, must not stop a terminal from opening.
#[derive(Debug, Default, Deserialize)]
struct Sections {
    #[serde(default)]
    apps: BTreeMap<String, Definition>,
    #[serde(default)]
    omarchy: Omarchy,
}

/// `[apps.<name>]`
#[derive(Debug, Deserialize)]
struct Definition {
    launch: String,
    #[serde(default)]
    launch_args: Vec<String>,
    /// For a new window, where that takes others.
    new_window_args: Option<Vec<String>>,
    process: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Omarchy {
    /// Omarchy's name for a job, and the `[apps.<name>]` that does it here.
    #[serde(default)]
    roles: BTreeMap<String, String>,
}

/// Where the choices are.
pub fn config() -> Option<PathBuf> {
    let home = std::env::var_os("WINMAKASE_HOME")?;
    Some(Path::new(&home).join("config.toml"))
}

#[derive(Debug, Default)]
pub struct Apps {
    definitions: BTreeMap<String, Definition>,
    roles: BTreeMap<String, String>,
    /// What was chosen in the menu, which comes before a role.
    terminal: Option<App>,
    editor: Option<App>,
}

/// One program and the arguments that open a new window of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub program: String,
    pub args: Vec<String>,
    /// The process its windows belong to, for finding one already open.
    pub process: Option<String>,
}

impl App {
    fn windows(program: &str) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            process: None,
        }
    }

    /// The program's bare name: `chrome` for `C:/…/chrome.exe`.
    pub fn stem(&self) -> String {
        Path::new(&self.program)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    }

    pub fn is_chromium(&self) -> bool {
        const FAMILY: [&str; 7] = [
            "chrome", "chromium", "msedge", "brave", "vivaldi", "opera", "helium",
        ];
        FAMILY.contains(&self.stem().as_str())
    }

    pub fn private_flag(&self) -> &'static str {
        match self.stem().as_str() {
            "msedge" => "--inprivate",
            "firefox" | "zen" | "librewolf" | "waterfox" => "-private-window",
            _ => "--incognito",
        }
    }
}

impl Apps {
    /// Read the config. A broken file is reported and treated as empty, so the
    /// keys keep opening Windows' own choices while it is being fixed.
    pub fn load() -> Self {
        Self {
            terminal: defaults::picked_terminal(),
            editor: defaults::picked_editor(),
            ..Self::from_config()
        }
    }

    fn from_config() -> Self {
        let Some(path) = config() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        Self::parse(&text).unwrap_or_else(|error| {
            eprintln!("{}: {error}", path.display());
            Self::default()
        })
    }

    fn parse(text: &str) -> Result<Self, String> {
        let Sections { apps, omarchy } = toml::from_str(text).map_err(|error| error.to_string())?;
        for (role, app) in &omarchy.roles {
            if !apps.contains_key(app) {
                return Err(format!(
                    "omarchy.roles.{role} names \"{app}\", which has no [apps.{app}] section"
                ));
            }
        }
        Ok(Self {
            definitions: apps,
            roles: omarchy.roles,
            ..Self::default()
        })
    }

    /// The app the user gave this job, or an app they named after it.
    pub fn chosen(&self, role: &str) -> Option<App> {
        let name = self.roles.get(role).map_or(role, String::as_str);
        let app = self.definitions.get(name)?;
        Some(App {
            program: app.launch.clone(),
            args: app
                .new_window_args
                .as_ref()
                .unwrap_or(&app.launch_args)
                .clone(),
            process: app.process.clone(),
        })
    }

    pub fn terminal(&self) -> App {
        let chosen = self.terminal.clone().or_else(|| self.chosen("terminal"));
        chosen.unwrap_or_else(|| self.console())
    }

    /// The terminal that runs commands, if somebody chose one. Not always the one a
    /// person works in: some take no command to run.
    pub fn for_commands(&self) -> Option<App> {
        self.chosen("console").or_else(|| self.terminal.clone())
    }

    fn console(&self) -> App {
        self.chosen("console").unwrap_or_else(|| {
            let found = ["wt.exe", "pwsh.exe"]
                .into_iter()
                .find(|program| launch::find_program(program).is_some());
            App::windows(found.unwrap_or("powershell.exe"))
        })
    }

    pub fn browser(&self) -> Option<App> {
        self.chosen("browser")
            .or_else(|| launch::default_browser().map(|path| App::windows(&path)))
    }

    pub fn webapp_browser(&self) -> Option<App> {
        self.chosen("webapp").or_else(|| self.browser())
    }

    pub fn editor(&self) -> App {
        let chosen = self.editor.clone().or_else(|| self.chosen("editor"));
        chosen.unwrap_or_else(|| App::windows("notepad.exe"))
    }

    pub fn files(&self) -> App {
        self.chosen("files")
            .unwrap_or_else(|| App::windows("explorer.exe"))
    }

    /// The Windows program for one of Omarchy's own apps, by its command.
    pub fn stand_in(&self, command: &str) -> Option<App> {
        let (role, program) = match command {
            "folio" | "nautilus" => ("files", "explorer.exe"),
            "omacalc" => ("calculator", "calc.exe"),
            "omawrite" | "plain" => ("writer", "notepad.exe"),
            "btop" => ("activity", "taskmgr.exe"),
            _ => return self.chosen(command),
        };
        Some(
            self.chosen(command)
                .or_else(|| self.chosen(role))
                .unwrap_or_else(|| App::windows(program)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: &str = r#"
        [keyboard]
        input_mode = "a value this file does not know"

        [apps.muxel]
        launch = "D:/apps/muxel.exe"
        process = "muxel"

        [apps.work]
        launch = "chrome.exe"
        launch_args = ["--profile-directory=Default"]
        process = "chrome"
        app_id = "Chrome"

        [apps.home]
        launch = "chrome.exe"
        launch_args = ["--profile-directory=Profile 1"]
        process = "chrome"
        app_id = "Chrome.Profile1"

        [omarchy.roles]
        terminal = "muxel"
        browser = "work"
        webapp = "home"
    "#;

    #[test]
    fn jobs_go_to_the_apps_the_user_named() {
        let apps = Apps::parse(DESK).unwrap();
        assert_eq!(apps.terminal().program, "D:/apps/muxel.exe");
        assert_eq!(
            apps.browser().unwrap().args,
            ["--profile-directory=Default"]
        );
        assert_eq!(
            apps.webapp_browser().unwrap().args,
            ["--profile-directory=Profile 1"]
        );
        // Nobody chose one, so Windows' own.
        assert_eq!(apps.files().program, "explorer.exe");
        assert_eq!(apps.stand_in("omacalc").unwrap().program, "calc.exe");
        assert_eq!(apps.stand_in("spotify"), None);
    }

    #[test]
    fn a_job_given_to_an_app_that_is_not_there_is_an_error() {
        let error = Apps::parse("[omarchy.roles]\nbrowser = \"chrom\"\n").unwrap_err();
        assert!(error.contains("no [apps.chrom] section"), "{error}");
    }
}
