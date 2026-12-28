//! Monitors that go and come back, with Omarchy's own code for their workspaces. The
//! switch is the one recorded on a desk with a KVM; the window manager follows it the
//! way GlazeWM does.

use noren_core::Typing;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use winmakase_hypr::backend::mock::Mock;
use winmakase_hypr::backend::{Action, Backend, Look, Refused};
use winmakase_hypr::met::Moment;
use winmakase_hypr::model::{
    Display, RawMonitor, RawState, RawWindow, RawWorkspace, Rect, WindowState,
};
use winmakase_hypr::windows::Windows;
use winmakase_hypr_core::server::Server;

/// The device name Windows gives it, what it says it is, and where it is.
#[derive(Clone, Debug, PartialEq)]
struct Screen(u32, &'static str, &'static str, Rect);

type Screens = Vec<Screen>;

/// Left, middle and right.
fn desk() -> Screens {
    vec![
        Screen(2, "DEL", "Panel 0001", Rect::new(-1200, -156, 1200, 1920)),
        Screen(1, "GSM", "Panel 00002+", Rect::new(0, 0, 3840, 1600)),
        Screen(3, "GSM", "Panel 03", Rect::new(3840, -400, 2560, 2880)),
    ]
}

/// What the KVM shows Windows while another computer has the monitors.
fn stand_in() -> Vec<Screen> {
    vec![Screen(1, "TXD", "HDMI", Rect::new(0, 0, 1920, 1080))]
}

struct Glaze {
    mock: Mock,
    screens: Vec<Screen>,
    made: usize,
}

impl Glaze {
    fn device(screen: &Screen) -> String {
        format!(r"\\.\DISPLAY{}", screen.0)
    }

    /// GlazeWM keeps a monitor it knows, gives the first one it lost to the first new
    /// one, and moves what was on the others to the first that is left.
    fn show(&mut self, screens: &[Screen]) {
        let known = std::mem::replace(&mut self.screens, screens.to_vec());
        let state = &mut self.mock.state;
        let mut lost: Vec<(Screen, RawMonitor)> =
            known.into_iter().zip(state.monitors.drain(..)).collect();
        let mut next: Vec<Option<RawMonitor>> = Vec::new();
        for screen in screens {
            let same = |(was, _): &(Screen, RawMonitor)| was.2 == screen.2;
            let found = lost.iter().position(same);
            next.push(found.map(|at| lost.remove(at).1));
        }
        for (screen, slot) in screens.iter().zip(&mut next) {
            let monitor = slot.get_or_insert_with(|| {
                if !lost.is_empty() {
                    return lost.remove(0).1;
                }
                self.made += 1;
                let id = format!("made{}", self.made);
                let taken = |name: &str| state.workspaces.iter().any(|ws| ws.name == name);
                let free = (1..).map(|n: u32| n.to_string());
                let name = free.into_iter().find(|name| !taken(name)).unwrap();
                state.workspaces.push(RawWorkspace {
                    id: format!("{id}-{name}"),
                    name: name.clone(),
                    monitor: id.clone(),
                });
                RawMonitor {
                    id,
                    displayed: Some(name),
                    scale: 1.0,
                    ..RawMonitor::default()
                }
            });
            monitor.device = Self::device(screen);
            (monitor.rect, monitor.work) = (screen.3, screen.3);
        }
        state.monitors = next.into_iter().flatten().collect();
        let first = state.monitors[0].id.clone();
        let there = |id: &String| state.monitors.iter().any(|monitor| monitor.id == *id);
        let windows = &state.windows;
        state.workspaces.retain(|ws| {
            there(&ws.monitor) || windows.iter().any(|window| window.workspace == ws.name)
        });
        for ws in &mut state.workspaces {
            if !there(&ws.monitor) {
                ws.monitor.clone_from(&first);
            }
        }
        if !state.focused_monitor.as_ref().is_some_and(there) {
            state.focused_monitor = Some(first);
        }
    }
}

