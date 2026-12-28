//! The pictures of the stand-in's scenario hypr-tiling, which GlazeWM behind it gives as
//! well. Screens, steps and expected places are the scenario's own, word for word. In the
//! Sandbox only the windows that refuse a size are still opened, as Windows has a say in it.

use crate::rig::{Rig, monitor};
use noren_core::fake::App;
use noren_core::{
    Ask, Call, Direction, Focus, Foreground, Gaps, MonitorId, MonitorSeen, Reason, Rect, Style,
    WinId, WindowState,
};
use std::collections::BTreeMap;

const HALF: &str = "3,10 958x1005";
const RIGHT: &str = "957,10 958x1005";
const UPPER: &str = "957,10 958x501";
const LOWER: &str = "957,514 958x501";

/// The scenario's desk: Omarchy's gaps, and Windows' taskbar on the screen it runs on.
struct Desk {
    rig: Rig,
    wins: BTreeMap<&'static str, WinId>,
}

impl Desk {
    /// Screens by their left edge, width and height, and all with their top at 0.
    fn on(screens: &[(i32, i32, i32)]) -> Self {
        let screens = screens.iter().zip(["1", "2", "3"]);
        let screens = screens.map(|(&(x, w, h), name)| MonitorSeen {
            rect: Rect::new(x, 0, w, h),
            work: Rect::new(x, 0, w, h.min(1018)),
            ..monitor(name, x)
        });
        let mut rig = Rig::on(screens.collect());
        rig.tiles_fill = false; // There are gaps.
        let gaps = Gaps {
            between: 10,
            edges: [10; 4],
        };
        rig.ask(Ask::Style(Style {
            gaps,
            ..Style::default()
        }));
        let wins = BTreeMap::new();
        Self { rig, wins }
    }

    fn open(&mut self, name: &'static str) {
        self.open_app(name, app(name));
    }

    fn open_app(&mut self, name: &'static str, app: App) {
        let win = self.rig.open_app(app);
        self.wins.insert(name, win);
    }

    fn to(&mut self, name: &str) {
        self.rig.ask(Ask::FocusWindow(self.wins[name]));
    }

    /// Super+Shift and an arrow, on the window in front.
    fn trade(&mut self, direction: Direction) {
        let window = self.rig.focused().expect("a window in front");
        self.rig.ask(Ask::MoveDirection { window, direction });
    }

    fn resize(&mut self, name: &str, w: i32, h: i32) {
        let window = self.wins[name];
        self.rig.ask(Ask::ResizeBy { window, w, h });
    }

    /// Where a window is as the scenario says it: with the border Windows draws nothing
    /// in, 7 pixels at every side but the top.
    fn place(&self, name: &str) -> String {
        let Rect { x, y, w, h } = self.rig.rect(self.wins[name]);
        format!("{},{y} {}x{}", x - 7, w + 14, h + 7)
    }

    /// The left edge and the width of each.
    fn across<const N: usize>(&self, names: [&str; N]) -> [(i32, i32); N] {
        names.map(|name| {
            let Rect { x, w, .. } = self.rig.rect(self.wins[name]);
            (x, w)
        })
    }

    /// These windows are in these places. That nothing goes on moving `Rig::settle` has
    /// seen to.
    fn shows(&self, expected: &[(&str, &str)]) {
        let now = expected.iter().map(|(name, _)| self.place(name));
        let now: Vec<String> = now.collect();
        let now = expected.iter().zip(&now);
        let now: Vec<(&str, &str)> = now.map(|((name, _), now)| (*name, now.as_str())).collect();
        assert_eq!(now, expected);
    }

    fn over(&self, over: &str, under: &str) -> bool {
        self.rig.fake().height(self.wins[over]) < self.rig.fake().height(self.wins[under])
    }
}

fn app(name: &str) -> App {
    App::new(name, Rect::new(234, 234, 700, 500))
}

