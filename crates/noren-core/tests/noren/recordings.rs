//! What a real desk went through when its monitors changed, as the recorder of the desk
//! wrote it down, lived through again. Every `*.jsonl` in `tests/recordings` is a test.
//!
//! A line has a `tick` in milliseconds and an `event`. `topology` lists the monitors there
//! are from then on. Of the others only what Windows says about the screen matters.

use crate::rig::{Rig, app};
use crate::walk::Dice;
use noren_core::{
    Ask, BLINK, Call, GATHER, Heard, Millis, MonitorSeen, REGROUP, Rect, Settling, Style, WinId,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

// The recorder's JSON --------------------------------------------------------

#[derive(Clone, Debug)]
enum Json {
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Fields(Vec<(String, Json)>),
    /// `true`, `false` and `null`, which nothing here depends on.
    Word,
}

struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn skip(&mut self, token: char) -> bool {
        let rest = self.0.trim_start();
        let found = rest.starts_with(token);
        self.0 = if found {
            &rest[token.len_utf8()..]
        } else {
            rest
        };
        found
    }

    fn text(&mut self) -> Option<String> {
        let mut text = String::new();
        let mut all = self.0.char_indices();
        while let Some((at, c)) = all.next() {
            match c {
                '"' => {
                    self.0 = &self.0[at + 1..];
                    return Some(text);
                }
                // It escapes the quote and the backslash and nothing else.
                '\\' => text.push(all.next()?.1),
                c => text.push(c),
            }
        }
        None
    }

    fn value(&mut self) -> Option<Json> {
        if self.skip('"') {
            return self.text().map(Json::Text);
        }
        if self.skip('[') {
            let mut list = Vec::new();
            while !self.skip(']') {
                list.push(self.value()?);
                self.skip(',');
            }
            return Some(Json::List(list));
        }
        if self.skip('{') {
            let mut fields = Vec::new();
            while !self.skip('}') {
                let name = self.skip('"').then(|| self.text())??;
                let value = self.skip(':').then(|| self.value())??;
                fields.push((name, value));
                self.skip(',');
            }
            return Some(Json::Fields(fields));
        }
        let end = self.0.find([',', ']', '}']).unwrap_or(self.0.len());
        let (word, rest) = self.0.split_at(end);
        self.0 = rest;
        match word.trim() {
            "true" | "false" | "null" => Some(Json::Word),
            number => number.parse().ok().map(Json::Number),
        }
    }
}

