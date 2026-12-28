//! Who has the keyboard, by what real Hyprland did with Omarchy's config. tests/hyprkey has
//! recorded it, and here each of its sheets is played: what happened there happens here, through
//! the stand-in, Omarchy's own binds and Noren, and each answer has to be Hyprland's. No
//! expected value in here is ours. Those that differ are on a list, each with its reason.
//!
//! What this says is where the keyboard and the mouse end up: who is in front of a pretend desktop when all has
//! settled. The recorder types a letter and hears who got it. Here none is typed, so nothing is
//! said of a letter on the way. The sheet with the clicks is not played.
//!
//! The sheets with the full screens ask for the windows as well: on which workspace each is, and
//! whether it is full and as big as the monitor. The one with the mouse's buttons and its wheel asks
//! for their places and sizes too.

use crate::rig::{app, handle};
use crate::start::{Start, in_front};
use noren_core::fake::FakeDesk;
use noren_core::{MonitorSeen, Rect, WinId, Wish};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;
use winmakase_hypr::core::Front;

/// The monitor the recorder has, with Omarchy's bar on it.
const SCREEN: Rect = Rect::new(0, 0, 960, 540);
/// The one to its right in "beside", which has no bar.
const RIGHT: Rect = Rect::new(960, 0, 960, 540);
const BAR: i32 = 26;
/// Where a surface lies that does not cover the monitor.
const CORNER: Rect = Rect::new(760, 440, 200, 100);

/// Omarchy's own, as they are.
const CONFIG: &str = r#"
dofile(omarchy .. "/looknfeel.lua")
dofile(omarchy .. "/input.lua")
dofile(omarchy .. "/bindings/tiling.lua")
"#;
/// And in "still", as the recorder has it there: the mouse stays where it is.
const STILL: &str = "hl.config({ cursor = { no_warps = true } })";

/// What Windows does with a new window, which it decides by things that are not in the sheet.
#[derive(Clone, Copy, Debug)]
enum Newcomer {
    InFront,
    Behind,
}

struct Play {
    start: Start,
    newcomer: Newcomer,
    /// The windows by the names the sheet has for them, which are their classes.
    windows: BTreeMap<String, WinId>,
    /// Where one was before it asked to be full.
    small: Rect,
    /// Super is down.
    held: bool,
    /// The binds that want to hear that the button comes up. None when the press was not for us.
    button: Option<Vec<i64>>,
}

impl Play {
    fn new(sheet: &str, newcomer: Newcomer) -> Self {
        let mut desk = FakeDesk::new();
        let two = ["Alacritty", "chrome"].map(|name| {
            let number = if name == "chrome" { 2 } else { 1 };
            (name.to_owned(), desk.open(app(name, number)))
        });
        let monitor = |number: u32, rect, work| MonitorSeen {
            make: "Headless".into(),
            path: format!("port {number}"),
            device: format!(r"\\.\DISPLAY{number}"),
            rect,
            work,
            dpi: 96,
            ..MonitorSeen::default()
        };
        let under_the_bar = Rect::new(0, BAR, SCREEN.w, SCREEN.h - BAR);
        let mut monitors = vec![monitor(1, SCREEN, under_the_bar)];
        if ["beside", "drag"].contains(&sheet) {
            monitors.push(monitor(2, RIGHT, RIGHT));
        }
        let still = if sheet == "still" { STILL } else { "" };
        let name = format!("keyboard-{sheet}-{newcomer:?}");
        let mut start = Start::over(desk, &name, &format!("{CONFIG}{still}"), monitors, "");
        start.settle();
        let mut play = Self {
            start,
            newcomer,
            windows: two.into(),
            small: SCREEN,
            held: false,
            button: None,
        };
        play.moves((480, 270));
        play
    }

    fn desk<T>(&mut self, does: impl FnOnce(&mut FakeDesk) -> T) -> T {
        does(self.start.desk.borrow_mut().desk_mut())
    }

    fn window(&self, name: &str) -> WinId {
        self.windows[name]
    }

    fn moves(&mut self, (x, y): (i32, i32)) {
        if !self.desk(|desk| desk.moves_mouse(x, y)) {
            return;
        }
        let now = self.start.now.get();
        self.start.desk.borrow_mut().pointer(now);
    }

    fn mouse(&mut self) -> (i32, i32) {
        self.desk(|desk| desk.pointer)
    }