/// One that is never smaller than this, whoever asks and however.
fn firm() -> App {
    App {
        least: (1186, 693),
        ..app("firm")
    }
}

/// One that takes the size it is given and at once its own again.
fn stubborn() -> App {
    App {
        insists: Some((1186, 693)),
        ..app("stubborn")
    }
}

const WIDE: &[(i32, i32, i32)] = &[(0, 1918, 1066)];

/// The longer side is halved, so on an upright screen the second goes below the first. The
/// places are those Windows showed in the Sandbox.
#[test]
fn a_new_one_goes_beside_or_below_by_the_shape_of_the_screen() {
    let screens: [((i32, i32), &[&str]); 4] = [
        ((1918, 1066), &[HALF, UPPER, LOWER]),
        (
            (1918, 799),
            &[
                "3,10 958x786",
                "957,10 481x786",
                "1434,10 481x392",
                "1434,405 481x391",
            ],
        ),
        (
            (853, 960),
            &["3,10 847x472", "3,485 426x472", "425,485 425x472"],
        ),
        (
            (640, 1066),
            &["3,10 634x501", "3,514 319x501", "318,514 319x501"],
        ),
    ];
    for ((w, h), places) in screens {
        let mut desk = Desk::on(&[(0, w, h)]);
        let expected: Vec<(&str, &str)> = ["a", "b", "c", "d"]
            .into_iter()
            .zip(places.iter().copied())
            .collect();
        for name in ["a", "b", "c", "d"].iter().take(places.len()) {
            desk.open(name);
        }
        desk.shows(&expected);
        if places.len() == 4 {
            // The room of those that close goes back to the one they had it from.
            for name in ["c", "d"] {
                let win = desk.wins[name];
                desk.rig.desk_mut().quit(win);
            }
            desk.rig.settle();
            desk.shows(&[("a", "3,10 958x786"), ("b", "957,10 958x786")]);
        }
    }
}

/// Super+Shift and a number, which goes along with the window. That is the active one, so it is the
/// mouse that says which tile there it halves. It lies on the window that is sent, on Omarchy.
#[test]
fn one_sent_to_a_workspace_halves_the_tile_there_that_is_nearest_to_the_mouse() {
    for (mouse, there) in [
        ((1400, 200), [("d", HALF), ("c", UPPER), ("b", LOWER)]),
        (
            (300, 200),
            [("d", "3,10 958x501"), ("c", RIGHT), ("b", "3,514 958x501")],
        ),
    ] {
        let mut desk = Desk::on(WIDE);
        for name in ["a", "b", "c"] {
            desk.open(name);
        }
        desk.rig.ask(Ask::FocusWorkspace("2".into()));
        desk.open("d");
        desk.rig.mouse(mouse.0, mouse.1);
        for name in ["c", "b"] {
            desk.to(name);
            desk.rig.ask(Ask::MoveToWorkspace {
                window: desk.wins[name],
                workspace: "2".into(),
            });
            desk.to(name);
        }
        desk.shows(&there);
    }
}

#[test]
fn one_too_big_for_its_tile_costs_the_others_nothing() {
    for (name, new) in [("firm", firm as fn() -> App), ("stubborn", stubborn)] {
        let mut desk = Desk::on(WIDE);
        desk.open("a");
        // Too big for its half.
        desk.open_app(name, new());
        desk.shows(&[("a", HALF)]);
        // And for its quarter.
        desk.open("b");
        desk.shows(&[("a", HALF), ("b", LOWER)]);
        desk.to(name);
        desk.trade(Direction::Left);
        desk.shows(&[("a", UPPER), ("b", LOWER)]);
        desk.to(name);
        desk.trade(Direction::Right);
        desk.shows(&[("a", HALF), ("b", LOWER)]);
        // It has its tile all the while, at the size it insists on.
        let window = desk.rig.window(desk.wins[name]);
        assert_eq!(window.state, WindowState::Tiled);
        assert_eq!(window.unmanaged, Some(Reason::RefusesSize));
        assert_eq!(window.rect, Rect::new(964, 10, 1186, 693));
    }
}

