//! Whether Windows' programs are light or dark, given back when the user signs out.
//!
//! The commands set it with the theme and write down what the user had, and at every other end
//! of a session `winmakase-omarchy give-back` puts that back. While Windows itself ends, it may
//! refuse to start a program, so then the keeper does the same without one.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::Deserialize;

use crate::place::Place;
use crate::registry;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const NAME: &str = "AppsUseLightTheme";

/// What the commands write down, in their `apps_look.rs`.
#[derive(Deserialize)]
struct Taken {
    /// What the user had, if anything.
    found: Option<u32>,
    /// What we have put in its place.
    ours: u32,
}

/// Is there from the start of a session until the setting is the user's again.
pub fn file(place: &Place) -> PathBuf {
    place.home().join(r".local\state\winmakase\apps-look.json")
}

/// If the user has changed it since, that stays.
pub fn give_back(file: &Path) -> Result<(), String> {
    let fail = |error: String| format!("{}: {error}", file.display());
    let text = match fs::read(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(fail(error.to_string())),
    };
    let taken: Taken = serde_json::from_slice(&text).map_err(|error| fail(error.to_string()))?;
    if registry::number(KEY, NAME) == Some(taken.ours) {
        match taken.found {
            Some(found) => registry::set_number(KEY, NAME, found)?,
            None => registry::remove(KEY, NAME),
        }
    }
    fs::remove_file(file).map_err(|error| fail(error.to_string()))
}
