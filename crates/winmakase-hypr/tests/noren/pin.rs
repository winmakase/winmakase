//! Where a pinned window goes and who has the keyboard then, by what real Hyprland did.

use crate::rig::{app, handle, monitor};
use crate::start::{Start, in_front};
use noren_core::fake::FakeDesk;
use noren_core::{Rect, WinId, WindowState};
use serde_json::Value;
use std::collections::BTreeMap;

const CONFIG: &str = r#"
hl.config({ cursor = { no_warps = false, warp_on_change_workspace = 1 } })
hl.workspace_rule({ workspace = "1", monitor = "KEY-1", default = true })
hl.workspace_rule({ workspace = "11", monitor = "KEY-2", default = true })
"#;

fn json(start: &mut Start, request: &str) -> Vec<Value> {
    serde_json::from_str(&start.server.answer(request)).unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

/// What the recorder has as one line: the monitors and the windows, by their names.
fn there(start: &mut Start) -> String {
    let mut said = Vec::new();
    for monitor in json(start, "j/monitors") {
        let special = text(&monitor["specialWorkspace"]["name"]);
        let and = if special.is_empty() { "" } else { " and " };
        let shown = text(&monitor["activeWorkspace"]["name"]);
        said.push(format!(
            "{} shows {shown}{and}{special}",
            text(&monitor["name"])
        ));
    }
    for window in json(start, "j/clients") {
        let mut line = format!(
            "{} on {}",
            text(&window["class"]),
            text(&window["workspace"]["name"])
        );
        for (name, off) in [("floating", false), ("pinned", false)] {
            if window[name] != off {
                line += &format!(" {name}");
            }
        }
        if window["fullscreen"] != 0 {
            line += &format!(" fullscreen {}", window["fullscreen"]);
        }
        said.push(line);
    }
    said.sort();
    said.join("; ")
}

#[test]
fn a_pinned_window_is_where_real_hyprland_has_it_and_so_is_the_keyboard() {
    let sheet = include_str!("../../../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/pin/pin.txt");
    let mut desk = FakeDesk::new();
    let mut windows: BTreeMap<&str, WinId> = BTreeMap::new();
    for (name, number) in [("Alacritty", 1), ("chrome", 2)] {
        windows.insert(name, desk.open(app(name, number)));
    }
    let monitors = [1, 2].map(|number| {
        let mut seen = monitor(number, 96);
        seen.device = format!("KEY-{number}");
        seen.rect = Rect::new((number - 1) * 960, 0, 960, 540);
        seen.work = seen.rect;
        seen
    });
    let mut start = Start::over(desk, "pin", CONFIG, monitors.into(), "");
    start.settle();

    let (mut compared, mut title, mut wrong) = (0, "", Vec::new());
    for line in sheet.lines().skip(2) {
        let rest = line.get(2..).unwrap_or_default();
        match line.chars().next() {
            Some('#') => title = rest,
            Some('>') if rest.starts_with("eval") => {}
            Some('>') => {
                let mut request = rest.to_owned();
                for (its, name) in [("a1", "Alacritty"), ("b1", "chrome")] {
                    let ours = format!("0x{:x}", handle(windows[name].0.into()));
                    request = request.replace(&format!("0x5e00000000{its}"), &ours);
                }
                start.server.answer(&request);
            }
            Some('!') => {
                let name = rest.split(' ').nth(1).unwrap();
                let number = windows.len() as u64 + 1;
                let window = start.desk.borrow_mut().desk_mut().open(app(name, number));
                windows.insert(name, window);
            }
            Some('<') if rest.starts_with("error") => {
                let theirs = rest.split_once(":1: ").unwrap().1;
                // Hyprland opens the scratchpad that a pinned window is put on, with nothing on
                // it, as it leaves the window where it is. Here it stays shut.
                let theirs = theirs.replace("13 and special:scratchpad", "13");
                let ours = there(&mut start);
                if ours != theirs {
                    wrong.push(format!("{title}\n  Hyprland: {theirs}\n  here:     {ours}"));
                }
                compared += 1;
            }
            Some('?') => {
                let front = in_front(&start.desk.borrow());
                let name = |win| windows.iter().find(|(_, other)| **other == win).unwrap().0;
                let letter = front.map_or("nobody", |win| name(win));
                if !rest.starts_with(&format!("letter: {letter} |")) {
                    wrong.push(format!("{title}\n  Hyprland: {rest}\n  here:     {letter}"));
                }
                compared += 1;
            }
            _ => {}
        }
        start.server.settle();
        start.settle();
    }
    assert!(
        wrong.is_empty(),
        "{} of {compared}\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert_eq!(compared, 72);
}

/// As Omarchy has it for a browser's picture in a picture.
#[test]
fn a_rule_pins_a_window_as_it_opens() {
    let rule = r#"hl.window_rule({ match = { class = "pip" }, float = true, pin = true })"#;
    let mut start = Start::over(FakeDesk::new(), "pip", rule, vec![monitor(1, 96)], "");
    start.settle();
    let open = |start: &mut Start, name, number| {
        let window = start.desk.borrow_mut().desk_mut().open(app(name, number));
        start.settle();
        window
    };
    open(&mut start, "chrome", 1);
    let pip = open(&mut start, "pip", 2);
    for workspace in ["2", "1", "3"] {
        let request = format!(r#"dispatch hl.dsp.focus({{ workspace = "{workspace}" }})"#);
        assert_eq!(start.server.answer(&request), "ok");
        start.settle();
        assert!(start.desk.borrow().desk().on_screen(pip), "{workspace}");
        let ours = there(&mut start);
        assert!(
            ours.ends_with(&format!("pip on {workspace} floating pinned")),
            "{ours}"
        );
    }
}

/// The window that says that it is connecting can be sized and belongs to no other, so nothing
/// about it tells that it is no tile. On a real desk it became one, and took half of the screen.
#[test]
fn our_own_rules_have_viscosity_and_the_calculator_float() {
    let ours = include_str!("../../../winmakase-hypr-core/src/windows.lua");
    let mut start = Start::over(FakeDesk::new(), "vpn", ours, vec![monitor(1, 96)], "");
    start.settle();
    for (name, number) in [("chrome", 1), ("Viscosity", 2)] {
        start.desk.borrow_mut().desk_mut().open(app(name, number));
        start.settle();
    }
    let view = start.desk.borrow().view();
    let is = view.windows.iter().map(|w| (w.state, w.rect));
    let tile = Rect::new(20, 60, 1880, 1000);
    // The monitor is 1920 by 1080, with a bar of 40 at the top.
    let middle = Rect::new(560, 260, 800, 600);
    let both = [(WindowState::Tiled, tile), (WindowState::Floating, middle)];
    assert_eq!(is.collect::<Vec<_>>(), both);

    // The name it goes by is the app's own, and not that of the program that draws its frame.
    let calculator = app("Microsoft.WindowsCalculator", 3);
    start.desk.borrow_mut().desk_mut().open(calculator);
    start.settle();
    let view = start.desk.borrow().view();
    assert_eq!(view.windows[2].state, WindowState::Floating);
}
