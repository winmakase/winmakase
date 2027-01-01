//! The stand-in's own start, from its first look at the desktop to its first settled one,
//! with Noren behind it and windows on the desk from before.

use crate::machine::Pretend;
use crate::rig::{app, handle, monitor};
use noren_core::fake::FakeDesk;
use noren_core::{
    Call, Focus, Foreground, Held, Millis, MonitorSeen, Rect, WinId, WindowState, Wish,
};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use winmakase_hypr::backend::noren::{Causes, Keeper, Listener, Noren, leaving};
use winmakase_hypr::core::Front;
use winmakase_hypr::model::Display;
use winmakase_hypr::noren::{home_room, may_start};
use winmakase_hypr::origin::Process;
use winmakase_hypr_core::server::Server;

pub type Desk = Rc<RefCell<noren_core::Noren<FakeDesk>>>;

/// The desk's own thread at its quickest: it has done something about each request
/// before the stand-in makes the next.
struct Quick {
    desk: Desk,
    now: Rc<Cell<Millis>>,
    /// How long the stand-in takes over each.
    pace: Millis,
    /// It stands still, does nothing yet about a request, and answers nobody who waits for it.
    stands: Rc<Cell<bool>>,
}

impl Keeper for Quick {
    fn notice(&self) -> Vec<u64> {
        let desk = self.desk.borrow();
        let front = desk.desk().fronts();
        let up = |old: u64| {
            let old = WinId((old - handle(0)) as u32);
            desk.desk().is_open(old) && desk.desk().on_screen(old)
        };
        desk.mind().front(self.now.get(), &front, up);
        front
    }

    fn look(&self) -> bool {
        if self.stands.get() {
            return false;
        }
        self.step();
        true
    }

    fn now(&self) -> Millis {
        self.now.get()
    }

    fn step(&self) {
        if self.stands.get() {
            return;
        }
        self.now.set(self.now.get() + self.pace);
        self.desk.borrow_mut().step(self.now.get());
    }

    fn hold(&self) -> Option<Held> {
        None
    }

    fn fade(&self, _: u64, _: u8) {}

    fn locked(&self) -> bool {
        false
    }

    fn is_there(&self) -> bool {
        true
    }

    fn end(&mut self) {}

    fn way_out(&self) -> fn() {
        leaving
    }
}

/// A program that an agent has started.
const AGENTS: u32 = 2;

fn processes() -> Vec<Process> {
    let process = |pid: u32, name: &str| Process {
        pid,
        parent: pid - 1,
        order: pid.into(),
        name: name.into(),
    };
    vec![process(1, "claude.exe"), process(AGENTS, "app.exe")]
}

pub struct Start {
    pub server: Server,
    pub machine: Rc<Pretend>,
    pub desk: Desk,
    pub now: Rc<Cell<Millis>>,
    /// Whether the desk stands still for a key that waits for it to look.
    pub stands: Rc<Cell<bool>>,
    directory: PathBuf,
    config: String,
    /// The monitors there are.
    set: Rc<RefCell<Vec<MonitorSeen>>>,
    /// The desk looks while the stand-in reads the monitors' names, which takes milliseconds.
    meanwhile: Rc<Cell<bool>>,
}

/// The edges before us are those of the main monitor at 100% and one at 150%, with a taskbar
/// below on each. Our bar is on top and keeps its room.
#[test]
fn at_the_end_a_monitor_has_windows_own_edges_and_our_bar_s() {
    let (main, other) = (monitor(1, 96), monitor(2, 144));
    let was = |m: &MonitorSeen, taskbar| {
        let none = [0; 4];
        let edges = [0, 0, 0, taskbar];
        (m.device.clone(), m.rect.size(), m.dpi, none, none, edges)
    };
    let home = home_room(vec![was(&main, 48), was(&other, 72)]);
    assert_eq!(home(&main), Some(Rect::new(0, 40, 1920, 992)));
    assert_eq!(home(&other), Some(Rect::new(1920, 40, 1920, 968)));
    // The taskbar is back already, or was never away.
    let mut back = main.clone();
    back.work.h -= 48;
    assert_eq!(home(&back), Some(back.work));

    // Another main monitor came since. It gets the taskbar, at its own scale.
    let (mut new, mut beside) = (monitor(1, 192), monitor(3, 96));
    new.device = r"\\.\DISPLAY7".into();
    assert_eq!(home(&new), Some(Rect::new(0, 40, 1920, 944)));
    beside.device = r"\\.\DISPLAY8".into();
    assert_eq!(home(&beside), None, "nobody knows whether it gets one");

    // One that hides by itself takes nothing.
    let hides = home_room(vec![was(&main, 0)]);
    assert_eq!(hides(&main), Some(main.work));
}

/// The window with the keyboard.
pub fn in_front(desk: &noren_core::Noren<FakeDesk>) -> Option<WinId> {
    match desk.desk().foreground() {
        Foreground::Known(Focus::Win(win)) => Some(win),
        _ => None,
    }
}

impl Start {
    /// What the hook gives a key that goes down now.
    pub fn pressed(&self) -> Front {
        let desk = self.desk.borrow();
        Front {
            typing: desk.mind().board().read(),
            window: desk.desk().fronts().first().copied().unwrap_or(0),
            instead: false,
            unsure: false,
            at: None,
            button: None,
        }
    }

    /// With Omarchy's own code for the numbers of each monitor, and a rule that sends what the
    /// agents open to them.
    pub fn new(name: &str, config: &str, set: Vec<MonitorSeen>, windows: &[(i32, bool)]) -> Self {
        let mut desk = FakeDesk::new();
        for (at, (x, agent)) in windows.iter().enumerate() {
            let mut app = app("app", at as u64 + 1);
            (app.seen.rect.x, app.seen.rect.w) = (x + 100, 900);
            if *agent {
                app.seen.process = AGENTS;
            }
            desk.open(app);
        }
        Self::over(desk, name, config, set, "")
    }

