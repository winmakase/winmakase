//! Bringing a session up, and taking it down from whatever state it is in.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::banners::{self, Back};
use crate::desk::{self, Screen};
use crate::explorer;
use crate::look;
use crate::patience::{LONGEST, Patience, Verdict, Work};
use crate::place::Place;
use crate::process::{self, Held, Parents, Process};
use crate::record::{Phase, Record};
use crate::say::{self, Log};
use crate::settings::{Settings, Theirs};
use crate::snap;
use crate::taskbar::{self, AUTOHIDE, Away, Back as Bar};
use crate::watch::{self, Watch};

pub struct Session {
    pub place: Place,
    pub settings: Settings,
    pub record: Record,
    pub log: Log,
    /// Start the shell with the plugins that somebody has added switched off.
    pub without_plugins: bool,
    in_use: RefCell<Option<InUse>>,
}

/// Which monitors the window manager uses. The others may be switched off in its config.
struct InUse {
    asked: Instant,
    all: Vec<Screen>,
    used: Vec<Screen>,
}

impl InUse {
    const GOOD_FOR: Duration = Duration::from_secs(10);
}

const HYPR: &str = "winmakase-hypr";
/// Its program.
pub const STAND_IN: &str = r"hypr\winmakase-hypr.exe";
/// And the shell's.
pub const SHELL: &str = r"qs\bin\quickshell.exe";
/// How the stand-in is told that it may move the windows of a real desktop. Without it, it
/// starts in Windows Sandbox and on the rig's test machine only.
const DESK: &str = "--desk";
const KEEPER: &str = "winmakase-session.exe";
/// How the stand-in is told whose end it has to watch for.
const KEPT_BY: &str = "--keeper";
/// What it starts the keeper's program with then.
pub const GONE: &str = "keeper-gone";

/// The word with which the stand-in, on its own way out, has the rest of the session stopped.
pub const LET_GO: &str = "let-go";

/// What `omarchy restart shell` starts the keeper's program with.
pub const NEW_BAR: &str = "restart-bar";
/// The name under which the shell is asked whether it answers. Setup makes it.
pub const ASKS_SHELL: &str = r"cmds\omarchy-shell.exe";

/// What a start waits for, and what to say when it ends meanwhile.
struct Awaited {
    what: &'static str,
    ended: &'static str,
}
const WINDOWS: Awaited = Awaited {
    what: "the window manager",
    ended: "the window manager ended by itself",
};
const BAR: Awaited = Awaited {
    what: "the bar and menu",
    ended: "the bar and menu ended by themselves",
};

/// Where somebody finds them again.
pub const PLUGINS_ARE_OFF: &str =
    "They are off now. Turn them on one at a time in the menu, under Setup > Plugins";

const TICK: Duration = Duration::from_millis(100);

/// The names that the command gives, when it did switch something off.
fn switched_off(ran: &process::Ran) -> Option<String> {
    let names = one_line(&ran.said);
    ran.well().then(|| match &*names {
        "" => "one that has no name".into(),
        _ => names,
    })
}

/// A plugin's own words go into the log and onto the terminal, where some characters do
/// things.
fn one_line(said: &str) -> String {
    let said: String = said
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    said.trim().to_owned()
}

/// Whether the shell's settings have a bar in the place of Omarchy's own.
fn names_own_bar(settings: &str) -> bool {
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap_or_default();
    let bar = settings["bar"]["id"].as_str().unwrap_or_default();
    !matches!(bar, "" | "omarchy.bar")
}

/// What the stand-in writes in its log about the keyboard, once in each start.
const HEARS_KEYS: &str = "keyboard hook on";
const HEARS_NO_KEYS: &str = "no keyboard hook: ";

/// Whether the stand-in hears the keyboard, or why not. Nothing as long as it hasn't said.
fn hears_keys(log: &str) -> Option<Result<(), String>> {
    log.lines().find_map(|line| {
        let why = line.split_once(HEARS_NO_KEYS).map(|(_, why)| why);
        match why {
            Some(why) => Some(Err(why.trim().to_owned())),
            None => line.ends_with(HEARS_KEYS).then_some(Ok(())),
        }
    })
}

/// Whether it came true in this time.
pub(crate) fn within(seconds: u64, mut ok: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        if ok() {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(TICK);
    }
}

impl Session {
    pub fn new(place: Place, settings: Settings, log: Log) -> Self {
        let record = Record {
            app: place.app.clone(),
            ..Record::default()
        };
        Self {
            place,
            settings,
            record,
            log,
            without_plugins: false,
            in_use: RefCell::new(None),
        }
    }

    pub fn file(place: &Place) -> PathBuf {
        place.state("session.json")
    }

    pub fn lock_file(place: &Place) -> PathBuf {
        place.state("lock")
    }

