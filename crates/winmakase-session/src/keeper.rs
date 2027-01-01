//! The process that brings a session up, watches it, and puts everything back.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::WaitForMultipleObjects;

use crate::autostart;
use crate::banners::{self, Banners};
use crate::check::{self, Finding};
use crate::command;
use crate::desk;
use crate::explorer;
use crate::files::{self, Changes};
use crate::message;
use crate::place::{COMPILING, Place};
use crate::process::{self, Held, Process};
use crate::pulse::Pulse;
use crate::record::{Phase, Record, lock};
use crate::registry;
use crate::say::{self, Log};
use crate::session::{PLUGINS_ARE_OFF, STAND_IN, Session};
use crate::settings::Settings;
use crate::setup::{self, WayBack};
use crate::taskbar::{self, Away};
use crate::watch::{self, Watch, Why};

/// The keeper's exit code when a session didn't come up and all is put back. A
/// keeper that was killed has another one.
pub const DID_NOT_START: i32 = 3;

/// So many times in ten minutes a shell that dies is started again.
const RESTARTS: usize = 5;
const RESTARTS_IN: u64 = 600;

/// Before this one the plugins that somebody has added are switched off. A crash that comes
/// alone costs nobody their plugins, and two more tries are left without them.
const WITHOUT_PLUGINS_FROM: usize = 3;

/// So many looks in a row, one a second, a shell is waited for that was up and doesn't answer.
/// It has the only bar there is while the taskbar is hidden.
const HANGS_FOR: u32 = 30;

/// The same for one that was started again and isn't up yet. From outside a slow start looks like
/// one that hangs. The first starts of two versions took it 47 and 55 s on a fast laptop, with
/// Windows' virus scanner reading along. A restart in the rig takes 2 to 4 s.
const STARTS_FOR: u32 = 60;

/// Every so many looks. A list of all processes takes 23 ms on a PC with 750 of them.
const LOOKS_FOR_RIVALS: u32 = 10;

/// Whether one more start is allowed, and written down if it is.
fn may_restart(restarts: &mut Vec<u64>, now: u64) -> bool {
    restarts.retain(|then| now.saturating_sub(*then) < RESTARTS_IN);
    let may = restarts.len() < RESTARTS;
    if may {
        restarts.push(now);
    }
    may
}

/// A session for the record that is there, with the programs of the version that
/// wrote it, which may be another than ours.
pub fn from_record(place: &Place, settings: Settings, log: Log, record: Option<Record>) -> Session {
    let theirs = record
        .as_ref()
        .filter(|record| record.app != place.app && record.app.is_dir())
        .and_then(|record| Place::new(&record.app, &place.data).ok());
    let mut session = Session::new(theirs.unwrap_or_else(|| place.clone()), settings, log);
    if let Some(record) = record {
        session.record = record;
    }
    session
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// `winmakase start`, which watches and says what happens.
    Terminal,
    StartMenu,
    SignIn,
}

