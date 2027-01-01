//! Bringing a session up, and taking it down from whatever state it is in.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::banners::{self, Back};
use crate::desk::{self, Screen};
use crate::explorer;
use crate::patience::{LONGEST, Patience, Verdict, Work};
use crate::place::Place;
use crate::process::{self, Held, Parents, Process};
use crate::record::{Phase, Record};
use crate::say::{self, Log};
use crate::settings::{Settings, Theirs};
use crate::snap;
use crate::stop::{Outcome, Save, Stop};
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
    manager: Option<Held>,
    bar: Option<(Held, Stop)>,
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

const BAR_LIMIT: Duration = Duration::from_secs(10);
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

fn same_screen(a: &Screen, b: &Screen) -> bool {
    a.name == b.name && (a.width, a.height, a.dpi) == (b.width, b.height, b.dpi)
}

/// Only Omarchy knows how to size a themed bar. Until we see one, use the
/// default height from the bundled Style.qml at this screen's scale.
fn thickness(on: &Screen, edge: usize, bars: &[Screen], default: i32) -> i32 {
    let known = bars.iter().filter(|b| b.dpi > 0 && b.edges[edge] > 0);
    let (size, dpi) = known
        .max_by_key(|b| (same_screen(b, on), b.dpi == on.dpi))
        .map_or((default, 96), |b| (b.edges[edge], b.dpi));
    let now = if on.dpi == 0 { 96 } else { on.dpi };
    (f64::from(size) * f64::from(now) / f64::from(dpi)).round() as i32
}