impl Json {
    fn get(&self, name: &str) -> Option<&Json> {
        let Json::Fields(fields) = self else {
            return None;
        };
        fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    fn number(&self) -> Option<f64> {
        match self {
            Json::Number(number) => Some(*number),
            _ => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    fn list(&self) -> Option<&[Json]> {
        match self {
            Json::List(list) => Some(list),
            _ => None,
        }
    }

    fn rect(&self) -> Option<Rect> {
        let sides: Option<Vec<i32>> = self
            .list()?
            .iter()
            .map(|n| Some(n.number()? as i32))
            .collect();
        let [left, top, right, bottom] = sides?[..] else {
            return None;
        };
        Some(Rect::new(left, top, right - left, bottom - top))
    }
}

/// What a line of the recorder says that matters here.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    /// These are the monitors now.
    Shows(Vec<MonitorSeen>),
    /// Windows said something.
    Says(Heard),
}

/// Every line that matters, with its time.
fn read(text: &str) -> Vec<(Millis, Line)> {
    let mut lines = Vec::new();
    for (at, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let parsed = read_line(line);
        let (tick, line) = parsed.unwrap_or_else(|| panic!("line {} makes no sense", at + 1));
        lines.extend(line.map(|line| (tick, line)));
    }
    lines
}

fn read_line(line: &str) -> Option<(Millis, Option<Line>)> {
    const SPI_SETWORKAREA: f64 = 47.0;
    let line = Parser(line).value()?;
    let tick = line.get("tick")?.number()? as Millis;
    let said = match line.get("event")?.text()? {
        "topology" => {
            // The one on no adapter is what Windows shows when there is none.
            let on = |m: &&Json| m.get("adapter").and_then(Json::text) != Some("");
            let all = line.get("monitors")?.list()?.iter().filter(on);
            Some(Line::Shows(all.map(seen).collect::<Option<_>>()?))
        }
        "WM_DISPLAYCHANGE" => Some(Line::Says(Heard::Screen)),
        "WM_DEVICECHANGE" => Some(Line::Says(Heard::Devices)),
        "WM_SETTINGCHANGE" => {
            let area = line.get("w")?.number()? == SPI_SETWORKAREA;
            area.then_some(Line::Says(Heard::Screen))
        }
        _ => None,
    };
    Some((tick, said))
}

/// The recorder does not read serial numbers. Make and product are in the path, as in
/// `\\?\DISPLAY#ACM1234#...`.
fn seen(monitor: &Json) -> Option<MonitorSeen> {
    let text = |name| Some(monitor.get(name)?.text()?.to_owned());
    let (device, path) = (text("device")?, text("monitor_id")?);
    let id = path.split('#').nth(1).unwrap_or_default();
    let (make, model) = id.split_at_checked(3).unwrap_or_default();
    Some(MonitorSeen {
        make: make.into(),
        model: model.into(),
        serial: String::new(),
        path: if path.is_empty() {
            device.clone()
        } else {
            path.clone()
        },
        device,
        rect: monitor.get("rect")?.rect()?,
        work: monitor.get("work")?.rect()?,
        dpi: monitor.get("dpi")?.number()? as u32,
    })
}

// Living it again ------------------------------------------------------------

/// A desk that goes through a recording: on each monitor two tiled windows, one that
/// floats and one that is hidden, and somewhere one of a program that nobody may move.
struct Life {
    rig: Rig,
    settling: Settling,
    shown: Vec<MonitorSeen>,
    /// Whether Windows minimises the windows of a monitor that goes, or moves them.
    minimizes: bool,
    hidden: Vec<WinId>,
    sealed: WinId,
    /// When the desk's thread would look again though nothing is heard.
    next: Option<Millis>,
    /// When each set was reported, with how long it had been changing.
    reports: Vec<(Millis, Millis, Vec<MonitorSeen>)>,
    /// Where each window belongs, and every time that became another place.
    places: BTreeMap<WinId, Rect>,
    given: Vec<(Millis, WinId, Rect)>,
}

impl Life {
    fn new(first: &[MonitorSeen], minimizes: bool) -> Self {
        let mut rig = Rig::on(first.to_vec());
        let (mut hidden, mut right) = (Vec::new(), WinId(0));
        for monitor in rig.view().monitors {
            rig.ask(Ask::FocusMonitor(monitor.id));
            rig.ask(Ask::FocusWorkspace(format!("behind {}", monitor.id.0)));
            hidden.push(rig.open("hidden"));
            rig.ask(Ask::FocusWorkspace(monitor.displayed));
            rig.open("left");
            right = rig.open("right");
            let window = rig.open("floating");
            rig.ask(Ask::Float { window, on: true });
            let (x, y) = (monitor.work.x + 300, monitor.work.y + 200);
            rig.ask(Ask::MoveTo { window, x, y });
        }
        let mut sealed = app("sealed");
        sealed.seen.elevated = true;
        let sealed = rig.open_app(sealed);
        rig.ask(Ask::FocusWindow(right));
        rig.forget_calls();
        let places = places(&rig);
        Self {
            rig,
            settling: Settling::new(first.to_vec()),
            shown: first.to_vec(),
            minimizes,
            hidden,
            sealed,
            next: None,
            reports: Vec::new(),
            places,
            given: Vec::new(),
        }
    }

    /// The config disables the monitors that begin like this, and no others.
    fn disable(&mut self, beginnings: &[&str]) {
        let disabled = beginnings.iter().map(|&begins| begins.into()).collect();
        self.rig.ask(Ask::Style(Style {
            disabled,
            ..Style::default()
        }));
    }

    fn look(&mut self, now: Millis, heard: Heard) {
        self.rig.now = now;
        if self.settling.look(now, self.shown.clone(), heard) {
            self.rig.noren.changing(now);
        }
        if self.settling.due().is_some() {
            let rects: Vec<Rect> = self.shown.iter().map(|monitor| monitor.rect).collect();
            self.rig.desk_mut().screens(&rects, self.minimizes);
        }
        let without = self.settling.disable(now, self.rig.noren.core().disabled());
        if let Some(settled) = without.or_else(|| self.settling.settled(now)) {
            let took = now - settled.since;
            self.reports.push((now, took, settled.set.clone()));
            self.rig.noren.settled(now, settled);
        }
        let next = self.rig.step();
        for (win, rect) in places(&self.rig) {
            if self.places.insert(win, rect) != Some(rect) {
                self.given.push((now, win, rect));
            }
        }
        for win in &self.hidden {
            assert!(!self.rig.fake().on_screen(*win), "{win:?} shows at {now}");
        }
        assert!(
            self.rig.fake().uncovered(self.sealed),
            "one that cannot be moved is covered at {now}"
        );
        let news = self.rig.fake().busy().then_some(now);
        let due = [next.again, news, self.settling.due()];
        self.next = due.into_iter().flatten().min();
    }

    /// Lets time pass as the desk's thread does, until then or until all is done.
    fn until(&mut self, end: Millis) {
        while let Some(due) = self.next {
            let now = due.max(self.rig.now + 10);
            if now >= end {
                break;
            }
            self.look(now, Heard::Nothing);
        }
    }
}

/// Where every window belongs that is Noren's to place.
fn places(rig: &Rig) -> BTreeMap<WinId, Rect> {
    let windows = rig.view().windows.into_iter();
    let ours = windows.filter(|w| w.unmanaged.is_none());
    ours.map(|w| (w.win, w.rect)).collect()
}

/// Lives through the lines, and checks what holds of every change of monitors.
fn live(text: &str, minimizes: bool) -> Life {
    live_without(&read(text), minimizes, &[]).0
}

/// The same with some monitors disabled. Says as well whether the monitors were in the end
/// what they had been, so that all that is checked of that was.
fn live_without(lines: &[(Millis, Line)], minimizes: bool, disabled: &[&str]) -> (Life, bool) {
    let mut lines = lines.iter();
    let first = lines.find_map(|(tick, line)| match line {
        Line::Shows(set) => Some((*tick, set)),
        Line::Says(_) => None,
    });
    let (start, first) = first.expect("a line that lists the monitors");
    let mut life = Life::new(first, minimizes);
    life.disable(disabled);
    let before = life.rig.view();
    // The desk was made in its own time, which the recording goes on from.
    let ahead = life.rig.now.saturating_sub(start);
    life.rig.now = start + ahead;
    for (tick, line) in lines {
        let now = tick + ahead;
        life.until(now);
        let heard = match line {
            Line::Shows(set) => {
                life.shown.clone_from(set);
                Heard::Nothing
            }
            Line::Says(heard) => *heard,
        };
        life.look(now.max(life.rig.now), heard);
    }
    let end = life.rig.now + GATHER + 5000;
    life.until(end);
    life.rig.settle();

    // Whoever is back has what it had, and the windows are where they were.
    let same = |a: &MonitorSeen, b: &MonitorSeen| {
        (&a.make, &a.model, &a.path, a.rect, a.work) == (&b.make, &b.model, &b.path, b.rect, b.work)
    };
    let back = first.len() == life.shown.len()
        && first.iter().all(|a| life.shown.iter().any(|b| same(a, b)));
    if back {
        let after = life.rig.view();
        let places = |view: &noren_core::View| {
            let windows = view.windows.iter();
            let mut all: Vec<_> = windows
                .filter(|w| w.unmanaged.is_none())
                .map(|w| (w.win, w.workspace.clone(), w.rect, w.state))
                .collect();
            all.sort_by_key(|(win, ..)| *win);
            all
        };
        assert_eq!(places(&after), places(&before));
        assert_eq!(after.focused_window, before.focused_window);
    }
    (life, back)
}

#[test]
fn every_recording_of_a_real_desk_ends_well() {
    let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    for entry in std::fs::read_dir(&all).expect("the folder of recordings") {
        let path = entry.expect("a file").path();
        if path.extension().is_some_and(|kind| kind == "jsonl") {
            println!("{}", path.display());
            let text = std::fs::read_to_string(&path).expect("a text");
            for minimizes in [false, true] {
                live(&text, minimizes);
            }
        }
    }
}

// Made-up recordings ---------------------------------------------------------

/// Three monitors side by side, as the recorder writes them. A name such as `LEF` is the
/// make, and says which it is. One that Windows has no name for has none. The number is that of
/// the device name.
fn topology(tick: Millis, monitors: &[(&str, u32, i32)]) -> String {
    let monitors = monitors.iter().map(|(make, device, x)| {
        let id = |make: &str| format!(r"\\\\?\\DISPLAY#{make}0001#port-{x}#");
        let asleep = id("TXD");
        let id = if make.is_empty() {
            String::new()
        } else {
            id(make)
        };
        let right = x + 1920;
        format!(
            r#"{{"device":"\\\\.\\DISPLAY{device}","monitor_id":"{id}","monitor_children":[{{"id":"{asleep}","state":2}},{{"id":"{id}","state":3}}],"adapter":"Some \"card\"","primary":false,"rect":[{x},0,{right},1080],"work":[{x},40,{right},1080],"dpi":96,"hz":59,"orientation":0}}"#
        )
    });
    let monitors: Vec<String> = monitors.collect();
    let monitors = monitors.join(",");
    format!(
        "{}{{\"seq\":2,\"tick\":{tick},\"event\":\"topology\",\"why\":\"displaychange\",\"monitors\":[{monitors}],\"windows\":[]}}\n",
        said(tick)
    )
}

fn said(tick: Millis) -> String {
    format!(
        "{{\"seq\":1,\"tick\":{tick},\"event\":\"WM_DISPLAYCHANGE\",\"bpp\":32,\"size\":1920,\"size_y\":1080}}\n"
    )
}

const LEFT: (&str, u32, i32) = ("LEF", 1, 0);
const MIDDLE: (&str, u32, i32) = ("MID", 2, 1920);
const RIGHT: (&str, u32, i32) = ("RIG", 3, 3840);

fn makes(set: &[MonitorSeen]) -> Vec<&str> {
    set.iter().map(|monitor| &*monitor.make).collect()
}

#[test]
fn a_kvm_that_takes_all_three_and_brings_them_back_is_one_change_each_way() {
    for minimizes in [false, true] {
        let text = [
            topology(0, &[LEFT, MIDDLE, RIGHT]),
            topology(60_000, &[LEFT, MIDDLE]),
            topology(61_500, &[MIDDLE]),
            topology(63_000, &[]),
            // Another computer has them for a while.
            topology(90_000, &[("RIG", 17, 3840)]),
            topology(91_200, &[("LEF", 18, 0), ("RIG", 17, 3840)]),
            topology(
                92_900,
                &[("LEF", 18, 0), ("MID", 33, 1920), ("RIG", 17, 3840)],
            ),
        ];
        let life = live(&text.concat(), minimizes);
        let sets: Vec<_> = life.reports.iter().map(|r| makes(&r.2)).collect();
        assert_eq!(sets, [vec![], vec!["LEF", "MID", "RIG"]]);
        let devices = life.rig.view().monitors.into_iter().map(|m| m.device);
        let expected = [18, 33, 17].map(|n| format!(r"\\.\DISPLAY{n}"));
        assert_eq!(devices.collect::<Vec<_>>(), expected);
        // From the first sign to the last, and then the wait. Next to none when none is left, and
        // none when all are there again.
        let took: Vec<_> = life.reports.iter().map(|r| r.1).collect();
        for (took, change, wait) in [(took[0], 3000, BLINK), (took[1], 2900, 0)] {
            let after = took - change;
            assert!((wait..wait + 20).contains(&after), "{after}");
        }
    }
}

/// The three of the desk lose their names, a KVM shows its own instead, and they return. So it
/// was 29 times of 33 on a real desk, with 313 to 672 ms in between.
fn kvm_shows_its_own() -> String {
    [
        topology(0, &[LEFT, MIDDLE, RIGHT]),
        topology(60_000, &[("", 1, 0), ("", 2, 1920), ("", 3, 3840)]),
        topology(60_421, &[("KVM", 1, 0)]),
        topology(71_000, &[LEFT, MIDDLE, RIGHT]),
    ]
    .concat()
}

#[test]
fn a_kvms_own_monitor_moves_nothing_once_it_is_disabled() {
    let lines = read(&kvm_shows_its_own());
    for minimizes in [false, true] {
        let (life, back) = live_without(&lines, minimizes, &["KVM 0001"]);
        assert!(back);
        assert_eq!(life.given, [], "no window has another place at any time");
        let sets: Vec<_> = life.reports.iter().map(|r| makes(&r.2)).collect();
        assert_eq!(sets, [vec![], vec!["LEF", "MID", "RIG"]]);
        // Nobody is left to wait for once it is alone.
        let took = life.reports[0].1;
        assert!((421 + BLINK..421 + BLINK + 20).contains(&took), "{took}");
        // Nor is any window touched while they are away. Each topology is two lines.
        let (away, _) = live_without(&lines[..6], minimizes, &["KVM 0001"]);
        assert_eq!(away.reports.len(), 1);
        assert_eq!(away.rig.position_calls(), 0);

        // The same with nobody disabled: all of them go there and back.
        let (life, back) = live_without(&lines, minimizes, &[]);
        assert!(back);
        let sets: Vec<_> = life.reports.iter().map(|r| makes(&r.2)).collect();
        assert_eq!(sets, [vec!["KVM"], vec!["LEF", "MID", "RIG"]]);
        assert!(!life.given.is_empty());
    }
}

#[test]
fn the_recorded_kvm_moves_nothing_once_its_own_monitor_is_disabled() {
    let text = include_str!("../recordings/desk-kvm.jsonl");
    let all = read(text);
    let shows = |make: &'static str| {
        move |(_, line): &(Millis, Line)| match line {
            Line::Shows(set) => set.iter().any(|monitor| monitor.make == make),
            Line::Says(_) => false,
        }
    };
    // From the last time the desk's own were there. Before that its bars had changed, and
    // what the bars leave is where windows belong.
    let kvm = all.iter().position(shows("KVM")).expect("the switch");
    let from = all[..kvm].iter().rposition(shows("MON")).expect("a desk");
    let lines = &all[from..];
    for minimizes in [false, true] {
        for disabled in [&["KVM 0000"][..], &[]] {
            let (life, back) = live_without(lines, minimizes, disabled);
            assert!(
                back,
                "the desk ends as it began, so the windows were compared"
            );
            // Then the bars come back one by one, and windows make room for them.
            let mut reports = life.reports.iter();
            let returned = reports.find(|(.., set)| makes(set).contains(&"MON"));
            let (returned, ..) = returned.expect("the return is reported");
            let moved = life.given.iter().any(|(at, ..)| at < returned);
            assert_eq!(moved, disabled.is_empty(), "minimizes {minimizes}");
        }
    }
}

#[test]
fn a_disabled_monitor_beside_others_is_not_there() {
    let text = topology(0, &[LEFT, MIDDLE, RIGHT]);
    let [(_, Line::Says(_)), (_, Line::Shows(all))] = &read(&text)[..] else {
        panic!("three monitors");
    };
    let mut life = Life::new(all, false);
    let before = life.rig.view();
    let [left, middle, right] = [0, 1, 2].map(|at| before.monitors[at].id);

    let now = life.rig.now;
    life.disable(&["RIG"]);
    life.look(now, Heard::Nothing);
    assert_eq!(life.reports.len(), 1, "at once");
    life.until(now + 5000);
    let view = life.rig.view();
    let ids = |view: &noren_core::View| view.monitors.iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids(&view), [left, middle]);
    assert!(view.workspaces.iter().all(|ws| ws.monitor != right));
    let off = all[2].rect;
    for w in view.windows.iter().filter(|w| w.unmanaged.is_none()) {
        let (x, y) = w.rect.center();
        assert!(!off.contains(x, y), "{w:?}");
    }
    // Nor does one that opens there stay there.
    let mut new = app("new");
    new.seen.rect = Rect::new(off.x + 100, 100, 600, 400);
    let new = life.rig.open_app(new);
    let (x, y) = life.rig.rect(new).center();
    assert!(!off.contains(x, y));
    let nowhere = life
        .rig
        .noren
        .ask(life.rig.now, None, Ask::FocusMonitor(right));
    assert!(nowhere.is_err());
    let window = new;
    life.rig.ask(Ask::Close(window));