/// Runs for as long as the session.
pub fn keep(from: From, without_plugins: bool) -> i32 {
    watch::be_asked_last();
    // With nobody watching, a failure has to be said on the screen.
    let failed = |why: &str, next: Option<WayBack>| {
        if from != From::Terminal {
            let why = format!("Winmakase didn't start: {why}.");
            match next {
                Some(next) => {
                    message::show(&format!("{why}\n\n{}", next.why), Some(&next.command));
                }
                None => message::show(&why, None),
            }
            message::wait();
        }
        DID_NOT_START
    };
    let place = match Place::here() {
        Ok(place) => place,
        Err(why) => return failed(&why, None),
    };
    let log = Log::new(place.log(), false);
    // One from before the task was put over this one, and doesn't know who starts us.
    if from == From::SignIn
        && let Ok(app) = setup::current(&place.data)
        && !process::is_same(&app, &place.app)
    {
        return give_way(&place, &app, &log);
    }
    if from == From::SignIn && !autostart::may_try(&place) {
        log.say("the last starts at sign-in failed, so this one was not tried");
        let next = setup::way_back(&place).unwrap_or_else(|| WayBack {
            why: "To try it and see more, run this in a terminal:".into(),
            command: setup::typed(&place, "start"),
        });
        return failed(
            "it failed at the last sign-ins too, so it was not tried again",
            Some(next),
        );
    }
    // After an update, or when somebody starts another version than the one that runs. That one
    // stays until this one is ready, so that the desktop is without both only for a moment, and
    // not at all when this one can't start.
    let mut asked = None;
    if from != From::SignIn && command::another_runs(&place).is_some() {
        log.say("another version runs, and stays until this one is ready");
        let gave_way = make_ready(&place, &log).and_then(|()| {
            asked = Some(Instant::now());
            command::stop("another version", false)
        });
        if let Err(why) = gave_way {
            log.say(format!("Winmakase didn't start: {why}"));
            return failed(&why, None);
        }
    }
    await_explorer(from, &log);
    match begin(&place, &log, without_plugins, asked, from) {
        Ok(Some((session, watch, away))) => {
            if let Some(said) = autostart::worked(&place) {
                log.say(said);
            }
            if from != From::Terminal {
                if command::first_time(&place) {
                    message::show(&command::know(&place, &session.record), None);
                } else if session.record.no_key {
                    let settings = Settings::read(&place.data).unwrap_or_default();
                    let body = format!(
                        "{} To stop it: {}.",
                        command::without_the_key(settings.taskbar),
                        command::ways_out(&session.record)
                    );
                    session.tell("One way to stop Winmakase is closed", &body);
                }
            }
            stay(session, &watch, away);
            message::wait();
            0
        }
        Ok(None) => {
            if from == From::StartMenu {
                message::show("Winmakase is running already.", None);
                message::wait();
            }
            0
        }
        Err(why) => {
            log.say(format!("Winmakase didn't start: {why}"));
            failed(&why, setup::way_back(&place))
        }
    }
}

/// The version that is set up starts, now and from the next sign-in on.
fn give_way(place: &Place, app: &Path, log: &Log) -> i32 {
    let name = app.file_name().unwrap_or_default().display();
    log.say(format!(
        "{name} is the version that is set up, so that one starts"
    ));
    let program = app.join("winmakase-session.exe");
    let (folder, plain) = (place.starts_in(), Place::plain());
    let started = autostart::hand_to(app)
        .and_then(|()| process::start("keeper", &program, &["sign-in"], &folder, &plain));
    match started {
        Ok(_) => 0,
        Err(why) => {
            log.say(format!("it didn't: {why}"));
            DID_NOT_START
        }
    }
}

/// Nothing is started before Windows has its own taskbar up.
fn await_explorer(from: From, log: &Log) {
    let patience = if from == From::SignIn { 60 } else { 10 };
    let waited = desk::await_explorer(Duration::from_secs(patience));
    if from == From::SignIn
        && let Some(since) = desk::signed_in()
    {
        log.say(format!(
            "started by the sign-in, which is {:.1} s ago",
            since.as_secs_f32()
        ));
    }
    match waited {
        Some(waited) if from == From::SignIn || waited.as_millis() > 100 => log.say(format!(
            "waited {} ms for Windows' own taskbar",
            waited.as_millis()
        )),
        Some(_) => {}
        None => log.say(format!(
            "Windows' own taskbar did not answer within {patience} s"
        )),
    }
}

type Begun = Option<(Session, Watch, Option<Away>)>;

/// The first reason not to start.
fn refuse(place: &Place, settings: &Settings, scope: check::Scope) -> Result<(), String> {
    let mut found = check::look(place, settings).into_iter();
    let no = |finding| match finding {
        Finding::No(why) => Some(why),
        _ => None,
    };
    let why = found
        .find_map(no)
        .or_else(|| check::rights(place, scope).into_iter().find_map(no));
    why.map_or(Ok(()), Err)
}

/// All that this version can do while another one runs. The two big programs run once: Windows
/// loads them, and a virus scanner reads them. Setup has compiled Omarchy's files already, unless a
/// folder was only unpacked, and one that can't load them is found out here. What the window manager
/// says is for `winmakase keys`: it finds the user's own mistakes in the config, and starts with
/// those too.
fn make_ready(place: &Place, log: &Log) -> Result<(), String> {
    let settings = Settings::read(&place.data)?;
    refuse(place, &settings, check::Scope::Full)?;
    place.run(&settings, STAND_IN, &["--check"], 30);
    let ran = place.compile(&settings);
    if ran.code.is_none() {
        // Nothing is wrong with that but the time: the first start does the rest.
        log.say(format!(
            "the bar and menu were not compiled within {COMPILING} s"
        ));
    } else if !ran.well() {
        return Err(format!("the bar and menu can't run here: {}", ran.why()));
    }
    Ok(())
}