    /// Both of us end and start again, over what there is and with what Omarchy's code has
    /// written down of the monitors.
    pub fn again(&self, name: &str) -> Self {
        let left = self.desk.borrow().desk().after_us();
        self.over_again(name, left, |_| {})
    }

    /// The same, and somebody has done this meanwhile.
    fn over_again(&self, name: &str, mut left: FakeDesk, does: impl Fn(&mut FakeDesk)) -> Self {
        does(&mut left);
        let written = self.directory.join("omarchy/monitors/workspaces");
        let written = std::fs::read_to_string(written).unwrap();
        let set = self.set.borrow().clone();
        Self::over(left, name, &self.config, set, &written)
    }

    pub fn over(
        desk: FakeDesk,
        name: &str,
        config: &str,
        set: Vec<MonitorSeen>,
        written: &str,
    ) -> Self {
        let mut desk = noren_core::Noren::new(desk);
        let now = Rc::new(Cell::new(1000));
        desk.monitors(1000, 1000, set.clone());
        desk.step(1000);
        let mind = desk.mind().clone();
        let desk = Rc::new(RefCell::new(desk));
        let stands = Rc::new(Cell::new(false));
        let quick = Quick {
            desk: desk.clone(),
            now: now.clone(),
            pace: if name == "slow" { 60 } else { 1 },
            stands: stands.clone(),
        };
        let backend = Noren::new(mind, quick, Causes::default(), Listener::default());

        let directory = format!("winmakase-noren-{}-{name}", std::process::id());
        let directory = std::env::temp_dir().join(directory);
        std::fs::create_dir_all(directory.join("omarchy/monitors")).unwrap();
        std::fs::write(directory.join("omarchy/monitors/workspaces"), written).unwrap();
        let place = directory.to_string_lossy().replace('\\', "/");
        let omarchy = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/omarchy").replace('\\', "/");
        let text = format!(
            r#"
local place, omarchy = "{place}", "{omarchy}"
package.loaded["default.hypr.paths"] =
  {{ home = place, config_home = place, state_home = place, omarchy_path = place }}
package.loaded["default.hypr.keyboard"] = dofile(omarchy .. "/keyboard.lua")
dofile(omarchy .. "/helpers.lua")
dofile(omarchy .. "/monitor-workspaces.lua")
hl.window_rule({{ match = {{ agent = true }}, workspace = "special:agent silent" }})
{config}
"#
        );
        let file = directory.join("hyprland.lua");
        std::fs::write(&file, text).unwrap();
        let set = Rc::new(RefCell::new(set));
        let there = set.clone();
        let meanwhile = Rc::new(Cell::new(false));
        let looks = (meanwhile.clone(), desk.clone(), now.clone());
        let displays = move || {
            if looks.0.take() {
                looks.1.borrow_mut().step(looks.2.get());
            }
            let display = |m: &MonitorSeen| Display {
                device: m.device.clone(),
                make: m.make.clone(),
                model: format!("{} {}", m.model, m.serial),
                rect: winmakase_hypr::model::Rect::new(m.rect.x, m.rect.y, m.rect.w, m.rect.h),
                scale: f64::from(m.dpi) / 96.0,
                ..Display::default()
            };
            let there = there.borrow();
            there
                .iter()
                .map(|m| (m.device.clone(), display(m)))
                .collect()
        };
        let machine = Rc::new(Pretend {
            desk: desk.clone(),
            processes: processes(),
            tabs: RefCell::default(),
            ended: Default::default(),
            typed: RefCell::default(),
            told: RefCell::default(),
        });
        let server = Server::new(
            Box::new(backend),
            machine.clone(),
            Box::new(displays),
            file,
            false,
        )
        .unwrap();
        // The order of `server::run`. Loading Omarchy's own config takes half a second.
        let mut start = Self {
            server,
            machine,
            desk,
            now,
            stands,
            directory,
            config: config.into(),
            set,
            meanwhile,
        };
        start.server.load();
        start.server.core.borrow_mut().set_apart();
        start.server.settle();
        start.server.start(false);
        start
    }

    /// The desk does all there is to do, and tells the stand-in as it goes.
    pub fn settle(&mut self) {
        for _ in 0..200 {
            let now = self.now.get();
            let next = self.desk.borrow_mut().step(now);
            if next.pulse {
                self.server.core.borrow_mut().dirty = true;
                self.server.settle();
                continue;
            }
            if !self.desk.borrow().desk().busy() && next.again.is_none() {
                self.server.core.borrow_mut().dirty = true;
                self.server.settle();
                return;
            }
            self.now.set(next.again.unwrap_or(0).max(now + 5));
        }
        panic!("it never settles");
    }

    /// Monitors come or go, and all has been done about it.
    pub fn monitors(&mut self, set: Vec<MonitorSeen>) {
        self.set.borrow_mut().clone_from(&set);
        let now = self.now.get();
        self.desk.borrow_mut().monitors(now, now, set);
        self.settle();
        // Omarchy's code acts a millisecond after it is told.
        let waits = |start: &Self| start.server.core.borrow().timers.iter().any(|t| t.enabled);
        while waits(self) {
            self.server.turn();
            self.settle();
        }
    }

    /// Monitors are there after a start without any. The desk has had its first look and no more when
    /// the stand-in is through with them. Or it has that look while the stand-in reads their names.
    fn comes_back(&mut self, set: Vec<MonitorSeen>, meanwhile: bool) {
        self.set.borrow_mut().clone_from(&set);
        let now = self.now.get();
        self.desk.borrow_mut().monitors(now, now, set);
        if !meanwhile {
            self.desk.borrow_mut().step(now);
        }
        self.meanwhile.set(meanwhile);
        self.stands.set(true);
        self.server.core.borrow_mut().dirty = true;
        self.server.settle();
        self.stands.set(false);
        self.meanwhile.set(false);
        self.settle();
    }