    /// Another program has the last way out. Without it the taskbar is not taken away.
    pub fn go_without_the_key(&mut self) {
        self.record.no_key = true;
        self.settings.taskbar = Theirs::Leave;
    }

    pub fn save(&self) -> Result<(), String> {
        self.record.save(&Self::file(&self.place))
    }

    fn say(&self, text: impl AsRef<str>) {
        self.log.say(text);
    }

    // ---- What runs ----

    /// What the session started, and what that started in turn: everything that runs from
    /// our own programs' folder, began after the session did and isn't somebody's own. The
    /// keeper is not among them, nor are the commands beside it.
    fn ours(&self) -> Vec<Process> {
        let (since, app) = (self.since(), &self.place.app);
        let parents = Parents::now();
        process::all()
            .into_iter()
            .filter(|p| p.started >= since && process::is_below(&p.path, app))
            .filter(|p| p.path.parent() != Some(app) && !is_somebodys(p, &parents, app))
            .filter(Process::may_be_ended)
            .collect()
    }

    /// The one that is written down, and one that nobody wrote down but that has started
    /// what is there.
    pub fn keepers(&self) -> Vec<Process> {
        let mut all: Vec<Process> = self.record.keeper.iter().cloned().collect();
        let parents = Parents::now();
        let above = self.ours().into_iter().filter_map(|p| parents.of(&p));
        all.extend(above.filter(|p| is_keeper(p, &self.place.app)));
        all.sort_by_key(|p| p.id);
        all.dedup_by_key(|p| p.id);
        all.retain(|p| p.id != std::process::id());
        all
    }

    fn since(&self) -> u64 {
        let keeper = self.record.keeper.as_ref();
        keeper.map_or(0, |keeper| keeper.started)
    }

    /// What an earlier session has left because nobody could end it. This one runs well
    /// beside it, but nobody can replace or delete its files.
    pub fn stuck(&self) -> Vec<Process> {
        let since = self.since();
        let mut found = process::named(&[HYPR, "quickshell"]);
        found.retain(|p| p.started < since && process::is_below(&p.path, &self.place.app));
        let parents = Parents::now();
        found.retain(|p| !is_somebodys(p, &parents, &self.place.app));
        found
    }

    fn ours_named(&self, name: &str) -> Option<Process> {
        self.ours().into_iter().find(|process| process.role == name)
    }

    pub fn start_shell(&self) -> Result<Process, String> {
        watch::no_cards_yet();
        let config = self.place.omarchys_shell();
        // Its detailed log has every window title, notification and typed reply in it. Said
        // either way, as builds of the shell differ in what they do unasked.
        let detailed = if self.settings.full_logs {
            "--no-detailed-logs=false"
        } else {
            "--no-detailed-logs"
        };
        process::start(
            "bar and menu",
            &self.place.shell(),
            &["--no-color", detailed, "-n", "-p", &config],
            &self.place.starts_in(),
            &self.place.session(&self.settings),
        )
    }

    fn start_hypr(&self) -> Result<Process, String> {
        // The keeper starts it, and it starts `GONE` when the keeper ends.
        let keeper = std::process::id().to_string();
        let arguments = [KEPT_BY, &keeper, DESK];
        process::start(
            "window manager",
            &self.place.app.join(STAND_IN),
            &arguments,
            &self.place.starts_in(),
            &self.place.session(&self.settings),
        )
    }

    fn ask_hypr(&self, arguments: &[&str]) -> process::Ran {
        self.place
            .run(&self.settings, r"hypr\hyprctl.exe", arguments, 5)
    }

    /// A card, as every notification in the session. Nothing when the shell isn't there.
    pub fn tell(&self, headline: &str, body: &str) {
        let program = r"cmds\omarchy-notification-send.exe";
        let ran = self
            .place
            .run(&self.settings, program, &[headline, body], 3);
        if !ran.well() {
            self.say(format!("  a card could not be shown: {}", ran.why()));
        }
    }

    /// Whether it says yes to "ping", which it does before all of it is loaded, or to
    /// "desktopReady".
    pub fn shell_answers(&self, asked: &str) -> bool {
        let ran = self
            .place
            .run(&self.settings, ASKS_SHELL, &["shell", asked], 5);
        ran.well() && ["ok", "pong", "true"].contains(&ran.said.trim())
    }

    /// Switch off every plugin that somebody has added, and give their names. Nothing when
    /// none was on. The shell must not run: it would write its settings over ours. The
    /// command also has the shell show a card with the names, once it is up.
    pub fn plugins_aside(&self) -> Option<String> {
        let program = r"cmds\winmakase-omarchy.exe";
        let ran = self
            .place
            .run(&self.settings, program, &["plugins-aside"], 20);
        let names = switched_off(&ran);
        if names.is_none() && !(ran.code == Some(1) && ran.said.is_empty()) {
            self.say(format!(
                "  the plugins could not be switched off: {}",
                one_line(&ran.why())
            ));
        }
        names
    }

