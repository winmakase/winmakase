//! Where each window is and who has the keyboard while monitors are away and after, by what real
//! Hyprland did with Omarchy's own code for them, which runs here as well.

use crate::rig::{app, handle, monitor};
use crate::start::{Start, in_front};
use noren_core::fake::FakeDesk;
use noren_core::{MonitorSeen, WinId};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write;

const CONFIG: &str = r#"dofile(omarchy .. "/bindings/tiling.lua")"#;

/// What the sheet calls each window, and the number it has in there.
const NAMES: [(&str, &str); 5] = [
    ("a1", "Alacritty"),
    ("b1", "chrome"),
    ("c1", "new"),
    ("d1", "other"),
    ("e1", "late"),
];

/// The answers that are not Hyprland's because we chose so, by their numbers.
///
/// First the way home. With Hyprland the workspace goes back to its monitor alone, and whatever the
/// other monitor shows then has the keyboard. Here the window has it that had it all along.
///
/// Then the time with no monitor. Hyprland makes one up, where Omarchy's code numbers all
/// workspaces anew and shows another one with each monitor that is back. Windows has nowhere to
/// show anything, so nothing is asked and nothing moves until there is a monitor.
const CHOSEN: [&[usize]; 2] = [
    &[9, 12, 29, 32, 69, 72, 93, 96],
    &[
        57, 59, 60, 63, 64, 65, 67, 68, 73, 75, 77, 79, 80, 81, 83, 84,
    ],
];

/// The one that the sheet calls KEY-1, 2 or 3. It is as large there, at a scale of 2.
fn key(number: i32) -> MonitorSeen {
    let mut seen = monitor(number, 192);
    seen.device = format!("KEY-{number}");
    let bar = if number == 1 { 52 } else { 0 };
    seen.work = seen.rect;
    (seen.work.y, seen.work.h) = (bar, seen.rect.h - bar);
    seen
}

struct Play {
    start: Start,
    windows: BTreeMap<String, WinId>,
    there: Vec<i32>,
}

impl Play {
    fn new() -> Self {
        let mut desk = FakeDesk::new();
        let mut windows = BTreeMap::new();
        for (name, number) in [("Alacritty", 1), ("chrome", 2)] {
            windows.insert(name.to_owned(), desk.open(app(name, number)));
        }
        let mut start = Start::over(desk, "homes", CONFIG, vec![key(1), key(2)], "");
        start.settle();
        let there = vec![1, 2];
        Self {
            start,
            windows,
            there,
        }
    }

    fn happens(&mut self, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [">", "output", does, .., name] => {
                let number: i32 = name["KEY-".len()..].parse().unwrap();
                self.there.retain(|there| *there != number);
                if does == "create" {
                    self.there.push(number);
                }
                let before = self.letter();
                self.start
                    .monitors(self.there.iter().map(|n| key(*n)).collect());
                assert_eq!(self.letter(), before, "{line}");
            }
            [">", "dispatch", ..] => {
                let mut request = line[2..].to_owned();
                for (its, name) in NAMES {
                    if let Some(win) = self.windows.get(name) {
                        let ours = format!("0x{:x}", handle(win.0.into()));
                        request = request.replace(&format!("0x5e00000000{its}"), &ours);
                    }
                }
                assert_eq!(self.start.server.answer(&request), "ok", "{line}");
            }
            ["!", "key", ..] => {
                let chord = winmakase_hypr::keys::parse(line["! key ".len()..].trim());
                let bind = {
                    let core = self.start.server.core.borrow();
                    let mut binds = core.binds.iter();
                    binds.find(|bind| bind.chord.same(&chord)).unwrap().id
                };
                let front = self.start.pressed();
                self.start.server.key(bind, true, Some(front));
            }
            ["!", "mouse", how, by] => {
                let (x, y) = by.split_once(',').unwrap();
                let (x, y): (i32, i32) = (x.parse().unwrap(), y.parse().unwrap());
                let mut desk = self.start.desk.borrow_mut();
                let from = if how == "by" {
                    desk.desk().pointer
                } else {
                    (0, 0)
                };
                if desk.desk_mut().moves_mouse(from.0 + 2 * x, from.1 + 2 * y) {
                    desk.pointer(self.start.now.get());
                }
            }
            // The bar.
            ["!", "open", "--layer", ..] | ["!", "close", "omarchy-bar"] => {}
            ["!", "open", name, _] => {
                let number = self.windows.values().map(|win| win.0).max().unwrap() + 1;
                let mut desk = self.start.desk.borrow_mut();
                let win = desk.desk_mut().open(app(name, number.into()));
                self.windows.insert(name.into(), win);
            }
            ["!", "close", name] => {
                let win = self.windows.remove(name).unwrap();
                self.start.desk.borrow_mut().desk_mut().quit(win);
            }
            _ => panic!("nobody knows what this is: {line}"),
        }
        self.start.settle();
    }

    fn letter(&self) -> String {
        let front = in_front(&self.start.desk.borrow());
        let named = self.windows.iter().find(|(_, win)| Some(**win) == front);
        named.map_or("nobody".into(), |(name, _)| name.clone())
    }
}

/// What matters of an answer in JSON: what each monitor shows and which has the focus, or where
/// each window is.
fn gist(request: &str, answer: &str) -> String {
    let all: Vec<Value> = serde_json::from_str(answer).expect(answer);
    let of = |one: &Value| match request {
        "j/monitors" => {
            let focused = if one["focused"] == true {
                " with the focus"
            } else {
                ""
            };
            let (name, shows) = (&one["name"], &one["activeWorkspace"]["name"]);
            format!("{name} shows {shows}{focused}")
        }
        "j/clients" => format!("{} on {}", one["class"], one["workspace"]["name"]),
        // Those that nobody sees and that are empty are only listed here.
        "j/workspaces" => String::new(),
        _ => panic!("nobody knows what this is: {request}"),
    };
    let mut parts: Vec<String> = all.iter().map(of).collect();
    parts.sort();
    parts.join(", ").replace('"', "")
}

#[test]
fn with_monitors_away_all_is_where_real_hyprland_has_it() {
    let sheet =
        include_str!("../../../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/hotplug/homes.txt");
    let mut play = Play::new();
    let (mut number, mut wrong) = (0, Vec::new());
    let (mut title, mut since) = ("", String::new());
    for step in sheet.split("\n\n").skip(1) {
        let mut lines = step.lines();
        let mut said = lines.next().unwrap();
        if said.starts_with('#') {
            title = said;
            said = lines.next().unwrap();
        }
        let (theirs, ours) = if let Some(request) = said.strip_prefix("> j/") {
            let request = format!("j/{request}");
            let reply: Vec<&str> = lines.filter_map(|line| line.strip_prefix("< ")).collect();
            let answer = play.start.server.answer(&request);
            (gist(&request, &reply.concat()), gist(&request, &answer))
        } else if let Some(letter) = said.strip_prefix("? letter: ") {
            (letter.split(' ').next().unwrap().to_owned(), play.letter())
        } else {
            write!(since, "\n    {said}").unwrap();
            if !said.starts_with("> eval") {
                play.happens(said);
            }
            continue;
        };
        number += 1;
        if (theirs != ours) != CHOSEN.concat().contains(&number) {
            wrong.push(format!(
                "#{number} {title}{since}\n  Hyprland: {theirs}\n  here:     {ours}"
            ));
        }
        since.clear();
    }
    let of = wrong.len();
    assert!(wrong.is_empty(), "{of} of {number}\n{}", wrong.join("\n"));
}