    fn binds(&self, keys: &str) -> Vec<i64> {
        let chord = winmakase_hypr::keys::parse(keys);
        let core = self.start.server.core.borrow();
        let on_it = core.binds.iter().filter(|bind| bind.chord.same(&chord));
        let ids: Vec<i64> = on_it.map(|bind| bind.id).collect();
        assert!(!ids.is_empty(), "{keys} is on nothing");
        ids
    }

    /// It has come up, or Super has, which is the end of it as well.
    fn button_ends(&mut self, at: Option<(i32, i32)>) {
        for id in self.button.iter_mut().flat_map(std::mem::take) {
            let front = self.start.pressed();
            let front = Front { at, ..front };
            self.start.server.key(id, false, Some(front));
        }
    }

    fn press(&mut self, keys: &str) {
        self.desk(|desk| desk.anyone_may = false);
        let ids = self.binds(keys);
        // One after the other, as the hook has the second wait for what the first does.
        for id in ids {
            let front = self.start.pressed();
            self.start.server.key(id, true, Some(front));
            self.start.settle();
        }
    }

    /// One line of the sheet that is something that happens.
    fn happens(&mut self, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [">", "dispatch", ..] | [">", "eval", ..] => {
                let mut request = line[2..].to_owned();
                let names = [
                    ("a1", "Alacritty"),
                    ("b1", "chrome"),
                    ("c1", "new"),
                    ("d1", "Second"),
                ];
                for (its, name) in names {
                    let its = format!("0x5e00000000{its}");
                    if request.contains(&its) {
                        let ours = format!("0x{:x}", handle(self.window(name).0.into()));
                        request = request.replace(&its, &ours);
                    }
                }
                assert_eq!(self.start.server.answer(&request), "ok", "{line}");
            }
            [">", "getoption", ..] => {}
            ["!", "key", ..] => self.press(line["! key ".len()..].trim()),
            ["!", "held:", what] => {
                self.held = what == "SUPER";
                if !self.held {
                    self.button_ends(None);
                }
            }
            ["!", "button", "down", number] => {
                let desk = self.start.desk.borrow();
                let ours = self.held && desk.mind().board().is_on_window();
                drop(desk);
                self.button = ours.then(|| self.binds(&format!("SUPER + mouse:{number}")));
                let at = Some(self.mouse());
                for id in self.button.clone().into_iter().flatten() {
                    let front = self.start.pressed();
                    self.start.server.key(id, true, Some(Front { at, ..front }));
                }
            }
            ["!", "button", "up", _] => {
                let at = self.mouse();
                self.button_ends(Some(at));
                self.button = None;
            }
            // The hook hears it only then, and takes any number of notches at once for one turn.
            ["!", "wheel", _] if !self.held => {}
            ["!", "wheel", by] => match by.starts_with('-') {
                true => self.press("SUPER + mouse_up"),
                false => self.press("SUPER + mouse_down"),
            },
            ["!", "mouse", how, by] => {
                let (x, y) = by.split_once(',').expect(line);
                let (x, y) = (x.parse::<i32>().unwrap(), y.parse::<i32>().unwrap());
                let from = if how == "by" { self.mouse() } else { (0, 0) };
                self.moves((from.0 + x, from.1 + y));
            }
            ["!", "open", "--surface", name, wish, place] => {
                let rect = if place == "whole" { SCREEN } else { CORNER };
                self.desk(|desk| desk.panel_opens(name, wished(wish), rect));
            }
            ["!", "open", "--full", name, _title] => {
                let number = self.windows.values().map(|w| w.0).max().unwrap() as u64 + 1;
                let mut full = app(name, number);
                (full.seen.rect, full.seen.framed, full.seen.process) = (SCREEN, false, 7);
                let win = self.desk(|desk| desk.open(full));
                self.windows.insert(name.into(), win);
            }
            ["!", name, "asks", "to", "be", size] => {
                let (win, full) = (self.window(name), size == "full");
                if full {
                    self.small = self.desk(|desk| desk.rect(win));
                }
                let rect = if full { SCREEN } else { self.small };
                self.desk(|desk| {
                    desk.app(win).seen.framed = !full;
                    desk.moves(win, rect);
                });
            }
            ["!", "open", name, _title] => {
                let new = app(
                    name,
                    self.windows.values().map(|w| w.0).max().unwrap() as u64 + 1,
                );
                let newcomer = self.newcomer;
                let win = self.desk(|desk| match newcomer {
                    Newcomer::InFront => desk.open(new),
                    Newcomer::Behind => desk.open_behind(new),
                });
                self.windows.insert(name.into(), win);
            }
            ["!", "close", name] => match self.windows.remove(name) {
                Some(win) => self.desk(|desk| desk.quit(win)),
                None => self.desk(|desk| desk.panel_closes(name)),
            },
            ["!", name, "wants", "the", "keyboard:", wish] => {
                self.desk(|desk| desk.panel_wants(name, wished(wish)));
            }
            // The word that Hyprland gives a program is Windows' right to come to the front.
            ["!", name, "asks", "to", "come", "to", "the", "front,", ..] => {
                let win = self.window(name);
                let has_a_word = !line.ends_with("with nothing to show for it");
                self.desk(|desk| match has_a_word {
                    true => desk.activate(win),
                    false => desk.asks(win),
                });
            }
            ["!", name, "is", "to", hold, "the", "mouse"] => {
                let keeps = (hold == "hold").then(|| self.window(name));
                self.desk(|desk| desk.keeps_mouse = keeps);
            }
            _ => panic!("nobody knows what this is: {line}"),
        }
        self.start.settle();
    }

    /// The same in few words of what Hyprland said here and what we say.
    fn compared(&mut self, request: &str, theirs: &str) -> Option<[String; 2]> {
        let say = match request {
            "j/clients" => windows,
            "j/workspaces" => workspaces,
            _ if request.starts_with("eval local said") => {
                let (_, theirs) = theirs.split_once("]:1: ")?;
                let ours = self.said();
                let ours = if is_like(theirs, &ours) {
                    theirs
                } else {
                    &ours
                };
                return Some([theirs, ours].map(str::to_owned));
            }
            _ => return None,
        };
        let ours = self.start.server.answer(request);
        Some([theirs, &*ours].map(|text| {
            let all: Vec<Value> = serde_json::from_str(text).expect(text);
            say(&all)
        }))
    }

    /// Which workspace each monitor shows and where each window is, as the recorder has it say.
    fn said(&mut self) -> String {
        let ask = |what: &str| -> Vec<Value> {
            let text = self.start.server.answer(what);
            serde_json::from_str(&text).expect(&text)
        };
        let monitor = |its: &Value| {
            let name = if its["x"] == 0 { "KEY-1" } else { "KEY-2" };
            format!("{name} shows {}", its["activeWorkspace"]["name"]).replace('"', "")
        };
        let window = |its: &Value| {
            let full = match its["fullscreen"].as_i64() {
                Some(0) => String::new(),
                level => format!(" fullscreen {}", level.unwrap()),
            };
            let what = |name: &str| match its[name] == true {
                true => format!(" {name}"),
                false => String::new(),
            };
            let [x, y, w, h] =
                [("at", 0), ("at", 1), ("size", 0), ("size", 1)].map(|(what, at)| &its[what][at]);
            let place = format!("{x},{y} {w}x{h}");
            let (class, on) = (&its["class"], &its["workspace"]["name"]);
            let (floating, pinned) = (what("floating"), what("pinned"));
            format!("{class} on {on}{floating}{pinned}{full} {place}").replace('"', "")
        };
        let mut said: Vec<String> = ask("j/monitors").iter().map(monitor).collect();
        said.extend(ask("j/clients").iter().map(window));
        said.sort();
        said.join("; ")
    }

    /// Who hears a letter, which window is the active one, and where the mouse is.
    fn answer(&mut self) -> [String; 3] {
        let front = in_front(&self.start.desk.borrow());
        let letter = match front {
            Some(win) => {
                let by_name = self.windows.iter().find(|(_, other)| **other == win);
                by_name.expect("one of the sheet's").0.clone()
            }
            None => {
                let panel = self.desk(|desk| desk.panel_in_front().map(str::to_owned));
                panel.unwrap_or("nobody".into())
            }
        };
        let active: Value =
            serde_json::from_str(&self.start.server.answer("j/activewindow")).unwrap();
        let active = active["class"].as_str().unwrap_or("none").to_owned();
        let (x, y) = self.mouse();
        [letter, active, format!("{x}, {y}")]
    }
}