    // Off the list it is back, as one that has just been plugged in, with what it had.
    let now = life.rig.now;
    life.disable(&[]);
    life.look(now, Heard::Nothing);
    assert_eq!(life.reports.len(), 2, "at once");
    life.until(now + 5000);
    life.rig.settle();
    let after = life.rig.view();
    assert_eq!(ids(&after), [left, middle, right]);
    assert_eq!(after.workspaces, before.workspaces);
}

#[test]
fn one_that_was_disabled_from_the_start_arrives_when_it_is_allowed() {
    let text = topology(0, &[LEFT, MIDDLE]) + &topology(60_000, &[LEFT, MIDDLE, RIGHT]);
    let (mut life, _) = live_without(&read(&text), false, &["RIG 0001"]);
    assert_eq!(life.reports, [], "nobody noticed it");
    assert_eq!(life.given, []);
    let before = life.rig.view();
    assert_eq!(before.monitors.len(), 2);

    let now = life.rig.now;
    life.disable(&[]);
    life.look(now, Heard::Nothing);
    life.until(now + 5000);
    let view = life.rig.view();
    assert_eq!(view.monitors[..2], before.monitors);
    let [.., new] = &view.monitors[..] else {
        panic!("no monitors");
    };
    assert!(before.monitors.iter().all(|m| m.id != new.id));
    let shown = view.workspaces.iter().find(|ws| ws.name == new.displayed);
    assert_eq!(shown.expect("a workspace of its own").monitor, new.id);
}