    /// Whether there is a bar on every monitor that is there now.
    pub fn bars_up(&self) -> bool {
        self.without_bar().is_empty()
    }

    /// The monitors that have none and should. A bar that somebody chose in the place of
    /// Omarchy's is there when the shell shows anything. The window manager is asked for those it uses
    /// only when one is missing, and not again for the same ones within ten seconds.
    pub fn without_bar(&self) -> Vec<Screen> {
        if self.bar_hidden() {
            return Vec::new();
        }
        let shell = self.record.shell.as_ref();
        let shown = shell.map_or(Vec::new(), |shell| desk::shown_by(shell.id));
        let now = desk::screens();
        // It may float, be a short one, or be on one monitor only, and whoever chose it knows.
        if self.own_bar() {
            return if shown.is_empty() { now } else { Vec::new() };
        }
        let mut without = desk::without_bar(&now, &shown);
        if without.is_empty() {
            return without;
        }
        let mut last = self.in_use.borrow_mut();
        let same = |all: &[Screen]| all.iter().map(Screen::at).eq(now.iter().map(Screen::at));
        let fresh = |known: &&InUse| known.asked.elapsed() < InUse::GOOD_FOR && same(&known.all);
        if last.as_ref().filter(fresh).is_none() {
            let answer = self.ask_hypr(&["-j", "monitors"]);
            let used = desk::in_list(&now, &answer.said).filter(|_| answer.well());
            *last = Some(InUse {
                asked: Instant::now(),
                used: used.unwrap_or_else(|| now.clone()),
                all: now,
            });
        }
        let used = last.iter().flat_map(|known| &known.used);
        let used: Vec<_> = used.map(Screen::at).collect();
        without.retain(|screen| used.contains(&screen.at()));
        without
    }

    /// "Hide Bar" in Omarchy's menu leaves this file, also for the next start.
    fn bar_hidden(&self) -> bool {
        let flag = r".local\state\omarchy\toggles\bar-off";
        self.place.home().join(flag).exists()
    }

    fn own_bar(&self) -> bool {
        let settings = self.place.home().join(r".config\omarchy\shell.json");
        std::fs::read_to_string(settings).is_ok_and(|settings| names_own_bar(&settings))
    }

    // ---- Up ----

    /// Everything from a bare desktop to a running session. On an error the caller
    /// takes it all down again.
    pub fn bring_up(&mut self, keeper: Process, watch: &Watch) -> Result<Option<Away>, String> {
        self.record = Record {
            phase: Phase::Starting,
            app: self.place.app.clone(),
            began: say::now(),
            keeper: Some(keeper),
            no_key: self.record.no_key,
            ..Record::default()
        };
        self.save()?;

        self.say("write down how the desktop is now");
        self.record.screens = desk::screens();
        self.record.windows = desk::windows().into_iter().filter(|w| !w.hidden).collect();
        self.save()?;
        self.say(format!(
            "  reserved {}; {} windows",
            desk::say_edges(&self.record.screens),
            self.record.windows.len()
        ));
        self.place.lay_out(&self.settings)?;
        if let Some(theme) = self.place.has_pictures_now() {
            let program = r"cmds\omarchy-theme-set.exe";
            let set = self.place.run(&self.settings, program, &[&theme], 60);
            self.log.say(if set.well() {
                format!("{theme} has pictures now, in place of the one that was drawn")
            } else {
                format!(
                    "the pictures of {theme} could not be laid in: {}",
                    set.why()
                )
            });
        }
        let menu = self.place.run(
            &self.settings,
            r"cmds\winmakase-omarchy.exe",
            &["build-menu"],
            30,
        );
        if !menu.well() {
            return Err(format!("the menu could not be built: {}", menu.why()));
        }
        self.go_on(watch)?;

        // The bar and menu find their own parts with bash, and come up empty without it. So it
        // goes to the home, and starts a second one of itself, as every script does.
        let (place, settings) = (self.place.clone(), self.settings.clone());
        let bash = std::thread::spawn(move || {
            let line = "cd && found=$(type -P omarchy-theme-set)";
            place.run(&settings, r"git\usr\bin\bash.exe", &["-c", line], 60)
        });

        self.say("start the window manager");
        let hypr = self.start_hypr()?;
        self.record.hypr = Some(hypr.clone());
        self.save()?;
        let mut unused = None;
        self.wait_for(watch, &hypr, &WINDOWS, || {
            unused = self.unused();
            unused.is_some()
        })?;
        match unused {
            None => return Err("the window manager does not answer".into()),
            Some(unused) if unused.is_empty() => {}
            Some(unused) => {
                let names = desk::names(&unused);
                self.say(format!("  it doesn't use {names}, so that gets no bar"));
            }
        }
        // Everything here is done with keys, and nothing has been taken away yet.
        let file = self.place.data.join(r"run\hypr\winmakase\hyprland.log");
        let mut hears = None;
        self.wait_for(watch, &hypr, &WINDOWS, || {
            hears = hears_keys(&std::fs::read_to_string(&file).unwrap_or_default());
            hears.is_some()
        })?;
        let hears = hears.unwrap_or_else(|| Err("it didn't say whether it does".into()));
        if let Err(why) = hears {
            return Err(format!(
                "the window manager doesn't hear the keyboard ({why}), so none of its keys would work"
            ));
        }
        let bash = bash.join().unwrap_or_default();
        if !bash.well() {
            return Err(format!(
                "bash doesn't work here, and the bar and menu need it: {}",
                bash.why()
            ));
        }

        match snap::off() {
            Ok(true) => self.say("Windows' own snapping is off"),
            Ok(false) => {}
            Err(why) => self.say(format!("Windows' own snapping stays as it is: {why}")),
        }
        let away = match self.settings.taskbar {
            Theirs::Hide => self.hide_taskbar()?,
            Theirs::Leave => None,
        };
        if away.is_none() {
            self.record.bare = self.record.screens.clone();
        }

        if self.without_plugins {
            self.say(match self.plugins_aside() {
                Some(names) => format!("without the plugins you added: {names}. {PLUGINS_ARE_OFF}"),
                None => "no plugin that you added is on".into(),
            });
        }
        // On Linux this folder is gone after every sign-out. Here every shell's log stayed.
        if !self.settings.full_logs {
            let _ = std::fs::remove_dir_all(self.place.data.join(r"run\quickshell"));
        }
        if let Err(why) = self.bring_up_shell(watch) {
            self.go_on(watch)?;
            if !hypr.alive() || watch::windows_is_ending() {
                return Err(why);
            }
            // One of the plugins may be what keeps it from coming up.
            self.quit_shell(self.shell_hangs());
            let Some(names) = self.plugins_aside() else {
                return Err(why);
            };
            self.say(format!("  that failed: {why}"));
            self.say(format!(
                "once more without the plugins you added: {names}. {PLUGINS_ARE_OFF}"
            ));
            self.bring_up_shell(watch).map_err(|why| {
                format!("{why}, also without the plugins you added, which are off now: {names}")
            })?;
        }
        self.say(format!("  reserved {}", desk::say_edges(&desk::screens())));
        Ok(away)
    }