/// The same, but for some pixels in a place or a size. A tile that is taken up grows by the gap
/// between two there, which is 9, and here it does not. The border that Hyprland draws counts here.
fn is_like(theirs: &str, ours: &str) -> bool {
    let words = |said: &str| said.replace(';', " ;");
    let (theirs, ours) = (words(theirs), words(ours));
    let pair = |word: &str| -> Option<[i32; 2]> {
        let (one, other) = word.split_once(',').or(word.split_once('x'))?;
        Some([one.parse().ok()?, other.parse().ok()?])
    };
    let near = |one: [i32; 2], other: [i32; 2]| (0..2).all(|at| one[at].abs_diff(other[at]) <= 9);
    let same = |(theirs, ours): (&str, &str)| {
        theirs == ours
            || pair(theirs)
                .zip(pair(ours))
                .is_some_and(|(a, b)| near(a, b))
    };
    let count = |said: &str| said.split(' ').count();
    count(&theirs) == count(&ours) && theirs.split(' ').zip(ours.split(' ')).all(same)
}

/// On which workspace each window is, and whether it is full.
fn windows(all: &[Value]) -> String {
    let mut said: Vec<String> = Vec::new();
    for w in all {
        let (class, workspace) = (&w["class"], &w["workspace"]["name"]);
        let mut line = format!("{class} on {workspace}").replace('"', "");
        for name in ["floating", "pinned"] {
            if w[name] == true {
                write!(line, " {name}").unwrap();
            }
        }
        if w["fullscreen"] != 0 || w["fullscreenClient"] != 0 {
            write!(line, " full {}/{}", w["fullscreen"], w["fullscreenClient"]).unwrap();
        }
        if w["at"] == json!([0, 0]) && w["size"] == json!([SCREEN.w, SCREEN.h]) {
            line += " and as big as the monitor";
        }
        said.push(line);
    }
    said.sort();
    said.join(", ")
}

