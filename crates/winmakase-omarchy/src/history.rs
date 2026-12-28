//! The switch for the clipboard history, for the menu, `winmakase clipboard` and setup.
//!
//! What turns it off is Omarchy's own list of plugins that are off, in `shell.json`.
//! What was chosen is kept beside it: when that file is renewed or can't be read, the
//! shell goes by Omarchy's own, which has the history on, and copies must not end up
//! on the disk because of that.

use std::fs;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{Outcome, desk, notify, out, session};

/// What holds until somebody uses the switch.
const KEPT_BY_DEFAULT: bool = true;

const PLUGIN: &str = "omarchy.clipboard";

fn choice() -> PathBuf {
    session::state_home().join("winmakase/clipboard-history")
}

fn is_wanted() -> bool {
    match fs::read_to_string(choice()) {
        Ok(choice) => choice.trim() == "on",
        // One that can't be read may well say "off".
        Err(error) => error.kind() == io::ErrorKind::NotFound && KEPT_BY_DEFAULT,
    }
}

pub fn is_kept() -> bool {
    is_wanted() && !desk::is_off(PLUGIN)
}

/// Before the shell starts, for a `shell.json` that no longer says what was chosen.
pub fn settle() -> Result<(), String> {
    if is_wanted() {
        return Ok(());
    }
    desk::use_plugin(PLUGIN, false)
}

fn say(headline: &str, body: &str, more: &[&str]) {
    let words = ["-g", "󰅇", headline, body];
    let words = words.iter().chain(more).map(|word| (*word).to_owned());
    let _ = notify::send(&words.collect::<Vec<_>>());
}

pub fn log(what: &str) {
    let file = session::state_home().join("winmakase/logs/omarchy.log");
    let log = fs::create_dir_all(file.parent().unwrap_or(&file))
        .and_then(|()| fs::OpenOptions::new().create(true).append(true).open(&file));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    if let Ok(mut log) = log {
        let _ = log.write_all(format!("{} {what}\n", now.as_millis()).as_bytes());
    }
}

fn delete() -> io::Result<()> {
    let dir = session::state_dir();
    let gone = |done: io::Result<()>| match done {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    };
    gone(fs::remove_file(dir.join("clipboard-history.json")))?;
    // The second has the texts that somebody opened in an editor.
    for folder in ["clipboard-images", "clipboard-open"] {
        gone(fs::remove_dir_all(dir.join(folder)))?;
    }
    // What a copy went through on its way, when something stopped it there.
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("clipboard.")
        {
            gone(fs::remove_file(entry.path()))?;
        }
    }
    Ok(())
}

/// The shell has the history in its memory and lets go of it a moment after it has
/// read its settings. Until then it may write the file again.
fn delete_for_good() -> io::Result<()> {
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        let done = delete();
        if Instant::now() >= until {
            return done;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn turn(on: bool) -> Result<(), String> {
    // First of all, because the watchers go by this for the next copy.
    session::write_whole(&choice(), if on { b"on\n" } else { b"off\n" })?;
    let told = desk::use_plugin(PLUGIN, on);
    if !on {
        delete_for_good().map_err(|error| format!("Not everything is deleted: {error}"))?;
    }
    told
}

/// `winmakase-omarchy clipboard-history [on|off|delete]`. Off deletes what is there.
/// So does "delete", which leaves the switch alone and is for when no shell runs.
pub fn command(args: &[String]) -> Outcome {
    let on = match args.first().map(String::as_str) {
        None => {
            out::say(if is_kept() { "on" } else { "off" });
            return Ok(0);
        }
        Some("delete") => {
            delete().map_err(|error| format!("Not everything is deleted: {error}"))?;
            return Ok(0);
        }
        Some("on") => true,
        Some("off") => false,
        Some(_) => return Err("Usage: winmakase-omarchy clipboard-history [on|off|delete]".into()),
    };
    if let Err(error) = turn(on) {
        say("Clipboard history", &error, &["-u", "critical"]);
        return Err(error);
    }
    if on {
        say(
            "Clipboard history is on",
            "Your last 500 copies are kept on this PC, passwords too if no program marks them.",
            &[],
        );
    } else {
        say(
            "Clipboard history is off",
            "What it had kept is deleted.",
            &[],
        );
    }
    Ok(0)
}