/// Nothing when a session runs already. `asked` is when another version was asked to stop, after
/// this one had looked at everything.
fn begin(
    place: &Place,
    log: &Log,
    without_plugins: bool,
    asked: Option<Instant>,
    from: From,
) -> Result<Begun, String> {
    let settings = Settings::read(&place.data)?;
    let file = Session::file(place);
    let keeper = Process::this("keeper").ok_or("this process can't be looked at")?;
    let Some(held) = lock(&Session::lock_file(place), Duration::from_secs(10)) else {
        return Err("another start or stop is at work".into());
    };
    let last = Record::read(&file)?;
    if let Some(last) = &last
        && last.phase == Phase::Running
        && last.keeper.as_ref().is_some_and(Process::alive)
    {
        return Ok(None);
    }
    let mut old = from_record(place, settings.clone(), log.clone(), last);
    if old.leftovers() {
        log.say("the last session was cut off, so what is left of it goes first");
        old.recover();
        if !old.remains().is_empty() {
            return Err(
                "The previous bar or window manager is still running. Restart the PC before starting Winmakase again."
                    .into(),
            );
        }
        if old.record.taskbar.is_some() {
            return Err("the last session could not restore the Windows taskbar settings. Run winmakase stop before starting again".into());
        }
    } else if let Some(last) = &old.record.keeper {
        // It may still show a message, and has the key as long as it does.
        last.end();
    }
    // What an earlier start had to say no longer holds.
    message::close();
    let (watch, key) = Watch::begin(&keeper)?;

    let mut session = Session::new(place.clone(), settings, log.clone());
    session.record.bars = old.record.bars;
    session.without_plugins = without_plugins;
    if !key {
        log.say(command::without_the_key(session.settings.taskbar));
        session.go_without_the_key();
    }
    if asked.is_none() {
        let scope = match from {
            From::SignIn => check::Scope::SignIn,
            From::Terminal | From::StartMenu => check::Scope::Full,
        };
        refuse(&session.place, &session.settings, scope)?;
    }
    let up = catch_unwind(AssertUnwindSafe(|| session.bring_up(keeper, &watch)))
        .unwrap_or_else(|_| Err("the keeper made a mistake".into()))
        .and_then(|away| {
            if let Some(asked) = asked {
                let took = asked.elapsed().as_secs_f32();
                session
                    .log
                    .say(format!("from the other version to this one in {took:.1} s"));
            }
            session.record.phase = Phase::Running;
            session.record.ran = true;
            session.save().map(|()| away)
        });
    let away = match up {
        Ok(away) => away,
        Err(why) => {
            log.say(format!("that failed: {why}"));
            session.take_down(&why);
            watch.done();
            let gone = files::gone(&session.place.app);
            return Err(gone.map_or(why.clone(), |gone| format!("{why}. {gone}")));
        }
    };
    log.say("Running");
    drop(held);
    Ok(Some((session, watch, away)))
}