    /// As a request over the pipe does.
    fn asks(&mut self, what: &str) {
        let request = format!("dispatch hl.dsp.{what}");
        assert_eq!(self.server.answer(&request), "ok", "{what}");
        self.settle();
    }

    fn workspaces(&self) -> Vec<String> {
        let view = self.desk.borrow().view();
        view.windows.into_iter().map(|w| w.workspace).collect()
    }

    /// How many calls were made on each window.
    pub fn calls(&self, windows: usize) -> Vec<usize> {
        let desk = self.desk.borrow();
        let on = |win: WinId| {
            let calls = desk.desk().calls.iter().map(|call| match call {
                Call::Place { moves, .. } => moves.iter().filter(|m| m.win == win).count(),
                _ => 0,
            });
            calls.sum()
        };
        (1..=windows).map(|win| on(WinId(win as u32))).collect()
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        let state = self.directory.join("omarchy/monitors");
        for file in [
            state.join("workspaces"),
            state.join("workspaces-merged"),
            self.directory.join("hyprland.lua"),
        ] {
            let _ = std::fs::remove_file(file);
        }
        for directory in [
            state,
            self.directory.join("omarchy"),
            self.directory.clone(),
        ] {
            let _ = std::fs::remove_dir(directory);
        }
    }
}

fn three() -> Vec<MonitorSeen> {
    (1..=3).map(|number| monitor(number, 96)).collect()
}

#[test]
fn every_window_is_placed_once_where_the_config_has_it() {
    let windows = [
        (0, false),
        (0, true),
        (1920, false),
        (1920, true),
        (3840, true),
        (3840, false),
        (3840, false),
    ];
    for name in ["quick", "slow"] {
        let mut start = Start::new(name, "", three(), &windows);
        start.settle();
        let agent = "special:agent";
        assert_eq!(
            start.workspaces(),
            ["1", agent, "11", agent, agent, "21", "21"],
            "{name}"
        );
        assert_eq!(start.calls(7), [1; 7], "{name}");
    }
}

/// Agents open windows all day, and nobody looks at them. They cost one call each when we
/// come, and nothing after that, however often somebody goes back and forth.
#[test]
fn fifty_that_nobody_looks_at_are_asked_once() {
    let five = [(0, false); 5];
    let windows: Vec<(i32, bool)> = five.into_iter().chain([(0, true); 50]).collect();
    let mut start = Start::new("fifty", "", vec![monitor(1, 96)], &windows);
    let size = |start: &Start, win: u32| start.desk.borrow().desk().rect(WinId(win)).size();
    let own: Vec<(i32, i32)> = (6..=55).map(|win| size(&start, win)).collect();
    start.settle();
    let homes = start.workspaces();
    assert!(homes[..5].iter().all(|home| home == "1"), "{homes:?}");
    assert!(
        homes[5..].iter().all(|home| home == "special:agent"),
        "{homes:?}"
    );
    assert_eq!(start.calls(55), [1; 55]);
    let now: Vec<(i32, i32)> = (6..=55).map(|win| size(&start, win)).collect();
    assert_eq!(now, own);

    for number in [4, 5] {
        let window = crate::rig::handle(number);
        start.asks(&format!(
            "window.move({{ workspace = '2', follow = false, window = 'address:0x{window:x}' }})"
        ));
    }
    start.desk.borrow_mut().desk_mut().calls.clear();
    for turn in 0..30 {
        start.asks(&format!("focus({{ workspace = {} }})", 2 - turn % 2));
    }
    let calls = start.calls(55);
    assert_eq!((&calls[..5], &calls[5..]), (&[30; 5][..], &[0; 50][..]));

    // And nothing at all when nothing happens.
    start.desk.borrow_mut().desk_mut().calls.clear();
    for _ in 0..10 {
        start.now.set(start.now.get() + 15_000);
        start.settle();
    }
    assert_eq!(start.desk.borrow().desk().calls, []);
}

/// Where somebody put a window counts after a start, and no rule that is for new ones. On
/// 24 December 2026 windows that had been taken out of special:agent went back there,
/// floating, when the two of us were started again.
#[test]
fn what_was_put_somewhere_by_hand_stays_there_over_a_restart() {
    let windows = [(0, false), (0, false), (0, true), (0, true)];
    let mut start = Start::new("kept", "", vec![monitor(1, 96)], &windows);
    start.settle();
    let [yours, by_hand, out] =
        [1, 2, 3].map(|win| format!("window = 'address:0x{:x}'", crate::rig::handle(win)));
    for (window, to) in [(&yours, 2), (&by_hand, 3), (&out, 2)] {
        start.asks(&format!(
            "window.move({{ workspace = '{to}', follow = false, {window} }})"
        ));
    }
    start.asks(&format!("window.float({{ action = 'on', {by_hand} }})"));
    start.asks(&format!("window.move({{ x = 620, y = 340, {by_hand} }})"));
    start.asks(&format!("window.float({{ action = 'off', {out} }})"));
    start.asks("focus({ workspace = 2 })");
    let there = |start: &Start| {
        let all = start.desk.borrow().view().windows.into_iter();
        let all = all.map(|w| (w.workspace, w.state, w.rect));
        all.collect::<Vec<_>>()
    };
    let was = there(&start);
    let is = |state| move |(ws, now, _): &(String, WindowState, Rect)| (ws.clone(), *now == state);
    let tiled: Vec<(String, bool)> = was.iter().map(is(WindowState::Tiled)).collect();
    let expected = [
        ("2", true),
        ("3", false),
        ("2", true),
        ("special:agent", false),
    ];
    assert_eq!(tiled, expected.map(|(ws, tiled)| (ws.to_owned(), tiled)));
    assert_eq!((was[1].2.x, was[1].2.y), (620, 340));

    // Nothing says that an empty workspace was shown. The one before it is instead.
    for (name, on, shown) in [("kept-2", 2, 2), ("kept-3", 3, 3), ("kept-4", 1, 3)] {
        start.asks(&format!("focus({{ workspace = {on} }})"));
        start = start.again(name);
        start.settle();
        assert_eq!(there(&start), was, "{name}");
        // Those one can see are asked nothing. Each hidden one goes under our new windows.
        let hidden = |(ws, ..): &(String, WindowState, Rect)| usize::from(*ws != shown.to_string());
        let hidden: Vec<usize> = was.iter().map(hidden).collect();
        assert_eq!(start.calls(4), hidden, "{name}");
    }
    assert_eq!(start.server.answer("reload"), "ok");
    start.server.settle();
    start.settle();
    assert_eq!(there(&start), was, "a config load moves none of them");
    // The next one of an agent is set apart as ever.
    let mut agent = app("app", 5);
    agent.seen.process = AGENTS;
    start.desk.borrow_mut().desk_mut().open(agent);
    start.settle();
    assert_eq!(start.workspaces()[4], "special:agent");
}