#[test]
fn a_monitor_is_disabled_by_how_make_model_and_serial_begin() {
    let monitor = |make: &str, model: &str, serial: &str| MonitorSeen {
        make: make.into(),
        model: model.into(),
        serial: serial.into(),
        ..MonitorSeen::default()
    };
    let whole = monitor("ACM", "Wide 34", "AC-1");
    let (bare, nameless) = (monitor("ACM", "Wide 34", ""), monitor("ACM", "", "AC-1"));
    for (monitor, begins, expected) in [
        (&whole, "ACM Wide 34 AC-1", true),
        (&whole, "ACM Wide", true),
        (&whole, "Wide 34", false),
        (&whole, "ACM  Wide 34", false),
        (&whole, "ACM Wide 34 AC-12", false),
        (&bare, "ACM Wide 34", true),
        (&bare, "ACM Wide 34 ", false),
        (&nameless, "ACM AC-1", true),
    ] {
        let list = ["other".to_owned(), begins.to_owned()];
        assert_eq!(monitor.begins_with(&list), expected, "{begins:?}");
    }
    assert!(!whole.begins_with(&[]));
}

/// How often our own windows were laid out since the desk was made.
fn laid_out(life: &Life) -> usize {
    let surfaces = |call: &&Call| matches!(call, Call::Surfaces(_));
    life.rig.fake().calls.iter().filter(surfaces).count()
}