    fn go_on(&self, watch: &Watch) -> Result<(), String> {
        match watch.asked(Duration::ZERO) {
            Some(_) => Err("it was asked to stop before it was up".to_owned()),
            None => Ok(()),
        }
    }

    /// Until `ok`, for as long as the program does something, however long that takes. False
    /// when it is there and does nothing.
    fn wait_for(
        &self,
        watch: &Watch,
        program: &Process,
        awaited: &Awaited,
        mut ok: impl FnMut() -> bool,
    ) -> Result<bool, String> {
        let held = program.hold();
        let work = || held.as_ref().map_or_else(Work::default, Held::work);
        let mut patience = Patience::new(Instant::now(), work());
        let what = awaited.what;
        loop {
            self.go_on(watch)?;
            if !program.alive() {
                return Err(awaited.ended.into());
            }
            if ok() {
                return Ok(true);
            }
            match patience.judge(Instant::now(), work()) {
                Verdict::Wait => {}
                Verdict::StillWaiting(since, lately) => self.say(format!(
                    "  waiting for {what} for {} s now. In the last ten: {lately}",
                    since.as_secs()
                )),
                Verdict::DoesNothing => return Ok(false),
                Verdict::TooLong => {
                    return Err(format!(
                        "after {} minutes {what} were still at work and not up",
                        LONGEST.as_secs() / 60
                    ));
                }
            }
            std::thread::sleep(TICK);
        }
    }

    /// The bar and the menu, until they can be seen. Windows may give the bar its room later, or
    /// take it for 0.2 s when Explorer looks at its edges once more. The bar sees to that by
    /// itself, so nobody waits for it.
    fn bring_up_shell(&mut self, watch: &Watch) -> Result<(), String> {
        self.say("start the bar and the menu");
        let shell = self.start_shell()?;
        self.record.shell = Some(shell.clone());
        self.save()?;
        let wait = |ok: &dyn Fn() -> bool| self.wait_for(watch, &shell, &BAR, ok);
        if !wait(&|| self.shell_answers("ping"))? {
            return Err("the bar and menu did not answer, and were doing nothing".into());
        }
        // Without Direct3D the shell runs and answers, and has its window only for a moment. So
        // this looks twice.
        let twice = || {
            self.bars_up() && {
                std::thread::sleep(Duration::from_secs(1));
                self.bars_up()
            }
        };
        if !wait(&twice)? {
            let edges = desk::say_edges(&desk::screens());
            return Err(if desk::shown_by(shell.id).is_empty() {
                "the bar and menu run, but show nothing. A graphics driver that fails can do that"
                    .into()
            } else {
                let names = desk::names(&self.without_bar());
                format!("there is no bar on {names}, where the edges are {edges}")
            });
        }
        Ok(())
    }