/// The screen that a switch shows in place of all three while it is on another computer.
fn instead() -> MonitorSeen {
    MonitorSeen {
        rect: three()[0].rect,
        work: three()[0].work,
        ..monitor(9, 96)
    }
}

/// The config says that it is none.
const NOT_INSTEAD: &str = r#"hl.monitor({ output = "desc:Acme Wide 9", disabled = true })"#;

/// A laptop off its dock, and then an update of ours or a sign-in before it is back on it.
/// Omarchy's code has given the workspaces of those monitors other numbers by then, and
/// forgets that when it starts. On 25 December 2026 all of their windows stayed on the first
/// monitor for good, although Windows itself had put them back.
#[test]
fn windows_go_home_to_monitors_that_were_away_over_a_restart() {
    let docked = || vec![three().remove(0)];
    // What is left, what the config says of it, whether that is so before we stop or only
    // after it, and how often we start meanwhile.
    let cases = [
        (docked(), "", true, 0),
        (docked(), "", true, 1),
        (docked(), "", true, 2),
        (docked(), "", false, 1),
        (vec![], "", true, 1),
        (vec![], "", false, 2),
        (vec![instead()], "", true, 1),
        (vec![instead()], "", false, 2),
        (vec![instead()], NOT_INSTEAD, true, 0),
        (vec![instead()], NOT_INSTEAD, true, 1),
        (vec![instead()], NOT_INSTEAD, false, 2),
    ];
    for (at, (left, config, before, starts)) in cases.into_iter().enumerate() {
        let windows = [(0, false), (1920, false), (1920, false), (3840, false)];
        let mut start = Start::new(&format!("dock-{at}"), config, three(), &windows);
        start.settle();
        start.asks("focus({ window = 'address:0x10002' })");
        let away = "workspace = 12, follow = false, window = 'address:0x10003'";
        start.asks(&format!("window.move({{ {away} }})"));
        start.asks("window.float({ action = 'on', window = 'address:0x10004' })");
        let there = |start: &Start| {
            let all = start.desk.borrow().view().windows.into_iter();
            all.map(|w| (w.workspace, w.rect)).collect::<Vec<_>>()
        };
        let was = there(&start);
        let workspaces: Vec<&str> = was.iter().map(|(ws, _)| &**ws).collect();
        assert_eq!(workspaces, ["1", "11", "12", "21"]);

        // Noren is told of the others only.
        let heard = if config.is_empty() { &*left } else { &[] };
        let goes = |start: &mut Start| {
            let screens: Vec<Rect> = left.iter().map(|m| m.rect).collect();
            let mut desk = start.desk.borrow_mut();
            desk.desk_mut().screens(&screens, false);
        };
        if before {
            goes(&mut start);
            start.monitors(heard.to_vec());
        }
        start.set.borrow_mut().clone_from(&left);
        for turn in 0..starts {
            start = start.again(&format!("dock-{at}-{turn}"));
            start.settle();
            if !before {
                goes(&mut start);
            }
        }
        start.monitors(vec![]);
        for (win, (_, rect)) in (1..).map(WinId).zip(&was) {
            start.desk.borrow_mut().desk_mut().moves(win, *rect);
        }
        start.monitors(three());
        let (now, float) = (there(&start), 3);
        assert_eq!(now[..float], was[..float], "{at}");
        assert_eq!(now[float].0, was[float].0, "{at}");
        // Where it floated there is not on its mark, so what Windows made of it counts.
        let (x, y) = now[float].1.center();
        assert!(three()[2].rect.contains(x, y), "{at}: {now:?}");
        assert!(starts > 0 || now == was, "{at}: {now:?}");
    }
}

