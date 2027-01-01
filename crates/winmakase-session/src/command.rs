//! What a person asks for: start, stop, status and check.

use std::ffi::OsString;
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::autostart;
use crate::banners;
use crate::check::{self, Finding};
use crate::clipboard;
use crate::desk;
use crate::files;
use crate::git;
use crate::keeper::{DID_NOT_START, from_record};
use crate::message;
use crate::place::{Place, claim};
use crate::process::{self, Process};
use crate::record::{Phase, Record, lock};
use crate::say::{Log, Tail};
use crate::session::{STAND_IN, Session};
use crate::settings::{Settings, Theirs};
use crate::setup;
use crate::taskbar;
use crate::watch;
use crate::weather;

const TICK: Duration = Duration::from_millis(100);

/// How this session can be ended. Nothing is named that would not work.
pub fn ways_out(now: &Record) -> String {
    let key = if now.no_key {
        String::new()
    } else {
        format!(", or {}", watch::KEY)
    };
    format!("Stop Winmakase in the Start menu (Ctrl+Esc){key}, or winmakase stop in a terminal")
}

/// Why the taskbar is there although it was to be hidden, and what can't be used.
pub fn without_the_key(settings: Theirs) -> String {
    let taskbar = match settings {
        Theirs::Hide => " So the Windows taskbar stays this time.",
        Theirs::Leave => "",
    };
    format!(
        "Another program has {}. That shortcut cannot stop Winmakase.{taskbar}",
        watch::KEY
    )
}

/// What a person has to know before anything goes wrong.
pub fn know(place: &Place, now: &Record) -> String {
    let settings = Settings::read(&place.data).unwrap_or_default();
    let taskbar = if now.no_key {
        without_the_key(settings.taskbar) + "\n\n"
    } else if now.taskbar.is_some() {
        "The Windows taskbar is hidden while it runs. winmakase taskbar leave keeps it from the next start on.\n\n".into()
    } else {
        String::new()
    };
    let again = if autostart::is_on() {
        ""
    } else {
        "After a restart of Windows it does not come back by itself. winmakase autostart on changes that.\n\n"
    };
    format!(
        "To stop, use {}.\n\n\
         Once the bar appears and the logo clears, press Win+Space once to open the menu. The Windows key alone opens your apps.\n\n\
         {taskbar}\
         {again}\
         Windows that run as administrator are not tiled, and Winmakase's keys do not work while one is in front.\n\n\
         {}\n\n\
         {}\n\n\
         It does not look for updates by itself. winmakase update says how to get one.",
        ways_out(now),
        clipboard::about(place),
        weather::about(place)
    )
}

/// Its name at winget. `manifests.ps1` looks here whether it writes the same.
const WINGET: &str = "Winmakase.Winmakase";
const RELEASES: &str = "https://github.com/winmakase/winmakase/releases";

/// How to get a newer version. It asks nobody whether there is one.
pub fn update(place: &Place) -> String {
    let (from, how) = match setup::came_by(place).as_deref() {
        Some("winget") => (
            "winget",
            format!("To get a newer one: winget upgrade --id {WINGET} --exact"),
        ),
        Some("scoop") => ("scoop", "To get a newer one: scoop update winmakase".into()),
        Some("installer") => (
            "its installer",
            format!("Newer ones are at {RELEASES}\nRun the new installer over this one."),
        ),
        _ => (
            "a zip",
            format!(
                "Newer ones are at {RELEASES}\nWith the zip on this PC: winmakase update <its path>. It puts the new one beside this, sets it up and starts it, and comes back to this one when that doesn't start."
            ),
        ),
    };
    format!(
        "This is Winmakase {}, from {from}, in {}.\n{how}\nYour settings stay.",
        crate::label(),
        place.app.display()
    )
}

/// True once.
pub fn first_time(place: &Place) -> bool {
    let told = place.state("told.txt");
    !told.exists() && std::fs::write(told, crate::say::now()).is_ok()
}

/// The record, or nothing when there is none or it can't be read, which is said.
fn record(place: &Place, log: &Log) -> Option<Record> {
    Record::read(&Session::file(place)).unwrap_or_else(|error| {
        log.say(error);
        None
    })
}

/// Whether a session is up.
pub fn runs(place: &Place) -> bool {
    is_running(Record::read(&Session::file(place)).ok().flatten().as_ref())
}

