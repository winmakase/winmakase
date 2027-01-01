//! One file to send with a bug report.
//!
//! Nothing in it says what somebody had open, typed or ran (contract C9). Nothing is
//! sent: the file is written, and its place is said.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use crate::banners;
use crate::check;
use crate::desk;
use crate::place::{Place, claim};
use crate::process;
use crate::record::Record;
use crate::say;
use crate::session::Session;
use crate::settings::Settings;
use crate::taskbar;

/// Where a user's name shows up, in each way a path is written.
fn without_names(text: &str, place: &Place) -> String {
    let Ok(profile) = std::env::var("USERPROFILE") else {
        return text.to_owned();
    };
    let slashed = profile.replace('\\', "/");
    let ways = [
        profile.replace('\\', r"\\"),
        profile.clone(),
        slashed.clone(),
        place.mount.to_posix(&profile).unwrap_or(slashed),
    ];
    ways.iter()
        .fold(text.to_owned(), |text, way| text.replace(way, "~"))
}

fn about(place: &Place, settings: &Settings) -> String {
    let build = crate::build();
    let mut lines = vec![
        format!(
            "winmakase {} ({}, {})",
            build.version, build.commit, build.profile
        ),
        format!("written {}", say::now()),
        format!("windows build {}", check::windows_build()),
    ];
    if let Some(note) = settings.timing_note() {
        lines.push(note.to_owned());
    }
    for screen in desk::screens() {
        lines.push(format!(
            "screen {}x{} at {},{}, scaling {} percent, reserved {:?}",
            screen.width,
            screen.height,
            screen.x,
            screen.y,
            desk::scaling(&screen),
            screen.edges
        ));
    }
    let last = Record::read(&Session::file(place)).ok().flatten();
    let last = last.unwrap_or_default();
    let state = |state: Option<u32>| state.map_or("not written down", taskbar::say_state);
    lines.push(format!(
        "windows taskbar: to {} it. The last session that hid it found it: {}, and left it: {}. Now: {}",
        settings.taskbar.word(),
        state(last.taskbar_found),
        state(last.taskbar_left),
        taskbar::get_state().map_or("Explorer did not answer", taskbar::say_state)
    ));
    lines.push(format!(
        "windows' notification banners: to {} them. Do Not Disturb is {} now, and programs {} read notifications",
        settings.banners.word(),
        if banners::file(place).exists() { "on by us" } else { "not on by us" },
        if banners::cards_come() { "may" } else { "may not" }
    ));
    for finding in check::look(place, settings)
        .into_iter()
        .chain(check::rights(place, check::Scope::Report))
        .chain(check::files(place))
        .chain(check::terminals(place))
    {
        lines.push(finding.to_string());
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let dumps = local.and_then(|local| fs::read_dir(local.join("CrashDumps")).ok());
    for dump in dumps.into_iter().flatten().flatten() {
        let name = dump.file_name().to_string_lossy().into_owned();
        if ["quickshell", "winmakase"]
            .iter()
            .any(|ours| name.starts_with(ours))
        {
            lines.push(format!(
                "there is a crash dump, {name}, which is not in here"
            ));
        }
    }
    lines.join("\n") + "\n"
}

/// What the window manager writes first when it was told to write everything down.
const HAS_EVERYTHING: &str = "WINMAKASE_HYPR_TRACE is on";

/// The logs of a folder, newest or not.
fn logs(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut logs: Vec<PathBuf> = files
        .map(|file| file.path())
        .filter(|path| path.is_file() && path.to_string_lossy().contains(".log"))
        .collect();
    logs.sort();
    logs
}

/// How many files of one piece go in. They are 2 MB each, and a piece may keep 256 MB.
const NEWEST: usize = 2;

/// The newest of each piece, which is what a name begins with: `hypr-2026-12-24.2.log`.
fn newest(logs: Vec<(PathBuf, SystemTime)>) -> Vec<PathBuf> {
    let piece = |file: &Path| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        name.split(['-', '.']).next().unwrap_or("").to_owned()
    };
    let mut logs = logs;
    logs.sort_by_key(|(_, written)| std::cmp::Reverse(*written));
    let mut taken = BTreeMap::<String, usize>::new();
    logs.retain(|(file, _)| {
        let before = taken.entry(piece(file)).or_default();
        *before += 1;
        *before <= NEWEST
    });
    let mut files: Vec<_> = logs.into_iter().map(|(file, _)| file).collect();
    files.sort();
    files
}