/// No prediction for a replacement bar. It may float, or cover only some screens.
fn omarchy_edge(settings: &str) -> Option<usize> {
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap_or_default();
    let bar = settings["bar"]["id"].as_str().unwrap_or_default();
    if !matches!(bar, "" | "omarchy.bar") {
        return None;
    }
    Some(match settings["bar"]["position"].as_str() {
        Some("left") => 0,
        Some("right") => 2,
        Some("bottom") => 3,
        _ => 1,
    })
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
            manager: None,
            bar: None,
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

    pub fn keeper(&self) -> Option<Process> {
        let keeper = self.record.keeper.as_ref()?;
        (is_keeper(keeper, &self.place.app) && keeper.watch().is_some()).then(|| keeper.clone())
    }

    /// A cut-off launch can be reclaimed by its recorded birth and the installed
    /// path of its role. A command run from our folder proves neither.
    fn recorded(&self, which: &Option<Process>, program: &str) -> Option<Process> {
        let part = which.as_ref()?;
        let keeper = self.record.keeper.as_ref()?;
        (is_keeper(keeper, &self.place.app)
            && part.started >= keeper.started
            && process::is_same(&part.path, &self.place.app.join(program))
            && part.watch().is_some())
        .then(|| part.clone())
    }

    pub fn start_shell(&mut self) -> Result<Process, String> {
        if self.bar.is_some() {
            return Err("the previous bar has not finished".into());
        }
        let stop = Stop::new().map_err(|e| format!("cannot prepare to stop the bar: {e}"))?;
        let mut environment = self.place.session(&self.settings);
        environment.insert("WINMAKASE_STOP_PREFIX".into(), stop.prefix.clone());
        watch::no_cards_yet();
        let config = self.place.omarchys_shell();
        // Its detailed log has every window title, notification and typed reply in it. Said
        // either way, as builds of the shell differ in what they do unasked.
        let detailed = if self.settings.full_logs {
            "--no-detailed-logs=false"
        } else {
            "--no-detailed-logs"
        };
        let (shell, held) = process::start_held(
            "bar and menu",
            &self.place.shell(),
            &["--no-color", detailed, "-n", "-p", &config],
            &self.place.starts_in(),
            &environment,
        )?;
        self.record.stop_prefix.clone_from(&stop.prefix);
        self.bar = Some((held, stop));
        Ok(shell)
    }

    fn start_hypr(&mut self) -> Result<Process, String> {
        // The keeper starts it, and it starts `GONE` when the keeper ends.
        let mut environment = self.place.session(&self.settings);
        if let Some(keeper) = &self.record.keeper {
            environment.insert(
                winmakase_start::STOP_EVENT.into(),
                watch::stop_event(keeper),
            );
        }
        let mut bare = desk::screens();
        bare.sort_by_key(|on| (on.x, on.y) != (0, 0));
        let before: Vec<_> = bare.iter().map(|on| on.edges).collect();
        if self.settings.taskbar == Theirs::Hide {
            desk::without_taskbars(&mut bare);
        }
        self.record.first = bare.clone();
        if let Some(edge) = self.bar_edge() {
            let default = std::fs::read_to_string(self.place.app.join("bar-height.txt"))
                .ok()
                .and_then(|s| s.trim().parse::<u16>().ok())
                .map_or(0, i32::from);
            for on in &mut self.record.first {
                on.edges[edge] =
                    on.edges[edge].saturating_add(thickness(on, edge, &self.record.bars, default));
            }
        }
        let rooms: Vec<winmakase_start::FirstRoom> = bare
            .into_iter()
            .zip(&self.record.first)
            .zip(before)
            .map(|((b, on), was)| (b.name, (b.width, b.height), b.dpi, b.edges, on.edges, was))
            .collect();
        environment.insert(
            winmakase_start::FIRST_ROOMS.into(),
            serde_json::to_string(&rooms).map_err(|e| e.to_string())?,
        );
        let keeper = std::process::id().to_string();
        let arguments = [KEPT_BY, &keeper, DESK];
        let (hypr, held) = process::start_held(
            "window manager",
            &self.place.app.join(STAND_IN),
            &arguments,
            &self.place.starts_in(),
            &environment,
        )?;
        self.manager = Some(held);
        Ok(hypr)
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
        if self.bar_edge().is_none() {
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

    fn bar_edge(&self) -> Option<usize> {
        if self.bar_hidden() {
            return None;
        }
        let file = self.place.home().join(r".config\omarchy\shell.json");
        let text = std::fs::read_to_string(file).unwrap_or_default();
        omarchy_edge(&text)
    }

    /// An early sight of the shell need not mean that Explorer has given it the strip yet.
    /// Keep the last good measurement then, and measure again before returning the taskbar.
    pub(crate) fn remember_bars(&mut self, now: &[Screen]) {
        let Some(edge) = self.bar_edge() else { return };
        let Some(shell) = self.record.shell.as_ref().filter(|shell| shell.alive()) else {
            return;
        };
        let shown = desk::shown_by(shell.id);
        for on in now {
            let Some(bare) = self.record.bare.iter().find(|b| same_screen(b, on)) else {
                continue;
            };
            let took = on.edges[edge] - bare.edges[edge];
            if took <= 0
                || !shown
                    .iter()
                    .any(|place| desk::bar_on(place, on) == Some((edge, took)))
            {
                continue;
            }
            let mut bar = on.clone();
            bar.edges = [0; 4];
            bar.edges[edge] = took;
            self.record
                .bars
                .retain(|b| !same_screen(b, on) || b.edges[edge] == 0);
            self.record.bars.push(bar);
        }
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
            bars: std::mem::take(&mut self.record.bars),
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
        let layout = Instant::now();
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
        if self.settings.profile {
            let ms = layout.elapsed().as_millis();
            self.say(format!("  layout and theme check took {ms} ms"));
        }
        let building = Instant::now();
        let menu = self.place.run(
            &self.settings,
            r"cmds\winmakase-omarchy.exe",
            &["build-menu"],
            30,
        );
        if self.settings.profile {
            let ms = building.elapsed().as_millis();
            self.say(format!("  build-menu took {ms} ms"));
        }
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
            self.quit_shell(watch)?;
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
        watch.rooms_ready();
        let now = desk::screens();
        self.remember_bars(&now);
        self.say(format!("  reserved {}", desk::say_edges(&now)));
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
        self.take_down_with(why, banners::When::Stopping)
    }

    pub fn recover(&mut self) {
        self.take_down_with("it was cut off", banners::When::Recovering);
    }

    fn take_down_with(&mut self, why: &str, when: banners::When) -> bool {
        // Failure and recovery can enter here without a stop request. Signal the
        // same event before Explorer can give the manager a different work area.
        if let Some(keeper) = &self.record.keeper {
            watch::ask_keeper(keeper);
        }
        self.record.phase = Phase::Stopping;
        self.record.trouble.clear();
        if self.record.why.is_empty() {
            self.record.why = why.to_owned();
        }
        self.keep();
        self.say(format!("putting everything back: {}", self.record.why));

        if let Some(keeper) = &self.record.keeper
            && keeper.id != std::process::id()
            && is_keeper(keeper, &self.place.app)
            && let Some(held) = keeper.reclaim()
            && !held.wait(3)
        {
            held.end();
        }
        if self.manager.is_none() {
            self.manager = self
                .recorded(&self.record.hypr, STAND_IN)
                .and_then(|p| p.reclaim());
        }
        if self.bar.is_none()
            && let Some(held) = self
                .recorded(&self.record.shell, SHELL)
                .and_then(|p| p.reclaim())
        {
            if let Some(stop) = Stop::reopen(&self.record.stop_prefix) {
                self.bar = Some((held, stop));
            } else {
                held.end();
                held.wait(10);
                self.trouble("the cut-off bar did not confirm its save".into());
            }
        }
        // Where our bars have room, before Windows' taskbar has its own again.
        let strips = desk::strips(&desk::screens(), &self.record.bare);
        // At once, as it is what somebody waits for. Every word to Explorer goes through our shell
        // while that runs. One that hangs keeps it, and then the taskbar hides by itself until
        // the shell has ended, below.
        if self.record.taskbar.is_some() {
            taskbar::show(true);
            self.say("asked Windows to show the taskbar");
        }
        // No synchronous Explorer call through a possibly frozen tray. While
        // the manager gives windows back, the shell can save and leave.
        let ending = self.bar.take().map(|(held, stop)| {
            self.say("ask the bar and menu to quit");
            std::thread::spawn(move || {
                stop.finish(&held, None, BAR_LIMIT)
                    .expect("no restart to interrupt")
            })
        });
        // Read while the bar saves, so that the look below is short.
        let names = process::script_names(&self.place.app);
        if let Err(why) = self.banners_back(when) {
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
        if let Some(hypr) = self.manager.as_ref().filter(|held| !held.ended()) {
            let mut exits = false;
            self.say("ask the window manager to give every window back and exit");
            // One that has just started doesn't listen yet, and one that hangs never does.
            // Its command says no at once in the first case and waits in the second.
            let mut answer = process::Ran::default();
            within(4, || {
                answer = self.ask_hypr(&["-j", "clients"]);
                answer.code.is_none() || answer.well() || hypr.ended()
            });
            if answer.well() {
                match answer.into_answer("the window manager's list of clients") {
                    Ok(list) => open.extend(clients(&list)),
                    Err(why) => self.say(format!("  {why}, using the recorded windows")),
                }
                answer = self.ask_hypr(&["dispatch", "hl.dsp.exit()"]);
                exits = answer.well();
            }
            if !exits && !hypr.ended() {
                self.say(format!("  it does not listen: {}", answer.why()));
            }
            if !hypr.wait(if exits { 10 } else { 0 }) {
                hypr.end();
                hypr.wait(10);
            }
        }
        if let Some(ending) = ending {
            match ending.join() {
                // Not asked again here: the job counts no helper a moment before
                // the last one has closed its files, and only that look held them.
                Ok(result) => {
                    if !result.gone {
                        self.trouble("could not confirm that the bar and helpers ended".into());
                    }
                    self.finished(result, true);
                }
                Err(_) => self.trouble("could not confirm the bar's save or exit".into()),
            }
        }
        let mut still = self.remains();
        // Not before now: what a script starts while the bar saves counts too.
        // End the survivors together, then wait on the same handles, with one
        // shared deadline.
        let scripts = self.scripts(names);
        for (_, held) in &scripts {
            if !held.ended() {
                held.end();
            }
        }
        // On a PC that has no time to spare the last ones took more than 2 s
        // to go (session-drift-1231-151922). Only one that hangs takes 10.
        let until = Instant::now() + Duration::from_secs(10);
        for (process, held) in scripts {
            if !held.wait_for(until.saturating_duration_since(Instant::now())) {
                still.push(process);
            }
        }
        if still.is_empty() {
            self.say("  nothing of ours runs any more");
        } else {
            self.trouble(format!("still running: {}", process::list(&still)));
        }

        self.explorer_back();
        let mut why = String::new();
        if !within(5, || {
            self.taskbar_back().map_err(|error| why = error).is_ok()
        }) {
            self.trouble(format!("the Windows taskbar may not be as it was: {why}"));
        }
        if !within(5, || {
            self.banners_back(when).map_err(|error| why = error).is_ok()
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
        if winmakase_colours::pending(&self.colour_state())
            && let Some(why) = self.give_back(r"cmds\winmakase-omarchy.exe", "give-back-mode")
        {
            self.trouble(format!(
                "Windows may still have our light or dark mode or accent colour: {why}"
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

    fn taskbar_back(&mut self) -> Result<(), String> {
        if taskbar::put_back(&mut self.record, &Self::file(&self.place), &self.log)?
            != Bar::WasNotOurs
        {
            self.say("the Windows taskbar is as it was");
        }
        Ok(())
    }

    fn banners_back(&self, when: banners::When) -> Result<(), String> {
        if banners::give_back(&banners::file(&self.place), &self.log, when)? == Back::AsItWas {
            self.say("Windows shows its notification banners again");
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

    fn trouble(&mut self, what: String) {
        self.say(format!("  TROUBLE: {what}"));
        self.record.trouble.push(what);
    }

    fn scripts(&mut self, names: Option<HashSet<String>>) -> Vec<(Process, Held)> {
        let Some(keeper) = self.record.keeper.as_ref() else {
            return Vec::new();
        };
        let skip: Vec<_> = [&self.record.hypr, &self.record.shell]
            .into_iter()
            .flatten()
            .map(|p| p.id)
            .collect();
        let began = Instant::now();
        let app = &self.place.app;
        if keeper.id != std::process::id() {
            // After a cut-off even the parent of a long-running script can be
            // gone. Keep the full recovery survey, including older packages.
            let parents = Parents::now();
            return process::all()
                .into_iter()
                .filter(|p| !skip.contains(&p.id) && p.started >= keeper.started)
                .filter(|p| p.path.parent() != Some(app) && process::is_below(&p.path, app))
                .filter(|p| !is_somebodys(p, &parents, app))
                .filter_map(|p| Some((p.clone(), p.reclaim()?)))
                .collect();
        }
        let scripts = names.and_then(|names| process::scripts(&names, app, keeper, &skip));
        let Some(scripts) = scripts else {
            self.trouble("could not check which session scripts are still running".into());
            return Vec::new();
        };
        self.say(format!(
            "  looked for session scripts in {} ms, found {}",
            began.elapsed().as_millis(),
            scripts.len()
        ));
        scripts
    }

    /// On a restart, keep the launch if its exit is uncertain. Even the retry
    /// without plugins has to go through this door.
    pub(crate) fn quit_shell(&mut self, watch: &Watch) -> Result<(), String> {
        if let Some((held, stop)) = &self.bar {
            let Some(result) = stop.finish(held, Some(watch.event()), BAR_LIMIT) else {
                return Err("the session is stopping".into());
            };
            let gone = result.gone;
            self.finished(result, false);
            if !gone {
                return Err("The previous bar or its helpers may still be running. Restart the PC before starting another bar.".into());
            }
            self.bar = None;
        }
        self.go_on(watch)
    }

    fn finished(&mut self, result: Outcome, stopping: bool) {
        let warning = match result.save {
            Save::Confirmed if result.hung => Some("the bar saved but hung on exit"),
            Save::Unasked | Save::Confirmed => None,
            Save::Failed => Some("the bar could not save its settings"),
            Save::Missing => Some("the bar did not confirm its save"),
        };
        if let Some(why) = warning {
            if stopping {
                self.trouble(why.to_owned());
            } else {
                self.say(format!("  TROUBLE: {why}"));
            }
        }
        if result.hung {
            self.say("  the bar was still there after 10 s");
        }
        if result.gone {
            self.say("  the bar and menu are gone, helpers gone");
        }
    }
    /// Save, and go on without it if that fails.
    fn keep(&self) {
        if let Err(error) = self.save() {
            self.say(format!("  could not write that down: {error}"));
        }
    }

    pub fn remains(&self) -> Vec<Process> {
        [
            self.recorded(&self.record.hypr, STAND_IN),
            self.recorded(&self.record.shell, SHELL),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub(crate) fn colour_state(&self) -> PathBuf {
        self.place.home().join(r".local\state")
    }

    /// Whether anything of a session is there, written down or not.
    pub fn leftovers(&self) -> bool {
        !self.record.is_over()
            || self.record.taskbar.is_some()
            || banners::file(&self.place).exists()
            || winmakase_colours::pending(&self.colour_state())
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
        assert!(omarchy_edge(r#"{"bar": {"id": "alice.island", "position": "top"}}"#).is_none());
        // Omarchy's by its name or by none, as its own settings have it, and a file cut short.
        for bar in [r#"{"id": "omarchy.bar"}"#, r#"{"id": ""}"#, "{}"] {
            assert_eq!(
                omarchy_edge(&format!(r#"{{"bar": {bar}}}"#)),
                Some(1),
                "{bar}"
            );
        }
        assert_eq!(omarchy_edge(r#"{"bar": {"id": "alice.isl"#), Some(1));
        assert_eq!(omarchy_edge(r#"{"bar":{"position":"bottom"}}"#), Some(3));
    }

    #[test]
    fn a_measured_bar_goes_by_size_and_scale_on_the_edge_it_was_on() {
        let a = Screen {
            name: "a".into(),
            width: 1920,
            height: 1080,
            dpi: 96,
            edges: [0, 32, 0, 0],
            ..Screen::default()
        };
        let mut b = Screen {
            name: "b".into(),
            dpi: 144,
            x: 1920,
            ..a.clone()
        };
        assert_eq!(thickness(&b, 1, &[], 24), 36);
        assert_eq!(thickness(&b, 1, std::slice::from_ref(&a), 24), 48);
        assert_eq!(thickness(&b, 3, std::slice::from_ref(&a), 24), 36);
        b.edges[1] = 54;
        let moved = Screen {
            x: -1920,
            ..b.clone()
        };
        assert_eq!(thickness(&moved, 1, &[b, a], 24), 54);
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
        let next = |program: &Path, stage: String| {
            let mut all: process::Environment = std::env::vars()
                .filter(|(name, _)| !name.starts_with('='))
                .collect();
            all.insert(STAGE.into(), stage);
            let only = [
                "--exact",
                "session::tests::what_a_session_started_is_told_from_what_somebody_started",
            ];
            process::start("test", program, &only, &temp, &all).unwrap()
        };
        let found = |app: &Path, keeper: &Process| {
            let names = process::script_names(app).unwrap();
            process::scripts(&names, app, keeper, &[])
                .unwrap()
                .into_iter()
                .map(|(p, _)| p.id)
                .collect::<Vec<_>>()
        };
        match std::env::var(STAGE) {
            Ok(stage) if stage.is_empty() => {
                return std::thread::sleep(Duration::from_secs(20));
            }
            Ok(file) => {
                // First look while both the helper and its fork are still running.
                let keeper = Parents::now()
                    .of(&Process::this("helper").unwrap())
                    .unwrap();
                let last = next(&this, String::new());
                let live = found(Path::new(&file).parent().unwrap(), &keeper);
                return std::fs::write(file, serde_json::to_vec(&(last, live)).unwrap()).unwrap();
            }
            Err(_) => {}
        }
        // Setup copies Git's programs after packing. Only its own list names them.
        let app = temp.join(format!("winmakase-above-{}", std::process::id()));
        std::fs::create_dir(&app).unwrap();
        std::fs::create_dir(app.join("cmds")).unwrap();
        std::fs::write(app.join(r"cmds\names.txt"), "").unwrap();
        std::fs::create_dir_all(app.join(r"git\usr\bin")).unwrap();
        let helper = app.join(r"git\usr\bin\helper.exe");
        std::fs::copy(&this, &helper).unwrap();
        std::fs::write(
            app.join(r"git\copied.txt"),
            "2.56.1\nusr\\bin\\helper.exe\n",
        )
        .unwrap();

        // For the second look use a separate keeper. This test is now the user's terminal.
        let keeper = next(&this, String::new());
        let file = app.join("child");
        let parent = next(&helper, file.display().to_string());
        assert!(parent.goes_within(20));
        let (last, live): (Process, Vec<u32>) =
            serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let one = next(&helper, String::new());
        let parents = Parents::now();
        assert!(last.alive() && !is_somebodys(&last, &parents, &app));
        assert!(one.alive() && is_somebodys(&one, &parents, &app));
        let orphaned = found(&app, &keeper);
        for child in [&last, &one, &keeper] {
            child.end();
            assert!(child.goes_within(5));
        }
        std::fs::remove_dir_all(app).unwrap();
        let mut both = vec![parent.id, last.id];
        both.sort_unstable();
        assert_eq!((live, orphaned), (both, vec![last.id]));
    }
}