/// The folder of another version whose session is up.
pub fn another_runs(place: &Place) -> Option<PathBuf> {
    let last = Record::read(&Session::file(place)).ok().flatten();
    let theirs = last.filter(|last| is_running(Some(last)) && last.app != place.app);
    theirs.map(|last| last.app)
}

fn is_running(record: Option<&Record>) -> bool {
    record.is_some_and(|record| {
        record.phase == Phase::Running && record.keeper.as_ref().is_some_and(Process::alive)
    })
}

fn print(findings: &[Finding]) -> bool {
    for finding in findings {
        println!("{finding}");
    }
    !findings.iter().any(|found| matches!(found, Finding::No(_)))
}

/// Prints what was found, and says whether a session can start.
pub fn look() -> Result<bool, String> {
    let place = Place::here()?;
    let settings = Settings::read(&place.data)?;
    if let Some(note) = settings.timing_note() {
        println!("{note}");
    }
    let mut findings = check::look(&place, &settings);
    findings.extend(check::rights(&place, check::Scope::Full));
    findings.extend(check::above(&place));
    findings.extend(check::files(&place));
    findings.extend(check::terminals(&place));
    Ok(print(&findings))
}

/// What `start` and the keeper take.
pub const WITHOUT_PLUGINS: &str = "--without-plugins";

/// True when a session is up at the end of it.
pub fn start(without_plugins: bool) -> Result<bool, String> {
    let place = Place::here()?;
    let _ = claim(&place.data);
    let log = Log::new(place.log(), true);
    turn(&place, &log).ok_or("another start or stop is at work and does not finish")?;
    let mut last = record(&place, &log);
    let another = another_runs(&place).is_some();
    if without_plugins && is_running(last.as_ref()) && !another {
        println!("Winmakase is running, so it stops first.");
        stop("winmakase start", true)?;
        last = record(&place, &log);
    }
    if is_running(last.as_ref()) && !another {
        let since = last.map(|record| record.began).unwrap_or_default();
        println!("Winmakase is running already, since {since}.");
        return Ok(true);
    }
    println!("Looking first:");
    let mut findings = check::look(&place, &Settings::read(&place.data)?);
    findings.extend(check::rights(&place, check::Scope::Full));
    if !print(&findings) {
        println!("So Winmakase was not started, and nothing has changed.");
        return Ok(false);
    }
    if another {
        println!("Another version runs. It stops as soon as this one is ready.");
    }
    println!("Starting. This goes on if you close the terminal.");
    let mut tail = Tail::new(&place.log());
    let program = place.app.join("winmakase-session.exe");
    let how: &[&str] = if without_plugins {
        &["keep", WITHOUT_PLUGINS]
    } else {
        &["keep"]
    };
    let keeper = process::start("keeper", &program, how, &place.starts_in(), &Place::plain())?;
    let held = keeper.hold();
    loop {
        // Asked before the last lines are read, so that none is missed.
        let ended = held.as_ref().is_none_or(process::Held::ended);
        tail.print();
        let now = Record::read(&Session::file(&place)).ok().flatten();
        let ours = |now: &Record| now.keeper.as_ref() == Some(&keeper);
        if let Some(now) = now.filter(|now| now.phase == Phase::Running && ours(now)) {
            if first_time(&place) {
                println!("\n{}", know(&place, &now));
                return Ok(true);
            }
            if now.no_key {
                let settings = Settings::read(&place.data).unwrap_or_default();
                println!("{}", without_the_key(settings.taskbar));
            }
            println!("To stop: {}.", ways_out(&now));
            return Ok(true);
        }
        if ended {
            break;
        }
        std::thread::sleep(TICK);
    }
    let code = held.and_then(|held| held.exit_code());
    if code != Some(DID_NOT_START as u32) && code != Some(0) {
        log.say("the keeper was ended in the middle of the start, going back without it");
        take_down(&place, &log, "the start was cut off")?;
    }
    if let Some(way) = setup::way_back(&place) {
        println!("{way}");
    }
    Ok(false)
}

/// `omarchy theme install …` in somebody's own terminal: Omarchy's word, which the page of
/// every theme and plugin has them type. The command runs as it does in a session.
pub fn omarchy(words: impl Iterator<Item = OsString>) -> Result<i32, String> {
    let place = Place::here()?;
    let settings = Settings::read(&place.data).unwrap_or_default();
    let program = place.app.join(OMARCHY);
    let status = process::in_this_terminal(&program)
        .args(words)
        .env_clear()
        .envs(place.session(&settings))
        .status()
        .map_err(|error| format!("{}: {error}", program.display()))?;
    Ok(status.code().unwrap_or(1))
}