    /// Before our bar is there. Explorer works out anew what is free when its taskbar
    /// goes, and that can take the room of a bar that has some already.
    fn hide_taskbar(&mut self) -> Result<Option<Away>, String> {
        let before = desk::screens();
        let file = Self::file(&self.place);
        let hidden = taskbar::hide(&mut self.record, &file, &self.place.app, &self.log);
        let away = match hidden {
            Ok(away) => away,
            Err(error) => {
                self.say(format!("the taskbar stays, because {error}"));
                taskbar::put_back(&mut self.record, &file, &self.log)?;
                return Ok(None);
            }
        };
        // Somebody may have it out of the way already.
        if self.record.taskbar.is_some_and(|was| was & AUTOHIDE == 0) {
            within(3, || desk::screens() != before);
        }
        self.record.bare = desk::settled_screens(Duration::from_millis(200));
        self.say(format!(
            "the Windows taskbar is out of the way: {}",
            desk::say_edges(&self.record.bare)
        ));
        Ok(Some(away))
    }

    /// The monitors that the window manager leaves alone, as they are switched off in its config.
    /// That can be all there are, when a KVM switch is on the other computer. Nothing as long
    /// as it doesn't answer: it does once it has looked at every monitor.
    fn unused(&self) -> Option<Vec<Screen>> {
        let answer = self.ask_hypr(&["-j", "monitors"]);
        let mut all = desk::screens();
        let used = desk::in_list(&all, &answer.said).filter(|_| answer.well())?;
        all.retain(|screen| !used.contains(screen));
        Some(all)
    }

    // ---- Down ----

