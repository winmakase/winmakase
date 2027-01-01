//! The stand-in's memory: the desktop as Hyprland would describe it, the config as
//! it was loaded, and what each of Hyprland's dispatchers means for the window
//! manager behind us. Nothing in here calls Lua, so Lua can always call it.

use crate::backend::{Action, Backend, Direction, Gaps, Look, Refused};
use crate::exec::{self, Environment};
use crate::keys::{self, Chord, Entry, Table};
use crate::layouts::Layouts;
use crate::log;
use crate::machine::Machine;
use crate::met::{self, Met, Moment, Shown};
use crate::model::*;
use crate::options;
use crate::origin::{About, Launch, Origin, Origins};
use crate::press::{self, Count, Step};
use crate::rules::{self, Subject, Terms, WindowRule};
use crate::settings::Settings;
use crate::win_keys;
use noren_core::Typing;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::rc::Rc;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime};
use winmakase_profile::{Cause, Kind, Local, Span};

/// The highest number a workspace gets here: Omarchy has ten for each monitor.
const MOST: u32 = 100;
/// The tag Omarchy leaves on a window it minimizes, with the workspace it was on.
const MINIMIZED_FROM: &str = "omarchy-minimized-from-";
/// How long a program has to open the window its exec rules are for.
const EXEC_RULE_LIFE: Duration = Duration::from_secs(60);
/// Windows Terminal, by its process and so by its class.
pub const TERMINAL: &str = "WindowsTerminal";
/// How long its new window is kept back until there is a tab in it, to go to its place at
/// once. Windows can have given it the keyboard, so not for longer. Whose it is, only the tab
/// says, however late: until then it is out of sight where an agent's belongs.
const TAB: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub struct Bind {
    pub id: i64,
    /// A dispatcher name or "function", never its arguments or description.
    action: String,
    pub chord: Chord,
    pub options: Value,
    /// It is told when the key comes up as well.
    pub both: bool,
    pub enabled: bool,
}

impl Bind {
    pub fn is(&self, option: &str) -> bool {
        self.options[option] == true
    }

    /// What it asks for and nobody does here. It never runs then. A button of the mouse can take a
    /// window along, and that is told of both.
    fn left_out(&self) -> impl Iterator<Item = &'static str> {
        let all = ["long_press", "click", "drag", "mouse"].into_iter();
        all.filter(|option| self.is(option) && (*option != "mouse" || !self.both))
    }

    /// Whether its keys do anything: Windows reports them, and nothing of it is left out.
    pub fn is_heard(&self) -> bool {
        self.enabled && self.chord.key.is_some() && self.left_out().next().is_none()
    }
}

#[derive(Debug)]
pub struct Timer {
    pub id: i64,
    pub due: Instant,
    pub every: Duration,
    pub repeat: bool,
    pub enabled: bool,
}

/// The line that says somebody else has the keyboard, or is to have it. It is ours, not
/// Hyprland's.
pub fn changed_hands(count: u64) -> String {
    format!("winmakasetyping>>{count}")
}

/// One thing that happened, for the sockets and for the config's handlers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Event {
    /// `name>>data` lines for the event socket.
    pub lines: Vec<String>,
    /// The handler's event, and its arguments as kind and key.
    pub lua: Option<(&'static str, Vec<(&'static str, String)>)>,
}

/// A program started with rules for the window it will open.
struct Expected {
    launch: Launch,
    /// Keeps Windows from giving its number to another when it has ended.
    _program: Option<Child>,
    name: String,
    rules: Value,
    until: Instant,
}

/// What set_prop asked of one window. It goes before any rule.
#[derive(Clone, Debug, Default)]
struct Props {
    /// In the order of `OPACITIES`.
    opacity: [Option<f64>; 3],
    opaque: Option<bool>,
}

fn say(
    events: &mut Vec<Event>,
    lines: Vec<String>,
    name: &'static str,
    arguments: Vec<(&'static str, String)>,
) {
    events.push(Event {
        lines,
        lua: Some((name, arguments)),
    });
}

/// The parts of a workspace rule that a window manager may know.
const GAPS: [&str; 2] = ["gaps_in", "gaps_out"];

/// Hyprland's names for how solid a window is with focus, without, and fullscreen.
const OPACITIES: [&str; 3] = ["opacity", "opacity_inactive", "opacity_fullscreen"];

/// Who asked for what is being done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Asker {
    /// The config, of itself.
    #[default]
    Config,
    /// A program, over the socket.
    Program,
    Key,
}

/// What a key of ours is about.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Front {
    /// Who had the keyboard when it went down, as far as Noren knew.
    pub typing: Typing,
    /// The window that Windows had in front then. 0 for none.
    pub window: u64,
    /// The key was pressed for another one, which the chord before it asked for and Windows
    /// never let come.
    pub instead: bool,
    /// It was pressed in one that Noren does not know, or could not tell of in time.
    pub unsure: bool,
    /// Where the mouse was, when it was a button of the mouse.
    pub at: Option<(i32, i32)>,
    /// Which press the mouse hook is following.
    pub button: Option<u64>,
}

pub struct Core {
    pub backend: Box<dyn Backend>,
    pub machine: Rc<dyn Machine>,
    read_displays: Box<dyn Fn() -> HashMap<String, Display>>,
    displays: HashMap<String, Display>,
    /// What the shell calls each display, by device name, as it last told us.
    screens: HashMap<String, String>,
    /// What it said of devices the window manager has not shown since.
    unseen: HashMap<String, String>,
    /// That list is new.
    named: bool,
    /// The name each monitor got that way, by its key. It keeps the name while it is away
    /// and comes back with it, half a minute before the shell says it again.
    called: HashMap<String, String>,
    /// What the config says of monitors being off, by Hyprland's name for them, or
    /// `desc:` and how they describe themselves, or nothing for any other.
    switched_off: Vec<(String, bool)>,
    /// That changed after the window manager was told.
    relook: bool,
    /// The window toggle and Hyprland's blur option, resolved together with the look.
    glassy: bool,
    /// Monitors have come, and Omarchy brings back what was on them.
    arriving: bool,
    pub asked_by: Asker,
    /// The window the key was pressed in. It is what the key means. None when that is
    /// whichever is in front by now.
    pub pressed_in: Option<Front>,
    /// It has come up again, and that is what the bind is told now.
    pub came_up: bool,
    /// A Super chord leaves this panel unless it types into it, as Super+V does.
    pub(crate) leave: Option<u64>,
    /// Every monitor there has been.
    pub met: Met,
    pub clock: Box<dyn Fn() -> Moment>,
    /// The config that was loaded.
    pub config: PathBuf,
    /// The monitors the display list was read for.
    displays_for: Vec<(String, Rect)>,
    ids: WorkspaceIds,
    monitor_ids: HashMap<String, i64>,

    pub now: Snapshot,
    told: Snapshot,
    /// How often the keyboard had changed hands by then.
    told_hands: u64,
    /// What is being announced as gone still answers its handlers' questions.
    past: Option<Snapshot>,
    pub dirty: bool,
    reachable: bool,
    /// Most recently used first, each with the monitor it was last seen on, as an
    /// empty one is gone once left.
    recent_workspaces: Vec<(String, String)>,
    tags: HashMap<u64, BTreeSet<String>>,
    props: HashMap<u64, Props>,
    initial: HashMap<u64, (String, String)>,
    /// Whether each window is an agent's, once a rule asked.
    agents: RefCell<HashMap<u64, bool>>,
    /// Who started which program.
    pub origins: RefCell<Origins>,
    /// New windows of Windows Terminal that have no tab yet, since when.
    tabless: HashMap<u64, Duration>,
    /// Those that had none when their time was up, since when they are there.
    untold: HashMap<u64, Duration>,
    /// Windows that the window manager has just put into the dock, and no command did.
    put_away: Vec<u64>,
    /// The programs in a terminal's tabs. A test sets its own.
    pub tabs: Box<dyn Fn(u64) -> Vec<u32>>,
    /// Hyprland's number for a window, which no later window gets.
    serials: HashMap<u64, u64>,
    next_serial: u64,
    /// How solid each window was last made.
    faded: HashMap<u64, u8>,
    /// Workspaces with a window that is to go on painting while they are hidden.
    painting: BTreeSet<String>,
    /// Something that decides how solid windows are, or whether they go on painting, may
    /// have changed.
    pub refade: bool,
    expected: Vec<Expected>,
    /// How many programs, for a token of its own for each.
    started: u64,

    next_id: i64,
    pub rules: Vec<WindowRule>,
    workspace_rules: Vec<Value>,
    /// The gaps the window manager has for single workspaces.
    gaps: BTreeMap<String, Gaps>,
    /// What the rules say of those may have changed.
    regap: bool,
    pub binds: Vec<Bind>,
    /// Those the hook still has while the config is loaded again.
    binds_before: Vec<Bind>,
    /// They are others than the keyboard hook has.
    rebound: bool,
    pub table: Arc<RwLock<Arc<Table>>>,
    pub timers: Vec<Timer>,
    options: BTreeMap<String, Value>,
    pub environment: Environment,
    /// Winmakase's own config.
    pub settings: Settings,
    /// Windows' keyboard layouts.
    pub layouts: Layouts,
    /// The config is being read, so not every rule is there.
    pub loading: bool,
    /// The windows that were open before us have been given their place.
    begun: bool,
    /// Asked for and not done, with an example of each.
    pub recorded: BTreeMap<String, BTreeSet<String>>,
    pub errors: Vec<String>,
    /// The config's files as they were when it was loaded, and those it goes on without.
    pub loaded: Vec<(PathBuf, Option<SystemTime>)>,

    /// Socket lines from dispatchers, sent as soon as the current work is done.
    pub outbox: Vec<Event>,
    /// Log commands instead of running them.
    pub dry_run: bool,
    /// The config may read files and write none: these monitors and windows are pretend,
    /// and what it would remember of them is not true.
    pub pretend: bool,
    /// Start nothing, for a session that begins without its programs.
    pub hold_programs: bool,
    pub quit: bool,
    pub reload: bool,
}

/// What Hyprland answers for options Omarchy asks about and does not set.
fn flatten(prefix: &str, value: Value, into: &mut BTreeMap<String, Value>) {
    // Gaps by side and gradients are values in themselves.
    let whole = |map: &serde_json::Map<String, Value>| {
        map.is_empty() || map.contains_key("top") || map.contains_key("colors")
    };
    match value {
        Value::Object(map) if !whole(&map) => {
            for (name, value) in map {
                // Written as { ["col.active_border"] = … } or nested, it is one option.
                let path = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}.{name}")
                };
                flatten(&path, value, into);
            }
        }
        value => {
            into.insert(options::plain(prefix), value);
        }
    }
}

/// Top, right, bottom, left, from a number, a table, or CSS's shorthand.
pub fn sides(value: &Value) -> Option<[i64; 4]> {
    let number = |value: &Value| value.as_f64().map(|n| n.round() as i64);
    if let Some(all) = number(value) {
        return Some([all; 4]);
    }
    if let Some(map) = value.as_object() {
        let side = |name: &str| map.get(name).and_then(number).unwrap_or(0);
        return Some([side("top"), side("right"), side("bottom"), side("left")]);
    }
    let parts: Vec<i64> = match value {
        Value::Array(list) => list.iter().filter_map(number).collect(),
        Value::String(text) => text
            .split([' ', ','])
            .filter_map(|part| part.trim_end_matches("px").parse().ok())
            .collect(),
        _ => return None,
    };
    match parts[..] {
        [all] => Some([all; 4]),
        [y, x] => Some([y, x, y, x]),
        [top, x, bottom] => Some([top, x, bottom, x]),
        [top, right, bottom, left] => Some([top, right, bottom, left]),
        _ => None,
    }
}

fn colour(value: &Value) -> Option<noren_core::Gradient> {
    let (stops, degrees) = options::stops(value)?;
    let from = *stops.first()?;
    Some(noren_core::Gradient {
        from,
        to: stops.get(1).copied().unwrap_or(from),
        millidegrees: (degrees * 1000.0).round() as i32,
    })
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => match number.as_f64() {
            Some(whole) if whole.fract() == 0.0 => Some((whole as i64).to_string()),
            _ => Some(number.to_string()),
        },
        _ => None,
    }
}

/// Toggle, on or off, in the words the config may use.
fn wanted(action: &Value, now: bool) -> bool {
    match action {
        Value::Bool(on) => *on,
        Value::String(word) => match word.as_str() {
            "on" | "set" | "enable" => true,
            "off" | "unset" | "disable" => false,
            _ => !now,
        },
        _ => !now,
    }
}

type Done = Result<(), String>;
type Effects = serde_json::Map<String, Value>;

impl Core {
    pub fn new(
        backend: Box<dyn Backend>,
        machine: Rc<dyn Machine>,
        read_displays: Box<dyn Fn() -> HashMap<String, Display>>,
    ) -> Self {
        let started = Instant::now();
        let [idle, list, began, tabs] = std::array::from_fn(|_| machine.clone());
        Self {
            backend,
            machine,
            read_displays,
            displays: HashMap::new(),
            screens: HashMap::new(),
            unseen: HashMap::new(),
            named: false,
            called: HashMap::new(),
            switched_off: Vec::new(),
            relook: false,
            glassy: false,
            arriving: false,
            asked_by: Asker::default(),
            pressed_in: None,
            leave: None,
            came_up: false,
            met: Met::new(None),
            clock: Box::new(move || {
                let at = started.elapsed();
                let date = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
                Moment {
                    at,
                    used: at.saturating_sub(idle.idle()),
                    date: date.map_or(0, |date| date.as_secs()),
                }
            }),
            config: PathBuf::new(),
            displays_for: Vec::new(),
            ids: WorkspaceIds::default(),
            monitor_ids: HashMap::new(),
            now: Snapshot::default(),
            told: Snapshot::default(),
            told_hands: 0,
            past: None,
            dirty: true,
            reachable: true,
            recent_workspaces: Vec::new(),
            tags: HashMap::new(),
            props: HashMap::new(),
            initial: HashMap::new(),
            agents: RefCell::default(),
            origins: RefCell::new(Origins::new(
                Box::new(move || list.processes()),
                Box::new(move |process| began.began(process)),
            )),
            tabless: HashMap::new(),
            untold: HashMap::new(),
            put_away: Vec::new(),
            tabs: Box::new(move |terminal| tabs.tabs(terminal)),
            serials: HashMap::new(),
            next_serial: 0x1800_0000,
            faded: HashMap::new(),
            painting: BTreeSet::new(),
            refade: false,
            expected: Vec::new(),
            started: 0,
            next_id: 0,
            rules: Vec::new(),
            workspace_rules: Vec::new(),
            gaps: BTreeMap::new(),
            regap: false,
            binds: Vec::new(),
            binds_before: Vec::new(),
            rebound: false,
            table: Arc::default(),
            timers: Vec::new(),
            options: BTreeMap::new(),
            environment: Environment::default(),
            settings: Settings::default(),
            layouts: Layouts::default(),
            loading: false,
            begun: false,
            recorded: BTreeMap::new(),
            errors: Vec::new(),
            loaded: Vec::new(),
            outbox: Vec::new(),
            dry_run: false,
            pretend: false,
            hold_programs: false,
            quit: false,
            reload: false,
        }
    }