/// On restart the windows survive. Omarchy brings the hidden workspace home and
/// refocuses the active window, even when the two belong on different monitors.
#[test]
fn reclaiming_a_hidden_workspace_after_a_restart_keeps_the_keyboard() {
    let windows = [0, 0, 1920, 3840, 1920].map(|x| (x, false));
    let mut start = Start::new("reclaim", "", three(), &windows);
    start.settle();
    start.asks("focus({ window = 'address:0x10003' })");
    start.asks("window.move({ workspace = 2, follow = false, window = 'address:0x10005' })");
    start.asks("focus({ window = 'address:0x10003' })");
    let before = start.desk.borrow().view();
    assert_eq!(before.focused_window, Some(WinId(3)));
    assert_eq!(before.windows[4].workspace, "2");
    assert!(three()[1].rect.contains(before.windows[4].rect.x, 500));
    start.monitors(vec![]);
    let mut back = start.again("reclaimed");
    back.settle();
    for w in &before.windows {
        back.desk.borrow_mut().desk_mut().moves(w.win, w.rect);
    }
    // The desk admits the windows between the stand-in's first snapshot and
    // the announcement. The updated snapshot arrives in the next pulse.
    let now = back.now.get();
    *back.set.borrow_mut() = three();
    back.desk.borrow_mut().monitors(now, now, three());
    back.desk.borrow_mut().step(now);
    back.stands.set(true);
    back.server.core.borrow_mut().dirty = true;
    back.server.core.borrow_mut().sync();
    back.stands.set(false);
    back.now.set(now + 1);
    let admitted = back.desk.borrow_mut().step(now + 1);
    back.server.settle();
    assert!(admitted.pulse);
    back.server.core.borrow_mut().dirty = true;
    back.server.settle();
    back.settle();
    let after = back.desk.borrow().view();
    assert_eq!(after.windows[4].workspace, "2");
    assert!(three()[0].rect.contains(after.windows[4].rect.x, 500));
    assert_eq!(after.focused_window, Some(WinId(3)));
    assert_eq!(in_front(&back.desk.borrow()), Some(WinId(3)));
}

/// Omarchy's code shows the lowest workspace of a monitor that is back, whichever was on screen
/// before. And what somebody has moved meanwhile stays where they put it.
#[test]
fn a_monitor_that_is_back_shows_what_it_showed() {
    let two = || three()[..2].to_vec();
    let ways = [
        (vec![], vec![]),
        (vec![], vec![two()]),
        (vec![instead()], vec![]),
        (vec![instead()], vec![two()]),
        (two(), vec![]),
    ];
    // What the first two show, and which window has the keyboard.
    for (first, second, front) in [(1, 12, 4), (2, 11, 2), (2, 11, 3), (1, 12, 1)] {
        for (at, (left, steps)) in ways.iter().enumerate() {
            let name = format!("shows-{first}-{second}-{front}-{at}");
            let windows = [0, 0, 1920, 1920, 3840].map(|x| (x, false));
            let mut start = Start::new(&name, "", three(), &windows);
            start.settle();
            for (window, workspace) in [(2, 2), (4, 12)] {
                let to = format!("workspace = {workspace}, follow = false");
                let window = format!("window = 'address:0x1000{window}'");
                start.asks(&format!("focus({{ {window} }})"));
                start.asks(&format!("window.move({{ {to}, {window} }})"));
            }
            for workspace in [first, second] {
                start.asks(&format!("focus({{ workspace = {workspace} }})"));
            }
            start.asks(&format!("focus({{ window = 'address:0x1000{front}' }})"));
            let stands = |start: &Start| {
                let view = start.desk.borrow().view();
                let shown = view.monitors.iter().map(|m| m.displayed.clone());
                (
                    shown.collect::<Vec<_>>(),
                    view.focused_window,
                    start.workspaces(),
                )
            };
            let was = stands(&start);
            assert_eq!(was.0, [first.to_string(), second.to_string(), "21".into()]);
            assert_eq!(was.1, Some(WinId(front)), "{name}");
            start.monitors(left.clone());
            for step in steps {
                start.monitors(step.clone());
            }
            start.monitors(three());
            assert_eq!(stands(&start), was, "{name}");
        }
    }
}

#[test]
fn a_window_moved_while_its_monitor_is_away_stays_where_it_was_put() {
    for starts in [0, 1] {
        let mut start = Start::new("put", "", three(), &[(0, false), (3840, false)]);
        start.settle();
        start.monitors(vec![three().remove(0)]);
        let away = "workspace = 1, follow = false, window = 'address:0x10002'";
        start.asks(&format!("window.move({{ {away} }})"));
        for _ in 0..starts {
            start = start.again("put-again");
            start.settle();
        }
        start.monitors(three());
        assert_eq!(start.workspaces(), ["1", "1"], "{starts}");
    }
}

/// On 25 December 2026 we started while a switch had all three monitors on another computer.
/// Thirteen windows were taken in on the screen it shows instead, and were on one workspace
/// for good. One that was with us before is marked with where it belongs, but these were not.
#[test]
fn without_a_monitor_no_window_is_taken_in_nor_marked() {
    for (at, config, set) in [(0, NOT_INSTEAD, vec![instead()]), (1, "", vec![])] {
        let windows = [(0, false), (20, false), (40, false)];
        let mut start = Start::new(&format!("none-{at}"), config, set, &windows);
        start.settle();
        assert_eq!(start.workspaces(), [""; 0], "{at}");
        let all = [1, 2, 3].map(WinId);
        for win in all {
            let mut desk = start.desk.borrow_mut();
            assert!(desk.desk_mut().app(win).left.is_none(), "{at}: {win:?}");
            // Windows takes them home before we hear that all monitors are there.
            let home = Rect::new(1920 * (win.0 as i32 - 1) + 100, 100, 800, 600);
            desk.desk_mut().moves(win, home);
        }
        start.monitors(three());
        assert_eq!(start.workspaces(), ["1", "11", "21"], "{at}");
        assert_eq!(start.calls(3), [1; 3], "{at}");
    }
}

/// What goes on painting out of sight lies elsewhere than the other hidden windows. Said
/// after a window has its place, that is a second call for it.
#[test]
fn what_goes_on_painting_gets_one_call_at_a_start_and_later() {
    let config = r#"
hl.window_rule({ match = { workspace = "special:agent" }, render_unfocused = true })
"#;
    let windows = [(0, false), (0, true), (1920, true)];
    let mut start = Start::new("painting", config, three(), &windows);
    start.settle();
    assert_eq!(start.calls(3), [1; 3]);

    // The first of such a workspace, and one that joins it.
    let mut start = Start::new("painting-later", config, three(), &[(0, false)]);
    start.settle();
    for number in [2, 3] {
        let mut agent = app("app", number);
        agent.seen.process = AGENTS;
        start.desk.borrow_mut().desk_mut().open(agent);
        start.settle();
    }
    assert_eq!(start.workspaces()[1..], ["special:agent"; 2]);
    assert_eq!(start.calls(3)[1..], [1; 2]);
}