impl Glaze {
    /// It carries a workspace one monitor over at a time, and a monitor that is left
    /// without one gets the first free number.
    fn carry(&mut self, workspace: &str, target: &str) -> Result<(), Refused> {
        loop {
            let state = &self.mock.state;
            let at = |id: &str| {
                let found = state.monitors.iter().position(|m| m.id == id);
                found.ok_or("no such monitor".to_owned())
            };
            let from = state.workspaces.iter().find(|ws| ws.name == workspace);
            let from = from.ok_or("no such workspace".to_owned())?;
            let (from, to) = (at(&from.monitor)?, at(target)?);
            let next = match from.cmp(&to) {
                Ordering::Less => from + 1,
                Ordering::Greater => from - 1,
                Ordering::Equal => return Ok(()),
            };
            let monitor = state.monitors[next].id.clone();
            let workspace = workspace.to_owned();
            self.mock
                .run(&Action::MoveWorkspaceToMonitor { workspace, monitor })?;
        }
    }
}

struct Shared(Rc<RefCell<Glaze>>);

impl Backend for Shared {
    fn state(&mut self) -> Result<RawState, String> {
        let mut glaze = self.0.borrow_mut();
        glaze.mock.state()
    }
    fn in_front(&self) -> Option<u64> {
        self.0.borrow().mock.in_front()
    }
    fn typing(&self) -> Typing {
        self.0.borrow().mock.typing()
    }
    fn run(&mut self, action: &Action) -> Result<(), Refused> {
        let mut glaze = self.0.borrow_mut();
        match action {
            Action::MoveWorkspaceToMonitor { workspace, monitor } => {
                glaze.carry(workspace, monitor)
            }
            _ => glaze.mock.run(action),
        }
    }
    fn look(&mut self, _: &Look) -> Result<(), Refused> {
        Ok(())
    }
    fn listen(&mut self, _: Box<dyn Fn() + Send>) {}
    fn release(&mut self) {}
    fn way_out(&self) -> fn() {
        || ()
    }
    fn locked(&self) -> bool {
        false
    }
}

struct Desktop {
    server: Server,
    glaze: Rc<RefCell<Glaze>>,
    time: Rc<Cell<Duration>>,
    directory: PathBuf,
}

impl Desktop {
    /// Three monitors, on each a workspace with a window that shows, and a hidden one on
    /// the middle one.
    fn new(name: &str, config: &str) -> Self {
        let mut desktop = Self::start(name, config, "");
        for (window, workspace, monitor) in [(1, "1", 0), (2, "11", 1), (3, "12", 1), (4, "21", 2)]
        {
            desktop.open(window, workspace, monitor);
        }
        desktop.settle();
        desktop
    }

    /// Three monitors, and what Omarchy wrote down of them in an earlier session.
    fn start(name: &str, config: &str, blocks: &str) -> Self {
        Self::among(name, config, blocks, &[])
    }

    /// With windows that were open before, by the number GlazeWM starts their monitor on.
    fn among(name: &str, config: &str, blocks: &str, windows: &[(u64, &str, WindowState)]) -> Self {
        let name = format!("winmakase-monitors-{}-{name}", std::process::id());
        let directory = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&directory).unwrap();
        let place = directory.to_string_lossy().replace('\\', "/");
        let omarchy = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/omarchy").replace('\\', "/");
        let config = format!(
            r#"
package.loaded["default.hypr.paths"] = {{ state_home = "{place}" }}
o = {{ bind_expressions = {{}} }}
{config}
dofile("{omarchy}/monitor-workspaces.lua")
"#
        );
        // Omarchy makes this folder with mkdir, which Windows may not have.
        std::fs::create_dir_all(directory.join("omarchy/monitors")).unwrap();
        std::fs::write(directory.join("omarchy/monitors/workspaces"), blocks).unwrap();
        let file = directory.join("hyprland.lua");
        std::fs::write(&file, config).unwrap();