/// Which workspaces there are, and which of them have a full window.
fn workspaces(all: &[Value]) -> String {
    let say = |ws: &Value| {
        let full = if ws["hasfullscreen"] == true {
            " full"
        } else {
            ""
        };
        format!("{}{full}", ws["name"]).replace('"', "")
    };
    let mut said: Vec<String> = all.iter().map(say).collect();
    said.sort();
    said.join(", ")
}

fn wished(wish: &str) -> Option<Wish> {
    match wish {
        "none" => None,
        "demand" => Some(Wish::OnDemand),
        "exclusive" => Some(Wish::Exclusive),
        _ => panic!("a wish nobody knows: {wish}"),
    }
}

/// Hyprland's answer, in the order of [`Play::answer`].
fn recorded(line: &str) -> [String; 3] {
    let part = |name: &str| {
        let mut parts = line[2..].split(" | ");
        let part = parts.find_map(|part| part.strip_prefix(name));
        part.expect(line).trim().to_owned()
    };
    [part("letter: "), part("active: "), part("mouse: ")]
}

/// Some of the answers in a sheet, by their numbers.
type Numbers = &'static [(&'static str, &'static [usize])];

/// The answers that are not Hyprland's because we chose so. Any other that differs is a fault.
///
/// While a menu is open Hyprland's active window is the one of the workspace that was left, and
/// when the menu goes with the mouse on the bar it shows that workspace again. With us another
/// workspace brings its own window, as a chord to close would else close one that nobody sees.
///
/// In "corner" and "rank" an older surface wants nothing for a while, and then all of the keyboard,
/// with a newer one open that has it. Without a wish it has no mark, and to Noren it is a new one.
///
/// In "covers" a game is born over the monitor. It is its program's: it goes with no workspace,
/// and no other window fills the monitor in its place.
///
/// In "drag" the middle of a tile that is taken up jumps to the mouse. Ours keeps the spot that was
/// clicked there, so while it is in hand it is elsewhere. Where it is put down it is Hyprland's.
const CHOSEN: Numbers = &[
    (
        "away",
        &[
            3, 7, 11, 15, 16, 22, 26, 30, 34, 38, 39, 42, 74, 79, 84, 88, 94,
        ],
    ),
    ("corner", &[112, 113]),
    ("covers", &[134, 144, 146, 147, 152, 155]),
    ("drag", &[18, 19, 24, 25, 27, 28, 33, 34, 36, 37, 39, 40]),
    ("rank", &[4, 5, 7, 34, 37]),
];

/// The same, where only the mouse is somewhere else.
///
/// In "focus" a program comes to the front by itself, and Hyprland takes the mouse to it. It has a
/// word for each such wish. Windows has none, and a click or Windows' own choice looks the same,
/// so the mouse would go from under the hand. In "beside" a workspace goes to the other monitor
/// with the mouse on the bar, and Hyprland leaves it in that monitor's far corner. Here it goes to
/// the window, as from anywhere else.
///
/// In "covers" the mouse never goes to a game by itself.
const CHOSEN_MOUSE: Numbers = &[
    ("focus", &[152, 153, 156, 160, 171]),
    ("beside", &[30]),
    ("covers", &[137, 159]),
];

/// The same, where only a window that Windows opens behind has it otherwise: with a game in front
/// Noren leaves it there.
const CHOSEN_BEHIND: Numbers = &[("covers", &[145])];