pub const OMARCHY: &str = r"cmds\omarchy.exe";

/// `winmakase keys ALT+TAB`: what a key does here, with somebody's own changes to it, and
/// what is wrong in those. The stand-in says it, against a pretend desktop. Asked by itself
/// it says nothing in a terminal and looks into the home of whoever asks, not into ours.
pub fn keys(chords: &[&str]) -> Result<i32, String> {
    let place = Place::here()?;
    let settings = Settings::read(&place.data)?;
    let theirs = place.home().join(r".config\hypr");
    if !theirs.join("hyprland.lua").is_file() {
        // The stand-in would make one, and nobody asked for that.
        return Err(format!(
            "there are no keys to look at yet. The first winmakase start puts Omarchy's into {}",
            theirs.display()
        ));
    }
    let file = place.data.join("config.toml");
    let there = if file.is_file() { "" } else { ", not there" };
    println!("your keys: {}", theirs.join("bindings.lua").display());
    println!("settings: {}{there}\n", file.display());
    let mut words = vec!["--check"];
    words.extend(chords.iter().flat_map(|chord| ["--press", chord]));
    let ran = place.run(&settings, STAND_IN, &words, 30);
    let code = ran.code.ok_or_else(|| ran.why())?;
    let said = if code == 0 {
        ran.into_answer(STAND_IN)?
    } else {
        ran.said
    };
    println!("{said}");
    Ok(code)
}

pub enum Stopped {
    WasNotRunning,
    Whole,
    With(Vec<String>),
}

impl From<&Record> for Stopped {
    fn from(record: &Record) -> Self {
        if record.trouble.is_empty() {
            Self::Whole
        } else {
            Self::With(record.trouble.clone())
        }
    }
}

/// A keeper that listens has something to say at once. One that doesn't is ended, and what it
/// was at is done over, so that a slow one costs nothing.
const FIRST_WORD: Duration = Duration::from_secs(3);

/// While it is at work it can be silent for longer, as when Explorer has to come back.
const NEXT_WORD: Duration = Duration::from_secs(40);

/// Ask the keeper and watch it. If it is gone, or doesn't finish, do its work. The log says who
/// asked, as the keeper only hears that somebody did.
pub fn stop(by: &str, aloud: bool) -> Result<Stopped, String> {
    let place = Place::here()?;
    let log = Log::new(place.log(), aloud);
    let settings = Settings::read(&place.data).unwrap_or_default();
    let mut written = Record::read(&Session::file(&place))?;
    let session = |record: &Option<Record>| {
        from_record(&place, settings.clone(), log.clone(), record.clone())
    };
    if !session(&written).leftovers() {
        // A start that has not got as far as writing itself down has the lock.
        if lock(&Session::lock_file(&place), Duration::ZERO).is_none() {
            std::thread::sleep(Duration::from_secs(2));
            written = Record::read(&Session::file(&place))?;
            if written.as_ref().is_none_or(Record::is_over)
                && lock(&Session::lock_file(&place), Duration::ZERO).is_none()
            {
                return Err(
                    "A start or stop is still in progress. Try again when it finishes.".into(),
                );
            }
        }
        if !session(&written).leftovers() {
            if let Some(keeper) = written.and_then(|record| record.keeper) {
                keeper.end(); // at most it still shows why the session ended
            }
            return Ok(Stopped::WasNotRunning);
        }
    }
    let keeper = session(&written).keeper();
    Log::new(place.log(), false).say(format!("{by} asks it to stop"));
    // One whose session is over only shows what it could not put back, and would say that again.
    let over = written.as_ref().is_some_and(Record::is_over);
    // At its own way out the window manager's end is the word, and a keeper that is well sees that
    // by itself. Asked by us too, it would take the key for somebody's `stop`.
    let key = by == watch::ITS_KEY;
    let asked = !over
        && keeper
            .as_ref()
            .is_some_and(|it| key || watch::ask_keeper(it));
    if !asked
        && written
            .iter()
            .flat_map(|r| [&r.keeper, &r.hypr, &r.shell])
            .flatten()
            .any(|part| part.watch().is_some() && !process::is_here(part.id))
    {
        // From here nobody can see its windows and the taskbar, or put them back.
        return Err(format!(
            "it runs on another desktop of this PC and does not listen. Stop it there, with {}",
            watch::KEY
        ));
    }
    let keeper_before = written.and_then(|record| record.keeper);
    if let Some(keeper) = &keeper
        && asked
    {
        let mut tail = Tail::new(&place.log());
        let (mut last_word, mut patience) = (Instant::now(), FIRST_WORD);
        while last_word.elapsed() < patience {
            let alive = keeper.alive();
            if aloud && tail.print() || !aloud && tail.moved() {
                (last_word, patience) = (Instant::now(), NEXT_WORD);
            }
            if let Some(now) = Record::read(&Session::file(&place)).ok().flatten() {
                if now.keeper.as_ref() == Some(keeper) {
                    if now.phase == Phase::Stopped {
                        return Ok(Stopped::from(&now));
                    }
                } else if now.keeper != keeper_before {
                    // Another start, which waits until this one is over. It is none of ours.
                    return Ok(Stopped::Whole);
                }
            }
            if !alive {
                break;
            }
            std::thread::sleep(TICK);
        }
        log.say(if keeper.alive() {
            "the keeper does not finish, so it is ended and its work done from here"
        } else {
            "the keeper was ended in the middle of it, going on without it"
        });
        keeper.end();
    }
    if key {
        return take_down(&place, &log, &format!("{by} was pressed"));
    }
    take_down(&place, &log, "it was asked to stop")
}