    pub fn id(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }

    /// Forgets the config, to load it again. The desktop stays.
    pub fn forget_config(&mut self) {
        self.rules.clear();
        self.workspace_rules.clear();
        self.switched_off.clear();
        self.binds_before = std::mem::take(self.binds_mut());
        self.timers.clear();
        self.options.clear();
        self.recorded.clear();
        self.errors.clear();
        self.loaded.clear();
        self.environment = Environment::default();
        self.refade = true;
        self.regap = true;
    }

    /// Notes something asked for that nothing here does.
    pub fn record(&mut self, what: &str, detail: &str) {
        let first = !self.recorded.contains_key(what);
        let details = self.recorded.entry(what.to_owned()).or_default();
        let new = details.insert(detail.to_owned());
        if first || (new && log::tracing()) {
            let what = format!("not done here: {what}");
            log::private(&what, &format!("{what} ({detail})"));
        }
    }

    // The desktop ----------------------------------------------------------

    /// Whose Alt+Tab it is. Windows' switcher is no use, as it lists what is on every
    /// workspace.
    pub fn alt_tab(&self) -> &str {
        self.settings.alt_tab.as_deref().unwrap_or("omarchy")
    }

    /// The state as of now, asking the window manager if anything may have moved.
    pub fn sync(&mut self) {
        // A rule that acts on a new window moves things again.
        for _ in 0..4 {
            if !self.dirty {
                return;
            }
            self.dirty = false;
            match self.look() {
                Ok(raw) => {
                    self.reachable = true;
                    self.describe(raw);
                }
                Err(error) => {
                    if self.reachable {
                        log::error(&format!("no state: {error}"));
                    }
                    self.reachable = false;
                    return;
                }
            }
            self.greet();
        }
    }

    /// Takes the shell's names for its screens. It matches ours against its own,
    /// so they have to be the same, and only it knows how Qt makes them. A display
    /// the newest list leaves out goes by its device name. An empty list is Windows
    /// between monitors, and names nothing.
    pub fn name_screens(&mut self, list: &str) -> Result<(), String> {
        let list: Vec<Value> = serde_json::from_str(list).map_err(|error| error.to_string())?;
        let mut screens = HashMap::new();
        for screen in &list {
            let text = |field: &str| {
                let text = screen[field].as_str().filter(|text| !text.is_empty());
                text.filter(|text| !text.contains(char::is_control))
                    .ok_or_else(|| format!("a screen without a {field}: {screen}"))
            };
            screens.insert(text("device")?.to_owned(), text("name")?.to_owned());
        }
        if !screens.is_empty() && screens != self.screens {
            log::private(
                &format!("the shell named {} screens", screens.len()),
                &format!("the shell's names for its screens: {screens:?}"),
            );
            self.unseen.clone_from(&screens);
            self.named = true;
            self.screens = screens;
            self.dirty = true;
        }
        Ok(())
    }