    /// Take down whatever there is and put Windows back. Every part looks at what is
    /// there now, and none keeps the others from being done. The caller has the lock.
    /// True when nothing is left.
    pub fn take_down(&mut self, why: &str) -> bool {
        self.record.phase = Phase::Stopping;
        self.record.trouble.clear();
        if self.record.why.is_empty() {
            self.record.why = why.to_owned();
        }
        self.keep();
        self.say(format!("putting everything back: {}", self.record.why));

        // First of all, so that nothing is started again. One that is just ending gets
        // the time for it.
        for keeper in self.keepers() {
            if !keeper.goes_within(3) {
                self.end(&keeper);
            }
        }
        // Where our bars have room, before Windows' taskbar has its own again.
        let strips = desk::strips(&desk::screens(), &self.record.bare);
        // At once, as it is what somebody waits for. Every word to Explorer goes through our shell
        // while that runs. One that hangs keeps it, and then the taskbar hides by itself until
        // the shell has ended, below.
        if self.record.taskbar.is_some() {
            taskbar::show(true);
        }
        let hangs = self.shell_hangs();
        let mut told = false;
        if !hangs {
            match taskbar::put_back_early(&self.record) {
                Ok(Bar::WasNotOurs) => {}
                Ok(_) => {
                    told = true;
                    self.say("the Windows taskbar is as it was");
                }
                Err(why) => self.say(format!("  the Windows taskbar has to wait: {why}")),
            }
        }
        if let Err(why) = self.banners_back() {
            self.say(format!(
                "  Windows' notification banners have to wait: {why}"
            ));
        }

        match snap::give_back() {
            Ok(true) => self.say("Windows snaps as before"),
            Ok(false) => {}
            Err(why) => self.say(format!(
                "  Windows' own snapping has to wait for the next sign-in: {why}"
            )),
        }

        let mut open = self.record.windows.clone();
        if let Some(hypr) = self.ours_named(HYPR) {
            let mut exits = false;
            self.say("ask the window manager to give every window back and exit");
            // One that has just started doesn't listen yet, and one that hangs never does.
            // Its command says no at once in the first case and waits in the second.
            let mut answer = process::Ran::default();
            within(4, || {
                answer = self.ask_hypr(&["-j", "clients"]);
                answer.code.is_none() || answer.well() || !hypr.alive()
            });
            if answer.well() {
                open.extend(clients(&answer.said));
                answer = self.ask_hypr(&["dispatch", "hl.dsp.exit()"]);
                exits = answer.well();
            }
            if !exits && hypr.alive() {
                self.say(format!("  it does not listen: {}", answer.why()));
            }
            if !hypr.goes_within(if exits { 10 } else { 0 }) {
                self.end(&hypr);
                hypr.goes_within(3);
            }
        }
        // Only now. With the bar gone first, the window manager would move every tile into
        // its room, and the next start would move them back.
        self.quit_shell(hangs);
        self.say("  the bar and menu are gone. Now what they had started");
        process::all_go_within(&self.ours(), 2);
        let left = || self.remains();
        for process in left() {
            self.end(&process);
        }
        within(5, || left().is_empty());
        let still = left();
        if still.is_empty() {
            self.say("  nothing of ours runs any more");
        } else {
            self.trouble(format!("still running: {}", process::list(&still)));
        }

        self.explorer_back();
        let mut why = String::new();
        if !within(5, || {
            self.taskbar_back(told).map_err(|error| why = error).is_ok()
        }) {
            self.trouble(format!("the Windows taskbar may not be as it was: {why}"));
        }
        if !within(5, || {
            self.banners_back().map_err(|error| why = error).is_ok()
        }) {
            self.trouble(format!(
                "Windows may still be in its Do Not Disturb, which you can turn off in Settings > System > Notifications: {why}"
            ));
        }

        // Nobody may be left who would make a see-through window whole again: a restart that is
        // called off ends the stand-in at once.
        // Not where no stand-in has ever run.
        let faded = desk::made_see_through();
        if self.place.home().join(r".local\state\winmakase").is_dir() {
            // Looked at just before and just after, so that the log shows who did it.
            let now = desk::see_through(&faded).len();
            self.say(format!("  see-through now: {now} windows"));
            if let Some(why) = self.give_back(STAND_IN, "--give-back") {
                self.trouble(format!(
                    "windows may still be see-through, or have our line around them: {why}"
                ));
            }
        }
        // Windows' setting for light and dark programs, which follows the theme. The command that
        // changes it writes down what the user had.
        if look::file(&self.place).exists()
            && let Some(why) = self.give_back(r"cmds\winmakase-omarchy.exe", "give-back")
        {
            self.trouble(format!(
                "Windows' programs may still be light or dark as our theme was: {why}"
            ));
        }

        let before = self.record.screens.clone();
        if !within(10, || !desk::strip_left(&desk::screens(), &before, &strips)) {
            self.trouble(format!(
                "there is still room reserved for a bar: {}, and it was {}",
                desk::say_edges(&desk::screens()),
                desk::say_edges(&before)
            ));
        }
        within(8, || desk::lost(&open).is_empty());
        let lost = desk::lost(&open);
        for window in &lost {
            self.trouble(format!("a window of {} is still hidden", whose(window)));
        }
        within(3, || desk::see_through(&faded).is_empty());
        let see_through = desk::see_through(&faded);
        for window in &see_through {
            self.trouble(format!(
                "a window of {} is still see-through",
                whose(window)
            ));
        }
        // Every answer in one line, for whoever reads the log later.
        let word = |state: Option<u32>| state.map_or("left alone", taskbar::say_state);
        let taskbar = match self.record.taskbar {
            Some(_) => "not back",
            None => word(self.record.taskbar_left),
        };
        self.say(format!(
            "looked at, as {}: programs of ours {}; taskbar {taskbar}, it was {}; room {}, it was {}; of {} windows {} hidden or off the screen, {} see-through",
            self.record.why,
            still.len(),
            word(self.record.taskbar_found),
            desk::say_edges(&desk::screens()),
            desk::say_edges(&before),
            open.len(),
            lost.len(),
            see_through.len()
        ));

        self.record.phase = Phase::Stopped;
        self.record.ended = say::now();
        self.keep();
        let whole = self.record.trouble.is_empty();
        self.say(if whole {
            // What was looked at and no more: a window's place and size were not.
            "Stopped. Nothing of Winmakase runs any more, and every window can be seen. They keep the place and size they had in it."
        } else {
            "Stopped, but for the trouble above"
        });
        whole
    }

    /// From Explorer itself, now that our shell has gone. `told` is whether it said so before,
    /// through the shell.
    fn taskbar_back(&mut self, told: bool) -> Result<(), String> {
        let back = taskbar::put_back(&mut self.record, &Self::file(&self.place), &self.log)?;
        match (back, told) {
            (Bar::IsNow, true) => {
                self.say("the Windows taskbar had changed again, and is as it was now")
            }
            (Bar::IsNow | Bar::WasThere, false) => self.say("the Windows taskbar is as it was"),
            (Bar::WasThere, true) | (Bar::WasNotOurs, _) => {}
        }
        Ok(())
    }

    fn banners_back(&self) -> Result<(), String> {
        match banners::give_back(&banners::file(&self.place))? {
            Back::WasNotOurs => {}
            Back::AsItWas => self.say("Windows shows its notification banners again"),
            Back::Changed => self.say("Windows' Do Not Disturb stays as somebody has set it since"),
        }
        Ok(())
    }