/// The same with nobody at a terminal, so that trouble is said on the screen.
pub fn stop_unseen(by: &str) -> i32 {
    let trouble = match stop(by, false) {
        Ok(Stopped::Whole) => return 0,
        Ok(Stopped::WasNotRunning) if by == watch::ITS_KEY => return 0,
        Ok(Stopped::WasNotRunning) => "Winmakase isn't running.".to_owned(),
        Ok(Stopped::With(trouble)) => format!(
            "Winmakase has stopped, but not everything is as it was:\n\n{}",
            trouble.join("\n")
        ),
        Err(why) => format!("Winmakase could not be stopped: {why}."),
    };
    message::show(&trouble, None);
    message::wait();
    1
}

/// The stand-in starts this at its own way out. A keeper that is well sees it end and does the
/// rest itself, and may still show what went wrong with that. One that hangs is ended.
pub fn let_go() -> i32 {
    let written = Place::here().and_then(|place| Record::read(&Session::file(&place)));
    if matches!(written, Ok(Some(written)) if written.is_over()) {
        return 0;
    }
    stop_unseen(watch::ITS_KEY)
}

/// Have the keeper end the bar and menu and start them again, and wait for them. False when no
/// keeper runs that would.
pub fn restart_bar() -> Result<bool, String> {
    let place = Place::here()?;
    let file = Session::file(&place);
    let now = Record::read(&file)?.filter(|now| is_running(Some(now)));
    let Some((keeper, app)) = now.and_then(|now| Some((now.keeper?, now.app))) else {
        return Ok(false);
    };
    // A new one couldn't start, so the one that runs is better left alone.
    let shell = app.join(r"omarchy\shell\shell.qml");
    if !shell.is_file() {
        return Err(format!("{} isn't there", shell.display()));
    }
    if !watch::ask_for_new_bar(&keeper) {
        return Ok(false);
    }
    let now = Record::read(&file)?.filter(|now| is_running(Some(now)));
    let Some(now) = now else {
        return Err("Winmakase was stopped meanwhile".into());
    };
    if now.gave_up {
        return Err("the bar and menu could not be restarted. Your windows and shortcuts still work. See the session log for the reason.".into());
    }
    Ok(true)
}

/// The keeper has ended without a word, and the stand-in saw it. Nothing when somebody has
/// stopped the session since, or has started another one.
pub fn without_keeper() -> Result<Option<Stopped>, String> {
    let place = Place::here()?;
    let log = Log::new(place.log(), false);
    let _held = lock(&Session::lock_file(&place), Duration::from_secs(60))
        .ok_or("another start or stop is at work and does not finish")?;
    let written = record(&place, &log);
    if is_running(written.as_ref()) {
        return Ok(None);
    }
    let settings = Settings::read(&place.data).unwrap_or_default();
    let mut session = from_record(&place, settings, log, written);
    if !session.leftovers() {
        return Ok(None);
    }
    session.take_down("its keeper had ended");
    Ok(Some(Stopped::from(&session.record)))
}