#[test]
fn a_monitor_the_config_switches_off_is_never_heard_of() {
    let config = r#"hl.monitor({ output = "desc:Acme Wide 2", disabled = true })"#;
    let mut start = Start::new("off", config, three(), &[(0, false), (1920, false)]);
    let monitors = start.server.answer("j/monitors");
    assert!(!monitors.contains("Wide 2"), "{monitors}");
    assert!(monitors.contains("Wide 1") && monitors.contains("Wide 3"));
    start.settle();
    assert_eq!(start.calls(2), [1; 2]);
    let desk = start.desk.borrow();
    let surfaces = desk.desk().surfaces_there();
    assert!(!surfaces.iter().any(|surface| surface.monitor().0 == 2));
}

/// To Noren it is a new window then, which waits to be let in. The stand-in never saw it go,
/// and takes it for a new one because it has no place.
#[test]
fn a_window_that_hides_and_comes_back_between_two_looks_is_placed_at_once() {
    let mut start = Start::new("back", "", three(), &[(0, false), (0, false)]);
    start.settle();
    let since = start.now.get();
    {
        let mut desk = start.desk.borrow_mut();
        desk.desk_mut().quit(WinId(1));
        desk.step(since);
        desk.desk_mut().open(app("app", 1));
        desk.step(since);
        let new = desk.view().windows.into_iter().find(|w| w.win == WinId(3));
        assert!(!new.expect("a new window").placed);
    }
    start.server.core.borrow_mut().dirty = true;
    start.server.settle();
    let view = start.desk.borrow().view();
    assert!(view.windows.iter().all(|w| w.placed), "{:?}", view.windows);
    assert!(start.now.get() < since + 100);
    assert_eq!(start.desk.borrow().mind().wrong(), []);
}

/// Its shell asks nobody where the launcher goes, but has what it was told last. And of the mouse
/// on another monitor's bar Windows tells nobody.
#[test]
fn the_shell_is_told_of_the_monitor_that_the_mouse_comes_onto() {
    for mode in [0, 1] {
        let config = format!("hl.config({{ input = {{ follow_mouse = {mode} }} }})");
        check_monitor_motion(&config);
    }
}

fn check_monitor_motion(config: &str) {
    let mut start = Start::new("mouse", config, three(), &[(0, false), (1920, false)]);
    start.settle();
    let goes = |start: &Start, x, y| {
        let mut desk = start.desk.borrow_mut();
        desk.desk_mut().pointer = (x, y);
        desk.pointer(start.now.get()) && desk.step(start.now.get()).pulse
    };
    let kept = start.desk.borrow().view().focused_window;
    goes(&start, 100, 10);
    // The second one has a window, the third has none.
    for (x, name) in [(1930, "2"), (3850, "3"), (100, "1")] {
        start.settle();
        assert!(goes(&start, x, 10), "{name}");
        let mut core = start.server.core.borrow_mut();
        core.dirty = true;
        let lines: Vec<String> = core.changes().into_iter().flat_map(|e| e.lines).collect();
        let told = lines.iter().find(|line| line.starts_with("focusedmon>>"));
        let told = told.is_some_and(|line| line.contains(&format!("DISPLAY{name},")));
        assert!(told, "{name}: {lines:?}");
    }
    assert_eq!(start.desk.borrow().view().focused_window, kept);
}

/// Hyprland has one event for it. To Omarchy's shell a workspace is its number, so the
/// stand-in tells that of a new one as well, but the config's handlers must not take it for
/// one that has gone: they would bring its windows to another monitor.
#[test]
fn a_renamed_workspace_has_not_gone() {
    let mut start = Start::new("renamed", "", three(), &[(0, false)]);
    start.settle();
    let rename = "dispatch hl.dsp.workspace.change_id({ workspace = \"1\", id = 5 })";
    assert_eq!(start.server.answer(rename), "ok");
    let mut core = start.server.core.borrow_mut();
    core.dirty = true;
    let events = core.changes();
    let lines: Vec<&str> = events
        .iter()
        .flat_map(|e| &e.lines)
        .map(String::as_str)
        .collect();
    assert!(lines.contains(&"changeworkspaceid>>1,5"), "{lines:?}");
    let handlers: Vec<&str> = events
        .iter()
        .filter_map(|e| Some(e.lua.as_ref()?.0))
        .collect();
    assert!(!handlers.contains(&"workspace.removed"), "{handlers:?}");
    println!("{lines:?} {handlers:?}");
}

/// Somebody has moved it while we were not there. On 25 December 2026 it was taken back, on a
/// PC with nothing else on that workspace.
#[test]
fn a_window_moved_while_we_were_away_stays_where_it_is_now() {
    // Alone on its workspace, and with another that has stayed.
    for others in [0, 1] {
        let windows = [(0, false), (3840, false), (0, false)];
        let mut before = Start::new("before-moved", "", three(), &windows[..2 + others]);
        before.settle();
        let left = before.desk.borrow().desk().after_us();
        let mut start = before.over_again("moved", left, |desk| {
            desk.app(WinId(1)).seen.rect.x += 1920;
        });
        start.settle();
        let rect = start.desk.borrow().desk().rect(WinId(1));
        assert!(monitor(2, 96).rect.contains(rect.x, rect.y), "{rect:?}");
        assert_eq!(start.workspaces()[0], "11", "with {others}");
        assert_eq!(start.workspaces()[1], "21");
        if others == 1 {
            assert_eq!(start.workspaces()[2], "1");
        }
    }
}

