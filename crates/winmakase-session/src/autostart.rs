//! Starting at sign-in: a task of the user's own. Older versions have a value in the registry's
//! `Run`, which Explorer works off late and one after another. On a PC that is lived in ours came
//! 58 seconds after the sign-in. Where Windows refuses the task the value still does it.

use std::fs;
use std::path::Path;

use crate::check;
use crate::place::Place;
use crate::registry::{self, RUN};
use crate::task;

const NAME: &str = "Winmakase";
/// Where Windows writes down that somebody turned one off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// So many starts in a row that failed, and it is left alone.
const TRIES: u32 = 2;

/// The keeper of the version in this folder.
fn program(app: &Path) -> std::path::PathBuf {
    app.join("winmakase-session.exe")
}

fn line(app: &Path) -> String {
    format!("\"{}\" sign-in", program(app).display())
}

pub fn is_on() -> bool {
    task::state() == Some(true) || in_run()
}

/// The value is there, and nobody has turned it off in Settings: then its first byte is odd.
fn in_run() -> bool {
    let off = registry::bytes(APPROVED, NAME)
        .is_some_and(|said| said.first().is_some_and(|b| b & 1 == 1));
    registry::text(RUN, NAME).is_some() && !off
}

/// Why Windows refused the task, if it did and the value has to do.
pub fn turn(place: &Place, on: bool) -> Result<Option<String>, String> {
    if !on {
        return forget().map(|()| None);
    }
    for finding in check::rights(place, check::Scope::Full) {
        if let check::Finding::No(why) = finding {
            return Err(why);
        }
    }
    let _ = fs::remove_file(tries(place));
    let refused = task::put(&program(&place.app), true).err();
    forget_value();
    if refused.is_some() {
        let _ = task::take_away();
        registry::set(RUN, NAME, &line(&place.app))?;
    }
    Ok(refused)
}

fn forget_value() {
    registry::remove(RUN, NAME);
    registry::remove(APPROVED, NAME);
}

pub fn forget() -> Result<(), String> {
    forget_value();
    task::take_away().map_err(|why| format!("the task that starts it at sign-in: {why}"))
}

/// After an update both still name the old version. Whether somebody turned it off stays as it is,
/// and so does which of the two it is: an update that fails goes back to a version that may know
/// only the value.
pub fn repoint(place: &Place) -> Result<(), String> {
    if let Some(on) = task::state() {
        task::put(&program(&place.app), on)?;
    }
    if registry::text(RUN, NAME).is_some() {
        registry::set(RUN, NAME, &line(&place.app))?;
    }
    Ok(())
}

/// For a version from before this one, which may know only the value.
pub fn hand_to(app: &Path) -> Result<(), String> {
    if task::state() == Some(true) {
        registry::set(RUN, NAME, &line(app))?;
    }
    task::take_away()
}

fn tries(place: &Place) -> std::path::PathBuf {
    place.state("sign-in.txt")
}

/// Counted before the start, so that one that takes the machine down counts too.
/// False when the last ones all failed.
pub fn may_try(place: &Place) -> bool {
    let failed = fs::read_to_string(tries(place))
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
        .unwrap_or(0);
    if failed >= TRIES {
        return false;
    }
    let _ = fs::create_dir_all(place.data.join("state"));
    let _ = fs::write(tries(place), (failed + 1).to_string());
    true
}

/// It came up, however it was started. What an older version left in `Run` becomes a task now that
/// nothing goes back to that version by itself. Says so for the log.
pub fn worked(place: &Place) -> Option<String> {
    let _ = fs::remove_file(tries(place));
    if !in_run() {
        return None;
    }
    Some(match turn(place, true) {
        Ok(None) => "from the next sign-in on a task starts it, which Windows does sooner".into(),
        Ok(Some(why)) | Err(why) => format!("Windows has no task for the sign-in: {why}"),
    })
}