/// What a message ends with when nobody knows better. Its full stop comes after it.
pub const START_AGAIN: &str = "winmakase start starts it again, and winmakase report collects what is needed for a bug report";

/// The stand-in starts this when the keeper has ended and nobody asked it to. Either program
/// does it, as the keeper's own may be what a virus scanner has taken.
pub fn keeper_gone() -> i32 {
    let more = match without_keeper() {
        Ok(None) => return 0,
        Ok(Some(Stopped::With(trouble))) => {
            format!("\n\nNot everything is as it was:\n{}", trouble.join("\n"))
        }
        Ok(Some(_)) => String::new(),
        Err(why) => format!("\n\nIt could not be stopped: {why}."),
    };
    let gone = Place::here().ok().and_then(|place| files::gone(&place.app));
    let next = gone.unwrap_or_else(|| START_AGAIN.into());
    message::show(
        &format!(
            "The part of Winmakase that watches over the others ended unexpectedly, so Winmakase was stopped.{more}\n\n{next}."
        ),
        None,
    );
    message::wait();
    1
}

/// One start or stop at a time, and the next one waits until it is done.
fn turn(place: &Place, log: &Log) -> Option<File> {
    let file = Session::lock_file(place);
    lock(&file, Duration::from_secs(1)).or_else(|| {
        log.say("another start or stop is at work, waiting for it");
        lock(&file, Duration::from_secs(60))
    })
}

/// Without a keeper, from whatever is written down and whatever is there.
fn take_down(place: &Place, log: &Log, why: &str) -> Result<Stopped, String> {
    let Some(_held) = turn(place, log) else {
        // A keeper that hangs before it could listen. It is ours, so it may be ended.
        let keeper = record(place, log).and_then(|record| record.keeper);
        if let Some(keeper) = keeper {
            log.say(format!("it does not finish, so {keeper} is ended"));
            keeper.end();
        }
        return match lock(&Session::lock_file(place), Duration::from_secs(10)) {
            Some(held) => {
                drop(held);
                take_down(place, log, why)
            }
            None => Err("another program holds the lock and does not let go".into()),
        };
    };
    let settings = Settings::read(&place.data).unwrap_or_default();
    let mut session = from_record(place, settings, log.clone(), record(place, log));
    if session.leftovers() {
        session.take_down(why);
    }
    Ok(Stopped::from(&session.record))
}

fn status_version(version: &str, commit: &str) -> String {
    if version.contains('-') {
        format!("{version} ({})", crate::short(commit))
    } else {
        version.to_owned()
    }
}