#[test]
fn one_that_takes_its_size_back_is_asked_twice_for_each_new_tile() {
    let mut desk = Desk::on(WIDE);
    desk.open("a");
    desk.rig.forget_calls();
    desk.open_app("stubborn", stubborn());
    let stubborn = desk.wins["stubborn"];
    assert_eq!(desk.rig.position_calls_for(stubborn), 2);
    desk.rig.forget_calls();
    desk.open("b");
    assert_eq!(desk.rig.position_calls_for(stubborn), 2);
    // Not for one that it has refused already.
    desk.rig.forget_calls();
    desk.rig.ask(Ask::FocusWorkspace("5".into()));
    desk.rig.ask(Ask::FocusWorkspace("1".into()));
    assert_eq!(desk.rig.position_calls_for(stubborn), 2);
    desk.shows(&[("a", HALF), ("stubborn", "957,10 1200x700"), ("b", LOWER)]);
}

#[test]
fn one_that_outgrows_the_size_it_insisted_on_is_not_put_in_its_tile_again() {
    let mut desk = Desk::on(WIDE);
    desk.open("a");
    desk.open_app("stubborn", stubborn());
    let stubborn = desk.wins["stubborn"];
    desk.rig.forget_calls();
    // What it shows has become longer. Its tile is as it was, and refused already.
    desk.rig.desk_mut().app(stubborn).insists = Some((1186, 793));
    desk.rig.settle();
    let asked = desk.rig.fake().calls.iter().filter_map(|call| match call {
        Call::Place { moves, .. } => Some(moves.iter().filter_map(|m| m.rect).map(|r| r.size())),
        _ => None,
    });
    let asked: Vec<(i32, i32)> = asked.flatten().collect();
    assert!(!asked.contains(&(944, 998)), "{asked:?}");
    assert!(asked.len() <= 2, "{asked:?}");
    desk.shows(&[("a", HALF), ("stubborn", "957,10 1200x800")]);
}

#[test]
fn one_that_takes_its_size_back_late_is_not_asked_for_ever() {
    let mut desk = Desk::on(WIDE);
    desk.open("a");
    desk.open("late");
    let late = desk.wins["late"];
    desk.rig.forget_calls();
    for _ in 0..5 {
        desk.rig.now += 5000;
        let at = desk.rig.rect(late);
        let own = Rect::new(at.x, at.y, 1186, 693);
        desk.rig.desk_mut().moves(late, own);
        desk.rig.settle();
    }
    // Put into its tile once. The second time says that this is the size it has.
    assert_eq!(desk.rig.position_calls_for(late), 1);
    assert_eq!(desk.rig.window(late).unmanaged, Some(Reason::RefusesSize));
    desk.shows(&[("a", HALF), ("late", "957,10 1200x700")]);
}

#[test]
fn of_two_tiles_that_overlap_the_one_in_front_is_on_top() {
    let mut desk = Desk::on(WIDE);
    desk.open("a");
    desk.open_app("stubborn", stubborn());
    desk.open("b");
    assert!(desk.over("b", "stubborn"));
    desk.to("stubborn");
    assert!(desk.over("stubborn", "b"));
    // With a in front the one used last of the two stays on top.
    desk.to("a");
    assert!(desk.over("stubborn", "b"));
}