/// From here to the end of the session, whatever ends it.
fn stay(mut session: Session, watch: &Watch, away: Option<Away>) {
    let ended = catch_unwind(AssertUnwindSafe(|| look_after(&mut session, watch, away)));
    let end = ended.unwrap_or_else(|_| End::Because("the keeper made a mistake".into()));
    let asked = matches!(end, End::Asked(_));
    let died = matches!(end, End::Died(_));
    // Only the keeper that saw the bar come up can take the last measurement.
    // A recovery may read Running long after Explorer has taken the edge back.
    session.remember_bars(&desk::screens());
    let why = match end {
        End::Asked(Why::SignOut) => {
            // Windows may refuse to start the usual helper during sign-out.
            let state = session.colour_state();
            if winmakase_colours::pending(&state)
                && let Err(why) = winmakase_colours::give_back(&state, &mut Default::default())
            {
                session
                    .log
                    .say(format!("  could not restore Windows colours: {why}"));
            }
            let file = Session::file(&session.place);
            let _ = taskbar::put_back(&mut session.record, &file, &session.log);
            let banners = banners::give_back(
                &banners::file(&session.place),
                &session.log,
                banners::When::Stopping,
            );
            session.record.phase = Phase::Stopped;
            session.record.why = "the user signed out".into();
            session.record.ended = say::now();
            let _ = session.save();
            session.log.say("the user signs out");
            if let Err(why) = banners {
                session.log.say(format!(
                    "  Do Not Disturb stays on until the next sign-in: {why}"
                ));
            }
            message::close();
            watch.done();
            return;
        }
        End::Asked(Why::Key) => format!("{} was pressed", watch::KEY),
        End::Asked(Why::ItsKey) => format!("{} was pressed", watch::ITS_KEY),
        End::Asked(Why::Command) => "it was asked to stop".into(),
        End::Because(why) => why,
        End::Died(code) => format!("the window manager ended with {code:#010X}"),
    };
    if asked {
        // Such as how to stop it.
        message::close();
    }
    // Whoever has the lock now is taking the session down already.
    if let Some(_held) = lock(&Session::lock_file(&session.place), Duration::from_secs(60)) {
        session.take_down(&why);
    }
    let trouble = session.record.trouble.join("\n");
    if died {
        // Only now, as a virus scanner ends a program first and then takes its file.
        let gone = files::gone(&session.place.app);
        if let Some(gone) = &gone {
            session.log.say(gone);
        }
        let next = gone.unwrap_or_else(|| command::START_AGAIN.into());
        let (what, more) = if trouble.is_empty() {
            ("so your ordinary desktop is back", String::new())
        } else {
            let more = format!("\n\nNot everything is as it was:\n{trouble}");
            ("and Winmakase has stopped", more)
        };
        message::show(
            &format!("Winmakase's window manager ended unexpectedly, {what}.{more}\n\n{next}."),
            None,
        );
    } else if !trouble.is_empty() {
        message::show(
            &format!("Winmakase has stopped, but not everything is as it was:\n\n{trouble}"),
            None,
        );
    }
    watch.done();
}

enum End {
    Asked(Why),
    Because(String),
    /// The window manager did, with this exit code and unasked.
    Died(u32),
}

/// The window manager's exit code after its own way out. It has that one too when nothing can
/// stop the session, and then there is no keeper to read it.
const LET_GO: u32 = 3;

/// The exit code of a program that Windows ended for a restart or a sign-out.
const BY_WINDOWS: u32 = 0x4001_0004;

/// What a program of ours ended of.
enum Fate {
    ItsOwn,
    /// Windows ended it, and then not itself.
    CalledOff,
    Asked(Why),
}

/// While Windows ends one program after another nothing is started again. We are asked last,
/// so this waits until that has come or is called off.
fn fate(code: u32, watch: &Watch) -> Fate {
    if code != BY_WINDOWS && !watch::windows_is_ending() {
        return Fate::ItsOwn;
    }
    loop {
        if let Some(why) = watch.asked(Duration::from_millis(100)) {
            return Fate::Asked(why);
        }
        if !watch::windows_is_ending() {
            return Fate::CalledOff;
        }
    }
}

fn without_bar(session: &mut Session, away: &mut Option<Away>, why: Option<&str>) {
    session.record.gave_up = true;
    drop(away.take());
    if session.record.taskbar.is_some() {
        taskbar::show(true);
        // Explorer's replies can go through the old bar while it is stuck.
        if why.is_none() {
            let file = Session::file(&session.place);
            let _ = taskbar::put_back(&mut session.record, &file, &session.log);
        }
    }
    let _ = session.save();
    if let Some(why) = why {
        session.log.say(why);
        message::show(
            &format!("{why} Your windows and shortcuts still work."),
            None,
        );
    }
}