pub fn status() -> Result<(), String> {
    let place = Place::here()?;
    let log = Log::new(place.log(), true);
    let settings = Settings::read(&place.data)?;
    let written = record(&place, &log);
    let running = is_running(written.as_ref());
    let session = from_record(&place, settings.clone(), log, written);
    let record = &session.record;
    // Somebody is starting or stopping it right now.
    let busy = lock(&Session::lock_file(&place), Duration::ZERO).is_none();
    let remains = session.remains();
    if !running && let Some(way) = setup::way_back(&place) {
        println!("{way}");
    }
    println!(
        "Winmakase {}: {}",
        status_version(crate::build().version, crate::build().commit),
        if running && !busy {
            format!("running since {}", record.began)
        } else if busy && record.phase == Phase::Starting {
            format!("starting since {}", record.began)
        } else if busy {
            "stopping".into()
        } else if record.is_over() && !remains.is_empty() {
            format!(
                "not running, but {} is still there. winmakase stop tries again to end it, and a restart of this PC does",
                crate::process::list(&remains)
            )
        } else if !record.is_over() {
            format!(
                "cut off while {}. winmakase stop clears up, and so does the next start",
                match record.phase {
                    Phase::Starting => "it was starting",
                    Phase::Stopping => "it was stopping",
                    Phase::Running | Phase::Stopped => "it was running",
                }
            )
        } else if record.ended.is_empty() {
            "not running".into()
        } else {
            format!("not running. Last: {}, {}", record.ended, record.why)
        }
    );
    if running {
        let parts = [&record.keeper, &record.hypr, &record.shell];
        for process in parts.into_iter().flatten() {
            let state = if process.alive() { "" } else { ", NOT RUNNING" };
            println!("  {process}{state}");
        }
        if record.gave_up {
            println!(
                "  the bar and menu are no longer restarted. See the session log for the reason."
            );
        } else if !record.restarts.is_empty() {
            println!(
                "  the bar and menu were started again {} times in the 10 minutes before the last time",
                record.restarts.len()
            );
        }
    }
    println!(
        "  Windows taskbar: {}",
        match (record.taskbar.is_some(), settings.taskbar) {
            (true, _) if running => about_hidden(taskbar::count()),
            (true, _) => {
                "its settings still need to be restored. Run winmakase stop".into()
            }
            (false, Theirs::Hide) if running && record.no_key => {
                "stays this time, as another program has the key that ends Winmakase when nothing else does".into()
            }
            (false, Theirs::Hide) => "to be hidden at the next start".into(),
            (false, Theirs::Leave) => "left alone".into(),
        }
    );
    println!(
        "  Windows' notification banners: {}",
        match (banners::file(&place).exists(), settings.banners) {
            (true, _) if running => "away, by Windows' Do Not Disturb",
            (true, _) =>
                "still away, as Windows didn't end its Do Not Disturb. winmakase stop does it",
            (false, Theirs::Hide) if running => "there this time, and the log says why",
            (false, Theirs::Hide) => "to be hidden at the next start",
            (false, Theirs::Leave) => "left alone",
        }
    );
    println!(
        "  reserved at the left, top, right and bottom edges: {}",
        desk::say_edges(&desk::screens())
    );
    println!(
        "  at sign-in: {}",
        if autostart::is_on() {
            "starts by itself"
        } else {
            "does not start"
        }
    );
    if let Some(version) = git::version(&place.app) {
        println!("  bash: from Git for Windows {version}");
    }
    println!("  settings: {}", place.data.join("session.toml").display());
    println!("  logs: {}", place.data.join("logs").display());
    if settings.full_logs {
        println!(
            "  full_logs is on: window titles, notifications and what is typed into them are in {}",
            place.data.join(r"run\quickshell\by-id").display()
        );
    }
    Ok(())
}

/// Count Explorer's actual windows, including any still around after a display change.
fn about_hidden((all, seen): (usize, usize)) -> String {
    if all == 0 {
        return "no Windows taskbar found".into();
    }
    match seen {
        0 => format!("hidden while Winmakase runs, {all} of {all}"),
        _ => format!("SHOULD BE HIDDEN, and {seen} of {all} can be seen"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_prereleases_need_a_commit_in_status() {
        assert_eq!(status_version("1.0.3", "e0ed65832374"), "1.0.3");
        assert_eq!(
            status_version("1.1.0-dogfood", "abcdef123456"),
            "1.1.0-dogfood (abcdef1)"
        );
    }

    #[test]
    fn a_taskbar_that_came_back_is_not_called_hidden() {
        assert_eq!(about_hidden((1, 0)), "hidden while Winmakase runs, 1 of 1");
        assert!(!about_hidden((0, 0)).starts_with("hidden"));
        assert!(about_hidden((3, 0)).starts_with("hidden"));
        assert!(!about_hidden((3, 1)).starts_with("hidden"));
    }

    #[test]
    fn nobody_is_told_of_a_key_that_another_program_has() {
        let taken = Record {
            no_key: true,
            ..Record::default()
        };
        assert!(ways_out(&Record::default()).contains(watch::KEY));
        assert!(!ways_out(&taken).contains(watch::KEY));
        let place = Place {
            app: r"C:\nowhere\app".into(),
            data: r"C:\nowhere\data".into(),
            mount: winmakase_paths::Mount::parse("C:/nowhere").unwrap(),
        };
        // The only word of it is that it doesn't work, and the taskbar is not said to be gone.
        let told = know(&place, &taken);
        assert_eq!(told.matches(watch::KEY).count(), 1);
        assert!(told.contains("Another program has") && told.contains("taskbar stays"));
        assert!(!told.contains("is hidden"));
        let hidden = Record {
            taskbar: Some(2),
            ..Record::default()
        };
        let told = know(&place, &hidden);
        assert!(told.contains("is hidden") && !told.contains("Another program has"));
    }
}