/// Those that are to be Hyprland's and are not yet. This list only gets shorter.
///
/// A program that holds the mouse, as a game does, keeps the keyboard when a window or a surface
/// opens: step 2, commit 6.
///
/// Super and the right button size nothing yet, and what comes after that in the sheet has its tiles
/// at the sizes from before. Of all else there, the left button among it, nothing differs.
const NOT_YET: Numbers = &[
    ("focus", &[163, 165]),
    ("still", &[163, 165]),
    (
        "drag",
        &[
            49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70,
            71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91,
        ],
    ),
];

fn is_on(list: Numbers, sheet: &str, number: usize) -> bool {
    let mut its = list.iter().filter(|(name, _)| *name == sheet);
    its.any(|(_, numbers)| numbers.contains(&number))
}

/// Plays a sheet to its end. Says of every answer that is not Hyprland's and on none of the lists
/// what had happened since the one before it, and names those on a list that are Hyprland's.
fn played(folder: &str, sheet: &str, newcomer: Newcomer) -> Vec<String> {
    let path = format!(
        "{}/../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/{folder}/{sheet}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect(&path);
    let mut play = Play::new(sheet, newcomer);
    let (mut number, mut wrong) = (0, Vec::new());
    let (mut section, mut since) = (String::new(), String::new());
    // A question to Hyprland, and what it has said to it so far.
    let mut asked: Option<(&str, String)> = None;
    for line in text.lines() {
        if let Some((_, said)) = &mut asked
            && let Some(more) = line.strip_prefix("< ")
        {
            said.push_str(more);
            continue;
        }
        if let Some((request, said)) = asked.take()
            && let Some([theirs, ours]) = play.compared(request, &said)
        {
            number += 1;
            let known = is_on(CHOSEN, sheet, number) || is_on(NOT_YET, sheet, number);
            if (theirs != ours) != known {
                wrong.push(format!(
                    "#{number} of {sheet}, a new window {newcomer:?}: {section}{since}\n      \
                     Hyprland: {theirs}\n      here:     {ours}"
                ));
            }
        }
        match line.chars().next() {
            Some('#') => section = line[2..].into(),
            Some('>') if line.starts_with("> j/") || line.starts_with("> eval local said") => {
                asked = Some((&line[2..], String::new()))
            }
            Some('!' | '>') => {
                write!(since, "\n      {line}").unwrap();
                play.happens(line);
            }
            Some('?') => {
                number += 1;
                let (theirs, ours) = (recorded(line), play.answer());
                let known = is_on(CHOSEN, sheet, number)
                    || is_on(NOT_YET, sheet, number)
                    || matches!(newcomer, Newcomer::Behind) && is_on(CHOSEN_BEHIND, sheet, number);
                let known_mouse = is_on(CHOSEN_MOUSE, sheet, number);
                let keys_differ = theirs[..2] != ours[..2];
                let mouse_differs = !known && theirs[2] != ours[2];
                if (keys_differ, mouse_differs) != (known, known_mouse) {
                    wrong.push(format!(
                        "#{number} of {sheet}, a new window {newcomer:?}: {section}{since}\n      \
                         Hyprland: {theirs:?}\n      here:     {ours:?}"
                    ));
                }
                since.clear();
                // What follows is about the place where it was there.
                let (x, y) = theirs[2].split_once(", ").unwrap();
                let there = (x.parse().unwrap(), y.parse().unwrap());
                play.desk(|desk| desk.pointer = there);
            }
            // What the shell was told, who said what, and nothing.
            Some('<' | '*' | '@') | None => {}
            _ => panic!("nobody knows what this is: {line}"),
        }
    }
    wrong
}

#[test]
fn the_keyboard_and_the_mouse_are_where_real_hyprland_has_them() {
    let sheets = ["focus", "still", "away", "corner", "jump", "beside", "rank"];
    all_are_hyprlands("focus", &sheets);
}

#[test]
fn a_full_screen_is_what_real_hyprland_makes_of_it() {
    all_are_hyprlands("full", &["covers", "tile"]);
}

#[test]
fn the_buttons_and_the_wheel_do_with_super_what_they_do_on_real_hyprland() {
    all_are_hyprlands("drag", &["drag"]);
}

fn all_are_hyprlands(folder: &str, sheets: &[&str]) {
    let sheets = sheets.iter().flat_map(|sheet| {
        let mut wrong = played(folder, sheet, Newcomer::InFront);
        wrong.append(&mut played(folder, sheet, Newcomer::Behind));
        wrong
    });
    let wrong: Vec<String> = sheets.collect();
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