fn look_after(session: &mut Session, watch: &Watch, mut away: Option<Away>) -> End {
    let log = session.log.clone();
    let hold = |process: &Option<Process>| process.as_ref().and_then(Process::hold);
    let Some(hypr) = hold(&session.record.hypr) else {
        return End::Because("the window manager ended".into());
    };
    let mut shell = hold(&session.record.shell);
    // Since when the shell that was started again has been awaited, and in how many looks in a
    // row it has answered.
    let mut awaited: Option<Instant> = None;
    let mut answered = 0;
    // It was started because somebody asked for a new one.
    let mut wished = false;
    let mut looked = Instant::now();
    let mut rivals = 0;
    let mut looks = 0u32;
    // Looks and not time: a PC that slept in between has not waited.
    let mut hung = 0;
    let mut pulse = Pulse::begin(session.place.hypr_pipe());
    let mut noted: Option<Instant> = None;
    let mut plugins_off: Option<String> = None;
    // The shell that ended last. The same one again means that no new one has started.
    let mut ended_last = 0;
    // A program of ours that goes, as when a virus scanner takes it, is said once: a menu whose
    // command is gone does nothing and says nothing.
    let app = session.place.app.clone();
    let changes = Changes::of(&app);
    let (mut look_at_files, mut told_of_files) = (true, false);
    let mut absence = explorer::Absence::default();
    let mut explorer = explorer::Known::default();
    // As with the shell: one that ends again and again is left alone.
    let mut explorers = Vec::new();
    let mut banners = Banners::new(&session.place, &session.settings, &log);
    if shell.is_some() {
        banners.look();
    }
    loop {
        let mut handles = vec![
            watch.event(),
            hypr.raw(),
            watch.new_bar_event(),
            watch.cards_event(),
        ];
        handles.extend(shell.as_ref().map(Held::raw));
        handles.extend(changes.as_ref().map(Changes::raw));
        // SAFETY: the handles are open for as long as this waits.
        unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, 1000) };

        if let Some(why) = watch.asked(Duration::ZERO) {
            return End::Asked(why);
        }
        if hypr.ended() {
            let code = hypr.exit_code().unwrap_or_default();
            match fate(code, watch) {
                Fate::ItsOwn => {}
                // A new one would not know which window was on which workspace.
                Fate::CalledOff => {
                    message::show(
                        "Windows ended Winmakase's window manager for a restart that was then called off, so your ordinary desktop is back.\n\nwinmakase start starts it again.",
                        None,
                    );
                    return End::Because(
                        "Windows ended the window manager for a restart that was called off".into(),
                    );
                }
                Fate::Asked(why) => return End::Asked(why),
            }
            if code == 0 {
                return End::Because("the window manager was told to let go".into());
            }
            if code == LET_GO {
                return End::Asked(Why::ItsKey);
            }
            return End::Died(code);
        }
        if watch.cards_come() {
            banners.shell_is_ready();
        }
        look_at_files |= changes.as_ref().is_some_and(Changes::any);
        // A setup that is at work takes every command away for a moment, and puts it back.
        if look_at_files
            && !told_of_files
            && let Some(_held) = lock(&session.place.state("setup-lock"), Duration::ZERO)
        {
            look_at_files = false;
            if let Some(gone) = files::gone(&app) {
                told_of_files = true;
                log.say(&gone);
                message::show(
                    &format!(
                        "A part of Winmakase is missing, so something in it won't work.\n\n{gone}."
                    ),
                    None,
                );
            }
        }
        if looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            looks = looks.wrapping_add(1);
            let is_here = explorer.is_here() || watch::windows_is_ending();
            match absence.look(is_here, Instant::now()) {
                explorer::Due::Nothing => {}
                explorer::Due::Start if may_restart(&mut explorers, say::seconds()) => {
                    match explorer::start() {
                        Ok(new) => {
                            log.say(format!(
                                "Explorer was gone for 5 s, so it was started, process {}",
                                new.id
                            ));
                            session.tell(
                                "Your Windows desktop is back",
                                "Explorer had stopped, and Windows didn't start it again, so Winmakase did.",
                            );
                        }
                        Err(why) => log.say(format!("Explorer is gone and did not start: {why}")),
                    }
                }
                explorer::Due::Start | explorer::Due::GiveUp => {
                    absence.give_up();
                    log.say("Explorer is gone, and stays away");
                    message::show(
                        "Explorer, which shows Windows' desktop and taskbar, has stopped and doesn't stay when Winmakase starts it.\n\nTo start it yourself, press Ctrl+Shift+Esc, choose Run new task and type:",
                        Some("explorer.exe"),
                    );
                }
            }
            if pulse.stopped() {
                message::show(
                    "Winmakase's window manager stopped answering, so your ordinary desktop is back.\n\nwinmakase start starts it again, and winmakase report collects what is needed for a bug report.",
                    None,
                );
                return End::Because("the window manager no longer answered".into());
            }
            let there = session
                .record
                .shell
                .as_ref()
                .filter(|bar| shell.is_some() && bar.alive());
            let hangs = there.is_some_and(|shell| match desk::answers(shell.id, 250) {
                Some(answers) => !answers,
                // With no monitor there is nothing to show.
                None => awaited.is_some() && !desk::screens().is_empty(),
            });
            hung = if hangs { hung + 1 } else { 0 };
            let patience = if awaited.is_some() {
                STARTS_FOR
            } else {
                HANGS_FOR
            };
            if let Some(shell) = there
                && hung >= patience
            {
                hung = 0;
                log.say(format!(
                    "the bar and menu have not answered for {patience} s, so they are ended"
                ));
                shell.end();
            }
            let there = looks
                .is_multiple_of(LOOKS_FOR_RIVALS)
                .then(|| check::rivals(&session.place));
            if there.is_some() && shell.is_some() {
                banners.look();
            }
            // Two looks in a row, because such a program also runs for a moment to pass on a
            // command.
            rivals = match &there {
                Some(there) if there.is_empty() => 0,
                Some(_) => rivals + 1,
                None => rivals,
            };
            if rivals >= 2
                && let Some(there) = there
            {
                let name = there[0].name;
                message::show(
                    &format!(
                        "{name} has started. Two window managers would fight over every window, so Winmakase has stopped."
                    ),
                    None,
                );
                return End::Because(format!(
                    "{name} has started, process {}",
                    there[0].process.id
                ));
            }
        }

        // Whoever asks while one is on its way gets that one.
        if watch.wants_new_bar() && awaited.is_none() {
            log.say("somebody asked for a new bar and menu");
            banners.show("the bar and menu are started anew");
            if let Err(why) = session.quit_shell(watch) {
                if let Some(request) = watch.asked(Duration::ZERO) {
                    return End::Asked(request);
                }
                shell = None;
                without_bar(session, &mut away, Some(&why));
                watch.bar_has_settled();
                continue;
            }
            if std::mem::take(&mut session.record.gave_up) {
                session.record.restarts.clear();
            }
            let new = start_again(session);
            if new.is_none() && shell.is_none() {
                without_bar(session, &mut away, None);
                watch.bar_has_settled();
                continue;
            }
            // Else one that did not start counts as one that ended, below.
            shell = new.or(shell);
            (awaited, answered, wished) = (Some(Instant::now()), 0, true);
            continue;
        }
        let Some(held) = &shell else { continue };
        if !held.ended() {
            // One that hangs isn't asked: that takes 5 s each time, and a look is meant to be a second.
            if let Some(since) = awaited
                && hung == 0
                && session.bars_up()
            {
                let answers = session.shell_answers("ping");
                answered = if answers { answered + 1 } else { 0 };
                // It answers before it has loaded what somebody has added, and that can still end
                // it. A bar that is hidden never says that it is ready.
                if answered >= 3 || answers && session.shell_answers("desktopReady") {
                    log.say(format!(
                        "the bar and menu are back after {} ms",
                        since.elapsed().as_millis()
                    ));
                    awaited = None;
                    wished = false;
                    noted = None;
                    watch.bar_has_settled();
                }
            }
            if noted.is_none_or(|then| then.elapsed() >= Duration::from_secs(300)) {
                noted = Some(Instant::now());
                note_memory(&log, held);
            }
            continue;
        }

        // The shell has ended by itself.
        let code = held.exit_code().unwrap_or_default();
        let was = session.record.shell.as_ref().map_or(0, |shell| shell.id);
        let by_windows = match fate(code, watch) {
            Fate::ItsOwn => false,
            Fate::CalledOff if hypr.ended() => continue,
            Fate::CalledOff => true,
            Fate::Asked(why) => return End::Asked(why),
        };
        let crash = dump(was).map_or(String::new(), |dump| {
            format!(", crash dump {}", dump.display())
        });
        log.say(if by_windows {
            format!(
                "Windows ended the bar and menu, process {was}, for a restart that was called off"
            )
        } else {
            format!("the bar and menu ended, process {was}, exit code {code:#010X}{crash}")
        });
        banners.show("the bar and menu have ended");
        if let Err(why) = session.quit_shell(watch) {
            if let Some(request) = watch.asked(Duration::ZERO) {
                return End::Asked(request);
            }
            shell = None;
            (awaited, wished) = (None, false);
            without_bar(session, &mut away, Some(&why));
            watch.bar_has_settled();
            continue;
        }
        if !by_windows && !may_restart(&mut session.record.restarts, say::seconds()) {
            shell = None;
            without_bar(session, &mut away, None);
            log.say(format!(
                "that was {} times in 10 minutes, so they stay away",
                RESTARTS + 1
            ));
            let plugins = plugins_off.as_ref().map_or(String::new(), |names| {
                format!(" The plugins you added are off now, which didn't help: {names}.")
            });
            let gone = files::gone(&app).map_or(String::new(), |gone| {
                told_of_files = true;
                log.say(&gone);
                format!("\n\n{gone}.")
            });
            message::show(
                &format!(
                    "Winmakase's bar and menu ended {} times in 10 minutes, so they are no longer restarted. Your windows and shortcuts still work.{plugins}{gone}\n\nTo stop Winmakase: {}.",
                    RESTARTS + 1,
                    command::ways_out(&session.record)
                ),
                None,
            );
            (awaited, wished) = (None, false);
            watch.bar_has_settled();
            continue;
        }
        // An update of a plugin asks for a new bar, and then nobody waits for the third time.
        let has_run = std::mem::replace(&mut ended_last, was) != was;
        let now_without =
            has_run && (session.record.restarts.len() == WITHOUT_PLUGINS_FROM || wished);
        wished = false;
        if !by_windows
            && now_without
            && let Some(names) = session.plugins_aside()
        {
            log.say(format!(
                "now without the plugins somebody has added: {names}. {PLUGINS_ARE_OFF}"
            ));
            plugins_off = Some(names);
        }
        // One that did not start is as good as one that ended, and is tried again.
        if let Some(new) = start_again(session) {
            shell = Some(new);
            awaited = Some(Instant::now());
            answered = 0;
        }
    }
}