    /// Which monitor is which, without those the config switched off. What the shell last
    /// said of their names is taken in.
    fn identify<'a>(&mut self, all: &'a [RawMonitor]) -> Vec<(&'a RawMonitor, Display, String)> {
        let mut found: Vec<(&RawMonitor, Display, Option<String>)> = Vec::new();
        for monitor in all {
            let display = self.displays.get(&monitor.device).cloned();
            let display = display.unwrap_or_else(|| Display {
                device: monitor.device.clone(),
                refresh: 60.0,
                ..Display::default()
            });
            // One of two that say the same stays the one it was.
            let same =
                |m: &&Monitor| m.backend_id == monitor.id && m.description == display.description();
            let key = self.now.monitors.iter().find(same).map(|m| m.key.clone());
            found.push((monitor, display, key));
        }
        for at in 0..found.len() {
            if found[at].2.is_some() {
                continue;
            }
            let (monitor, display, _) = &found[at];
            let named = [&display.make, &display.model, &display.serial];
            let first = if named.iter().all(|part| part.is_empty()) {
                monitor.id.clone()
            } else {
                display.description()
            };
            let numbered = (2..).map(|n| format!("{first} #{n}"));
            let free = std::iter::once(first.clone()).chain(numbered).find(|key| {
                found
                    .iter()
                    .all(|(_, _, taken)| taken.as_ref() != Some(key))
            });
            found[at].2 = free;
        }

        let named = std::mem::take(&mut self.named);
        let mut identified = Vec::new();
        for (monitor, display, key) in found {
            let key = key.expect("every one has got a key");
            match self.unseen.remove(&monitor.device) {
                Some(name) if name != monitor.device => {
                    self.called.insert(key.clone(), name);
                }
                None if !named => {}
                // It goes by the device's name there, or is not there.
                _ => {
                    self.called.remove(&key);
                }
            }
            identified.push((monitor, display, key));
        }
        let off = |(monitor, display, key): &(&RawMonitor, Display, String)| {
            let name = self.called.get(key).unwrap_or(&monitor.device);
            self.is_off(name, &display.description())
        };
        let shown = identified.iter().map(|m| Shown {
            description: m.1.description(),
            name: match (&*m.1.make, &*m.1.model) {
                ("", _) | (_, "") => String::new(),
                (make, model) => format!("{make} {model}"),
            },
            off: off(m),
            built_in: m.1.built_in,
        });
        let shown: Vec<Shown> = shown.collect();
        let dark = shown.iter().all(|m| m.off);
        if dark {
            identified.clear();
        } else if let Some(monitor) = shown.iter().find(|m| m.off) {
            // The window manager goes on putting windows there, so it is better seen.
            self.record("a disabled monitor beside others", &monitor.description);
        }
        if let Some(who) = self.met.look(&shown, (self.clock)()) {
            let question = met::question(self.met.short(&who), &who);
            if let Err(error) = self.spawn(&question, &Value::Null) {
                log::failure("WARN asking about a monitor", &error);
            }
        }
        identified
    }

    /// The answer to that question. Yes goes into the person's own config, where they can
    /// see it and take it back.
    pub fn answer_about_monitor(&mut self, answer: &str) -> Done {
        let (answer, who) = answer.split_once(' ').unwrap_or((answer, ""));
        if !self.met.was_asked_about(who) {
            return Err("nobody asked about that monitor".into());
        }
        match answer {
            "keep" => Ok(()),
            "ignore" if self.is_off(who, who) => Ok(()),
            "ignore" => {
                let short = self.met.short(who).to_owned();
                let done = self.switch_off(&short);
                if let Err(why) = &done {
                    let _ = self.spawn(&met::by_hand(&short, why), &Value::Null);
                }
                done
            }
            _ => Err("keep or ignore".into()),
        }
    }

    fn switch_off(&mut self, short: &str) -> Done {
        let file = self.config.with_file_name("monitors.lua");
        let file = file.canonicalize();
        let file = file.map_err(|_| "There is no monitors.lua beside your hyprland.lua")?;
        let this = |path: &PathBuf| path.canonicalize().is_ok_and(|path| path == file);
        if !self.loaded.iter().any(|(path, _)| this(path)) {
            return Err("Your hyprland.lua does not load monitors.lua".into());
        }
        let failed = |error: std::io::Error| format!("Writing monitors.lua failed: {error}");
        let text = std::fs::read_to_string(&file).map_err(failed)?;
        let line = met::line(short);
        if !text.lines().any(|other| other.trim() == line) {
            let gap = if text.ends_with('\n') { "\n" } else { "\n\n" };
            let mut entry = gap.to_owned() + &met::entry(short, &Local::now().day().to_string());
            if text.contains("\r\n") {
                entry = entry.replace('\n', "\r\n");
            }
            let open = std::fs::OpenOptions::new().append(true).open(&file);
            let written = open.and_then(|mut file| file.write_all(entry.as_bytes()));
            written.map_err(failed)?;
        }
        self.reload = true;
        Ok(())
    }

    /// The monitors that Windows has and the config switches off. The window manager is told to do
    /// without them, so it has nothing to say of them, and Windows is asked.
    pub fn off(&self) -> Vec<Monitor> {
        let displays = (self.read_displays)().into_values();
        let mut displays: Vec<Display> = displays.collect();
        displays.sort_unstable_by(|a, b| a.device.cmp(&b.device));
        displays.retain(|display| {
            let here = |m: &Monitor| m.device == display.device;
            !self.now.monitors.iter().any(here)
        });
        let monitors = displays.into_iter().zip(self.monitor_ids.len() as i64..);
        let monitors = monitors.map(|(display, new)| {
            let description = display.description();
            let name = self.called.get(&description);
            let name = name.or_else(|| self.screens.get(&display.device));
            Monitor {
                id: self.monitor_ids.get(&description).copied().unwrap_or(new),
                name: name.unwrap_or(&display.device).clone(),
                description,
                make: display.make,
                model: display.model,
                serial: display.serial,
                size_mm: display.size_mm,
                rect: display.rect,
                scale: display.scale,
                refresh: display.refresh,
                transform: display.transform,
                device: display.device,
                ..Monitor::default()
            }
        });
        monitors
            .filter(|m| self.is_off(&m.name, &m.description))
            .collect()
    }

    /// Whether the config switches a monitor off. The last word on it counts, and what is
    /// said of any monitor only when nothing is said of this one.
    pub fn is_off(&self, name: &str, description: &str) -> bool {
        let this = |output: &str| {
            let described = output.strip_prefix("desc:");
            output == name || described.is_some_and(|start| description.starts_with(start))
        };
        let last = |fits: &dyn Fn(&str) -> bool| {
            let mut rules = self.switched_off.iter().rev();
            rules.find(|(output, _)| fits(output)).map(|(_, off)| *off)
        };
        last(&this)
            .or_else(|| last(&str::is_empty))
            .unwrap_or_default()
    }

    /// The monitors that are off, by how they describe themselves.
    fn disabled(&self) -> Vec<String> {
        let mut disabled = Vec::new();
        for (output, off) in &self.switched_off {
            let known = self.called.iter().find(|(_, name)| *name == output);
            let described = output.strip_prefix("desc:");
            let Some(start) = described.or(known.map(|(key, _)| key.as_str())) else {
                continue;
            };
            disabled.retain(|other| other != start);
            if *off {
                disabled.push(start.to_owned());
            }
        }
        disabled
    }

    /// `hl.monitor`. Only whether it is on: the rest is for Windows' display settings.
    pub fn monitor_rule(&mut self, rule: &Value) {
        if let (Some(output), Some(off)) = (rule["output"].as_str(), rule["disabled"].as_bool()) {
            self.switched_off.push((output.to_owned(), off));
            self.dirty = true;
            self.relook = true;
            if off {
                return;
            }
        }
        self.record("monitor", &rule.to_string());
    }

    /// Nobody tells us when only the rate of a monitor is another, or when it is turned over. So
    /// it is asked for when somebody wants to know. Which monitors there are is not for this to
    /// say: as they go, Windows has fewer already than the window manager.
    pub fn read_modes(&mut self) {
        for (device, now) in (self.read_displays)() {
            let same = |known: &Display| known.description() == now.description();
            if self.displays.get(&device).is_some_and(same) {
                self.displays.insert(device, now);
            }
        }
        for monitor in &mut self.now.monitors {
            if let Some(display) = self.displays.get(&monitor.device) {
                (monitor.refresh, monitor.transform) = (display.refresh, display.transform);
            }
        }
    }

    fn describe(&mut self, raw: RawState) {
        let shape: Vec<(String, Rect)> = raw
            .monitors
            .iter()
            .map(|m| (m.device.clone(), m.rect))
            .collect();
        if shape != self.displays_for {
            self.displays = (self.read_displays)();
            self.displays_for = shape;
        }
        let mut next = Snapshot::default();
        let mut names: HashMap<&str, String> = HashMap::new();
        let mut on_screen: Vec<String> = Vec::new();
        for (monitor, display, key) in self.identify(&raw.monitors) {
            let known = self.monitor_ids.len() as i64;
            let id = *self.monitor_ids.entry(key.clone()).or_insert(known);
            // No two may share a name: workspaces and the shell go by it.
            let name = self
                .called
                .get(&key)
                .filter(|name| names.values().all(|other| other != *name))
                .unwrap_or(&monitor.device)
                .clone();
            let active = monitor.displayed.clone().unwrap_or_default();
            let special = monitor.special.clone();
            on_screen.extend(special.clone());
            on_screen.push(active.clone());
            let logical = |pixels: i32| (f64::from(pixels) / monitor.scale).round() as i64;
            let (rect, work) = (monitor.rect, monitor.work);
            names.insert(&monitor.id, name.clone());
            next.monitors.push(Monitor {
                id,
                description: display.description(),
                name,
                make: display.make,
                model: display.model,
                serial: display.serial,
                size_mm: display.size_mm,
                rect,
                scale: monitor.scale,
                refresh: display.refresh,
                transform: display.transform,
                reserved: [
                    logical(work.x - rect.x),
                    logical(work.y - rect.y),
                    logical(rect.x + rect.w - work.x - work.w),
                    logical(rect.y + rect.h - work.y - work.h),
                ],
                active,
                special,
                device: monitor.device.clone(),
                key,
                backend_id: monitor.id.clone(),
            });
        }

        for ws in &raw.workspaces {
            let monitor = names.get(ws.monitor.as_str()).cloned().unwrap_or_default();
            next.workspaces
                .push(self.workspace(&ws.id, &ws.name, monitor));
        }
        // The one on a monitor is always there to Hyprland, even when it is empty and
        // the window manager has dropped it under a special one.
        for monitor in &next.monitors {
            if next.workspaces.iter().all(|ws| ws.name != monitor.active) {
                let key = format!("under:{}", monitor.active);
                let missing = self.workspace(&key, &monitor.active, monitor.name.clone());
                next.workspaces.push(missing);
            }
        }

        let mut left: HashSet<&str> = HashSet::new();
        for window in &raw.windows {
            let find = |name: &str| next.workspaces.iter().position(|ws| ws.name == name);
            let Some(mut at) = find(&window.workspace) else {
                continue;
            };
            // Without a place it is new to the window manager. If we know it, it went and came
            // back since the last look, and the rules are for it once more.
            let before = self.now.window(window.handle);
            if window.unplaced && before.is_none_or(|before| !before.unplaced) {
                self.forget(window.handle);
            }
            let on = next.workspaces[at].monitor.clone();
            let minimized = window.state == WindowState::Minimized;
            if minimized && !is_special(&window.workspace) {
                left.insert(&window.workspace);
                at = find(MINIMIZED).unwrap_or_else(|| {
                    let new = self.workspace(MINIMIZED, MINIMIZED, on.clone());
                    next.workspaces.push(new);
                    next.workspaces.len() - 1
                });
            }
            // As omarchy-hyprland-window-minimize does it, for one that has come without that: its
            // own button was pressed, or it was minimised before the window manager knew it.
            let before = self.now.window(window.handle);
            let was = before.map(|before| &before.workspace);
            let into =
                next.workspaces[at].name == MINIMIZED && was.is_none_or(|was| was != MINIMIZED);
            let from = if minimized {
                Some(&window.workspace)
            } else {
                was
            };
            if into && let Some(from) = from.filter(|from| !is_special(from)) {
                let tags = self.tags.entry(window.handle).or_default();
                tags.retain(|tag| !tag.starts_with(MINIMIZED_FROM));
                tags.insert(format!("{MINIMIZED_FROM}{from}"));
            }
            let placed = !window.unplaced && before.is_some_and(|before| before.unplaced);
            if window.workspace == MINIMIZED && (into || placed) {
                self.put_away.push(window.handle);
            }
            let ws = &mut next.workspaces[at];
            ws.windows += 1;
            let fullscreen = match window.state {
                WindowState::Maximized => 1,
                WindowState::Fullscreen => 2,
                _ => 0,
            };
            ws.fullscreen |= fullscreen != 0;
            let monitor = next.monitors.iter().find(|monitor| monitor.name == on);
            let (origin, scale) = monitor.map_or((Rect::default(), 1.0), |m| (m.rect, m.scale));
            let logical = |pixels: i32| (f64::from(pixels) / scale).round() as i64;
            let rect = window.rect;
            let class = class_for(&window.process);
            let rule_alias = before
                .filter(|w| w.backend_id == window.id && w.pid == window.pid)
                .map(|w| w.rule_alias)
                .unwrap_or_else(|| {
                    crate::model::rule_alias(&class, &self.machine.window_class(window.handle))
                });
            next.windows.push(Window {
                address: window.handle,
                backend_id: window.id.clone(),
                workspace: ws.name.clone(),
                monitor: on,
                rect,
                at: (
                    i64::from(origin.x) + logical(rect.x - origin.x),
                    i64::from(origin.y) + logical(rect.y - origin.y),
                ),
                size: (logical(rect.w), logical(rect.h)),
                floating: window.floats || window.state == WindowState::Floating,
                fullscreen,
                minimized,
                class,
                rule_alias,
                title: window.title.clone(),
                pid: window.pid,
                modal: window.modal,
                unplaced: window.unplaced,
                kept: window.kept,
                pinned: window.pinned || window.unmanaged == Some(Reason::AlwaysOnTop),
                unmanaged: window.unmanaged,
            });
            let window = next.windows.last().expect("just added");
            let before = self.now.window(window.address);
            if let Some(reason) = window.unmanaged
                && before.is_none_or(|before| before.unmanaged != window.unmanaged)
            {
                let (address, class) = (window.address, &window.class);
                log::line(&format!(
                    "window {address:x} ({class}) goes its own way: {reason}"
                ));
            }
        }
        for ws in &mut next.workspaces {
            ws.visible = on_screen.contains(&ws.name);
        }
        // Only minimized windows are left there, so to Hyprland it is gone.
        let shown = |name: &String| next.monitors.iter().any(|m| m.active == *name);
        next.workspaces.retain(|ws| {
            ws.windows > 0 || ws.visible || shown(&ws.name) || !left.contains(&*ws.name)
        });
        let monitor = raw.focused_monitor.as_deref().and_then(|id| names.get(id));
        next.focused_monitor = monitor.or(names.values().next()).cloned();
        next.focused_window = raw
            .focused_window
            .filter(|handle| next.window(*handle).is_some_and(|w| !w.minimized));
        next.keys_elsewhere = raw.keys_elsewhere;
        next.keys_kept = raw.keys_kept;
        next.refused = raw.refused;
        next.history = raw.history;
        if let Some(monitor) = next.focused_monitor() {
            let active = (monitor.active.clone(), monitor.backend_id.clone());
            if self.recent_workspaces.first() != Some(&active) {
                self.recent_workspaces.retain(|(name, _)| *name != active.0);
                self.recent_workspaces.insert(0, active);
            }
        }
        self.refade |=
            next.windows != self.now.windows || next.focused_window != self.now.focused_window;
        self.now = next;
    }

    fn workspace(&mut self, key: &str, name: &str, monitor: String) -> Workspace {
        Workspace {
            key: key.to_owned(),
            id: self.ids.id(name),
            name: name.to_owned(),
            monitor,
            special: is_special(name),
            ..Workspace::default()
        }
    }

    /// The config has loaded and has said where the windows belong that were open before
    /// us. Now they get their place, and later ones as soon as the rules have run.
    pub fn begin(&mut self) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        self.sync();
        let windows = self.now.windows.iter().filter(|w| w.unplaced).cloned();
        self.admit(windows.collect());
    }

    /// The rules are done with these windows, and now they get their place.
    fn admit(&mut self, windows: Vec<Window>) {
        if windows.is_empty() {
            return;
        }
        // One that goes on painting out of sight lies elsewhere, so that has to be known
        // first, of the workspace the rules have put it on.
        self.sync_quietly();
        self.fade();
        self.dirty = true;
        for window in windows {
            if let Err(error) = self.ask(&Action::Admit(window.address)) {
                log::failure(
                    &format!("WARN placing {}", window.class),
                    &error.to_string(),
                );
            }
        }
    }

    fn forget(&mut self, window: u64) {
        self.tags.remove(&window);
        self.initial.remove(&window);
        self.props.remove(&window);
        self.serials.remove(&window);
        self.agents.get_mut().remove(&window);
    }

    /// Whether the user has turned the dock off. As the command for it asks, there would be no way
    /// back for a window then.
    fn has_no_dock(&self) -> bool {
        let home = self.config.parent().and_then(Path::parent);
        let file = home.map(|home| home.join("omarchy/shell.json"));
        let settings = file.and_then(|file| std::fs::read_to_string(file).ok());
        let settings = settings.and_then(|text| serde_json::from_str::<Value>(&text).ok());
        settings.is_some_and(|all| all["dock"]["visibility"] == "off")
    }

    /// Puts windows that just opened through the rules, which have to be there for that.
    fn greet(&mut self) {
        if self.loading {
            return;
        }
        for window in std::mem::take(&mut self.put_away) {
            let mut tags = self.tags.get(&window).into_iter().flatten();
            let from = tags.find_map(|tag| tag.strip_prefix(MINIMIZED_FROM));
            if let Some(workspace) = from.map(str::to_owned)
                && self.has_no_dock()
                && let Err(error) = self.act(Action::MoveToWorkspace { window, workspace })
            {
                log::failure("WARN a window that was minimised", &error);
            }
        }
        self.tags
            .retain(|address, _| self.now.window(*address).is_some());
        self.initial
            .retain(|address, _| self.now.window(*address).is_some());
        self.props
            .retain(|address, _| self.now.window(*address).is_some());
        self.serials
            .retain(|address, _| self.now.window(*address).is_some());
        self.agents
            .get_mut()
            .retain(|address, _| self.now.window(*address).is_some());
        self.untold
            .retain(|address, _| self.now.window(*address).is_some());
        self.learn_of_tabs();
        let new: Vec<Window> = self
            .now
            .windows
            .iter()
            .filter(|window| !self.initial.contains_key(&window.address))
            .cloned()
            .collect();
        let mut done = Vec::new();
        for window in new {
            let names = (window.class.clone(), window.title.clone());
            self.initial.insert(window.address, names);
            self.serials.insert(window.address, self.next_serial);
            self.next_serial += 1;
            let mut effects = self.outcome(&window).effects;
            for (name, value) in self.expected_rules(&window).unwrap_or_default() {
                rules::say(&mut effects, &name, &value);
            }
            self.apply(&window, effects);
            if window.unplaced && self.begun {
                done.push(window);
            }
        }
        self.admit(done);
    }

    fn apply(&mut self, window: &Window, effects: Effects) {
        for (name, value) in rule_order(effects) {
            if let Err(error) = self.effect(window, &name, &value) {
                log::failure(&format!("WARN rule {name} on {}", window.class), &error);
            }
        }
    }

    /// Terminals nobody knew the owner of may have a tab by now. One that is the user's comes
    /// to where he is, as a window does that opens now.
    fn learn_of_tabs(&mut self) {
        let told = |(window, _): &(&u64, &Duration)| !(self.tabs)(**window).is_empty();
        let told = self.untold.iter().filter(told);
        let told: Vec<(u64, Duration)> = told.map(|(window, since)| (*window, *since)).collect();
        for (address, since) in told {
            let Some(window) = self.now.window(address).cloned() else {
                continue;
            };
            let before = self.outcome(&window).effects;
            self.untold.remove(&address);
            let mut effects = self.outcome(&window).effects;
            let apart = before.get("workspace").and_then(text_of);
            let expected = self.expected_rules(&window).unwrap_or_default();
            let told = |effects: &Effects| effects.contains_key("workspace");
            let apart = apart.filter(|_| !told(&effects) && !told(&expected));
            let apart = apart
                .is_some_and(|name| name.trim_end_matches("silent").trim_end() == window.workspace);
            effects.retain(|name, value| before.get(name) != Some(value));
            for (name, value) in &expected {
                rules::say(&mut effects, name, value);
            }
            let after = (self.clock)().at.saturating_sub(since).as_millis();
            log::line(&format!(
                "terminal {address:x}: it has a tab now, after {after} ms"
            ));
            winmakase_profile::odd("tab-came").set("after_ms", after);
            if apart && let Err(error) = self.bring_here(&window) {
                log::failure("WARN bringing a terminal", &error);
            }
            self.apply(&window, effects);
            self.refade = true;
        }
    }

    /// Puts a window where it would have opened, with the keyboard in it.
    fn bring_here(&mut self, window: &Window) -> Done {
        let monitor = self.now.focused_monitor().ok_or("no monitor")?;
        let workspace = monitor.active.clone();
        self.act(Action::FollowTo {
            window: window.address,
            workspace,
        })
    }

    /// Sends windows that were open before the config was there to the workspace their
    /// program belongs on. Their other rules are for a window that opens.
    pub fn set_apart(&mut self) {
        self.sync();
        let apart = |window: &&Window| {
            let subject = self.subject(window);
            let rules = self.rules.iter().rev();
            let mut rules = rules.filter(|rule| rule.applies(&subject));
            let workspace = rules.find_map(WindowRule::sets_apart)?;
            (window.workspace != workspace).then_some((window.address, workspace))
        };
        let windows = self.now.windows.iter().filter(|window| !window.kept);
        let found: Vec<(u64, String)> = windows.filter_map(|window| apart(&window)).collect();
        for (window, workspace) in found {
            if let Err(error) = self.act(Action::MoveToWorkspace { window, workspace }) {
                log::failure("WARN a window that belongs elsewhere", &error);
            }
        }
    }

    /// Whether a window may still come that we have rules for.
    fn expects(&mut self) -> bool {
        let now = Instant::now();
        for late in self
            .expected
            .extract_if(.., |expected| expected.until <= now)
        {
            // Its window came by a way we cannot follow, or it opened none.
            winmakase_profile::odd("rules-without-a-window").set("program", late.name);
        }
        !self.expected.is_empty()
    }

    /// The rules that its program was started with, if this is the first window it opens.
    fn expected_rules(&mut self, window: &Window) -> Option<serde_json::Map<String, Value>> {
        if !self.expects() {
            return None;
        }
        let origins = self.origins_of(window);
        let of = |expected: &Expected| origins.contains(&Origin::Launch(expected.launch.number));
        let index = self.expected.iter().position(of)?;
        self.expected.remove(index).rules.as_object().cloned()
    }

    /// Who started what the window shows. In a terminal that is what runs in its tabs.
    fn origins_of(&self, window: &Window) -> Vec<Origin> {
        let programs = match window.class == TERMINAL {
            true => (self.tabs)(window.address),
            false => vec![window.pid],
        };
        let launches: Vec<Launch> = self.expected.iter().map(|e| e.launch).collect();
        let draws = |pid| {
            let mut windows = self.now.windows.iter();
            windows.any(|w| w.pid == pid && w.rule_alias != Some("conhost"))
        };
        let about = About {
            us: std::process::id(),
            agents: &self.settings.agents,
            launches: &launches,
            draws: &draws,
        };
        let mut origins = self.origins.borrow_mut();
        let programs = programs.into_iter();
        programs.map(|pid| origins.of(pid, &about)).collect()
    }

    fn pin(&mut self, window: &Window, on: bool) -> Done {
        if on && (!window.floating || window.fullscreen > 0) {
            return Err("Window does not qualify to be pinned".into());
        }
        let window = window.address;
        self.act(Action::Pin { window, on })
    }

    fn effect(&mut self, window: &Window, name: &str, value: &Value) -> Done {
        let handle = window.address;
        let on = value.as_bool().unwrap_or(false);
        match name {
            "workspace" => {
                let text = text_of(value).unwrap_or_default();
                let silent = text.strip_suffix("silent").map(str::trim);
                let target = self.workspace_name(silent.unwrap_or(&text))?;
                if target == window.workspace {
                    return Ok(());
                }
                self.send_to(window, target, silent.is_none())
            }
            "float" if window.floating != on => self.act(Action::Float { window: handle, on }),
            // Nothing comes of it for a tile, here as there.
            "pin" if on => self.act(Action::Pin { window: handle, on }),
            // The first is done already, the others whenever something changes.
            "float" | "opacity" | "opaque" | "render_unfocused" => Ok(()),
            "fullscreen" if on => self.act(Action::Fullscreen {
                window: handle,
                maximized: false,
            }),
            "maximize" if on => self.act(Action::Fullscreen {
                window: handle,
                maximized: true,
            }),
            "center" if on => self.act(Action::Center(handle)),
            "size" | "move" => {
                // Tiled windows get their size from the layout, here as there.
                self.sync_quietly();
                let Some(window) = self.now.window(handle).filter(|w| w.floating).cloned() else {
                    return Ok(());
                };
                let Some(monitor) = self.now.monitor(&window.monitor).cloned() else {
                    return Ok(());
                };
                let whole = (
                    f64::from(monitor.rect.w) / monitor.scale,
                    f64::from(monitor.rect.h) / monitor.scale,
                );
                let size = (window.size.0 as f64, window.size.1 as f64);
                let terms = Terms {
                    monitor: whole,
                    window: size,
                };
                let bad = || format!("cannot work out {value}");
                let x = rules::measure(&value[0], terms, whole.0).ok_or_else(bad)?;
                let y = rules::measure(&value[1], terms, whole.1).ok_or_else(bad)?;
                let pixels = |n: f64| (n * monitor.scale).round() as i32;
                self.act(if name == "size" {
                    Action::ResizeTo {
                        window: handle,
                        w: pixels(x),
                        h: pixels(y),
                    }
                } else {
                    Action::MoveTo {
                        window: handle,
                        x: monitor.rect.x + pixels(x),
                        y: monitor.rect.y + pixels(y),
                    }
                })
            }
            _ => {
                self.record(&format!("window rule {name}"), &value.to_string());
                Ok(())
            }
        }
    }

    /// What the window manager has now.
    fn look(&mut self) -> Result<RawState, String> {
        let why = match winmakase_profile::cause().map(Cause::kind) {
            Some(Kind::Key) => "key",
            Some(Kind::Request) => "request",
            Some(Kind::Window) => "news",
            Some(Kind::Timer) => "timer",
            Some(Kind::Config) => "config",
            None => "idle",
        };
        let _span = Span::new("look").name(why);
        press::count(Count::Looks);
        let mut raw = self.backend.state()?;
        self.hold_tabless(&mut raw);
        Ok(raw)
    }

    /// Leaves out a new window of Windows Terminal until there is a tab in it, for what
    /// runs there may decide where the window goes.
    fn hold_tabless(&mut self, raw: &mut RawState) {
        let there: HashSet<u64> = raw.windows.iter().map(|w| w.handle).collect();
        let asked = self.expects() || self.rules.iter().any(WindowRule::asks_for_agents);
        let known = &self.initial;
        let new = |handle: &u64| there.contains(handle) && !known.contains_key(handle);
        self.tabless.retain(|handle, _| new(handle));
        if !asked {
            return;
        }
        let at = (self.clock)().at;
        raw.windows.retain(|window| {
            if window.process != TERMINAL || known.contains_key(&window.handle) {
                return true;
            }
            let since = at.saturating_sub(*self.tabless.entry(window.handle).or_insert(at));
            let tabs = (self.tabs)(window.handle).len();
            let ready = tabs > 0 || since > TAB;
            if ready {
                if tabs == 0 {
                    self.untold.insert(window.handle, at.saturating_sub(since));
                    drop(winmakase_profile::odd("tab-late"));
                }
                log::line(&format!(
                    "terminal {:x}: {tabs} tabs after {} ms",
                    window.handle,
                    since.as_millis()
                ));
            }
            ready
        });
    }

    /// Whether there is a terminal that nobody knows the owner of.
    pub fn asks_whose(&self) -> bool {
        self.waits() || !self.untold.is_empty()
    }

    /// Whether to look again soon.
    pub fn waits(&self) -> bool {
        !self.tabless.is_empty()
    }

    /// A fresh look without running rules again.
    fn sync_quietly(&mut self) {
        if self.dirty
            && let Ok(raw) = self.look()
        {
            self.describe(raw);
        }
    }

    /// Whether an agent opened it. A terminal is an agent's if all its tabs are: with one of
    /// yours in it, it is yours.
    fn is_agents(&self, window: &Window) -> bool {
        if let Some(known) = self.agents.borrow().get(&window.address) {
            return *known;
        }
        let origins = self.origins_of(window);
        let all = !origins.is_empty() && origins.iter().all(|origin| *origin == Origin::Agent);
        for origin in origins {
            // An agent's shell is often gone before the window is there, and then so is the
            // only sign that it was the agent's. How often that is, this line has to say.
            if let Origin::Unknown(up) = origin {
                let mut odd = winmakase_profile::odd("started-by-one-who-has-gone");
                odd.set("class", &window.class);
                odd.set("win", format_args!("{:x}", window.address));
                odd.set("steps_up", up);
            }
        }
        self.agents.borrow_mut().insert(window.address, all);
        all
    }

    fn subject(&self, window: &Window) -> Subject {
        let initial = self.initial.get(&window.address).cloned();
        let (initial_class, initial_title) =
            initial.unwrap_or_else(|| (window.class.clone(), window.title.clone()));
        let untold = self.untold.contains_key(&window.address);
        Subject {
            class: window.class.clone(),
            class_alias: window.rule_alias,
            title: window.title.clone(),
            initial_class,
            initial_title,
            workspace: window.workspace.clone(),
            floating: window.floating,
            fullscreen: window.fullscreen > 0,
            modal: window.modal,
            pinned: window.pinned,
            tags: self.tags.get(&window.address).cloned().unwrap_or_default(),
            untold,
            agents: !untold
                && self.rules.iter().any(WindowRule::asks_for_agents)
                && self.is_agents(window),
        }
    }

    fn outcome(&self, window: &Window) -> rules::Outcome {
        rules::evaluate(&self.rules, &self.subject(window))
    }

    pub fn tags_of(&self, window: &Window) -> Vec<String> {
        self.outcome(window).tags
    }

    /// The window's stableId.
    pub fn serial_of(&self, window: &Window) -> String {
        let serial = self.serials.get(&window.address);
        serial.map_or_else(String::new, |serial| format!("{serial:x}"))
    }

    /// The three `OPACITIES` of a window, and whether it is solid whatever they say.
    fn opacities(&self, window: &Window, effects: &Effects) -> ([f64; 3], bool) {
        let props = self.props.get(&window.address).cloned();
        let props = props.unwrap_or_default();
        let mut all = effects.get("opacity").map_or([1.0; 3], rules::opacities);
        for (opacity, asked) in all.iter_mut().zip(props.opacity) {
            *opacity = asked.unwrap_or(*opacity);
        }
        let ruled = || effects.get("opaque").is_some_and(rules::truthy);
        (all, props.opaque.unwrap_or_else(ruled))
    }

    /// What `hyprctl getprop` prints for the properties that do something here.
    pub fn prop(&self, window: &Window, name: &str) -> Option<String> {
        let (opacities, opaque) = self.opacities(window, &self.outcome(window).effects);
        if name == "opaque" {
            return Some(opaque.to_string());
        }
        let at = OPACITIES.iter().position(|known| *known == name)?;
        Some(opacities[at].to_string())
    }

    /// Makes every window as solid as the rules and the keys now have it, and says which
    /// workspaces have one that is to go on painting.
    fn fade(&mut self) {
        if !std::mem::take(&mut self.refade) {
            return;
        }
        let blur = self.glassy;
        let mut faded = HashMap::new();
        let mut painting = BTreeSet::new();
        for window in &self.now.windows {
            let effects = self.outcome(window).effects;
            if effects.get("render_unfocused").is_some_and(rules::truthy) {
                painting.insert(window.workspace.clone());
            }
            let (opacities, opaque) = self.opacities(window, &effects);
            let at = if window.fullscreen == 2 {
                2
            } else {
                usize::from(self.now.focused_window != Some(window.address))
            };
            let solid = blur && (window.floating || window.pinned || is_special(&window.workspace));
            let alpha = if opaque || solid { 1.0 } else { opacities[at] };
            faded.insert(
                window.address,
                (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            );
        }
        let before = std::mem::replace(&mut self.faded, faded.clone());
        for (window, alpha) in faded {
            if before.get(&window).copied().unwrap_or(u8::MAX) == alpha {
                continue;
            }
            match self.backend.run(&Action::Fade { window, alpha }) {
                Ok(()) => {}
                Err(Refused::Cannot(_)) => self.record("window rule opacity", ""),
                Err(error) => log::failure("WARN opacity", &error.to_string()),
            }
        }
        let before = std::mem::replace(&mut self.painting, painting.clone());
        for workspace in before.symmetric_difference(&painting) {
            let asked = self.ask(&Action::KeepPainting {
                workspace: workspace.clone(),
                on: painting.contains(workspace),
            });
            match asked {
                Ok(()) => {}
                Err(Refused::Cannot(_)) => self.record("window rule render_unfocused", "true"),
                Err(error) => log::failure("WARN painting", &error.to_string()),
            }
        }
    }

    /// The gaps the rules give single workspaces, with what a rule leaves out from the
    /// look.
    fn workspace_gaps(&self) -> BTreeMap<String, Gaps> {
        let general = self.general_gaps();
        let own = |rule: &Value| {
            let name = ruled_workspace(rule)?;
            let (inner, outer) = (sides(&rule["gaps_in"]), sides(&rule["gaps_out"]));
            if inner.is_none() && outer.is_none() {
                return None;
            }
            let gaps = Gaps {
                between: inner.map_or(general.between, |inner| inner[0] * 2),
                edges: outer.unwrap_or(general.edges),
            };
            Some((name, gaps))
        };
        self.workspace_rules.iter().filter_map(own).collect()
    }

    /// Tells the window manager about those that changed. What it cannot do counts as
    /// not done, and is asked again when a rule changes.
    fn regap(&mut self) {
        if !std::mem::take(&mut self.regap) {
            return;
        }
        let wanted = self.workspace_gaps();
        let all: BTreeSet<&String> = self.gaps.keys().chain(wanted.keys()).collect();
        let changed = |name: &&&String| self.gaps.get(**name) != wanted.get(**name);
        let changed: Vec<String> = all.iter().filter(changed).copied().cloned().collect();
        for workspace in changed {
            let gaps = wanted.get(&workspace).copied();
            let asked = self.ask(&Action::WorkspaceGaps {
                workspace: workspace.clone(),
                gaps,
            });
            match asked {
                Ok(()) => {
                    self.dirty = true;
                    self.gaps.remove(&workspace);
                    self.gaps.extend(gaps.map(|gaps| (workspace, gaps)));
                }
                Err(Refused::Cannot(_)) => {
                    let mut rules = self.workspace_rules.clone().into_iter();
                    let named = |rule: &Value| ruled_workspace(rule).as_ref() == Some(&workspace);
                    self.record_rule(&rules.find(named).unwrap_or_default(), &GAPS);
                }
                Err(error) => log::failure("WARN workspace gaps", &error.to_string()),
            }
        }
    }

    /// Notes these parts of a workspace rule as not done.
    fn record_rule(&mut self, rule: &Value, parts: &[&str]) {
        for (name, value) in rule.as_object().into_iter().flatten() {
            if parts.contains(&name.as_str()) {
                self.record(&format!("workspace rule {name}"), &value.to_string());
            }
        }
    }

    pub fn initial_of(&self, window: &Window) -> (String, String) {
        let subject = self.subject(window);
        (subject.initial_class, subject.initial_title)
    }

    // What changed ---------------------------------------------------------

    /// Windows that were open when the window manager started are on 1, 2 and 3, by their
    /// monitor. To Omarchy those are all the first monitor's, and it would bring them there
    /// with their windows. So each monitor begins with a number of its own. One that shows a
    /// workspace from before a restart has its number already.
    pub fn number_monitors(&mut self, own: &HashMap<String, (u32, u32)>) {
        self.sync();
        let kept = |m: &&Monitor| {
            let windows = &self.now.windows;
            windows.iter().any(|w| w.kept && w.workspace == m.active)
        };
        let monitors = self.now.monitors.iter().filter(|m| !kept(m));
        let mut started: Vec<(u32, (u32, u32))> = monitors
            .filter_map(|m| Some((m.active.parse().ok()?, *own.get(&m.name)?)))
            .collect();
        // The lowest number is the first that another monitor may need.
        started.sort_unstable();
        for (number, (first, last)) in started {
            let free = |n: &u32| self.now.workspace(&n.to_string()).is_none();
            let Some(to) = (first..=last).find(free) else {
                continue;
            };
            if (first..to).contains(&number) {
                continue;
            }
            let done = self.rename_workspace(&number.to_string(), &to.to_string());
            if let Err(error) = done {
                log::failure("WARN a monitor's first workspace", &error);
            }
            self.sync();
        }
    }

    fn rename_workspace(&mut self, from: &str, to: &str) -> Done {
        self.act(Action::RenameWorkspace {
            from: from.to_owned(),
            to: to.to_owned(),
        })?;
        for (name, _) in &mut self.recent_workspaces {
            if name == from {
                to.clone_into(name);
            }
        }
        // Where a minimized window goes back to.
        let was = format!("{MINIMIZED_FROM}{from}");
        for tags in self.tags.values_mut() {
            if tags.remove(&was) {
                tags.insert(format!("{MINIMIZED_FROM}{to}"));
            }
        }
        Ok(())
    }

    /// A window manager starts a monitor on the first free number, which may be that of a
    /// workspace Omarchy is about to bring back. So the empty one on these monitors moves
    /// up.
    fn make_room(&mut self, on: impl Fn(&Monitor) -> bool) {
        let now = &self.now;
        let empty = |ws: &&Workspace| ws.windows == 0 && !ws.special;
        let started = now.monitors.iter().filter(|m| on(m));
        let started = started.filter_map(|m| now.workspace(&m.active).filter(empty));
        let started: Vec<String> = started.map(|ws| ws.name.clone()).collect();
        let free = |n: &String| now.workspace(n).is_none();
        let numbers = (1..=MOST).rev().map(|n| n.to_string());
        let free: Vec<String> = numbers.filter(free).collect();
        for (from, to) in started.into_iter().zip(free) {
            if let Err(error) = self.rename_workspace(&from, &to) {
                log::failure("WARN making room for a workspace", &error);
            }
        }
        self.sync();
    }

    /// Compares the desktop with what was last announced, in the order Hyprland
    /// announces things: what appears before what uses it, and what goes last.
    pub fn changes(&mut self) -> Vec<Event> {
        if self.relook {
            self.apply_look();
        }
        self.regap();
        self.sync();
        let before = &self.told.monitors;
        // After a restart with no monitors, the surviving windows are listed
        // before the desk admits them together and knows which has the keyboard.
        // Omarchy restores that window on monitor.added, or focuses the first
        // monitor if we announce it too soon. Admission sends the next change.
        if before.is_empty()
            && !self.now.monitors.is_empty()
            && self.now.windows.iter().any(|w| w.kept && w.unplaced)
        {
            return std::mem::take(&mut self.outbox);
        }
        let known: Vec<String> = before.iter().map(|m| m.key.clone()).collect();
        let new = |m: &Monitor| !known.is_empty() && !known.contains(&m.key);
        self.arriving = self.now.monitors.iter().any(new);
        if self.arriving {
            self.make_room(new);
        }
        self.fade();
        let mut events = std::mem::take(&mut self.outbox);
        let (old, new) = (std::mem::take(&mut self.told), self.now.clone());
        let monitor_id = |m: &Monitor| m.key.clone();
        let mon = |snapshot: &Snapshot, name: &str| {
            snapshot.monitor(name).map(monitor_id).unwrap_or_default()
        };
        let window_key = |address: u64| (address as i64).to_string();
        // Not Hyprland's: there nothing comes between a surface and the keyboard. The shell then
        // closes what would stand there and hear nothing.
        let refused = new.refused.iter().filter(|it| !old.refused.contains(it));
        events.extend(refused.map(|(window, number)| Event {
            lines: vec![format!("winmakaserefused>>0x{window:x},{number}")],
            lua: None,
        }));

        // Nor is this. Whoever means to type something looks again who has the keyboard.
        let hands = self.backend.holder().typing.count;
        if std::mem::replace(&mut self.told_hands, hands) != hands {
            events.push(Event {
                lines: vec![changed_hands(hands)],
                lua: None,
            });
        }

        // One that got another number is the same workspace. Omarchy forgets where it came
        // from when it hears that it is new.
        let renamed = |ws: &Workspace| {
            let was = old.workspace_by_key(&ws.key);
            was.filter(|was| was.name != ws.name)
        };

        let mut layout = false;
        for m in new.monitors.iter().filter(|m| {
            let was = old.monitor(&m.name);
            was.is_none_or(|was| was.key != m.key)
        }) {
            layout = true;
            say(
                &mut events,
                vec![
                    format!("monitoradded>>{}", m.name),
                    format!("monitoraddedv2>>{},{},{}", m.id, m.name, m.description),
                ],
                "monitor.added",
                vec![("monitor", monitor_id(m))],
            );
        }
        for ws in new
            .workspaces
            .iter()
            .filter(|ws| old.workspace(&ws.name).is_none())
        {
            // The shell knows a workspace by its number, so to it this one is new.
            let mut lines = vec![
                format!("createworkspace>>{}", ws.name),
                format!("createworkspacev2>>{},{}", ws.address(), ws.name),
            ];
            if let Some(was) = renamed(ws) {
                lines.push(format!(
                    "changeworkspaceid>>{},{}",
                    was.address(),
                    ws.address()
                ));
                events.push(Event { lines, lua: None });
            } else {
                let this = vec![("workspace", ws.key.clone())];
                events.push(Event {
                    lines,
                    lua: Some(("workspace.created", this)),
                });
            }
        }
        for ws in &new.workspaces {
            let Some(was) = old.workspace(&ws.name) else {
                continue;
            };
            if was.monitor != ws.monitor && !ws.monitor.is_empty() {
                say(
                    &mut events,
                    vec![
                        format!("moveworkspace>>{},{}", ws.name, ws.monitor),
                        format!(
                            "moveworkspacev2>>{},{},{}",
                            ws.address(),
                            ws.name,
                            ws.monitor
                        ),
                    ],
                    "workspace.move_to_monitor",
                    vec![
                        ("workspace", ws.key.clone()),
                        ("monitor", mon(&new, &ws.monitor)),
                    ],
                );
            }
        }
        for w in &new.windows {
            let address = format!("{:x}", w.address);
            let ws = new.workspace(&w.workspace);
            let (ws_address, ws_key) =
                ws.map_or_else(Default::default, |ws| (ws.address(), ws.key.clone()));
            let this = ("window", window_key(w.address));
            let Some(was) = old.window(w.address) else {
                // Class and title are free text, and a comma or newline in the
                // class would shift the fields after it.
                let title = w.title.replace('\n', " ");
                say(
                    &mut events,
                    vec![format!(
                        "openwindow>>{address},{},{},{title}",
                        w.workspace, w.class
                    )],
                    "window.open",
                    vec![this],
                );
                continue;
            };
            if was.workspace != w.workspace {
                let moved = old
                    .workspace(&was.workspace)
                    .is_none_or(|ws| ws.key != ws_key);
                let arguments = vec![this.clone(), ("workspace", ws_key)];
                events.push(Event {
                    lines: vec![
                        format!("movewindow>>{address},{}", w.workspace),
                        format!("movewindowv2>>{address},{ws_address},{}", w.workspace),
                    ],
                    lua: moved.then_some(("window.move_to_workspace", arguments)),
                });
            }
            if was.floating != w.floating {
                say(
                    &mut events,
                    vec![format!(
                        "changefloatingmode>>{address},{}",
                        i32::from(w.floating)
                    )],
                    "window.floating",
                    vec![this.clone()],
                );
            }
            if was.pinned != w.pinned {
                say(
                    &mut events,
                    vec![format!("pin>>{address},{}", i32::from(w.pinned))],
                    "window.pin",
                    vec![this.clone()],
                );
            }
            if was.fullscreen != w.fullscreen {
                say(
                    &mut events,
                    vec![format!("fullscreen>>{}", i32::from(w.fullscreen > 0))],
                    "window.fullscreen",
                    vec![this.clone()],
                );
            }
            if was.title != w.title {
                say(
                    &mut events,
                    vec![
                        format!("windowtitle>>{address}"),
                        format!("windowtitlev2>>{address},{}", w.title.replace('\n', " ")),
                    ],
                    "window.title",
                    vec![this],
                );
            }
        }

        for w in old
            .windows
            .iter()
            .filter(|w| new.window(w.address).is_none())
        {
            let this = vec![("window", window_key(w.address))];
            events.push(Event {
                lines: vec![format!("closewindow>>{:x}", w.address)],
                lua: Some(("window.close", this.clone())),
            });
            events.push(Event {
                lines: Vec::new(),
                lua: Some(("window.destroy", this)),
            });
        }

        let special_changed = |m: &&Monitor| {
            let was = old.monitor(&m.name).and_then(|was| was.special.as_ref());
            was != m.special.as_ref()
        };
        let special = |m: &Monitor| {
            let ws = m.special.as_deref().and_then(|name| new.workspace(name));
            let (address, name) =
                ws.map_or_else(Default::default, |ws| (ws.address(), ws.name.as_str()));
            Event {
                lines: vec![
                    format!("activespecial>>{name},{}", m.name),
                    format!("activespecialv2>>{address},{name},{}", m.name),
                ],
                lua: Some((
                    "workspace.special_active",
                    vec![
                        ("workspace", ws.map(|ws| ws.key.clone()).unwrap_or_default()),
                        ("monitor", monitor_id(m)),
                    ],
                )),
            }
        };
        let focus = (old.focused_window != new.focused_window).then(|| {
            let window = new.focused_window.and_then(|address| new.window(address));
            let lines = match window {
                Some(w) => vec![
                    format!("activewindow>>{},{}", w.class, w.title.replace('\n', " ")),
                    format!("activewindowv2>>{:x}", w.address),
                ],
                None => vec!["activewindow>>,".to_owned(), "activewindowv2>>".to_owned()],
            };
            let key = window.map(|w| window_key(w.address)).unwrap_or_default();
            Event {
                lines,
                lua: Some(("window.active", vec![("window", key)])),
            }
        });
        // A special workspace closes first and opens last. Focus leaves the old window
        // before the workspace changes, and goes to the new one once its monitor
        // is known.
        let (closing, opening): (Vec<_>, Vec<_>) = new
            .monitors
            .iter()
            .filter(special_changed)
            .partition(|m| m.special.is_none());
        let (lost, found) = match new.focused_window {
            None => (focus, None),
            Some(_) => (None, focus),
        };
        events.extend(closing.into_iter().map(special));
        events.extend(lost);

        let focused_monitor = new.focused_monitor.clone().unwrap_or_default();
        let hop = old.focused_monitor != new.focused_monitor;
        let focused_lines = |m: &Monitor| {
            let ws = new.workspace(&m.active).map(Workspace::address);
            let ws = ws.unwrap_or_default();
            vec![
                format!("focusedmon>>{},{}", m.name, m.active),
                format!("focusedmonv2>>{},{ws}", m.name),
            ]
        };
        // The shell gives a workspace change to whichever monitor has focus, so a
        // change on another one is told as a visit there and back.
        let mut visited = false;
        for m in &new.monitors {
            let was = old.monitor(&m.name);
            if was.is_some_and(|was| was.active != m.active) && m.name != focused_monitor {
                visited = true;
                events.push(Event {
                    lines: focused_lines(m),
                    lua: None,
                });
            }
        }
        if let Some(m) = new.monitor(&focused_monitor)
            && (hop || visited)
        {
            events.push(Event {
                lines: focused_lines(m),
                lua: hop.then(|| ("monitor.focused", vec![("monitor", monitor_id(m))])),
            });
        }
        events.extend(found);
        if let Some(m) = new.monitor(&focused_monitor) {
            let was = old.monitor(&m.name);
            if (hop || was.is_some_and(|was| was.active != m.active))
                && let Some(ws) = new.workspace(&m.active)
            {
                events.push(Event {
                    lines: vec![
                        format!("workspace>>{}", ws.name),
                        format!("workspacev2>>{},{}", ws.address(), ws.name),
                    ],
                    lua: Some(("workspace.active", vec![("workspace", ws.key.clone())])),
                });
            }
        }
        events.extend(opening.into_iter().map(special));
        for m in &new.monitors {
            if let Some(was) = old.monitor(&m.name)
                && (was.rect, was.scale.to_bits(), was.reserved)
                    != (m.rect, m.scale.to_bits(), m.reserved)
            {
                layout = true;
            }
        }
        for ws in old
            .workspaces
            .iter()
            .filter(|ws| new.workspace(&ws.name).is_none())
        {
            events.push(Event {
                lines: vec![
                    format!("destroyworkspace>>{}", ws.name),
                    format!("destroyworkspacev2>>{},{}", ws.address(), ws.name),
                ],
                lua: (new.workspace_by_key(&ws.key).is_none())
                    .then(|| ("workspace.removed", vec![("workspace", ws.key.clone())])),
            });
        }
        for m in old
            .monitors
            .iter()
            .filter(|m| new.monitor(&m.name).is_none())
        {
            layout = true;
            events.push(Event {
                lines: vec![
                    format!("monitorremoved>>{}", m.name),
                    format!("monitorremovedv2>>{},{},{}", m.id, m.name, m.description),
                ],
                // One that only changed its name is still there, and Omarchy
                // would send its workspaces to another monitor.
                lua: (new.monitors.iter().all(|n| n.key != m.key))
                    .then(|| ("monitor.removed", vec![("monitor", monitor_id(m))])),
            });
        }
        if layout {
            events.push(Event {
                lines: Vec::new(),
                lua: Some(("monitor.layout_changed", vec![])),
            });
        }

        self.past = Some(old);
        self.told = new;
        events
    }

    /// The handlers have run; what went is gone.
    pub fn announced(&mut self) {
        self.past = None;
    }

    fn find_window(&self, address: u64) -> Option<(&Window, &Snapshot)> {
        [Some(&self.now), self.past.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|snapshot| snapshot.window(address).map(|window| (window, snapshot)))
    }

    // What handles read ----------------------------------------------------

    pub fn window_fields(&mut self, key: i64) -> Option<Value> {
        self.sync();
        let (window, snapshot) = self.find_window(key as u64)?;
        let (initial_class, initial_title) = self.initial_of(window);
        let mut history = snapshot.history.iter();
        let history = history.position(|address| *address == window.address);
        Some(json!({
            "address": format!("0x{:x}", window.address),
            "class": window.class,
            "title": window.title,
            "initial_class": initial_class,
            "initial_title": initial_title,
            "pid": window.pid,
            "workspace": snapshot.workspace(&window.workspace).map(|ws| &ws.key),
            "monitor": snapshot.monitor(&window.monitor).map(|m| &m.key),
            "floating": window.floating,
            "fullscreen": window.fullscreen,
            "fullscreen_client": window.fullscreen,
            "pinned": window.pinned,
            "xwayland": false,
            "mapped": true,
            "hidden": false,
            "tags": self.tags_of(window),
            "at": { "x": window.at.0, "y": window.at.1 },
            "size": { "x": window.size.0, "y": window.size.1 },
            "focus_history_id": history,
            "stable_id": self.serial_of(window),
            "inhibiting_idle": false,
        }))
    }

    pub fn workspace_fields(&mut self, key: &str) -> Option<Value> {
        self.sync();
        let snapshots = [Some(&self.now), self.past.as_ref()];
        let (ws, snapshot) = snapshots
            .into_iter()
            .flatten()
            .find_map(|snapshot| snapshot.workspace_by_key(key).map(|ws| (ws, snapshot)))?;
        let last = snapshot.history.iter().find(|address| {
            snapshot
                .window(**address)
                .is_some_and(|window| window.workspace == ws.name)
        });
        Some(json!({
            "id": ws.id,
            "name": ws.name,
            "monitor": snapshot.monitor(&ws.monitor).map(|m| &m.key),
            "special": ws.special,
            "windows": ws.windows,
            "is_empty": ws.windows == 0,
            "visible": ws.visible,
            "has_fullscreen": ws.fullscreen,
            "last_window": last.map(|address| *address as i64),
            "tiled_layout": self.layout(),
        }))
    }

    pub fn monitor_fields(&mut self, key: &str) -> Option<Value> {
        self.sync();
        let snapshots = [Some(&self.now), self.past.as_ref()];
        let (m, snapshot) = snapshots.into_iter().flatten().find_map(|snapshot| {
            let found = snapshot.monitors.iter().find(|m| m.key == key);
            found.map(|m| (m, snapshot))
        })?;
        let ws = |name: &str| snapshot.workspace(name).map(|ws| ws.key.clone());
        let [left, top, right, bottom] = m.reserved;
        let (width, height) = m.panel();
        Some(json!({
            "id": m.id,
            "name": m.name,
            "description": m.description,
            "make": m.make,
            "model": m.model,
            "serial": m.serial,
            "width": width,
            "height": height,
            "x": m.rect.x,
            "y": m.rect.y,
            "position": { "x": m.rect.x, "y": m.rect.y },
            "size": { "width": width, "height": height },
            "scale": m.scale,
            "transform": m.transform,
            "refresh_rate": m.refresh,
            "reserved": { "left": left, "top": top, "right": right, "bottom": bottom },
            "focused": snapshot.focused_monitor.as_deref() == Some(&m.name),
            "active_workspace": ws(&m.active),
            "active_special_workspace": m.special.as_deref().and_then(ws),
            "is_mirror": false,
            "dpms_status": true,
            "disabled": false,
        }))
    }

    pub fn layout(&self) -> String {
        self.option("general.layout")
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    /// The keys of everything of a kind, for `hl.get_windows` and its like.
    pub fn list(&mut self, kind: &str, filter: &Value) -> Vec<Value> {
        self.sync();
        match kind {
            "monitor" => self.now.monitors.iter().map(|m| json!(m.key)).collect(),
            "workspace" => self.now.workspaces.iter().map(|ws| json!(ws.key)).collect(),
            _ => {
                let workspace = text_of(&filter["workspace"])
                    .map(|text| self.workspace_name(&text).unwrap_or(text));
                let monitor = text_of(&filter["monitor"]);
                let monitor = monitor.map(|text| self.monitor(&text).map(|m| m.name.clone()));
                let tag = filter["tag"].as_str().map(|tag| tag.trim_end_matches('*'));
                let class = filter["class"].as_str();
                let floating = filter["floating"].as_bool();
                let fits = |w: &&Window| {
                    workspace.as_ref().is_none_or(|name| *name == w.workspace)
                        && monitor
                            .as_ref()
                            .is_none_or(|name| name.as_ref() == Ok(&w.monitor))
                        && class.is_none_or(|class| class == w.class)
                        && floating.is_none_or(|floating| floating == w.floating)
                        && tag.is_none_or(|tag| {
                            self.tags_of(w)
                                .iter()
                                .any(|has| has.trim_end_matches('*') == tag)
                        })
                };
                let windows = self.now.windows.iter().filter(fits);
                windows.map(|w| json!(w.address as i64)).collect()
            }
        }
    }

    pub fn find(&mut self, kind: &str, selector: &Value) -> Option<Value> {
        self.sync();
        let text = text_of(selector);
        match kind {
            "window" => self.window(selector).ok().map(|w| json!(w.address as i64)),
            "monitor" => self.monitor(&text?).ok().map(|m| json!(m.key)),
            _ => {
                let name = self.workspace_name(&text?).ok()?;
                self.now.workspace(&name).map(|ws| json!(ws.key))
            }
        }
    }

    pub fn active(&mut self, kind: &str) -> Option<Value> {
        self.sync();
        match kind {
            "window" => {
                let window = self.active_window().ok();
                window.map(|window| json!(window.address as i64))
            }
            "last_window" => {
                let last = self.now.history.get(1);
                last.map(|address| json!(*address as i64))
            }
            "monitor" => self.now.focused_monitor().map(|m| json!(m.key)),
            _ => self.now.active_workspace().map(|ws| json!(ws.key)),
        }
    }

    // Selectors ------------------------------------------------------------

    /// The window a dispatcher means: the active one when it names none.
    pub fn window(&self, selector: &Value) -> Result<&Window, String> {
        let Some(text) = text_of(selector) else {
            return self.active_window();
        };
        let none = || format!("no window {text}");
        if text == "activewindow" {
            return self.window(&Value::Null);
        }
        if let Some(address) = text.strip_prefix("address:") {
            let address = u64::from_str_radix(address.trim_start_matches("0x"), 16);
            return address
                .ok()
                .and_then(|a| self.now.window(a))
                .ok_or_else(none);
        }
        if let Some(pid) = text.strip_prefix("pid:") {
            return self
                .now
                .windows
                .iter()
                .find(|w| w.pid.to_string() == pid)
                .ok_or_else(none);
        }
        let (field, pattern) = text
            .split_once(':')
            .filter(|(field, _)| {
                matches!(
                    *field,
                    "class" | "title" | "initialclass" | "initialtitle" | "tag"
                )
            })
            .unwrap_or(("class", &text));
        let regex = regex::Regex::new(&format!("^(?:{pattern})$")).map_err(|e| e.to_string())?;
        // The one used last, when several fit.
        let ordered = self.now.history.iter();
        let ordered = ordered.filter_map(|address| self.now.window(*address));
        ordered
            .chain(&self.now.windows)
            .find(|w| match field {
                "title" => regex.is_match(&w.title),
                "initialclass" => regex.is_match(&self.initial_of(w).0),
                "initialtitle" => regex.is_match(&self.initial_of(w).1),
                "tag" => self
                    .tags_of(w)
                    .iter()
                    .any(|t| regex.is_match(t.trim_end_matches('*'))),
                _ => regex.is_match(&w.class),
            })
            .ok_or_else(none)
    }

    pub fn monitor(&self, selector: &str) -> Result<&Monitor, String> {
        let here = self.now.focused_monitor().ok_or("no monitors")?;
        let missing = || format!("no monitor {selector}");
        if let Some(found) = self.now.monitor(selector) {
            return Ok(found);
        }
        if selector.is_empty() || selector == "current" {
            return Ok(here);
        }
        if let Some(description) = selector.strip_prefix("desc:") {
            let found = self
                .now
                .monitors
                .iter()
                .find(|m| m.description.starts_with(description));
            return found.ok_or_else(missing);
        }
        if selector.starts_with(['+', '-'])
            && let Ok(step) = selector.parse::<i64>()
        {
            let count = self.now.monitors.len() as i64;
            let at = self
                .now
                .monitors
                .iter()
                .position(|m| m.name == here.name)
                .unwrap_or(0);
            let next = (at as i64 + step).rem_euclid(count);
            return self.now.monitors.get(next as usize).ok_or_else(missing);
        }
        if let Ok(id) = selector.parse::<i64>() {
            return self
                .now
                .monitors
                .iter()
                .find(|m| m.id == id)
                .ok_or_else(missing);
        }
        let direction = Direction::parse(selector).ok_or_else(missing)?;
        let (x, y) = here.rect.center();
        let beyond = |m: &&Monitor| {
            let r = m.rect;
            match direction {
                Direction::Left => r.x + r.w <= here.rect.x,
                Direction::Right => r.x >= here.rect.x + here.rect.w,
                Direction::Up => r.y + r.h <= here.rect.y,
                Direction::Down => r.y >= here.rect.y + here.rect.h,
            }
        };
        let distance = |m: &&Monitor| {
            let (mx, my) = m.rect.center();
            i64::from(mx - x).pow(2) + i64::from(my - y).pow(2)
        };
        let near = self.now.monitors.iter().filter(beyond).min_by_key(distance);
        near.ok_or_else(|| format!("no monitor to the {}", direction.name()))
    }

    /// The name of the workspace a selector means, whether or not it exists yet.
    pub fn workspace_name(&self, selector: &str) -> Result<String, String> {
        let selector = selector.trim();
        if let Some(name) = selector.strip_prefix("name:") {
            return Ok(name.to_owned());
        }
        if let Ok(id) = selector.parse::<i64>()
            && !selector.starts_with('+')
            && let Some(ws) = self.now.workspaces.iter().find(|ws| ws.id == id)
        {
            return Ok(ws.name.clone());
        }
        let current = self.now.active_workspace().map_or(1, |ws| ws.id);
        let monitor = self
            .now
            .focused_monitor()
            .map(|m| m.name.clone())
            .unwrap_or_default();
        let mut open: Vec<&Workspace> = self
            .now
            .workspaces
            .iter()
            .filter(|ws| !ws.special)
            .collect();
        open.sort_by_key(|ws| (ws.id < 0, ws.id.abs()));
        match selector {
            "previous" | "previous_per_monitor" => {
                // One that emptied is gone, and comes back where it was.
                let here = self.now.focused_monitor().map(|m| &m.backend_id);
                let on = |(name, last): &&(String, String)| {
                    selector == "previous"
                        || match self.now.workspace(name) {
                            Some(ws) => ws.monitor == monitor,
                            None => Some(last) == here,
                        }
                };
                let found = self.recent_workspaces.iter().skip(1).find(on);
                return found
                    .map(|(name, _)| name.clone())
                    .ok_or_else(|| "no previous workspace".into());
            }
            "empty" | "emptyn" | "emptym" | "emptynm" => {
                let from = if selector.contains('n') { current } else { 1 };
                let free = |id: &i64| {
                    open.iter()
                        .find(|ws| ws.id == *id)
                        .is_none_or(|ws| ws.windows == 0)
                };
                return Ok((from.max(1)..).find(free).unwrap_or(1).to_string());
            }
            _ => {}
        }
        let (kind, step) = selector.find(['+', '-']).map_or(("", None), |at| {
            (&selector[..at], selector[at..].parse::<i64>().ok())
        });
        match (kind, step) {
            ("", Some(step)) => Ok((current + step).max(1).to_string()),
            ("e" | "m" | "r", Some(step)) => {
                if kind != "e" {
                    open.retain(|ws| ws.monitor == monitor);
                }
                let at = open.iter().position(|ws| ws.id == current).unwrap_or(0) as i64;
                let next = (at + step).rem_euclid(open.len().max(1) as i64);
                let found = open.get(next as usize).map(|ws| ws.name.clone());
                found.ok_or_else(|| "no workspaces".into())
            }
            _ if selector.is_empty() => Err("no workspace named".into()),
            _ => Ok(selector.to_owned()),
        }
    }

    // Doing ----------------------------------------------------------------

    fn act(&mut self, action: Action) -> Done {
        if action.moves_focus() {
            // From here on another window is in front.
            self.pressed_in = None;
        }
        self.regap();
        self.dirty = true;
        press::step(Step::Asked);
        let done = self.ask(&action);
        press::step(Step::Done);
        done.map_err(|refused| refused.to_string())
    }

    fn ask(&mut self, action: &Action) -> Result<(), Refused> {
        let _span = Span::new("ask").name(action.name());
        press::count(Count::Calls);
        self.backend.run(action)
    }

    /// Noren hears of a window in front some ms after Windows has it there, and of a few never. A
    /// key right behind a click is quicker. So when Windows had another one in front than Noren,
    /// Noren looks first, and if it has that one too by then the key is about that one. If not,
    /// or when the look takes too long, it is about no window, and least of all the one before.
    pub(crate) fn with_a_look(&self, mut front: Front) -> Front {
        let known = front.typing.window == front.window || front.typing.alone;
        if front.window == 0 || known || front.instead {
            return front;
        }
        let looked = self.backend.looked();
        if looked.is_none() {
            let there = self.machine.program_and_class(front.window);
            log::warn(&format!(
                "a key pressed in {there} waited no longer for Noren to look who is in front"
            ));
            drop(winmakase_profile::odd("slow-look"));
        }
        if let Some((window, now)) = looked
            && window == front.window
            && now.window != 0
        {
            front.typing = now;
        } else {
            (front.typing.window, front.unsure) = (0, true);
        }
        front
    }

    /// The window in front, or the one the key was pressed in. What cannot be undone is done to
    /// this one, and never to one that is only remembered.
    fn front(&self) -> Result<&Window, String> {
        let front = match self.pressed_in {
            Some(front) => Some(front.typing.window).filter(|window| *window != 0),
            None => self.backend.in_front(),
        };
        let window = front.and_then(|address| self.now.window(address));
        window.ok_or_else(|| match front {
            Some(front) => format!(
                "{} has the keyboard, and is no window on a workspace on screen",
                self.machine.program_and_class(front)
            ),
            None => {
                let there = self.pressed_in.map(|front| front.window);
                let there = there.filter(|window| *window != 0);
                let there = there.map(|window| self.machine.program_and_class(window));
                let there = there.unwrap_or_else(|| "nobody".into());
                format!("no window we know has the keyboard, and {there} was in front")
            }
        })
    }

    /// A surface of the shell has the keyboard for itself alone, or had it when the key went down.
    fn keys_kept(&self) -> bool {
        let pressed = self.pressed_in.map(|front| front.typing.alone);
        pressed.unwrap_or(self.now.keys_kept)
    }

    /// The window that is meant when none is named. It is not the same for everybody who asks.
    fn active_window(&self) -> Result<&Window, String> {
        let active = self.now.focused_window;
        let active = active.and_then(|address| self.now.window(address));
        let active = active.ok_or_else(|| "no window has focus".into());
        match self.asked_by {
            // Somebody who types into one window means that one with every key. With a surface of
            // the shell open it is the one beneath, as on Hyprland.
            Asker::Key if self.keys_kept() => active,
            Asker::Key if self.pressed_in.is_some_and(|front| front.unsure) => self.front(),
            Asker::Key => self
                .front()
                .or_else(|nobody| match self.now.keys_elsewhere {
                    true => active,
                    false => Err(nobody),
                }),
            // The shell's own menu can be in front, and Hyprland's active window is the one
            // beneath.
            Asker::Program => self.front().or(active),
            Asker::Config => active,
        }
    }

    /// Runs one of Hyprland's dispatchers.
    pub fn run(&mut self, name: &str, arguments: &[Value]) -> Done {
        // A script can send anything as one, so only what looks like one is noted.
        let like_one = name.len() <= 24
            && name
                .chars()
                .all(|c| "_.".contains(c) || c.is_ascii_lowercase());
        let _span = Span::new("dispatch").name(if like_one { name } else { "other" });
        self.sync();
        let first = arguments.first().cloned().unwrap_or(Value::Null);
        let word = |field: &str| text_of(&first[field]);
        let named = || first.as_str().map(str::to_owned);
        match name {
            "focus" => {
                if let Some(direction) = word("direction") {
                    let direction = Direction::parse(&direction).ok_or("no such direction")?;
                    return self.act(Action::FocusDirection(direction));
                }
                if let Some(monitor) = word("monitor") {
                    let id = self.monitor(&monitor)?.backend_id.clone();
                    return self.act(Action::FocusMonitor(id));
                }
                if let Some(workspace) = word("workspace") {
                    let name = self.workspace_name(&workspace)?;
                    return self.show(&name);
                }
                if first["last"] == true || first["urgent_or_last"] == true {
                    let last = *self.now.history.get(1).ok_or("no other window")?;
                    return self.act(Action::FocusWindow(last));
                }
                // Hyprland only warns of this one.
                let target = self.window(&first["window"]);
                let target = target.map_err(|_| "warning: hl.focus: window not found")?;
                let target = target.address;
                self.act(Action::FocusWindow(target))
            }
            "monitor.set_workspace" => {
                let monitor = self.monitor(&word("monitor").unwrap_or_default())?.clone();
                let name = self.workspace_name(&word("workspace").ok_or("no workspace")?)?;
                self.show_on(&monitor, &name)
            }
            "layout" => match named().as_deref() {
                Some("togglesplit") => {
                    let window = self.window(&Value::Null)?.address;
                    self.act(Action::ToggleSplit(window))
                }
                other => self.cannot("layout message", other.unwrap_or("")),
            },
            "exec_cmd" | "exec_raw" => {
                let command = named().ok_or("no command")?;
                self.spawn(&command, arguments.get(1).unwrap_or(&Value::Null))
            }
            "global" => {
                let name = named().ok_or("no shortcut")?;
                self.global(&name, true);
                self.global(&name, false);
                Ok(())
            }
            "event" => {
                let line = format!("custom>>{}", named().unwrap_or_default());
                self.outbox.push(Event {
                    lines: vec![line],
                    lua: None,
                });
                Ok(())
            }
            "exit" => {
                self.quit = true;
                Ok(())
            }
            "cursor.move" => {
                let (x, y) = (first["x"].as_f64(), first["y"].as_f64());
                let (x, y) = x.zip(y).ok_or("cursor.move needs x and y")?;
                if !self.dry_run {
                    self.machine.move_cursor(x as i32, y as i32);
                }
                Ok(())
            }
            "send_shortcut" | "send_key_state" => self.send_keys(name, &first),
            "no_op" => {
                self.leave = None;
                Ok(())
            }
            "force_renderer_reload" => Ok(()),
            _ if name.starts_with("window.") => self.run_window(&name[7..], &first),
            _ if name.starts_with("workspace.") => self.run_workspace(&name[10..], &first),
            other => self.cannot(other, &first.to_string()),
        }
    }

    fn cannot(&mut self, what: &str, detail: &str) -> Done {
        self.record(&format!("dispatcher {what}"), detail);
        Err(format!("{what} is not available on Windows yet"))
    }

    /// The user has pressed a button of the mouse to take a window along, or that is over. Which
    /// window it is Noren finds out where that was.
    fn drag(&mut self, resize: bool) -> Done {
        let at = self.pressed_in.and_then(|front| front.at);
        let button = self.pressed_in.and_then(|front| front.button);
        match at {
            at if self.came_up => self.act(Action::PutDown { at, button }),
            Some(at) => {
                // Picking up a window gives it the keyboard. A press over a
                // panel picks up nothing and must not dismiss the panel.
                self.leave = None;
                self.act(Action::PickUp { at, resize, button })
            }
            None => self.cannot(
                if resize {
                    "window.resize"
                } else {
                    "window.drag"
                },
                "by a key or a function",
            ),
        }
    }

    fn run_window(&mut self, name: &str, argument: &Value) -> Done {
        if name == "drag" || (name == "resize" && argument.is_null()) {
            return self.drag(name == "resize");
        }
        let selector = argument.get("window").cloned().unwrap_or_else(|| {
            // close() and the like also take the window itself.
            if argument.is_string() {
                argument.clone()
            } else {
                Value::Null
            }
        });
        let nameless = text_of(&selector).is_none_or(|window| window == "activewindow");
        let closes = nameless && matches!(name, "close" | "kill");
        if closes
            && let Some(front) = self.pressed_in
            && (front.instead
                || front.unsure
                || front.window == 0
                || front.typing.window == 0
                || self
                    .backend
                    .looked()
                    .is_none_or(|(_, now)| now != front.typing))
        {
            log::warn("nothing was closed, as the key could not be matched to the window in front");
            drop(winmakase_profile::odd("not-closed"));
            return Ok(());
        }
        // Beside a menu that has the keyboard, what is in front is there by a click or by its own
        // wish, and not for long.
        let window = match closes {
            true if self.keys_kept() => Err("a menu has the keyboard".into()),
            true => self.front(),
            false => self.window(&selector),
        };
        let window = match window {
            Ok(window) => window.clone(),
            // Then the round begins with the one that was used last there.
            Err(_) if name == "cycle_next" && self.now.focused_window.is_none() => {
                let shown = self.now.active_workspace().map(|ws| &ws.name);
                let mut used = self.now.history.iter();
                let there = |window: &Window| !window.minimized && Some(&window.workspace) == shown;
                let last = used.find(|address| self.now.window(**address).is_some_and(there));
                return match last.copied() {
                    Some(last) => self.act(Action::FocusWindow(last)),
                    None => Ok(()),
                };
            }
            // Nothing to do it to is no mistake to Hyprland: windows come and go.
            Err(why) if nameless => {
                log::warn(&format!("window.{name}: nothing was done, as {why}"));
                return Ok(());
            }
            Err(error) => {
                let what = format!("window.{name}: ");
                log::private(&(what.clone() + "no such window"), &(what + &error));
                return Ok(());
            }
        };
        let handle = window.address;
        match name {
            "close" => {
                if !self.dry_run && self.now.focused_window == Some(handle) {
                    // It may have something to ask first, and wants the keyboard for that.
                    self.machine.let_others_take_focus();
                }
                self.act(Action::Close(handle))
            }
            "kill" => {
                self.dirty = true;
                if self.dry_run {
                    Ok(())
                } else {
                    self.machine.end_process(window.pid)
                }
            }
            "float" => {
                let on = wanted(&argument["action"], window.floating);
                self.act(Action::Float { window: handle, on })
            }
            "pin" => self.pin(&window, wanted(&argument["action"], window.pinned)),
            "fullscreen" => {
                let maximized = match &argument["mode"] {
                    Value::String(mode) => mode.starts_with("max"),
                    mode => mode == 1,
                };
                let level = if maximized { 1 } else { 2 };
                let on = wanted(&argument["action"], window.fullscreen == level);
                self.fullscreen(&window, if on { level } else { 0 })
            }
            "fullscreen_state" => {
                // -1 leaves it as it is, and 3 is maximized and fullscreen at once: fullscreen
                // wins.
                let level = |part: &str| argument[part].as_i64().map(|level| level.min(2));
                let internal = level("internal").unwrap_or(0);
                let fills = if internal < 0 {
                    window.fullscreen
                } else {
                    internal
                };
                if level("client").is_some_and(|client| client > fills) {
                    // Windows has no word to tell a program so.
                    return self.cannot("window.fullscreen_state", "client");
                }
                if internal < 0 {
                    return Ok(());
                }
                let level = internal;
                let toggle = window.fullscreen == level && argument["action"] != "set";
                self.fullscreen(&window, if toggle { 0 } else { level })
            }
            "center" => self.act(Action::Center(handle)),
            "move" => self.move_window(&window, argument),
            "swap" => {
                let direction = text_of(&argument["direction"]);
                let Some(direction) = direction.as_deref().and_then(Direction::parse) else {
                    return self.cannot("window.swap", &argument.to_string());
                };
                self.act(Action::MoveDirection {
                    window: handle,
                    direction,
                })
            }
            "resize" => {
                let (x, y) = (argument["x"].as_f64(), argument["y"].as_f64());
                let (Some(x), Some(y)) = (x, y) else {
                    return self.cannot("window.resize", "missing dimensions");
                };
                let scale = self.now.monitor(&window.monitor).map_or(1.0, |m| m.scale);
                let (w, h) = ((x * scale).round() as i32, (y * scale).round() as i32);
                self.act(if argument["relative"] == true {
                    Action::ResizeBy {
                        window: handle,
                        w,
                        h,
                    }
                } else {
                    Action::ResizeTo {
                        window: handle,
                        w,
                        h,
                    }
                })
            }
            "cycle_next" => {
                let windows: Vec<u64> = self
                    .now
                    .windows
                    .iter()
                    .filter(|w| w.workspace == window.workspace && !w.minimized)
                    .map(|w| w.address)
                    .collect();
                let at = windows
                    .iter()
                    .position(|other| *other == handle)
                    .unwrap_or(0);
                let step = if argument["next"] == false {
                    windows.len().max(1) - 1
                } else {
                    1
                };
                match windows.get((at + step) % windows.len().max(1)) {
                    Some(next) if *next != handle => self.act(Action::FocusWindow(*next)),
                    _ => Ok(()),
                }
            }
            "tag" => {
                let tag = text_of(&argument["tag"]).ok_or("no tag")?;
                let tags = self.tags.entry(handle).or_default();
                let bare = tag.trim_start_matches(['+', '-']).to_owned();
                if tag.starts_with('-') || (!tag.starts_with('+') && tags.contains(&bare)) {
                    tags.remove(&bare);
                } else {
                    tags.insert(bare);
                }
                self.refade = true;
                let this = vec![("window", (handle as i64).to_string())];
                let lua = Some(("window.update_rules", this));
                self.outbox.push(Event {
                    lines: Vec::new(),
                    lua,
                });
                Ok(())
            }
            "set_prop" => {
                let prop = text_of(&argument["prop"]).ok_or("no prop")?;
                let value = text_of(&argument["value"]).ok_or("no value")?;
                self.set_prop(&window, &prop, &value)
            }
            "bring_to_top" => self.act(Action::Raise {
                window: handle,
                top: true,
            }),
            "alter_zorder" => {
                let top = argument["mode"] != "bottom";
                self.act(Action::Raise {
                    window: handle,
                    top,
                })
            }
            other => self.cannot(&format!("window.{other}"), &argument.to_string()),
        }
    }

    fn set_prop(&mut self, window: &Window, prop: &str, value: &str) -> Done {
        let effects = self.outcome(window).effects;
        let solid = self.opacities(window, &effects).1;
        let opacity = OPACITIES.iter().position(|known| *known == prop);
        let props = self.props.entry(window.address).or_default();
        match (prop, opacity) {
            (_, Some(at)) => {
                let number = value.parse().map_err(|_| format!("{value} is no number"));
                props.opacity[at] = Some(number?);
            }
            ("opaque", _) => {
                props.opaque = match value {
                    "unset" => None,
                    "toggle" => Some(!solid),
                    value => Some(rules::truthy(&json!(value))),
                }
            }
            // The dock's way to move a window without a show. There is none here.
            ("no_anim", _) => {}
            _ => {
                let _ = self.cannot("window.set_prop", &format!("{prop} {value}"));
                return Err(format!("window has no {prop} on Windows yet"));
            }
        }
        self.refade = true;
        Ok(())
    }

    fn fullscreen(&mut self, window: &Window, level: i64) -> Done {
        let handle = window.address;
        if window.fullscreen == level {
            return Ok(());
        }
        if level == 0 {
            return self.act(Action::LeaveFullscreen(handle));
        }
        self.act(Action::Fullscreen {
            window: handle,
            maximized: level == 1,
        })
    }

    fn move_window(&mut self, window: &Window, argument: &Value) -> Done {
        let handle = window.address;
        let follow = argument["follow"] != false && argument["silent"] != true;
        if let Some(target) = text_of(&argument["workspace"]) {
            let (target, silent) = match target.strip_suffix(" silent") {
                Some(name) => (name.to_owned(), true),
                None => (target, false),
            };
            let name = self.workspace_name(&target)?;
            return self.send_to(window, name, follow && !silent);
        }
        if let Some(target) = text_of(&argument["monitor"]) {
            let monitor = self.monitor(&target)?;
            let name = monitor
                .special
                .clone()
                .unwrap_or_else(|| monitor.active.clone());
            return self.send_to(window, name, follow);
        }
        if let Some(direction) = text_of(&argument["direction"]) {
            let direction = Direction::parse(&direction).ok_or("no such direction")?;
            return self.act(Action::MoveDirection {
                window: handle,
                direction,
            });
        }
        if let (Some(x), Some(y)) = (argument["x"].as_f64(), argument["y"].as_f64()) {
            let monitor = self.now.monitor(&window.monitor).ok_or("no monitor")?;
            let (origin, scale) = (monitor.rect, monitor.scale);
            let pixels = |n: f64| (n * scale).round() as i32;
            let (x, y) = if argument["relative"] == true {
                (window.rect.x + pixels(x), window.rect.y + pixels(y))
            } else {
                // Logical, measured across the whole desktop.
                (
                    origin.x + pixels(x - f64::from(origin.x)),
                    origin.y + pixels(y - f64::from(origin.y)),
                )
            };
            return self.act(Action::MoveTo {
                window: handle,
                x,
                y,
            });
        }
        self.cannot("window.move into or out of a group", &argument.to_string())
    }

    fn send_to(&mut self, window: &Window, workspace: String, follow: bool) -> Done {
        let (stays, window) = (window.workspace == workspace, window.address);
        match follow {
            true => self.act(Action::FollowTo { window, workspace }),
            false if stays => Ok(()),
            false => self.act(Action::MoveToWorkspace { window, workspace }),
        }
    }

    fn run_workspace(&mut self, name: &str, argument: &Value) -> Done {
        let field = |name: &str| text_of(&argument[name]);
        match name {
            "toggle_special" => {
                let given = text_of(argument)
                    .or_else(|| field("name"))
                    .or_else(|| field("workspace"));
                let name = match given {
                    Some(name) if is_special(&name) => name,
                    Some(name) => format!("special:{name}"),
                    None => "special".to_owned(),
                };
                let monitor = self.now.focused_monitor().ok_or("no monitors")?.clone();
                if monitor.special.as_ref() == Some(&name) {
                    self.act(Action::FocusWorkspace(monitor.active))
                } else {
                    self.show(&name)
                }
            }
            "move" => {
                let monitor = self
                    .monitor(&field("monitor").ok_or("no monitor")?)?
                    .clone();
                let workspace = match field("workspace") {
                    Some(name) => self.workspace_name(&name)?,
                    None => self
                        .now
                        .active_workspace()
                        .ok_or("no workspace")?
                        .name
                        .clone(),
                };
                let of = |name: &str| self.now.workspace(name);
                let hidden = of(&workspace).is_some_and(|ws| !ws.visible);
                let kept = of(&monitor.active).filter(|ws| hidden && ws.windows > 0);
                let kept = kept.map(|ws| ws.name.clone());
                let before = self.now.workspaces.iter().map(|ws| ws.name.clone());
                let before: Vec<String> = before.collect();
                self.act(Action::MoveWorkspaceToMonitor {
                    workspace,
                    monitor: monitor.backend_id.clone(),
                })?;
                if self.arriving {
                    // A monitor it left, or came by, may have been given a new one.
                    self.sync();
                    self.make_room(|m| !before.contains(&m.active));
                }
                // One that was hidden stays hidden, unless there is nothing to see anyway.
                match kept {
                    Some(name) => self.show_on(&monitor, &name),
                    None => Ok(()),
                }
            }
            "change_id" | "rename" => {
                let from = field("workspace").or_else(|| field("id").filter(|_| name == "rename"));
                let from = self.workspace_name(&from.ok_or("no workspace")?)?;
                let to =
                    field(if name == "rename" { "name" } else { "id" }).ok_or("no new name")?;
                if from == to {
                    return Ok(());
                }
                self.rename_workspace(&from, &to)
            }
            "swap_monitors" => {
                let mut ends = Vec::new();
                for name in ["monitor1", "monitor2"] {
                    let monitor = self.monitor(&field(name).ok_or("needs two monitors")?)?;
                    ends.push((monitor.backend_id.clone(), monitor.active.clone()));
                }
                let [(a, on_a), (b, on_b)] = [ends[0].clone(), ends[1].clone()];
                self.act(Action::MoveWorkspaceToMonitor {
                    workspace: on_a,
                    monitor: b,
                })?;
                self.act(Action::MoveWorkspaceToMonitor {
                    workspace: on_b,
                    monitor: a,
                })
            }
            other => self.cannot(&format!("workspace.{other}"), &argument.to_string()),
        }
    }

    /// Shows a workspace and goes there, as Super and its number do.
    fn show(&mut self, name: &str) -> Done {
        let here = self.now.focused_monitor().ok_or("no monitors")?.clone();
        let shown = here.special.as_deref().unwrap_or(&here.active);
        if shown == name {
            // The mouse goes to its window all the same.
            return match is_special(name) {
                true => Ok(()),
                false => self.act(Action::FocusWorkspace(name.to_owned())),
            };
        }
        match self.now.workspace(name).map(|ws| ws.monitor.clone()) {
            // A special workspace comes to you.
            Some(there) if is_special(name) && there != here.name => {
                self.act(Action::MoveWorkspaceToMonitor {
                    workspace: name.to_owned(),
                    monitor: here.backend_id.clone(),
                })?;
            }
            None if !is_special(name) => {
                let home = self
                    .workspace_rules
                    .iter()
                    .filter(|rule| text_of(&rule["workspace"]).as_deref() == Some(name))
                    .filter_map(|rule| text_of(&rule["monitor"]))
                    .find_map(|monitor| self.monitor(&monitor).ok().cloned());
                if let Some(home) = home.filter(|home| home.name != here.name) {
                    self.act(Action::FocusMonitor(home.backend_id))?;
                }
            }
            _ => {}
        }
        self.act(Action::FocusWorkspace(name.to_owned()))
    }

    /// Shows a workspace on a monitor and leaves the keyboard where it is.
    fn show_on(&mut self, monitor: &Monitor, name: &str) -> Done {
        self.act(Action::ShowWorkspace {
            workspace: name.to_owned(),
            monitor: monitor.backend_id.clone(),
        })
    }

    fn send_keys(&mut self, name: &str, argument: &Value) -> Done {
        let mods = keys::parse(argument["mods"].as_str().unwrap_or_default()).mods;
        let key = argument["key"].as_str().unwrap_or_default();
        let code = match keys::virtual_key(key) {
            Some(keys::Key::Virtual(code)) => Some(code),
            Some(keys::Key::Scan(scan)) => self.machine.key_at(scan),
            None if key.is_empty() => None,
            Some(keys::Key::Wheel { .. }) | None => return Err(format!("no key {key}")),
        };
        // Omarchy presses the keys and lets go of them 50 ms later, for a fault of Hyprland's. Here
        // they come up at once: whoever is killed in between would leave them down.
        if let ("send_key_state", Some("up" | "release" | "released")) =
            (name, argument["state"].as_str())
        {
            return Ok(());
        }
        if self.dry_run {
            log::private("would press keys", &format!("would press {argument}"));
        } else {
            self.leave = None;
            self.machine.type_chord(mods, code);
        }
        Ok(())
    }

    /// They are others now, or another one is in use.
    pub fn set_layouts(&mut self, now: Layouts) {
        if self.layouts != now {
            self.layouts = now;
            let line = format!("activelayout>>keyboard,{}", self.layouts.name());
            self.outbox.push(Event {
                lines: vec![line],
                lua: None,
            });
        }
    }

    /// `hyprctl switchxkblayout <keyboard> <next|prev|number>`. Windows has one choice for
    /// all keyboards.
    pub fn switch_layout(&mut self, which: &str) -> Done {
        // What the watching thread said last can be from before the switch just now.
        if !self.dry_run
            && let Some(now) = self.machine.layouts()
        {
            self.set_layouts(now);
        }
        let count = self.layouts.all.len();
        let index = match which {
            "next" => (self.layouts.active + 1) % count.max(1),
            "prev" => (self.layouts.active + count.max(1) - 1) % count.max(1),
            number => number.parse().map_err(|_| "no such layout")?,
        };
        let layout = self.layouts.all.get(index).ok_or("no such layout")?;
        if self.dry_run {
            let mut now = self.layouts.clone();
            now.active = index;
            self.set_layouts(now);
        } else if index != self.layouts.active {
            self.machine.switch_layout(layout)?;
        }
        Ok(())
    }

    /// Tells the shell one of its shortcuts was pressed or let go.
    pub fn global(&mut self, name: &str, down: bool) {
        if down && !self.dry_run {
            // The shell will want the keyboard for what it opens.
            self.machine.claim_input();
            self.machine.let_others_take_focus();
        }
        let line = format!("globalshortcut>>{name},{}", i32::from(down));
        self.outbox.push(Event {
            lines: vec![line],
            lua: None,
        });
    }

    pub fn spawn(&mut self, command: &str, rules: &Value) -> Done {
        let (does, done) = match (self.dry_run, self.hold_programs) {
            (true, _) => ("would run", true),
            (_, true) => ("not started:", true),
            _ => ("run", false),
        };
        log::private(
            &format!("{does} {}", exec::program_name(command)),
            &format!("{does} {command}"),
        );
        if done {
            return Ok(());
        }
        self.machine.claim_input();
        self.machine.let_others_take_focus();
        self.start(command, rules)
    }

    /// Without giving it the right to the keyboard.
    pub fn start(&mut self, command: &str, rules: &Value) -> Done {
        let rules_for = rules.as_object().filter(|rules| !rules.is_empty());
        self.started += 1;
        let token = rules_for.map(|_| format!("{}-{}", std::process::id(), self.started));
        let started = (self.machine).spawn(command, &self.environment, token.as_deref())?;
        if token.is_some() {
            self.expected.push(Expected {
                launch: Launch {
                    number: self.started,
                    pid: started.process,
                    began: started.began.unwrap_or_default(),
                },
                _program: started.program,
                name: exec::program_name(command).to_owned(),
                rules: rules.clone(),
                until: Instant::now() + EXEC_RULE_LIFE,
            });
        }
        Ok(())
    }

    // Config ---------------------------------------------------------------

    pub fn set_options(&mut self, values: Value) {
        flatten("", values, &mut self.options);
        // Also when a program asks for it, long after the config.
        (self.relook, self.dirty) = (true, true);
        // Nothing enlarges the screen here, and a number that goes up would say so.
        if self.options.remove("cursor.zoom_factor").is_some() {
            self.record("zoom. Windows' Magnifier does it", "");
        }
    }

    pub fn option(&self, name: &str) -> Option<Value> {
        let set = self.set_option(name).cloned();
        set.or_else(|| options::default(name))
    }

    /// What the config or a program has made of it.
    pub fn set_option(&self, name: &str) -> Option<&Value> {
        self.options.get(&options::plain(name))
    }

    /// Options nothing here acts on, for the report.
    pub fn unused_options(&self) -> Vec<&str> {
        let used = [
            "general.gaps_in",
            "general.gaps_out",
            "general.border_size",
            "general.layout",
            "decoration.rounding",
            "decoration.blur.enabled",
            "input.follow_mouse",
            "layout.single_window_aspect_ratio",
            "layout.single_window_aspect_ratio_tolerance",
            "cursor.no_warps",
            "cursor.warp_on_change_workspace",
            "misc.on_focus_under_fullscreen",
            "binds.scroll_event_delay",
        ];
        self.options
            .keys()
            .map(String::as_str)
            .filter(|name| !used.contains(name) && !name.starts_with("general.col."))
            .collect()
    }

    /// The shape of a tile that has its workspace to itself: [1, 1] with Omarchy's
    /// Super+Ctrl+Backspace, and [0, 0] for none.
    fn lone_shape(&self) -> Option<[f64; 3]> {
        let option = |name: &str| self.option(&format!("layout.single_window_aspect_ratio{name}"));
        let [wide, high] = options::pair(&option("")?)?;
        Some([wide, high, option("_tolerance")?.as_f64()?])
    }

    fn general_gaps(&self) -> Gaps {
        let gaps = |name: &str| self.option(name).as_ref().and_then(sides).unwrap_or([0; 4]);
        Gaps {
            // Hyprland's inner gap is each window's own; ours is between two.
            between: gaps("general.gaps_in")[0] * 2,
            edges: gaps("general.gaps_out"),
        }
    }

    pub fn apply_look(&mut self) {
        self.relook = false;
        self.refade = true;
        // One of the options goes with the binds.
        self.rebound = true;
        let fallback = Look::default();
        // The default dock loads glass.lua too. Only the window toggle
        // asks for glass under tiles. Missing config candidates have no stamp.
        self.glassy = self
            .option("decoration.blur.enabled")
            .is_some_and(|v| v == true)
            && self.loaded.iter().any(|(path, stamp)| {
                stamp.is_some() && path.ends_with("toggles/hypr/window-glassy.lua")
            });
        let border = |name: &str| self.option(name).as_ref().and_then(colour);
        let look = Look {
            gaps: self.general_gaps(),
            lone: self.lone_shape(),
            frame: self.settings.frame,
            blur: self.glassy,
            caption: self.settings.caption,
            border_size: self
                .option("general.border_size")
                .and_then(|size| size.as_f64())
                .map_or(0, |n| n.round() as u16),
            active_border: border("general.col.active_border").unwrap_or(fallback.active_border),
            inactive_border: border("general.col.inactive_border")
                .unwrap_or(fallback.inactive_border),
            square: self
                .option("decoration.rounding")
                .is_some_and(|size| size == 0),
            // 2 and 3 leave the keyboard where it was, which no window manager here can.
            follow_mouse: self
                .option("input.follow_mouse")
                .map_or(fallback.follow_mouse, |mode| mode == 1),
            jumps: self.option("cursor.no_warps").is_none_or(|on| on != true),
            jumps_on_switch: self
                .option("cursor.warp_on_change_workspace")
                .is_some_and(|mode| mode != 0),
            takes_over: self
                .option("misc.on_focus_under_fullscreen")
                .is_some_and(|mode| mode == 1),
            apart: self
                .rules
                .iter()
                .filter_map(WindowRule::sets_apart)
                .collect(),
            disabled: self.disabled(),
        };
        match self.backend.look(&look) {
            Err(Refused::Cannot(what)) => self.record(what, ""),
            Err(error) => log::failure("WARN look", &error.to_string()),
            Ok(()) => {}
        }
        self.regap();
        self.dirty = true;
    }

    pub fn add_workspace_rule(&mut self, rule: Value) {
        let known = ["workspace", "monitor", "default", "persistent"];
        let mut parts: Vec<&str> = rule
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| name.as_str())
            .collect();
        parts.retain(|name| !known.contains(name));
        if ruled_workspace(&rule).is_some() {
            // Up to the window manager.
            parts.retain(|name| !GAPS.contains(name));
            self.regap = true;
        }
        self.record_rule(&rule, &parts);
        let same = |other: &Value| other["workspace"] == rule["workspace"];
        self.workspace_rules.retain(|other| !same(other));
        self.workspace_rules.push(rule);
    }

    /// A rule with a name replaces the one that had it.
    pub fn add_window_rule(&mut self, rule: &Value) -> i64 {
        let id = self.id();
        self.refade = true;
        let rule = WindowRule::new(id, rule);
        match self
            .rules
            .iter_mut()
            .find(|old| old.name.is_some() && old.name == rule.name)
        {
            Some(old) => *old = rule,
            None => self.rules.push(rule),
        }
        id
    }

    pub fn bind(&mut self, text: &str, options: Value, both: bool, action: String) -> i64 {
        let id = self.id();
        let chord = keys::parse(text);
        if win_keys::is_kept(&chord) {
            self.record("a chord that Windows keeps", text);
            return id;
        }
        if chord.key.is_none() {
            self.record("keys Windows does not report", &chord.name);
        }
        if chord.key.is_some_and(keys::Key::is_mouse) && chord.mods & keys::SUPER == 0 {
            // We hear the mouse while Super is held and never else.
            self.record("the mouse without Super", text);
        }
        let bind = Bind {
            id,
            action,
            chord,
            options,
            both,
            enabled: true,
        };
        for option in bind.left_out() {
            self.record(&format!("bind option {option}"), text);
        }
        self.binds_mut().push(bind);
        id
    }

    pub fn unbind(&mut self, text: &str) -> Vec<i64> {
        let chord = keys::parse(text);
        let all = text.trim() == "all";
        let gone = self
            .binds_mut()
            .extract_if(.., |bind| all || bind.chord.reads_as(&chord));
        gone.map(|bind| bind.id).collect()
    }

    /// The bind with this number. For a key that was pressed before the config was loaded again,
    /// and comes now, that is the one that has its keys now.
    pub fn bind_of(&self, id: i64) -> Option<&Bind> {
        let known = self.binds.iter().find(|bind| bind.id == id);
        known.or_else(|| {
            let at = self.binds_before.iter().position(|bind| bind.id == id)?;
            let (before, was) = (&self.binds_before[..at], &self.binds_before[at]);
            let like = |bind: &&Bind| {
                bind.chord.same(&was.chord) && bind.is("release") == was.is("release")
            };
            // The same keys can have several, and each has come with its own number.
            let nth = before.iter().filter(like).count();
            self.binds.iter().filter(like).nth(nth)
        })
    }

    pub fn binds_mut(&mut self) -> &mut Vec<Bind> {
        self.rebound = true;
        &mut self.binds
    }

    /// Hands the binds to the keyboard hook when they are others than it has.
    pub fn publish_binds(&mut self) {
        if !std::mem::take(&mut self.rebound) {
            return;
        }
        let delay = self.option("binds.scroll_event_delay");
        let mut table = Table::default();
        table.scroll_delay = delay.and_then(|ms| ms.as_u64()).unwrap_or(0) as u32;
        for bind in self.binds.iter().filter(|bind| bind.is_heard()) {
            let Some(key) = bind.chord.key else { continue };
            let entry = Entry {
                id: bind.id,
                mods: bind.chord.mods,
                ignore_mods: bind.is("ignore_mods"),
                on_release: bind.is("release"),
                both: bind.both,
                repeating: bind.is("repeating"),
                passes: bind.is("non_consuming"),
            };
            table.actions.insert(bind.id, bind.action.clone());
            table.add(key, entry);
        }
        // The hook looks in here with every key on the machine, so it is only for the swap.
        let mut table = Arc::new(table);
        if let Ok(mut shared) = self.table.write() {
            std::mem::swap(&mut *shared, &mut table);
        }
    }
}

/// The workspace a rule is for, when it names one. Hyprland can also choose them by what
/// is on them, as in `w[tv1]`, which nothing here knows.
fn ruled_workspace(rule: &Value) -> Option<String> {
    let name = text_of(&rule["workspace"])?;
    let name = name.strip_prefix("name:").unwrap_or(&name);
    (!name.contains('[')).then(|| name.to_owned())
}

/// Effects in an order that works: a window has to be where it is going, and
/// floating, before it can be sized, and sized before it can be centred.
fn rule_order(effects: serde_json::Map<String, Value>) -> Vec<(String, Value)> {
    let rank = |name: &str| match name {
        "workspace" => 0,
        "float" => 1,
        "size" => 2,
        "center" | "move" => 3,
        _ => 4,
    };
    let mut effects: Vec<(String, Value)> = effects.into_iter().collect();
    effects.sort_by_key(|(name, _)| rank(name));
    effects
}