    /// Only Explorer can show a window that was hidden, and gives back the room of a bar.
    /// Windows starts it again when it crashes, but not after two crashes within seconds.
    fn explorer_back(&self) {
        if watch::windows_is_ending() {
            return;
        }
        if !explorer::is_here() {
            self.say("Explorer is gone, and everything needs it back");
            if !within(explorer::PATIENCE.as_secs(), explorer::is_here) {
                match explorer::start() {
                    Ok(new) => self.say(format!("  it was started, process {}", new.id)),
                    Err(why) => return self.say(format!("  it did not start: {why}")),
                }
            }
        }
        if !within(20, || !desk::taskbars().is_empty()) {
            self.say("  Explorer has no taskbar yet");
        }
    }

    /// Have one of our programs put right what is left of one that is gone: the stand-in's makes
    /// whole what was see-through or has our line around it. It needs nothing else of ours. Says
    /// what went wrong.
    fn give_back(&self, program: &str, how: &str) -> Option<String> {
        let ran = self.place.run(&self.settings, program, &[how], 10);
        let said = ran.said.trim();
        self.say(format!("  {program} {how}: {}", ran.why()));
        match ran.code {
            Some(0) => None,
            Some(_) if !said.is_empty() => Some(said.to_owned()),
            _ => Some(ran.why()),
        }
    }

    fn end(&self, process: &Process) {
        self.say(format!("  ending {process}, which is still there"));
        process.end();
    }

    fn trouble(&mut self, what: String) {
        self.say(format!("  TROUBLE: {what}"));
        self.record.trouble.push(what);
    }

    /// Whether nothing comes back from it. On a busy PC it may stand still for a moment.
    pub fn shell_hangs(&self) -> bool {
        let shell = self.record.shell.as_ref().filter(|shell| shell.alive());
        shell.is_some_and(|shell| desk::answers(shell.id, 2000) == Some(false))
    }

    /// One that hangs would never hear that it is to quit.
    pub fn quit_shell(&self, hangs: bool) {
        let Some(shell) = self.record.shell.clone().filter(Process::alive) else {
            return;
        };
        let patience = if hangs {
            self.say("the bar and menu did not answer for 2 s, so they are not asked to quit");
            0
        } else {
            self.say("ask the bar and menu to quit");
            let config = self.place.omarchys_shell();
            let quit = ["kill", "-p", &config, "--any-display"];
            let heard = self.place.run(&self.settings, SHELL, &quit, 8).well();
            if heard { 8 } else { 1 }
        };
        if !shell.goes_within(patience) {
            self.end(&shell);
            shell.goes_within(3);
        }
    }

    /// Save, and go on without it if that fails.
    fn keep(&self) {
        if let Err(error) = self.save() {
            self.say(format!("  could not write that down: {error}"));
        }
    }

    /// Our programs that are there although nothing runs. A keeper that has finished and
    /// still shows its message is nothing to clear up.
    pub fn remains(&self) -> Vec<Process> {
        [self.ours(), self.stuck()].concat()
    }

    /// Whether anything of a session is there, written down or not.
    pub fn leftovers(&self) -> bool {
        !self.record.is_over()
            || self.record.taskbar.is_some()
            || banners::file(&self.place).exists()
            || !self.remains().is_empty()
    }
}

fn is_keeper(process: &Process, app: &Path) -> bool {
    process::is_same(&process.path, &app.join(KEEPER))
}

/// Whether somebody started this program of ours for themselves, in a terminal or from
/// Explorer: the nearest one above it that still runs isn't ours. Above what a session has
/// started are its own programs, up to the keeper, or nobody. A bash gives its place to what it
/// starts, so a program that somebody's own bash runs has nobody above it either, and counts
/// as the session's.
pub fn is_somebodys(process: &Process, parents: &Parents, app: &Path) -> bool {
    let mut at = process.clone();
    while let Some(above) = parents.of(&at) {
        if !process::is_below(&above.path, app) {
            return true;
        }
        if is_keeper(&above, app) {
            return false;
        }
        at = above;
    }
    false
}

/// The program a window belongs to, without its title.
fn whose(window: &desk::Window) -> String {
    let program = Process::look(window.process, "").map(|process| process.path);
    let program = program.as_deref().and_then(|path| path.file_name());
    let program = program.unwrap_or_default().display();
    format!("{program} (process {})", window.process)
}