/// Noren goes on as if it were not plugged in. `hyprctl monitors all` has it with its place and size
/// all the same, as on Hyprland, so that Omarchy's panel can show it and switch it on again.
#[test]
fn a_monitor_that_the_config_switches_off_is_told_as_there_and_off() {
    let set = three();
    let off = format!(
        r#"hl.monitor({{ output = "desc:{} {} {}", disabled = true }})"#,
        set[1].make, set[1].model, set[1].serial
    );
    let mut start = Start::new(
        "listed-off",
        &off,
        set.clone(),
        &[(0, false), (1920, false)],
    );
    let told = |start: &Start, what: &str| {
        let said = start.server.answer(what);
        let said: Vec<serde_json::Value> = serde_json::from_str(&said).unwrap();
        let of = |m: &serde_json::Value| {
            let number = |name: &str| m[name].as_i64().unwrap();
            let name = m["name"].as_str().unwrap().to_owned();
            let is_off = m["disabled"].as_bool().unwrap();
            (name, is_off, number("x"), number("width"), number("id"))
        };
        said.iter().map(of).collect::<Vec<_>>()
    };
    // What is left when the desk has heard of it, with the monitors that are there as before.
    let goes_on = |start: &mut Start, rest: Vec<MonitorSeen>| {
        let now = start.now.get();
        start.desk.borrow_mut().monitors(now, now, rest);
        start.settle();
    };
    goes_on(&mut start, vec![set[0].clone(), set[2].clone()]);
    let [first, second, third] = [0, 1, 2].map(|at| set[at].device.clone());
    let on = [
        (first.clone(), false, 0, 1920, 0),
        (third.clone(), false, 3840, 1920, 2),
    ];
    assert_eq!(told(&start, "j/monitors"), on);
    let one_off = (second.clone(), true, 1920, 1920, 1);
    let all = [on.to_vec(), vec![one_off.clone()]].concat();
    assert_eq!(told(&start, "j/monitors all"), all);
    let clients = start.server.answer("j/clients");
    assert!(!clients.contains("\"monitor\": 1,"), "{clients}");
    assert!(!start.server.answer("monitors all").contains("lastSeen"));

    // It is all that there is, as when the switch has gone to another computer.
    *start.set.borrow_mut() = vec![set[1].clone()];
    goes_on(&mut start, Vec::new());
    assert_eq!(told(&start, "j/monitors"), []);
    assert_eq!(told(&start, "j/monitors all"), [one_off]);
}

/// The shell reads both: the workspace has a full window, and one of its windows is full. Else it
/// would put its bar and its messages over the game.
#[test]
fn a_game_is_told_as_a_full_screen_and_nothing_places_it() {
    let mut desk = FakeDesk::new();
    let tile = desk.open(app("tile", 1));
    let mut start = Start::over(desk, "game", "", vec![monitor(1, 96)], "");
    start.settle();
    let screen = start.set.borrow()[0].rect;
    let mut game = app("game", 2);
    (game.seen.rect, game.seen.framed, game.seen.process) = (screen, false, 7);
    let game = start.desk.borrow_mut().desk_mut().open(game);
    start.settle();

    let told = |start: &Start| {
        let all = |what: &str| -> Vec<serde_json::Value> {
            serde_json::from_str(&start.server.answer(what)).unwrap()
        };
        let clients = all("j/clients");
        let game = clients.iter().find(|w| w["class"] == "game").unwrap();
        let full = all("j/workspaces")[0]["hasfullscreen"].clone();
        let [at, size] = ["at", "size"].map(|name| game[name].to_string());
        (
            game["workspace"]["name"].to_string(),
            at + &size,
            game["fullscreen"].clone(),
            full,
            game["contentType"].to_string(),
        )
    };
    let is_full = (
        "\"1\"".to_owned(),
        "[0,0][1920,1080]".to_owned(),
        2.into(),
        true.into(),
        "\"game\"".to_owned(),
    );
    assert_eq!(told(&start), is_full);

    let ask = |start: &mut Start, what: &str| {
        let window = format!("address:0x{:x}", handle(game.0.into()));
        let request = what.replace("GAME", &format!("window = '{window}'"));
        let answer = start.server.answer(&format!("dispatch hl.dsp.{request}"));
        start.settle();
        answer
    };
    for what in [
        "window.fullscreen({ GAME })",
        "window.float({ GAME })",
        "window.pin({ GAME })",
        "window.move({ workspace = '2', GAME })",
        "window.move({ x = 100, y = 100, GAME })",
        "window.resize({ x = 100, y = 100, GAME })",
    ] {
        let answer = ask(&mut start, what);
        assert!(answer.starts_with("error: "), "{what}: {answer}");
        assert_eq!(told(&start), is_full, "{what}");
    }
    let is_there = |start: &Start, win| start.desk.borrow().desk().rect(win);
    assert_eq!(is_there(&start, game), screen);
    let front = |start: &Start| in_front(&start.desk.borrow());
    assert_eq!(
        ask(
            &mut start,
            &format!("focus({{ window = 'address:0x{:x}' }})", handle(1))
        ),
        "ok"
    );
    assert_eq!(front(&start), Some(tile));
    assert_eq!(ask(&mut start, "focus({ GAME })"), "ok");
    assert_eq!(front(&start), Some(game));

    // Minimised to a dot, as a game that has lost the keyboard may be.
    let dot = Rect::new(0, 0, 1, 1);
    start.desk.borrow_mut().desk_mut().moves(game, dot);
    start.settle();
    let (_, place, full, any, content) = told(&start);
    assert_eq!((&*place, full, any), ("[0,0][1,1]", 0.into(), false.into()));
    assert_eq!(content, "\"none\"");

    // A film that fills the screen from its tile is no game.
    ask(&mut start, "window.fullscreen({ window = 'class:tile' })");
    let clients = start.server.answer("j/clients");
    let clients: Vec<serde_json::Value> = serde_json::from_str(&clients).unwrap();
    let film = clients.iter().find(|w| w["class"] == "tile").unwrap();
    assert_eq!(
        [&film["fullscreen"], &film["contentType"]],
        [&serde_json::json!(2), &serde_json::json!("none")]
    );
    assert_eq!(ask(&mut start, "window.close({ GAME })"), "ok");
    assert!(!start.server.answer("j/clients").contains("game"));
}