#[test]
fn one_that_has_only_one_size_floats_until_it_is_made_a_tile() {
    let mut desk = Desk::on(WIDE);
    desk.open("a");
    desk.open("b");
    let mut fixed = app("fixed");
    fixed.seen.fixed = true;
    (fixed.least, fixed.most) = ((496, 298), (496, 298));
    fixed.seen.rect = Rect::new(234, 234, 496, 298);
    desk.open_app("fixed", fixed);
    let window = desk.wins["fixed"];
    desk.shows(&[("a", HALF), ("b", RIGHT)]);
    // It becomes a tile where the mouse is.
    desk.rig.mouse(1400, 200);
    assert_eq!(desk.rig.state_of(window), WindowState::Floating);
    assert_eq!(desk.rig.rect(window).size(), (496, 298));

    desk.rig.ask(Ask::Float { window, on: false });
    assert_eq!(desk.rig.state_of(window), WindowState::Tiled);
    desk.shows(&[("a", HALF), ("b", UPPER)]);
    desk.trade(Direction::Up);
    desk.shows(&[("a", HALF), ("b", LOWER)]);
}

#[test]
fn resizing_a_tile_moves_the_line_and_whoever_is_beyond_it_gives_way() {
    let mut desk = Desk::on(WIDE);
    for name in ["a", "b", "c"] {
        desk.open(name);
    }
    desk.shows(&[("a", HALF), ("b", UPPER), ("c", LOWER)]);
    // Omarchy calls -100 on y "shrink window up" and 100 "expand window down", and the same
    // two on x "expand window left" and "shrink window left": less than zero moves the line
    // up or left, more than zero down or right, whichever side of it the window is on.
    desk.resize("c", 0, -100);
    desk.shows(&[
        ("a", HALF),
        ("b", "957,10 958x401"),
        ("c", "957,414 958x601"),
    ]);
    desk.resize("c", 0, 200);
    desk.shows(&[
        ("a", HALF),
        ("b", "957,10 958x601"),
        ("c", "957,614 958x401"),
    ]);
    desk.resize("b", 0, -200);
    desk.resize("c", 100, 0);
    desk.shows(&[
        ("a", "3,10 1058x1005"),
        ("b", "1057,10 858x401"),
        ("c", "1057,414 858x601"),
    ]);
    desk.resize("c", -100, 0);
    desk.to("a");
    desk.resize("a", 200, 0);
    let before = [
        ("a", "3,10 1158x1005"),
        ("b", "1157,10 758x401"),
        ("c", "1157,414 758x601"),
    ];
    desk.shows(&before);

    // Two that trade places leave every size as it is.
    desk.trade(Direction::Right);
    let [a, b, c] = before.map(|(_, place)| place);
    desk.shows(&[("a", c), ("b", b), ("c", a)]);
    desk.trade(Direction::Left);
    desk.shows(&before);
    // So does turning a split.
    let split = Ask::ToggleSplit(desk.wins["b"]);
    desk.rig.ask(split.clone());
    desk.shows(&[
        ("a", a),
        ("b", "1157,10 307x1005"),
        ("c", "1460,10 455x1005"),
    ]);
    desk.rig.ask(split);
    desk.shows(&before);
}

/// Lower than it is wide in every half, so that all windows stand beside each other.
const LOW: &[(i32, i32, i32)] = &[(0, 1918, 799)];

/// Measured on Hyprland 0.57.2: the line that moves is that of the first split on the
/// axis, going up from the window, whichever half the window is in.
#[test]
fn the_line_that_moves_is_the_one_of_the_first_split_going_up() {
    let mut desk = Desk::on(LOW);
    for name in ["a", "b", "c"] {
        desk.open(name);
    }
    // a | (b | c)
    let there = desk.across(["a", "b", "c"]);
    let [a, b, c] = there;
    desk.resize("b", 100, 0);
    let right = [a, (b.0, b.1 + 100), (c.0 + 100, c.1 - 100)];
    assert_eq!(desk.across(["a", "b", "c"]), right);
    desk.resize("b", -100, 0);
    assert_eq!(desk.across(["a", "b", "c"]), there);
    desk.resize("b", -100, 0);
    let left = [a, (b.0, b.1 - 100), (c.0 - 100, c.1 + 100)];
    assert_eq!(desk.across(["a", "b", "c"]), left);
}

