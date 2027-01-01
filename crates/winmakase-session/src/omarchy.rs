//! The switches that belong to our Omarchy commands. This only passes on what somebody chose.

use crate::place::Place;
use crate::settings::Settings;

/// Runs one of them, also while no session does. What it says, or why it could not.
pub fn ask(place: &Place, name: &str, words: &[&str]) -> Result<String, String> {
    let settings = Settings::read(&place.data).unwrap_or_default();
    let all: Vec<&str> = [name].iter().chain(words).copied().collect();
    let ran = place.run(&settings, r"cmds\winmakase-omarchy.exe", &all, 15);
    if words.is_empty() {
        ran.into_answer(name)
    } else if ran.well() {
        Ok(ran.said)
    } else {
        Err(format!("{name}: {}", ran.why()))
    }
}

pub fn is_on(place: &Place, name: &str) -> Result<bool, String> {
    match ask(place, name, &[])?.as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        other => Err(format!("{name} is neither on nor off: {other}")),
    }
}

/// At once, also in a session that is running.
pub fn turn(place: &Place, name: &str, on: bool) -> Result<(), String> {
    ask(place, name, &[if on { "on" } else { "off" }]).map(drop)
}