/// Nothing when it did not start.
fn start_again(session: &mut Session) -> Option<Held> {
    let started = session.start_shell();
    match &started {
        Ok(new) => session.log.say(format!(
            "started them again as process {}, {} of {RESTARTS}",
            new.id,
            session.record.restarts.len()
        )),
        Err(error) => session
            .log
            .say(format!("they could not be started again: {error}")),
    }
    let new = started.ok()?;
    let held = new.hold();
    session.record.shell = Some(new);
    let _ = session.save();
    held
}

/// It grew with every monitor that went away and came back, once.
fn note_memory(log: &Log, shell: &Held) {
    // SAFETY: the structure is as long as it says, and begins with the shorter one.
    let counters = unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let to = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
        if GetProcessMemoryInfo(shell.raw(), to, counters.cb) == 0 {
            return;
        }
        counters
    };
    log.say(format!(
        "the bar and menu have {} MB in memory now, and {} MB of their own, in memory or not",
        counters.WorkingSetSize >> 20,
        counters.PrivateUsage >> 20
    ));
}

/// The dump Windows wrote when the shell crashed. It writes one only where an
/// administrator has asked for them.
fn dump(id: u32) -> Option<PathBuf> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";
    let asked = [format!(r"{KEY}\quickshell.exe"), KEY.to_owned()];
    let asked = asked
        .iter()
        .filter_map(|key| registry::machine_text(key, "DumpFolder"))
        .map(PathBuf::from);
    let usual = std::env::var_os("LOCALAPPDATA").map(|data| PathBuf::from(data).join("CrashDumps"));
    asked
        .chain(usual)
        .map(|folder| folder.join(format!("quickshell.exe.{id}.dmp")))
        .find(|dump| dump.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_that_keeps_dying_is_left_after_five_times_in_ten_minutes() {
        let mut restarts = Vec::new();
        for minute in 0..5 {
            assert!(may_restart(&mut restarts, 1000 + minute * 60));
        }
        assert!(!may_restart(&mut restarts, 1000 + 5 * 60));
        // The first was ten minutes ago, so there is room for one again.
        assert!(may_restart(&mut restarts, 1000 + 600));
        assert!(!may_restart(&mut restarts, 1000 + 601));
    }
}