/// Says what is in it and asks, unless `sure`. False when it was not wanted.
pub fn write(sure: bool) -> Result<bool, String> {
    let place = Place::here()?;
    let settings = Settings::read(&place.data).unwrap_or_default();
    let failed = |error: std::io::Error| error.to_string();
    let _ = claim(&place.data);
    let staged = place.data.join("report");
    let _ = fs::remove_dir_all(&staged);
    fs::create_dir_all(&staged).map_err(failed)?;

    let mut parts = vec![(
        "about.txt".to_owned(),
        about(&place, &settings),
        "versions, screens, and what winmakase check says",
    )];
    let mut files = vec![
        (
            place.state("session.json"),
            "what the last session started, and how it ended",
        ),
        (
            place.data.join("session.toml"),
            "the settings of the session",
        ),
    ];
    for log in logs(&place.data.join("logs")) {
        files.push((log, "starts, stops and restarts"));
    }
    for log in logs(&place.data.join(r"run\hypr\winmakase")) {
        files.push((log, "what the window manager did"));
    }
    let theirs = logs(&place.home().join(r".local\state\winmakase\logs"));
    let written = |file: PathBuf| {
        let at = fs::metadata(&file).and_then(|facts| facts.modified());
        (file, at.unwrap_or(SystemTime::UNIX_EPOCH))
    };
    for log in newest(theirs.into_iter().map(written).collect()) {
        let what = if log.ends_with("omarchy.log") {
            "what went wrong in Omarchy's commands"
        } else {
            "how long things took, with the names of keys and programs"
        };
        files.push((log, what));
    }
    let mut left_out = Vec::new();
    for (file, what) in files {
        if let (Ok(bytes), Some(name)) = (fs::read(&file), file.file_name()) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let name = name.to_string_lossy().into_owned();
            if text.contains(HAS_EVERYTHING) {
                left_out.push(name);
            } else {
                parts.push((name, text, what));
            }
        }
    }
    if let Some(note) = settings.timing_note() {
        println!("{note}");
    }
    println!("The report would have in it:");
    for (name, text, what) in &parts {
        let text = without_names(text, &place);
        fs::write(staged.join(name), &text).map_err(failed)?;
        println!("  {name}, {} KB: {what}", text.len().div_ceil(1024));
    }
    println!(
        "Your user folder is written as ~ in all of them. You can read them first, in {}.",
        staged.display()
    );
    println!(
        "Not in it: window titles, what you typed, what programs were started with, config.toml, crash dumps."
    );
    println!(
        "The bar and menu's own log isn't in it either: it can hold whatever Omarchy's shell, its scripts or a plugin print."
    );
    for name in left_out {
        println!(
            "{name} is left out as well: it was written with WINMAKASE_HYPR_TRACE on, so it has window titles and command lines in it."
        );
    }
    if !sure {
        print!("Write it? Nothing is sent. [y/N] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().lock().read_line(&mut answer);
        if !answer.trim().eq_ignore_ascii_case("y") {
            let _ = fs::remove_dir_all(&staged);
            println!("Nothing was written.");
            return Ok(false);
        }
    }
    let stamp: String = say::now().chars().filter(char::is_ascii_digit).collect();
    let name = format!("winmakase-report-{stamp}.zip");
    let (file, beside) = (place.data.join(&name), format!("../{name}"));
    // Each file by its name: Explorer shows nothing of a zip whose names begin with "./".
    let mut arguments = vec!["-a", "-c", "-f", &beside];
    arguments.extend(parts.iter().map(|(name, _, _)| name.as_str()));
    let ran = process::tar(&arguments, Stdio::null(), &staged, Duration::from_secs(60));
    let _ = fs::remove_dir_all(&staged);
    if !ran.well() {
        return Err(format!("the zip could not be written: {}", ran.why()));
    }
    println!("Written: {}", file.display());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_each_piece_the_newest_files_go_in() {
        let at = |name: &str, second| {
            let written = SystemTime::UNIX_EPOCH + Duration::from_secs(second);
            (PathBuf::from(name), written)
        };
        // By when it was written: by its name, a day's tenth file comes before its second.
        let logs = vec![
            at("hypr-2026-12-24.10.log", 9),
            at("hypr-2026-12-24.2.log", 5),
            at("hypr-2026-12-24.9.log", 8),
            at("omarchy.log", 1),
            at("shell-2026-12-01.log", 2),
        ];
        let kept = [
            "hypr-2026-12-24.10.log",
            "hypr-2026-12-24.9.log",
            "omarchy.log",
            "shell-2026-12-01.log",
        ];
        assert_eq!(newest(logs), kept.map(PathBuf::from));
    }

    #[test]
    fn the_window_managers_word_for_a_log_with_everything_is_known() {
        let log = Path::new(env!("CARGO_MANIFEST_DIR")).join("../winmakase-hypr-core/src/log.rs");
        let log = fs::read_to_string(log).unwrap();
        assert!(log.contains(&format!("\"{HAS_EVERYTHING}")));
    }
}
