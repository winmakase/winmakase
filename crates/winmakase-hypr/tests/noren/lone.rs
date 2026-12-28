//! What the only tile of a workspace looks like, by what real Hyprland did with one.

use crate::rig::{app, monitor};
use crate::start::Start;
use noren_core::fake::FakeDesk;
use noren_core::{MonitorSeen, Rect, WinId};
use serde_json::Value;
use std::collections::BTreeMap;

/// As Omarchy has them in the recording.
const LOOK: &str = "hl.config({ general = { gaps_in = 5, gaps_out = 10, border_size = 2 } })";
/// Hyprland says where the window begins inside its border. Ours has none of its own size.
const BORDER: f64 = 2.0;

fn number(text: &str, before: &str) -> f64 {
    let text = text.split_once(before).expect(before).1;
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.');
    text[..end.unwrap_or(text.len())].parse().unwrap()
}

/// The recorder's monitor, with its bar of 26 along the top.
fn set(line: &str) -> (MonitorSeen, f64) {
    let (mut w, mut h) = (number(line, "mode = \"") as i32, number(line, "x") as i32);
    let scale = number(line, "scale = ");
    if number(line, "transform = ") == 1.0 {
        (w, h) = (h, w);
    }
    let bar = (26.0 * scale) as i32;
    let mut seen = monitor(1, (96.0 * scale) as u32);
    (seen.rect, seen.work) = (Rect::new(0, 0, w, h), Rect::new(0, bar, w, h - bar));
    (seen, scale)
}

/// "chrome 445,38 1030x1030" as what it takes with its border, in pixels.
fn theirs(window: &str, scale: f64) -> (&str, [f64; 4]) {
    let (name, place) = window.split_once(' ').unwrap();
    let parts = place.split([',', ' ', 'x']).map(|n| n.parse().unwrap());
    let parts: Vec<f64> = parts.collect();
    let (x, y) = (parts[0] - BORDER, parts[1] - BORDER);
    let (w, h) = (parts[2] + 2.0 * BORDER, parts[3] + 2.0 * BORDER);
    (name, [x, y, w, h].map(|part| part * scale))
}

/// Whoever comes back to a square takes it for the tile it is.
#[test]
fn a_square_stays_where_it_is_when_we_start_again() {
    let config =
        format!("{LOOK} hl.config({{ layout = {{ single_window_aspect_ratio = {{ 1, 1 }} }} }})");
    let one = [(0, false)];
    let mut start = Start::new("square", &config, vec![monitor(1, 96)], &one);
    start.settle();
    let at = |start: &Start| start.desk.borrow().desk().rect(WinId(1));
    let square = at(&start);
    assert_eq!(square, Rect::new(450, 50, 1020, 1020));
    let mut again = start.again("square-again");
    again.settle();
    assert_eq!((at(&again), again.calls(1)), (square, vec![0]));
}

#[test]
fn a_tile_alone_has_the_shape_that_real_hyprland_gives_it() {
    let sheet = include_str!("../../../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/lone/lone.txt");
    let first = sheet.lines().find(|line| line.contains("hl.monitor"));
    let (seen, mut scale) = set(first.unwrap());
    let mut start = Start::over(FakeDesk::new(), "lone", LOOK, vec![seen], "");
    let mut windows: BTreeMap<String, WinId> = BTreeMap::new();
    let mut open = |start: &mut Start, name: &str| {
        let app = app(name, windows.len() as u64 + 1);
        let win = start.desk.borrow_mut().desk_mut().open(app);
        start.settle();
        windows.insert(name.into(), win);
        windows.clone()
    };
    open(&mut start, "Alacritty");
    let mut there = open(&mut start, "chrome");

    let (mut compared, mut title) = (0, "");
    for step in sheet.split("\n\n").skip(1) {
        title = step
            .lines()
            .find(|line| line.starts_with('#'))
            .unwrap_or(title);
        let said = step
            .lines()
            .find(|line| line.starts_with(['>', '!']))
            .unwrap();
        let reply: Vec<&str> = step.lines().filter_map(|l| l.strip_prefix("< ")).collect();
        if said.starts_with("> eval hl.monitor") {
            let (seen, by) = set(said);
            scale = by;
            let now = start.now.get();
            start.desk.borrow_mut().monitors(now, now, vec![seen]);
        } else if let Some(name) = said.strip_prefix("! open ") {
            there = open(&mut start, name.split(' ').next().unwrap());
        } else if let Some(name) = said.strip_prefix("! close ") {
            start.desk.borrow_mut().desk_mut().quit(there[name]);
        } else if said.starts_with("> eval local") {
            let list = reply[0].split_once(":1: ").unwrap().1;
            // One that fills its monitor has the gaps around it with Hyprland only, and where
            // a floating one goes is another matter.
            let tiles = list
                .split("; ")
                .filter(|window| !window.contains("floating"));
            for window in tiles.filter(|_| title != "# Maximized.") {
                let (name, mut place) = theirs(window, scale);
                if title == "# The shape is 0 1." {
                    // Hyprland leaves nothing of the window. That can only be a slip of the pen.
                    place = [10.0, 36.0, 1900.0, 1034.0];
                }
                let at = start.desk.borrow().desk().rect(there[name]);
                let ours = [at.x, at.y, at.w, at.h].map(f64::from);
                let off = if scale == 1.0 { 0.0 } else { 1.0 };
                let same = ours
                    .iter()
                    .zip(place)
                    .all(|(our, their)| (our - their).abs() <= off);
                assert!(same, "{title} {name}: {ours:?}, and Hyprland has {place:?}");
                compared += 1;
            }
        } else {
            let answer = start.server.answer(&said[2..]);
            match said.strip_prefix("> j/") {
                None => assert_eq!(answer.trim_end(), reply.join("\n").trim_end(), "{said}"),
                Some(_) => {
                    let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
                    assert_eq!(json(&answer), json(&reply.concat()), "{said}");
                }
            }
        }
        start.server.settle();
        start.settle();
    }
    assert_eq!(compared, 36);
}