/// This machine is a real desktop, or somebody's build machine. What makes a test machine is
/// tested in noren-win.
#[test]
fn noren_does_not_start_here_unless_it_is_told() {
    assert!(may_start(false).is_err());
    assert!(may_start(true).is_ok());
}

/// What a program that types for the user reads, and that it hears of each change.
#[test]
fn whoever_types_for_the_user_can_ask_where_it_goes() {
    let mut start = Start::new("typing", "", three(), &[(0, false), (0, false)]);
    start.settle();
    let mut count = 0;
    let mut says = |start: &mut Start| {
        let told = start.machine.told.take();
        let heard = told.iter().rfind(|line| line.contains("typing")).cloned();
        let said = start.server.answer("winmakase/typing");
        let said: serde_json::Value = serde_json::from_str(&said).unwrap();
        let now = said["count"].as_u64().unwrap();
        let news = (now != count).then(|| format!("winmakasetyping>>{now}"));
        assert_eq!(heard, news);
        count = now;
        let word = |name: &str| said[name].as_str().unwrap().to_owned();
        let is = |name: &str| said[name].as_bool().unwrap();
        assert!(!is("refused"));
        (word("window"), is("surface"), is("alone"), word("before"))
    };
    let window = |win: WinId| format!("0x{:x}", handle(win.0.into()));
    let active = in_front(&start.desk.borrow()).expect("a window");
    let nobody = String::new();
    assert_eq!(says(&mut start), (window(active), false, false, nobody));
    let whole = Rect::new(0, 0, 1920, 1080);
    let desk = start.desk.clone();
    let opens = |wish| {
        desk.borrow_mut()
            .desk_mut()
            .panel_opens("menu", wish, whole)
    };
    opens(Some(Wish::Exclusive));
    start.settle();
    let menu = desk.borrow().desk().wished("menu").unwrap().handle;
    let menu = format!("0x{menu:x}");
    assert_eq!(says(&mut start), (menu, true, true, window(active)));
    desk.borrow_mut().desk_mut().panel_closes("menu");
    start.settle();
    assert_eq!(
        says(&mut start),
        (window(active), false, false, window(active))
    );
}

/// The monitors are back after a start without them, and the desk has its first look between two
/// things that the stand-in does. That had read which numbers they show, and by those it asked for
/// workspace 2 to be called 2, which took it away from under a window that nobody saw: it was on no
/// workspace and stayed minimised (monitors-away-1227-121953). Or it was to be called 11.
#[test]
fn the_first_look_may_come_while_the_monitors_get_their_numbers() {
    // The third one may be known by then, and so have the first number. The config says that it is
    // none until the others are back.
    for known in [true, false] {
        let at: &[i32] = if known {
            &[0, 0, 3840, 1920]
        } else {
            &[0, 0, 3840]
        };
        let windows: Vec<(i32, bool)> = at.iter().map(|x| (*x, false)).collect();
        let mut start = Start::new(&format!("numbers-{known}"), "", three(), &windows);
        start.settle();
        start.asks("window.move({ workspace = 2, follow = false, window = 'address:0x10002' })");
        let was = start.workspaces();
        assert_eq!(was, ["1", "2", "21", "11"][..at.len()]);
        let mut left = start.desk.borrow().desk().after_us();
        for at in (1..=at.len()).filter(|at| at % 2 == 0) {
            left.minimize(WinId(at as u32));
        }
        let written = start.directory.join("omarchy/monitors/workspaces");
        let written = std::fs::read_to_string(written).unwrap();
        let there = if known { three().split_off(2) } else { vec![] };
        let off = |m: &MonitorSeen| {
            let called = format!("{} {} {}", m.make, m.model, m.serial);
            format!(r#"hl.monitor({{ output = "desc:{called}", disabled = true }})"#)
        };
        let off: String = there.iter().map(off).collect();
        let name = format!("numbers-again-{known}");
        let mut start = Start::over(left, &name, &off, there, &written);
        let file = start.directory.join("hyprland.lua");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace(&off, "")).unwrap();
        start.server.load();
        start.comes_back(three(), true);
        assert_eq!(start.workspaces(), was, "{known}");
        start.asks("focus({ workspace = 2 })");
        assert!(start.desk.borrow().desk().on_screen(WinId(2)), "{known}");
    }
}

/// Two of the three are back before the third, which the config calls none until then. What is on
/// that one is a guest meanwhile, and Omarchy's code looked for a free number for it. It got that of
/// a workspace whose only window Windows had minimised, and took that window home with it
/// (monitors-away-1227-123758).
#[test]
fn a_guest_does_not_get_the_number_of_what_has_yet_to_come_up() {
    let windows = [0, 1920, 3840].map(|x| (x, false));
    let mut start = Start::new("guest", "", three(), &windows);
    start.settle();
    let was = start.workspaces();
    assert_eq!(was, ["1", "11", "21"]);
    let mut left = start.desk.borrow().desk().after_us();
    left.minimize(WinId(2));
    let written = start.directory.join("omarchy/monitors/workspaces");
    let written = std::fs::read_to_string(written).unwrap();
    let mut start = Start::over(left, "guest-again", "", vec![], &written);
    start.comes_back(three()[..2].to_vec(), false);
    start.monitors(three());
    assert_eq!(start.workspaces(), was);
}