        let mut glaze = Glaze {
            mock: Mock::new(1),
            screens: stand_in(),
            made: 0,
        };
        glaze.show(&desk());
        for (handle, workspace, state) in windows {
            glaze.mock.state.windows.push(RawWindow {
                id: format!("window{handle}"),
                handle: *handle,
                workspace: (*workspace).into(),
                process: "demo".into(),
                state: *state,
                ..RawWindow::default()
            });
        }
        let glaze = Rc::new(RefCell::new(glaze));
        let shown = glaze.clone();
        let displays = move || {
            let display = |screen: &Screen| Display {
                device: Glaze::device(screen),
                make: screen.1.into(),
                model: screen.2.into(),
                ..Display::default()
            };
            let screens = &shown.borrow().screens;
            let displays = screens.iter().map(display);
            displays.map(|d| (d.device.clone(), d)).collect()
        };
        let backend = Box::new(Shared(glaze.clone()));
        let server = Server::new(
            backend,
            Rc::new(Windows::default()),
            Box::new(displays),
            file,
            true,
        )
        .unwrap();
        let time = Rc::new(Cell::new(Duration::ZERO));
        let now = time.clone();
        server.core.borrow_mut().clock = Box::new(move || Moment {
            at: now.get(),
            used: now.get(),
            date: 0,
        });
        let mut desktop = Self {
            server,
            glaze,
            time,
            directory,
        };
        desktop.server.load();
        desktop.server.settle();
        desktop.server.start(false);
        desktop.name_screens();
        desktop
    }

    fn open(&mut self, handle: u64, workspace: &str, monitor: usize) {
        let mut glaze = self.glaze.borrow_mut();
        let state = &mut glaze.mock.state;
        if state.workspaces.iter().all(|ws| ws.name != workspace) {
            let monitor = state.monitors[monitor].id.clone();
            state.workspaces.push(RawWorkspace {
                id: format!("opened-{workspace}"),
                name: workspace.into(),
                monitor,
            });
        }
        state.windows.push(RawWindow {
            id: format!("window{handle}"),
            handle,
            workspace: workspace.into(),
            process: "demo".into(),
            ..RawWindow::default()
        });
        self.server.core.borrow_mut().dirty = true;
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.server.settle();
            std::thread::sleep(Duration::from_millis(2));
            self.server.timers();
        }
        self.server.settle();
    }

    fn show(&mut self, screens: &[Screen]) {
        self.glaze.borrow_mut().show(screens);
        self.server.core.borrow_mut().dirty = true;
        self.settle();
    }

    /// Nothing changes for a few seconds. Says what was moved in them.
    fn rest(&mut self) -> Vec<Action> {
        let trace = self.glaze.borrow().mock.trace.clone();
        trace.borrow_mut().clear();
        for _ in 0..5 {
            self.time.set(self.time.get() + Duration::from_secs(1));
            self.server.core.borrow_mut().dirty = true;
            self.server.settle();
            self.server.timers();
        }
        trace.take()
    }

    /// What the shell sends when its screens changed.
    fn name_screens(&mut self) {
        let screens = self.glaze.borrow().screens.clone();
        let screens = screens
            .iter()
            .map(|screen| serde_json::json!({ "name": screen.2, "device": Glaze::device(screen) }));
        let list = Value::from_iter(screens);
        let answer = self.server.answer(&format!("winmakase/screens {list}"));
        assert_eq!(answer, "ok");
        self.settle();
    }

    fn ask(&self, request: &str) -> Vec<Value> {
        serde_json::from_str(&self.server.answer(request)).unwrap()
    }

    /// Each window with its workspace and the monitor that is on.
    fn windows(&self) -> Vec<(String, String)> {
        let workspaces = self.ask("j/workspaces");
        let clients = self.ask("j/clients");
        let place = |client: &Value| {
            let name = client["workspace"]["name"].as_str().unwrap();
            let on = workspaces.iter().find(|ws| ws["name"] == name).unwrap();
            (name.to_owned(), on["monitor"].as_str().unwrap().to_owned())
        };
        let mut places: Vec<_> = clients
            .iter()
            .map(|c| (c["address"].to_string(), place(c)))
            .collect();
        places.sort();
        places.into_iter().map(|(_, place)| place).collect()
    }

    /// Each monitor with the workspace it shows.
    fn monitors(&self) -> Vec<(String, i64)> {
        let monitors = self.ask("j/monitors");
        let shown = |m: &Value| m["activeWorkspace"]["id"].as_i64().unwrap();
        let name = |m: &Value| m["name"].as_str().unwrap().to_owned();
        monitors.iter().map(|m| (name(m), shown(m))).collect()
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let state = self.directory.join("omarchy/monitors");
        for name in ["workspaces", "workspaces-merged"] {
            let _ = std::fs::remove_file(state.join(name));
        }
        for name in ["hyprland.lua", "monitors.lua"] {
            let _ = std::fs::remove_file(self.directory.join(name));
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

fn owned(places: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(a, b): &(&str, &str)| ((*a).to_owned(), (*b).to_owned());
    places.iter().map(owned).collect()
}

fn at_home() -> Vec<(String, String)> {
    owned(&[
        ("1", "Panel 0001"),
        ("11", "Panel 00002+"),
        ("12", "Panel 00002+"),
        ("21", "Panel 03"),
    ])
}

fn shown_at_home() -> Vec<(String, i64)> {
    [("Panel 0001", 1), ("Panel 00002+", 11), ("Panel 03", 21)]
        .map(|(name, id)| (name.to_owned(), id))
        .into()
}

#[test]
fn a_kvm_switch_and_back_leaves_every_window_where_it_was() {
    let mut desktop = Desktop::new("kvm", "");
    assert_eq!(desktop.windows(), at_home());
    assert_eq!(desktop.monitors(), shown_at_home());

    desktop.show(&stand_in());
    desktop.name_screens();
    desktop.show(&desk());
    // The shell takes half a minute to say this again.
    assert_eq!(desktop.windows(), at_home());
    assert_eq!(desktop.monitors(), shown_at_home());
    desktop.name_screens();
    assert_eq!(desktop.windows(), at_home());
    assert_eq!(desktop.monitors(), shown_at_home());
}

const PLACEHOLDER_OFF: &str = r#"hl.monitor({ output = "desc:TXD", disabled = true })"#;

/// The windows are where they were before anybody asks.
#[test]
fn nothing_is_moved_when_the_window_manager_keeps_the_homes_itself() {
    for (name, config) in [("kept", ""), ("kept-off", PLACEHOLDER_OFF)] {
        let mut desktop = Desktop::new(name, config);
        desktop.show(&stand_in());
        desktop.rest();
        let mut glaze = desktop.glaze.borrow_mut();
        glaze.show(&desk());
        let state = &mut glaze.mock.state;
        for (window, monitor) in [(0, 0), (2, 1), (1, 1), (3, 2)] {
            let monitor = &mut state.monitors[monitor];
            let home = state.windows[window].workspace.clone();
            let ws = state.workspaces.iter_mut().find(|ws| ws.name == home);
            ws.unwrap().monitor.clone_from(&monitor.id);
            monitor.displayed = Some(home);
        }
        // One without a window goes when it is not shown.
        let windows = &state.windows;
        let used = |ws: &RawWorkspace| windows.iter().any(|w| w.workspace == ws.name);
        state.workspaces.retain(used);
        drop(glaze);
        desktop.server.core.borrow_mut().dirty = true;
        desktop.settle();
        assert_eq!(desktop.rest(), []);
        assert_eq!(desktop.windows(), at_home());
        assert_eq!(desktop.monitors(), shown_at_home());
    }
}

/// Then Omarchy's script has done it all, and there is nothing to help with.
#[test]
fn nothing_is_moved_after_a_switch_that_omarchys_script_got_through() {
    for (name, config) in [("quiet", ""), ("quiet-off", PLACEHOLDER_OFF)] {
        let mut desktop = Desktop::new(name, config);
        let (one, two) = (desk()[1..2].to_vec(), desk()[..2].to_vec());
        let steps = [
            stand_in(),
            one.clone(),
            desk(),
            two.clone(),
            desk(),
            one,
            two,
        ];
        for screens in steps.into_iter().chain([desk()]) {
            desktop.show(&screens);
            desktop.name_screens();
            assert_eq!(desktop.rest(), []);
        }
        assert_eq!(desktop.windows(), at_home());
        assert_eq!(desktop.monitors(), shown_at_home());
    }
}

/// What the KVM's screen showed while it was there the time before is over. Showing it
/// again took the focus to another window than the person had left.
#[test]
fn the_screen_a_kvm_fills_in_with_shows_what_the_script_put_there() {
    for (name, config) in [("stale", ""), ("stale-off", PLACEHOLDER_OFF)] {
        let mut desktop = Desktop::new(name, config);
        for workspace in [11, 1, 21] {
            let go = format!("dispatch hl.dsp.focus({{ workspace = {workspace} }})");
            assert_eq!(desktop.server.answer(&go), "ok");
            desktop.settle();
            desktop.rest();
            let focused = desktop.server.answer("j/activewindow");
            for screens in [stand_in(), desk()] {
                desktop.show(&screens);
                assert_eq!(desktop.rest(), [], "{name}, {workspace}");
            }
            assert_eq!(desktop.windows(), at_home());
            assert_eq!(desktop.monitors(), shown_at_home());
            assert_eq!(desktop.server.answer("j/activewindow"), focused);
        }
    }
}

/// The first start on a desk with three monitors once put every window on the first one.
#[test]
fn windows_that_were_open_stay_on_their_monitor() {
    let open = [
        (1, "1", WindowState::Tiled),
        (2, "2", WindowState::Tiled),
        (3, "2", WindowState::Minimized),
        (4, "3", WindowState::Tiled),
    ];
    let records = [
        ("fresh", "", [1, 11, 21]),
        // A screen that is not there has the first ten.
        ("gone", "0\t\tTXD HDMI\n", [11, 21, 31]),
        // Every number GlazeWM starts with belongs to another monitor here.
        (
            "turned",
            "0\t\tGSM Panel 03\n1\t\tDEL Panel 0001\n2\t\tGSM Panel 00002+\n",
            [11, 21, 1],
        ),
    ];
    for (name, blocks, [left, middle, right]) in records {
        let mut desktop = Desktop::among(name, "", blocks, &open);
        let monitors = ["Panel 0001", "Panel 00002+", "Panel 03"].map(str::to_owned);
        let shown: Vec<_> = monitors.into_iter().zip([left, middle, right]).collect();
        let place = |at: usize| (shown[at].1.to_string(), shown[at].0.clone());
        let home = [place(0), place(1), place(2)];
        for time in ["at the start", "after the KVM"] {
            assert_eq!(desktop.monitors(), shown, "{name}, {time}");
            let mut windows = desktop.windows();
            let minimized = windows.remove(2);
            assert_eq!(windows, home, "{name}, {time}");
            assert_eq!(minimized.0, "special:minimized");
            desktop.show(&stand_in());
            desktop.show(&desk());
        }
        // Where the dock brings it back to.
        let tags = desktop.ask("j/clients")[2]["tags"].clone();
        let from = format!("omarchy-minimized-from-{middle}");
        assert!(tags.as_array().unwrap().contains(&from.into()), "{tags}");
    }
}

#[test]
fn a_monitor_that_goes_leaves_its_workspaces_as_guests_until_it_is_back() {
    let mut desktop = Desktop::new("unplugged", "");
    desktop.show(&desk()[..2]);
    let away = desktop.windows();
    assert_eq!(away[..3], at_home()[..3]);
    assert_eq!(away[3], ("2".to_owned(), "Panel 0001".to_owned()));

    desktop.show(&desk());
    assert_eq!(desktop.windows(), at_home());
}

/// The number it had is the first free one, so any monitor left empty on the way would
/// be given it.
#[test]
fn a_lone_window_on_the_far_monitor_gets_its_number_back() {
    let blocks = "0\t\tGSM Panel 03\n1\t\tGSM Panel 00002+\n2\t\tDEL Panel 0001\n";
    let mut desktop = Desktop::start("far", "", blocks);
    desktop.open(1, "1", 2);
    let answer = desktop
        .server
        .answer("dispatch hl.dsp.focus({ workspace = 1 })");
    assert_eq!(answer, "ok");
    desktop.settle();
    let home = owned(&[("1", "Panel 03")]);
    assert_eq!(desktop.windows(), home);
    desktop.show(&stand_in());
    desktop.show(&desk());
    assert_eq!(desktop.windows(), home);
    let shown = desktop.monitors();
    let shown = shown.iter().map(|(_, id)| *id);
    assert_eq!(shown.collect::<Vec<_>>(), [21, 11, 1]);
}

#[test]
fn nothing_moves_for_a_screen_the_config_switches_off() {
    let off = r#"hl.monitor({ output = "desc:TXD", disabled = true })"#;
    let mut desktop = Desktop::new("off", off);
    let trace = desktop.glaze.borrow().mock.trace.clone();
    trace.borrow_mut().clear();
    desktop.show(&stand_in());
    desktop.name_screens();
    assert!(desktop.monitors().is_empty());
    assert_eq!(desktop.ask("j/clients").len(), 4);
    assert_eq!(*trace.borrow(), []);

    desktop.show(&desk());
    assert_eq!(desktop.windows(), at_home());
    assert_eq!(desktop.monitors(), shown_at_home());
}

/// Super+Shift+Ctrl, Super+Shift+Alt and Ctrl+Alt+Tab, as Omarchy binds them.
#[test]
fn windows_and_workspaces_go_to_the_monitor_beside_them() {
    let mut desktop = Desktop::new("beside", "");
    let mut press = |what: &str| {
        let answer = desktop.server.answer(&format!("dispatch {what}"));
        assert_eq!(answer, "ok", "{what}");
        desktop.settle();
        let monitors = desktop.ask("j/monitors");
        let focused = monitors.iter().find(|m| m["focused"] == true).unwrap();
        let focused = focused["name"].as_str().unwrap().to_owned();
        (focused, desktop.windows(), desktop.monitors())
    };
    let next = r#"hl.dsp.focus({ monitor = "+1" })"#;
    let focused = [next, next, next].map(|key| press(key).0);
    assert_eq!(focused, ["Panel 00002+", "Panel 03", "Panel 0001"]);

    let (focused, windows, _) = press(r#"o.workspaces.move_window_to_monitor("r")"#);
    assert_eq!(focused, "Panel 00002+");
    assert_eq!(windows[0], ("11".to_owned(), "Panel 00002+".to_owned()));

    // It joins that monitor's own, where 1 is taken, and what is left behind shows again.
    let (focused, windows, shown) = press(r#"o.workspaces.move_to_monitor("r")"#);
    assert_eq!(focused, "Panel 03");
    let there = ("22".to_owned(), "Panel 03".to_owned());
    assert_eq!(windows[..2], [there.clone(), there]);
    assert_eq!(windows[2], ("12".to_owned(), "Panel 00002+".to_owned()));
    assert_eq!(
        shown[1..],
        [("Panel 00002+".to_owned(), 12), ("Panel 03".to_owned(), 22)]
    );
}

/// The screen a KVM fills in with, from being noticed to being switched off.
#[test]
fn yes_puts_one_line_into_your_own_config() {
    let place = std::env::temp_dir().join(format!("winmakase-monitors-{}-yes", std::process::id()));
    std::fs::create_dir_all(&place).unwrap();
    let own = place.join("monitors.lua");
    let before = "-- Mine.\r\nhl.monitor({ output = \"\", scale = 1 })";
    std::fs::write(&own, before).unwrap();
    let load = format!("dofile([[{}]])", own.display());
    let mut desktop = Desktop::start("yes", &load, "");
    let time = Rc::new(Cell::new(0));
    let clock = time.clone();
    desktop.server.core.borrow_mut().met.asks = true;
    desktop.server.core.borrow_mut().clock = Box::new(move || Moment {
        at: Duration::from_secs(clock.get()),
        date: 1_800_000_000 + clock.get(),
        ..Moment::default()
    });
    let yes = "winmakase/placeholder ignore TXD HDMI";

    time.set(600);
    desktop.show(&stand_in());
    time.set(611);
    desktop.show(&desk());
    assert_ne!(desktop.server.answer(yes), "ok");
    time.set(630);
    desktop.show(&desk());
    assert_eq!(
        desktop.server.answer("winmakase/placeholder keep TXD HDMI"),
        "ok"
    );
    assert_eq!(std::fs::read_to_string(&own).unwrap(), before);
    for _ in 0..2 {
        assert_eq!(desktop.server.answer(yes), "ok");
        assert_eq!(desktop.server.answer(yes), "ok");
        desktop.server.load();
        desktop.settle();
    }
    let after = std::fs::read_to_string(&own).unwrap();
    assert!(after.starts_with(before));
    let line = r#"hl.monitor({ output = "desc:TXD HDMI", disabled = true })"#;
    let lines: Vec<&str> = after.split("\r\n").collect();
    assert_eq!(lines.iter().filter(|other| **other == line).count(), 1);

    let all = desktop.server.answer("monitors all");
    let gone = all.split("TXD HDMI:\n").nth(1).unwrap();
    assert!(gone.contains("lastSeen: just now") && gone.contains("disabled: true"));
    assert_eq!(desktop.ask("j/monitors all").len(), 3);
    desktop.show(&stand_in());
    assert_eq!(desktop.monitors(), []);
    assert_eq!(desktop.ask("j/monitors all")[0]["disabled"], true);
}