/// Nothing comes or goes then, and still ours have to fit.
#[test]
fn a_monitor_of_another_size_has_ours_laid_out_again() {
    let whole = topology(0, &[LEFT, MIDDLE]);
    let small = topology(60_000, &[LEFT, MIDDLE]).replace("[0,0,1920,1080]", "[0,0,1600,900]");
    let small = small.replace("[0,40,1920,1080]", "[0,40,1600,900]");
    let life = live(&[whole, small].concat(), false);
    assert_eq!(life.reports.len(), 1, "{:?}", life.reports);
    assert_eq!(laid_out(&life), 1);
}

#[test]
fn a_blink_is_no_change_but_the_windows_are_put_back() {
    // None for as long as a remote session's display, and for so long that it is said.
    for (none, said) in [(130, false), (1200, true)] {
        let text = [
            topology(0, &[LEFT, MIDDLE, RIGHT]),
            topology(60_000, &[RIGHT]),
            topology(60_900, &[]),
            topology(60_900 + none, &[MIDDLE]),
            topology(61_800 + none, &[LEFT, MIDDLE, RIGHT]),
        ];
        for minimizes in [false, true] {
            let life = live(&text.concat(), minimizes);
            let sets: Vec<_> = life.reports.iter().map(|r| makes(&r.2)).collect();
            let all = vec!["LEF", "MID", "RIG"];
            let expected = if said { vec![vec![], all] } else { vec![all] };
            assert_eq!(sets, expected);
            // Ours may have been spread out for the time between.
            assert_eq!(laid_out(&life), 1);
            assert_eq!(life.given, [], "no window has another place at any time");
        }
    }
}

#[test]
fn one_that_never_comes_back_leaves_its_windows_on_another() {
    let text = [
        topology(0, &[LEFT, MIDDLE, RIGHT]),
        topology(60_000, &[MIDDLE]),
        topology(61_000, &[]),
        topology(62_000, &[("MID", 9, 1920)]),
        topology(62_400, &[("MID", 9, 1920), ("RIG", 8, 3840)]),
    ];
    let life = live(&text.concat(), false);
    let sets: Vec<_> = life.reports.iter().map(|r| makes(&r.2)).collect();
    assert_eq!(sets, [vec![], vec!["MID", "RIG"]]);
    let view = life.rig.view();
    let mut shown: Vec<_> = view.monitors.iter().map(|m| m.displayed.clone()).collect();
    shown.sort();
    assert_eq!(shown, ["2", "3"], "each keeps what it showed");
    assert!(life.rig.has_workspace("1"));
    let lost = view.workspaces.iter().find(|ws| ws.name == "1");
    let on = lost.expect("it waits for its monitor").monitor;
    assert!(view.monitors.iter().any(|m| m.id == on));
}

#[test]
fn at_another_desk_everything_is_on_the_monitor_there() {
    let text = [
        topology(0, &[LEFT, MIDDLE]),
        topology(60_000, &[]),
        topology(70_000, &[("NEW", 5, 0)]),
    ];
    for minimizes in [false, true] {
        let view = live(&text.concat(), minimizes).rig.view();
        let [new] = &view.monitors[..] else {
            panic!("one monitor: {:?}", view.monitors);
        };
        assert!(view.workspaces.iter().all(|ws| ws.monitor == new.id));
        assert_eq!(new.displayed, "2", "what was in use");
    }
}

#[test]
fn a_new_one_gets_a_workspace_of_its_own() {
    // The recorder counts from when the machine was started.
    let text = [
        topology(91_626_578, &[LEFT, MIDDLE]),
        topology(91_686_578, &[LEFT, MIDDLE, RIGHT]),
    ];
    let life = live(&text.concat(), false);
    let view = life.rig.view();
    let shown: Vec<_> = view.monitors.iter().map(|m| m.displayed.clone()).collect();
    assert_eq!(shown[..2], ["1", "2"]);
    assert_eq!(shown.len(), 3);
    assert!(!shown[..2].contains(&shown[2]));
}

#[test]
fn a_strip_that_is_reserved_waits_for_nobody() {
    // A taskbar's comes in two parts, as in the Sandbox.
    let strip = |tick, top: i32| {
        let left = topology(tick, &[LEFT, MIDDLE]);
        left.replace("[0,40,1920,1080]", &format!("[0,{top},1920,1080]"))
    };
    let text = [strip(0, 40), strip(60_000, 50), strip(60_070, 70)];
    let life = live(&text.concat(), false);
    let took: Vec<_> = life.reports.iter().map(|r| (r.1, r.2[0].work.y)).collect();
    assert_eq!(took, [(0, 50), (0, 70)]);
    let tops = |at: Millis| {
        let given = life.given.iter().filter(move |given| given.0 == at);
        given.map(|(.., rect)| rect.y).collect::<BTreeSet<_>>()
    };
    let (first, second) = (life.reports[0].0, life.reports[1].0);
    assert_eq!((tops(first), tops(second)), ([50].into(), [70].into()));
    assert_eq!(laid_out(&life), 0, "ours are where they were");
    assert_eq!(life.settling.due(), None, "nobody looks again");
}

#[test]
fn what_windows_only_says_changes_nothing() {
    let text = [topology(0, &[LEFT, MIDDLE]), said(60_000), said(60_050)];
    let life = live(&text.concat(), false);
    assert_eq!(life.reports, []);
    assert_eq!(life.settling.due(), None, "nobody looks again");
}