/// The windows in the stand-in's own list. Some of them came after ours was written.
fn clients(said: &str) -> Vec<desk::Window> {
    let clients: Vec<serde_json::Value> = serde_json::from_str(said).unwrap_or_default();
    let one = |client: &serde_json::Value| {
        let address = client["address"].as_str()?.trim_start_matches("0x");
        Some(desk::Window {
            handle: i64::from_str_radix(address, 16).ok()?,
            process: client["pid"].as_u64()? as u32,
            hidden: false,
        })
    };
    clients.iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_knows_every_word_that_it_is_started_with() {
        // One it doesn't know ends it at once, and nobody has a desktop. That it wants to be
        // told of a real one no Sandbox shows.
        let main = Path::new(env!("CARGO_MANIFEST_DIR")).join("../winmakase-hypr/src/main.rs");
        let main = std::fs::read_to_string(main).unwrap();
        for word in [KEPT_BY, DESK, "--check", "--press"] {
            assert!(main.contains(&format!("\"{word}\" =>")), "{word}");
        }
    }

    #[test]
    fn the_stand_ins_word_on_the_keyboard_is_understood() {
        let said = |line: &str| hears_keys(&format!("     0.002 ready\n     0.021 {line}\n"));
        assert_eq!(said(HEARS_KEYS), Some(Ok(())));
        let refused = said(
            "ERROR no Super key works, Windows gives us no keyboard hook: Not enough memory (os error 8)",
        );
        assert_eq!(refused, Some(Err("Not enough memory (os error 8)".into())));
        assert_eq!(said("the config changed on disk"), None);
        // It hears the mouse as well, and every key works without that.
        let mouse = "ERROR Super and the mouse do nothing, Windows gives us no hook for it: Not enough memory (os error 8)";
        assert_eq!(said(mouse), None);
        // These are its words, so they have to be in its source.
        let hook = Path::new(env!("CARGO_MANIFEST_DIR")).join("../winmakase-hypr/src/hook.rs");
        let hook = std::fs::read_to_string(hook).unwrap();
        assert!(hook.contains(&format!("\"{HEARS_KEYS}\"")));
        let (no_keys, ends) = HEARS_NO_KEYS.split_at(HEARS_NO_KEYS.len() - 2);
        assert_eq!(ends, ": ");
        assert!(hook.contains(&format!("{no_keys}\"")) && hook.contains("{what}: {error}"));
    }

    #[test]
    fn only_a_bar_that_somebody_chose_may_have_no_room() {
        assert!(names_own_bar(
            r#"{"bar": {"id": "alice.island", "position": "top"}}"#
        ));
        // Omarchy's by its name or by none, as its own settings have it, and a file cut short.
        for bar in [r#"{"id": "omarchy.bar"}"#, r#"{"id": ""}"#, "{}"] {
            assert!(!names_own_bar(&format!(r#"{{"bar": {bar}}}"#)), "{bar}");
        }
        assert!(!names_own_bar(r#"{"bar": {"id": "alice.isl"#));
    }

    #[test]
    fn plugins_count_as_off_only_when_the_command_says_so() {
        let ran = |code, said: &str| process::Ran {
            code,
            said: said.into(),
        };
        let off = |code, said: &str| switched_off(&ran(code, said));
        assert_eq!(off(Some(0), "Dock, My Bar"), Some("Dock, My Bar".into()));
        // A name that would clear the terminal, and one that would write a line of its own.
        let names = off(Some(0), "\u{1b}[2JDock\r\nstarted").unwrap();
        assert!(!names.contains(char::is_control) && names.contains("Dock"));
        assert!(off(Some(0), "").is_some());
        // None was on, it couldn't, and it took too long: a second start would be the same.
        assert_eq!(off(Some(1), ""), None);
        assert_eq!(off(Some(1), "shell.json: access denied"), None);
        assert_eq!(off(None, "Dock"), None);
    }

    /// This test starts itself, that one starts itself once more and ends, as a bash does that
    /// gives its place to another program.
    #[test]
    fn what_a_session_started_is_told_from_what_somebody_started() {
        const STAGE: &str = "WINMAKASE_TEST_ABOVE";
        let this = std::env::current_exe().unwrap();
        let temp = std::env::temp_dir();
        let next = |stage: String| {
            let mut all: process::Environment = std::env::vars()
                .filter(|(name, _)| !name.starts_with('='))
                .collect();
            all.insert(STAGE.into(), stage);
            let only = [
                "--exact",
                "session::tests::what_a_session_started_is_told_from_what_somebody_started",
            ];
            process::start("test", &this, &only, &temp, &all).unwrap()
        };
        match std::env::var(STAGE) {
            Ok(stage) if stage.is_empty() => {
                return std::thread::sleep(Duration::from_secs(20));
            }
            Ok(file) => {
                let last = toml::to_string(&next(String::new())).unwrap();
                return std::fs::write(file, last).unwrap();
            }
            Err(_) => {}
        }
        let app = this.parent().unwrap();
        let file = temp.join(format!("winmakase-above-{}", std::process::id()));
        assert!(next(file.display().to_string()).goes_within(20));
        let last: Process = toml::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(last.alive() && !is_somebodys(&last, &Parents::now(), app));
        last.end();
        // One whose own parents run, up to whoever runs the tests.
        let one = next(String::new());
        assert!(is_somebodys(&one, &Parents::now(), app));
        one.end();
    }
}