#[test]
fn what_is_beyond_the_line_shares_the_change_as_it_shares_its_room() {
    let mut desk = Desk::on(LOW);
    desk.open("a");
    desk.open("b");
    desk.to("a");
    desk.open("d");
    // (a | d) | b
    let there = desk.across(["a", "d", "b"]);
    let [a, d, b] = there;
    desk.resize("d", 100, 0);
    let inner = [(a.0, a.1 + 100), (d.0 + 100, d.1 - 100), b];
    assert_eq!(desk.across(["a", "d", "b"]), inner);
    desk.resize("d", -100, 0);
    assert_eq!(desk.across(["a", "d", "b"]), there);
    desk.resize("b", 100, 0);
    let outer = [
        (a.0, a.1 + 50),
        (d.0 + 50, d.1 + 50),
        (b.0 + 100, b.1 - 100),
    ];
    assert_eq!(desk.across(["a", "d", "b"]), outer);
}

#[test]
fn at_the_edge_of_the_screen_it_is_the_same_line_and_without_one_nothing_moves() {
    let mut desk = Desk::on(LOW);
    desk.open("a");
    let alone = desk.across(["a"]);
    desk.resize("a", 100, 100);
    assert_eq!(desk.across(["a"]), alone);

    desk.open("b");
    let there = desk.across(["a", "b"]);
    let [a, b] = there;
    for name in ["a", "b"] {
        for by in [100, -100] {
            desk.resize(name, by, 0);
            let moved = [(a.0, a.1 + by), (b.0 + by, b.1 - by)];
            assert_eq!(desk.across(["a", "b"]), moved, "{name} {by}");
            desk.resize(name, -by, 0);
        }
        // No line lies that way.
        let place = desk.place(name);
        desk.resize(name, 0, 100);
        assert_eq!(desk.place(name), place);
    }
}

#[test]
fn two_windows_trade_places_across_monitors() {
    let mut desk = Desk::on(&[(0, 958, 1066), (958, 640, 1066)]);
    desk.open("a");
    desk.open("b");
    desk.rig.ask(Ask::FocusMonitor(MonitorId(2)));
    desk.open("e");
    let (a, b, e) = ("3,10 952x501", "3,514 952x501", "961,10 634x1005");
    desk.shows(&[("a", a), ("b", b), ("e", e)]);
    desk.to("b");
    desk.trade(Direction::Right);
    desk.shows(&[("a", a), ("b", e), ("e", b)]);
    let front = Foreground::Known(Focus::Win(desk.wins["b"]));
    assert_eq!(desk.rig.fake().foreground(), front);
}

#[test]
fn a_window_goes_from_the_left_monitor_to_the_right_one_in_three_steps() {
    let mut desk = Desk::on(&[(0, 300, 480), (300, 960, 400), (1260, 640, 720)]);
    desk.open("d");
    desk.rig.ask(Ask::FocusMonitor(MonitorId(2)));
    desk.open("a");
    desk.open("b");
    desk.rig.ask(Ask::FocusMonitor(MonitorId(3)));
    desk.open("e");
    let spots = [
        "3,10 294x467",
        "303,10 479x387",
        "778,10 479x387",
        "1263,10 634x707",
    ];
    let shows = |desk: &Desk, names: [&str; 4]| {
        let expected: Vec<(&str, &str)> = names.into_iter().zip(spots).collect();
        desk.shows(&expected);
    };
    shows(&desk, ["d", "a", "b", "e"]);
    desk.to("b");
    desk.trade(Direction::Right);
    shows(&desk, ["d", "a", "e", "b"]);
    desk.trade(Direction::Left);
    shows(&desk, ["d", "a", "b", "e"]);
    desk.to("a");
    desk.trade(Direction::Left);
    shows(&desk, ["a", "d", "b", "e"]);
    desk.trade(Direction::Right);
    shows(&desk, ["d", "a", "b", "e"]);
    desk.to("d");
    for _ in 0..3 {
        desk.trade(Direction::Right);
    }
    shows(&desk, ["a", "b", "e", "d"]);
}