#[test]
fn a_keyboard_that_follows_the_monitors_keeps_nobody_waiting() {
    let devices = |tick| said(tick).replace("WM_DISPLAYCHANGE", "WM_DEVICECHANGE");
    let mut text = vec![
        topology(0, &[LEFT]),
        devices(30_000),
        topology(60_000, &[LEFT, MIDDLE]),
    ];
    text.extend((1..40).map(|n| devices(60_000 + 200 * n)));
    let life = live(&text.concat(), false);
    let [(_, took, _)] = life.reports[..] else {
        panic!("one change: {:?}", life.reports);
    };
    assert!((GATHER..GATHER + 20).contains(&took), "{took}");
}

// A desk whose KVM does it in steps ------------------------------------------

/// The monitors of such a desk that are there, in the places Windows gives them: around
/// the middle one, or in a row when that is away. Each time they come they have other
/// device names. `KVM` is what the switch shows while they are away.
fn desk(there: &[&str], round: u32) -> Vec<MonitorSeen> {
    let size = |make: &str| match make {
        "LEF" => (1200, 1920),
        "MID" => (3840, 1600),
        "RIG" => (2560, 1440),
        _ => (1920, 1080),
    };
    let mut x = match there.first() {
        Some(&"LEF") if there.contains(&"MID") => -1200,
        _ => 0,
    };
    let mut set = Vec::new();
    for (at, make) in there.iter().enumerate() {
        let (w, h) = size(make);
        set.push(MonitorSeen {
            make: (*make).into(),
            model: "Wide 1".into(),
            serial: format!("serial {make}"),
            path: format!("port-{make}"),
            device: format!(r"\\.\DISPLAY{}", 10 * round + at as u32),
            rect: Rect::new(x, 0, w, h),
            work: Rect::new(x, 40, w, h - 40),
            dpi: 96,
        });
        x += w;
    }
    set
}

const ALL: [&str; 3] = ["LEF", "MID", "RIG"];

/// How the switch's own monitor begins.
const OWN: &str = "KVM Wide 1 serial";

/// Windows says something right after a change that has nothing new in it, and goes on
/// about devices for as long as this.
fn mumble(lines: &mut Vec<(Millis, Line)>, at: Millis, long: Millis) {
    let screen = [50, 300, 900].map(|after| (at + after, Line::Says(Heard::Screen)));
    let devices = (1..)
        .map(|n| at + 1000 * n)
        .take_while(|tick| *tick < at + long);
    let devices = devices.map(|tick| (tick, Line::Says(Heard::Devices)));
    lines.extend(screen.into_iter().chain(devices));
}

/// When the first of them comes back.
const BACK: Millis = 90_000;

/// Away in one step, and back as one monitor and then the other two, so much later.
fn there_and_back_in_two_steps(first: &str, later: Millis) -> Vec<(Millis, Line)> {
    let mut lines = vec![(0, Line::Shows(desk(&ALL, 0)))];
    for (at, set, long) in [
        (60_000, desk(&["KVM"], 1), 12_000),
        (BACK, desk(&[first], 2), later),
        (BACK + later, desk(&ALL, 3), 20_000),
    ] {
        lines.push((at, Line::Shows(set)));
        mumble(&mut lines, at, long);
    }
    lines.sort_by_key(|(tick, _)| *tick);
    lines
}

/// Which monitor each workspace is on, by what the monitor is.
fn homes(life: &Life) -> BTreeMap<String, String> {
    let view = life.rig.view();
    let make = |device: &str| {
        let shown = life.shown.iter().find(|m| m.device == device);
        shown.map(|m| m.make.clone()).unwrap_or_default()
    };
    let on = |ws: &noren_core::WorkspaceView| {
        let monitor = view.monitors.iter().find(|m| m.id == ws.monitor);
        monitor.map(|m| make(&m.device)).unwrap_or_default()
    };
    view.workspaces
        .iter()
        .map(|ws| (ws.name.clone(), on(ws)))
        .collect()
}

/// How often each window was asked to go somewhere.
fn moves(life: &Life) -> Vec<usize> {
    let calls = life.rig.fake().calls.iter();
    let places = calls.filter_map(|call| match call {
        Call::Place { moves, .. } => Some(moves),
        _ => None,
    });
    let moved: Vec<WinId> = places
        .flatten()
        .filter(|place| place.rect.is_some())
        .map(|place| place.win)
        .collect();
    let windows = life.rig.view().windows.into_iter();
    let ours = windows.filter(|w| w.unmanaged.is_none());
    ours.map(|w| moved.iter().filter(|win| **win == w.win).count())
        .collect()
}

/// The sets that were reported, and that any two with other monitors in them were at least
/// [`GATHER`] apart, unless all are there again or none is left.
fn sets(life: &Life) -> Vec<Vec<&str>> {
    let reports = &life.reports;
    for (at, (first, _, one)) in reports.iter().enumerate() {
        for (second, _, other) in &reports[at + 1..] {
            let apart = second - first;
            let whole = makes(other) == ALL || other.is_empty();
            assert!(
                makes(one) == makes(other) || whole || apart >= GATHER,
                "{apart} ms"
            );
        }
    }
    reports.iter().map(|(.., set)| makes(set)).collect()
}

/// What each workspace's monitor is at the start of these.
const HOMES: [(&str, &str); 6] = [
    ("1", "LEF"),
    ("2", "MID"),
    ("3", "RIG"),
    ("behind 1", "LEF"),
    ("behind 2", "MID"),
    ("behind 3", "RIG"),
];

fn all_at_home(life: &Life) -> bool {
    let expected = HOMES.map(|(ws, make)| (ws.to_owned(), make.to_owned()));
    homes(life) == BTreeMap::from(expected)
}

/// His other window manager logged the monitors going in one step, and coming back as one
/// and then the other two, 2.0, 2.1 and 3.3 s later. The one recording of a real flip has
/// all of them back in one step.
#[test]
fn a_desk_that_comes_back_in_two_steps_is_one_change() {
    for later in [2000, 2100, 3300] {
        for first in ALL {
            for minimizes in [false, true] {
                let lines = there_and_back_in_two_steps(first, later);
                let case = format!("{first}, then the others {later} ms later");

                let (life, back) = live_without(&lines, minimizes, &[OWN]);
                assert!(back && all_at_home(&life), "{case}");
                assert_eq!(sets(&life), [vec![], ALL.to_vec()], "{case}");
                assert_eq!(life.given, [], "{case}");
                // Windows moves or minimises some, and those are put back.
                assert!(moves(&life).iter().all(|n| *n <= 1), "{case}");
                // The wait is over when the last of them is there, whatever Windows says then.
                let took = life.reports[1].1 - later;
                assert!((0..20).contains(&took), "{case}: {took}");

                let (life, back) = live_without(&lines, minimizes, &[]);
                assert!(back && all_at_home(&life), "{case}");
                assert_eq!(sets(&life), [vec!["KVM"], ALL.to_vec()], "{case}");
                // To the switch's own monitor and home again.
                assert!(moves(&life).iter().all(|n| *n <= 2), "{case}");
            }
        }
    }
}

/// A real desk's three were all there at the first look, and nothing came after them: 2.0 of the
/// 2.9 s until its bars were right had been this wait. They are the same by what they are, and
/// not by the port they are on.
#[test]
fn a_desk_that_is_whole_again_is_not_waited_for() {
    let twin = |port: u32, x: i32| MonitorSeen {
        path: port.to_string(),
        rect: Rect::new(x, 0, 1920, 1080),
        work: Rect::new(x, 0, 1920, 1080),
        make: "TWI".into(),
        ..MonitorSeen::default()
    };
    let new = MonitorSeen {
        make: "NEW".into(),
        ..twin(9, 9000)
    };
    let twins = vec![twin(1, 0), twin(2, 1920)];
    let full = desk(&ALL, 1);
    let more = [full.clone(), vec![new.clone()]].concat();
    let instead = vec![full[0].clone(), full[1].clone(), new];
    for (case, before, then, wait) in [
        ("whole", full.clone(), desk(&ALL, 2), 0),
        (
            "on other ports",
            twins.clone(),
            vec![twin(3, 0), twin(4, 1920)],
            0,
        ),
        ("one of three", full.clone(), desk(&["MID"], 2), REGROUP),
        (
            "two of three",
            full.clone(),
            desk(&["LEF", "MID"], 2),
            REGROUP,
        ),
        ("one of two alike", twins, vec![twin(1, 0)], REGROUP),
        ("one more", full.clone(), more, GATHER),
        ("another instead", full, instead, GATHER),
    ] {
        let mut settling = Settling::new(before);
        settling.look(1000, Vec::new(), Heard::Screen);
        settling.settled(1000 + GATHER).unwrap();
        settling.look(9000, then.clone(), Heard::Screen);
        assert_eq!(settling.due(), Some(9000 + wait), "{case}");
        assert_eq!(settling.settled(9000 + wait).unwrap().set, then, "{case}");
    }
}

/// The switch's own monitor stays, and a bar takes a strip of it, as the recording has it.
#[test]
fn what_changes_while_a_desk_is_away_does_not_make_it_forgotten() {
    let mut lines = there_and_back_in_two_steps("LEF", 3300);
    let mut barred = desk(&["KVM"], 1);
    barred[0].work = Rect::new(0, 66, 1920, 1014);
    lines.push((66_000, Line::Shows(barred)));
    lines.sort_by_key(|(tick, _)| *tick);
    let (life, back) = live_without(&lines, false, &[]);
    assert!(back && all_at_home(&life));
    assert_eq!(sets(&life), [vec!["KVM"], vec!["KVM"], ALL.to_vec()]);
}

/// Made-up ones: the three go and come one after the other, and the switch's own is there
/// in between. Also which of them leaves only that.
fn sequence(changes: usize) -> (Vec<&'static [&'static str]>, usize) {
    match changes {
        2 => (vec![&["KVM"], &ALL], 0),
        3 => (vec![&["MID", "RIG"], &["KVM"], &ALL], 1),
        4 => (vec![&["RIG"], &["KVM"], &["LEF"], &ALL], 1),
        8 => (
            vec![
                &["MID", "RIG"],
                &["RIG"],
                &["RIG", "KVM"],
                &["KVM"],
                &["KVM", "RIG"],
                &["RIG"],
                &["MID", "RIG"],
                &ALL,
            ],
            3,
        ),
        _ => unreachable!(),
    }
}

/// Such a one with this between two changes, and with this long a rest while the desk is
/// away.
fn spaced(changes: usize, apart: Millis, rest: Millis) -> Vec<(Millis, Vec<MonitorSeen>)> {
    let (sets, away) = sequence(changes);
    let mut at = 60_000;
    let mut all = Vec::new();
    for (n, set) in sets.into_iter().enumerate() {
        all.push((at, desk(set, n as u32 + 1)));
        at += if n == away { rest } else { apart };
    }
    all
}

/// Two sets that are reported and differ in which monitors are there are never less than
/// 2 s apart, and what comes and goes faster is one change, or none. That none is left is said at
/// once, and moves no window.
#[test]
fn what_comes_and_goes_within_two_seconds_is_one_change() {
    for changes in [2, 3, 4, 8] {
        for apart in [100, 500, 2000] {
            for (rest, minimizes) in [
                (apart, false),
                (apart, true),
                (10_000, false),
                (10_000, true),
            ] {
                let case = format!("{changes} changes {apart} ms apart, away for {rest}");
                let all = spaced(changes, apart, rest);
                let mut lines = vec![(0, Line::Shows(desk(&ALL, 0)))];
                lines.extend(all.iter().map(|(at, set)| (*at, Line::Shows(set.clone()))));
                let rests = rest > GATHER;
                let none = rest > BLINK;

                let (life, back) = live_without(&lines, minimizes, &[OWN]);
                assert!(back && all_at_home(&life), "{case}");
                assert_eq!(life.given, [], "{case}");
                // All there again before that is said is no change, but the windows are put back.
                let expected = if none {
                    vec![vec![], ALL.to_vec()]
                } else {
                    vec![ALL.to_vec()]
                };
                assert_eq!(sets(&life), expected, "{case}");
                assert!(moves(&life).iter().all(|n| *n <= 1), "{case}");

                let (life, back) = live_without(&lines, minimizes, &[]);
                assert!(back && all_at_home(&life), "{case}");
                let expected = if rests {
                    vec![vec!["KVM"], ALL.to_vec()]
                } else {
                    vec![ALL.to_vec()]
                };
                assert_eq!(sets(&life), expected, "{case}");
                assert_eq!(life.given.is_empty(), !rests, "{case}");
                assert!(moves(&life).iter().all(|n| *n <= 2), "{case}");
            }
        }
    }
}

/// Each of these is reported, as the wait is over before the next. The set that is remembered
/// is then that of the last to go, so on the way back nobody is missed either.
#[test]
fn what_comes_and_goes_more_slowly_are_changes_of_their_own() {
    let all = spaced(8, 2100, 10_000);
    let mut lines = vec![(0, Line::Shows(desk(&ALL, 0)))];
    lines.extend(all.into_iter().map(|(at, set)| (at, Line::Shows(set))));
    let (life, back) = live_without(&lines, false, &[OWN]);
    assert!(back && all_at_home(&life));
    let mut sets = sets(&life);
    sets.dedup();
    let (two, one) = (vec!["MID", "RIG"], vec!["RIG"]);
    let expected = [two.clone(), one.clone(), vec![], one, two, ALL.to_vec()];
    assert_eq!(sets, expected);
}

#[test]
fn a_workspace_sent_elsewhere_while_monitors_change_stays_there() {
    let mut accepted = 0;
    for changes in [2, 4] {
        for (apart, rest) in [(500, 500), (2000, 10_000)] {
            for disabled in [&[OWN][..], &[]] {
                for (workspace, at) in ["1", "behind 1"]
                    .iter()
                    .flat_map(|ws| (0..changes).map(move |at| (*ws, at)))
                {
                    let case = format!(
                        "{workspace} after change {at} of {changes}, {apart} ms apart, away for {rest}, {disabled:?}"
                    );
                    let mut life = Life::new(&desk(&ALL, 0), false);
                    life.disable(disabled);
                    // The one that is sent shows there, and so does what it uncovers.
                    life.hidden.clear();
                    let right = life.rig.view().monitors[2].id;
                    let start = life.rig.now;
                    let mut sent = false;
                    for (n, (tick, set)) in spaced(changes, apart, rest).into_iter().enumerate() {
                        life.until(start + tick);
                        life.shown = set;
                        life.look(start + tick, Heard::Screen);
                        if n == at {
                            let now = start + tick + 50;
                            life.until(now);
                            // With no monitor at all the desk is kept as it was.
                            let there = life.rig.view().monitors;
                            let there = there.is_empty() || there.iter().any(|m| m.id == right);
                            let ask = Ask::MoveWorkspaceToMonitor {
                                workspace: workspace.into(),
                                monitor: right,
                            };
                            sent = life.rig.noren.ask(now, None, ask).is_ok();
                            assert_eq!(sent, there, "{case}");
                            life.look(now, Heard::Nothing);
                        }
                    }
                    life.until(life.rig.now + 20_000);
                    life.rig.settle();
                    accepted += u32::from(sent);
                    let mut expected = BTreeMap::from(HOMES);
                    if sent {
                        expected.insert(workspace, "RIG");
                    }
                    let homes = homes(&life);
                    let homes = homes.iter().map(|(ws, make)| (ws.as_str(), make.as_str()));
                    assert_eq!(homes.collect::<BTreeMap<_, _>>(), expected, "{case}");
                    let view = life.rig.view();
                    let of_it = view.windows.iter().filter(|w| w.workspace == workspace);
                    for w in of_it {
                        let home = life.shown.iter().find(|m| m.make == expected[workspace]);
                        let (x, y) = w.rect.center();
                        assert!(home.expect("back").rect.contains(x, y), "{case}: {w:?}");
                    }
                }
            }
        }
    }
    assert!(accepted > 30, "{accepted} were sent");
}

/// Any of the four come and go in any order, some faster than the wait and some slower.
#[test]
fn whatever_monitors_do_a_whole_desk_is_as_it_was() {
    for seed in 1..=60 {
        let mut dice = Dice(seed);
        let disabled = [&[OWN][..], &[]][dice.roll(2) as usize];
        let first = desk(&ALL, 0);
        let mut life = Life::new(&first, dice.roll(2) == 0);
        life.disable(disabled);
        let before = life.places.clone();
        let mut now = life.rig.now + 60_000;
        for round in 1..=dice.roll(8) + 1 {
            let mut there: Vec<&str> = ALL.to_vec();
            there.push("KVM");
            there.retain(|_| dice.roll(2) == 0);
            life.until(now);
            life.shown = desk(&there, round as u32);
            life.look(now, Heard::Screen);
            let most = [400, 2500, 6000][dice.roll(3) as usize];
            now += 50 + dice.roll(most);
        }
        life.until(now);
        life.shown = desk(&ALL, 20);
        life.look(now, Heard::Screen);
        life.until(now + 20_000);
        life.rig.settle();
        assert!(all_at_home(&life), "seed {seed}: {:?}", homes(&life));
        assert_eq!(places(&life.rig), before, "seed {seed}: {:?}", sets(&life));
        sets(&life);
    }
}
