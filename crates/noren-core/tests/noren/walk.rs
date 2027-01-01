//! Long walks of random requests and events. The rig checks the rules after every
//! one of them, and that the desk settles as wanted.

use crate::edges::{ACTIVE, INACTIVE, look};
use crate::profile::{listen, odd};
use crate::rig::{Rig, app, monitor};
use noren_core::fake::App;
use noren_core::{
    Ask, Call, Direction, Focus, Foreground, MonitorId, MonitorView, Outline, Reason, Rect, Style,
    View, WinId, WindowState, WindowView, Wish, Wished,
};
use std::collections::{BTreeMap, BTreeSet};

/// A small generator, so that a seed is all it takes to walk the same way again.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> Option<T> {
        let sides = from.len().max(1) as u64;
        from.get(self.roll(sides) as usize).cloned()
    }
}

fn ask(dice: &mut Dice, windows: &[WinId]) -> Option<Ask> {
    let names = ["1", "2", "3", "11", "special:pad", "special:qconsole"];
    let sides = [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ];
    let workspace = dice.pick(&names)?.to_owned();
    let direction = dice.pick(&sides)?;
    let monitor = MonitorId(1 + dice.roll(3) as u32);
    let on = dice.roll(2) == 0;
    let (x, y) = (dice.roll(4000) as i32, dice.roll(1000) as i32);
    let general = [
        Ask::FocusDirection(direction),
        Ask::FocusMonitor(monitor),
        Ask::FocusWorkspace(workspace.clone()),
        // By a roll that was made anyway, so that a seed goes on being the walk it was.
        match on {
            true => Ask::ShowWorkspace {
                workspace: workspace.clone(),
                monitor,
            },
            false => Ask::MoveWorkspaceToMonitor {
                workspace: workspace.clone(),
                monitor,
            },
        },
        Ask::RenameWorkspace {
            from: workspace.clone(),
            to: "7".into(),
        },
        Ask::KeepPainting {
            workspace: workspace.clone(),
            on,
        },
    ];
    let Some(window) = dice.pick(windows).filter(|_| dice.roll(3) > 0) else {
        return dice.pick(&general);
    };
    dice.pick(&[
        Ask::FocusWindow(window),
        match on {
            true => Ask::FollowTo { window, workspace },
            false => Ask::MoveToWorkspace { window, workspace },
        },
        Ask::MoveDirection { window, direction },
        Ask::Close(window),
        Ask::Float { window, on },
        Ask::Float { window, on: false },
        Ask::Fullscreen {
            window,
            maximized: on,
        },
        Ask::LeaveFullscreen(window),
        Ask::MoveTo { window, x, y },
        Ask::ResizeTo {
            window,
            w: 200 + x / 4,
            h: 200 + y / 2,
        },
        Ask::ResizeBy {
            window,
            w: x / 10 - 200,
            h: y / 5 - 100,
        },
        // By rolls that were made anyway, as above.
        match x % 2 == 0 {
            true => Ask::Pin { window, on },
            false => Ask::Center(window),
        },
        Ask::ToggleSplit(window),
        Ask::Raise { window, top: on },
    ])
}

/// Something the user or an app does without asking us.
fn event(dice: &mut Dice, rig: &mut Rig, windows: &[WinId]) {
    let Some(win) = dice.pick(windows) else {
        return;
    };
    let kind = dice.roll(10);
    println!("event {kind} {win:?}");
    if kind == 2 || kind == 3 {
        // A real desk is looked at after every change, so what the user picks is seen
        // to be another window than the one before.
        rig.step();
        if !rig.fake().is_open(win) {
            return;
        }
    }
    match kind {
        0 => rig.desk_mut().quit(win),
        1 => rig.desk_mut().minimize(win),
        2 | 3 => {
            rig.desk_mut().activate(win);
            if win.0.is_multiple_of(2) {
                // Nobody heard it, and somebody asks for something before the next look.
                if rig.noren.mind().front(rig.now, &[win.0.into()], |_| true) {
                    assert_eq!(rig.noren.core().foreground(), rig.fake().foreground());
                }
            }
        }
        4 => rig.desk_mut().raise(win),
        5 => rig.desk_mut().show_desktop_twice(),
        6 => rig.desk_mut().moves(win, Rect::new(700, 300, 500, 400)),
        9 => {
            let (how, desk) = (dice.roll(4), rig.desk_mut());
            desk.no_focus = how % 2 == 0;
            // It says yes and does nothing, and our key may help or not.
            (desk.empty_yes, desk.no_key) = (how == 1, dice.0 & 64 == 0);
        }
        7 => {
            let owner = rig.fake().is_open(win).then_some(win);
            let mut dialog = app("dialog");
            dialog.seen.owner = owner;
            // It is of the same program.
            if let Some(owner) = owner.map(|win| rig.desk_mut().app(win)) {
                (dialog.denied, dialog.seen.elevated) = (owner.denied, owner.seen.elevated);
            }
            dialog.seen.modal = dice.roll(2) == 0;
            rig.desk_mut().open(dialog);
        }
        _ => {
            let all = [monitor("1", 0), monitor("2", 1920), monitor("3", 3840)];
            let kept = dice.roll(8);
            let set = all.into_iter().enumerate();
            let set = set.filter(|(at, _)| kept & (1 << at) != 0);
            let set: Vec<_> = set.map(|(_, monitor)| monitor).collect();
            let places: Vec<Rect> = set.iter().map(|monitor| monitor.rect).collect();
            let since = rig.now;
            rig.noren.changing(since);
            rig.desk_mut().screens(&places, dice.roll(2) == 0);
            for _ in 0..dice.roll(4) {
                rig.pass(dice.0 % 40);
            }
            rig.noren.monitors(rig.now, since, set);
        }
    }
}

/// The shell opens or closes a menu, nobody is in front for a moment, or the mouse moves.
fn shell(dice: &mut Dice, rig: &mut Rig) {
    match dice.roll(8) {
        0 => rig.desk_mut().look_away(),
        1 | 2 => rig.desk_mut().look_back(),
        3 => rig.desk_mut().blink(),
        4 => rig.desk_mut().gap = dice.roll(3) > 0,
        5 | 6 => {
            let (x, y) = (dice.roll(5760) as i32, dice.roll(1080) as i32);
            rig.step();
            // As that look found it, which is all there is to go by.
            let front = rig.noren.core().foreground();
            println!("mouse {x} {y} {front:?}");
            let open = |rig: &Rig| {
                let mut view = rig.view();
                // The mouse makes its monitor the active one whoever is in front, and an empty desk
                // that is asked for is that one's.
                view.focused_monitor = None;
                let asked = rig.noren.core().awaiting();
                let empty = asked.map(|on| matches!(on, Focus::Empty(_)));
                (view, empty, asked.filter(|_| empty == Some(false)))
            };
            let before = open(rig);
            rig.mouse(x, y);
            if matches!(front, Foreground::Other(_)) && !rig.noren.core().carries() {
                assert_eq!(open(rig), before, "a menu lost the keyboard to the mouse");
            }
        }
        _ => {
            // The button in some window's title bar.
            let all: Vec<WinId> = rig.view().windows.iter().map(|w| w.win).collect();
            let all: Vec<WinId> = all.into_iter().filter(|w| rig.fake().is_open(*w)).collect();
            if let Some(win) = dice.pick(&all) {
                let on = !rig.desk_mut().app(win).seen.maximized;
                println!("maximise {win:?} {on}");
                // Windows does it on the monitor that the window is on.
                let rect = rig.rect(win);
                let monitors = rig.view().monitors;
                let middle = (rect.x + rect.w / 2, rect.y + rect.h / 2);
                let its = monitors
                    .iter()
                    .find(|m| m.rect.contains(middle.0, middle.1));
                let work = its.or(monitors.first()).map_or(rect, |m| m.work);
                if on {
                    // Or its program does it.
                    if dice.roll(4) > 0 {
                        rig.press(win);
                    }
                    rig.desk_mut().maximize(win, work);
                } else {
                    let small = Rect::new(work.x + 500, 200, 600, 500);
                    rig.desk_mut().restore(win, small);
                }
            }
        }
    }
}

/// The user takes a window up with Super and the button, goes about with it and puts it down. When
/// Super is up first nobody says where that was.
fn carry(dice: &mut Dice, rig: &mut Rig) {
    let at = (dice.roll(5760) as i32, dice.roll(1080) as i32);
    let monitors = rig.view().monitors;
    if !monitors.is_empty() && !monitors.iter().any(|m| m.rect.contains(at.0, at.1)) {
        return; // The mouse is on a screen.
    }
    let carries = rig.noren.core().carries();
    let ask = match (carries, dice.roll(3)) {
        (false, _) => Ask::PickUp { at, button: None },
        (true, 0) => {
            println!("it goes to {at:?}");
            rig.mouse(at.0, at.1);
            return;
        }
        (true, 1) => Ask::PutDown {
            button: None,
            at: None,
        },
        (true, _) => Ask::PutDown {
            button: None,
            at: Some(at),
        },
    };
    println!("{ask:?}");
    rig.say(ask).unwrap();
}

/// The user drags a window by its title bar or its border, or an app moves its own along with the
/// mouse. Something else may happen before they let go.
fn drag(dice: &mut Dice, rig: &mut Rig, wild: bool) {
    let all: Vec<WinId> = rig.view().windows.iter().map(|w| w.win).collect();
    let there = |win: &WinId| rig.fake().is_open(*win) && rig.fake().on_screen(*win);
    let all = all.into_iter().filter(there);
    let Some(win) = dice.pick(&all.collect::<Vec<_>>()) else {
        return;
    };
    let was = rig.rect(win);
    println!("{win:?} is dragged");
    rig.desk_mut().grab(win, true);
    for _ in 0..=dice.roll(3) {
        let (x, y) = (dice.roll(5760) as i32, dice.roll(1080) as i32);
        if !rig.fake().is_open(win) {
            return;
        }
        let to = match dice.roll(5) {
            0 => Rect::new(was.x, was.y, was.w + 60, was.h),
            _ => Rect::new(x - 200, y - 10, was.w, was.h),
        };
        println!("to {to:?}, the mouse to {x},{y}");
        rig.desk_mut().moves(win, to);
        rig.mouse(x, y);
        rig.pass(dice.0 % 40);
        if dice.roll(4) == 0 {
            turn(dice, rig, wild);
        }
    }
    if rig.fake().is_open(win) {
        println!("and let go");
        rig.desk_mut().grab(win, false);
    }
}

/// A game comes, over a whole monitor, or makes itself a dot, or is big again.
fn a_game(dice: &mut Dice, rig: &mut Rig) {
    let over = Rect::new(dice.roll(3) as i32 * 1920, 0, 1920, 1080);
    let all: Vec<WinId> = rig.view().windows.iter().map(|w| w.win).collect();
    let is_game = |win: &WinId| rig.fake().is_open(*win) && rig.window(*win).class == "game".into();
    let there: Vec<WinId> = all.into_iter().filter(is_game).collect();
    match dice.roll(3) {
        0 if there.len() < 2 => {
            let mut game = app("game");
            (game.seen.rect, game.seen.framed) = (over, false);
            (game.seen.on_top, game.seen.process) = (dice.roll(2) == 0, 7);
            println!("a game over {over:?}");
            rig.desk_mut().open(game);
        }
        how => {
            if let Some(game) = dice.pick(&there) {
                let to = if how == 1 {
                    Rect::new(over.x, 0, 1, 1)
                } else {
                    over
                };
                println!("{game:?} goes to {to:?}");
                rig.desk_mut().moves(game, to);
            }
        }
    }
}

/// The shell opens or closes a surface of its own, or has it want something else.
fn surface(dice: &mut Dice, rig: &mut Rig) {
    let name = dice.pick(&["menu", "panel"]).expect("two of them");
    let wishes = [None, Some(Wish::OnDemand), Some(Wish::Exclusive)];
    let wish = dice.pick(&wishes).expect("three of them");
    let there = rig.fake().has_panel(name);
    match dice.roll(4) {
        0 if !there => {
            println!("{name} opens: {wish:?}");
            let rect = Rect::new(1920 * dice.roll(3) as i32, 0, 1920, 1080);
            rig.desk_mut().panel_opens(name, wish, rect);
        }
        1 if there => {
            println!("{name} wants: {wish:?}");
            rig.desk_mut().panel_wants(name, wish);
        }
        2 if there => {
            println!("{name} closes");
            rig.desk_mut().panel_closes(name);
        }
        _ => {}
    }
}

/// An app that has one bad habit, or none.
fn any_app(dice: &mut Dice) -> App {
    let mut app = app("app");
    match dice.roll(10) {
        8 => app.insists = Some((900, 700)),
        0 => app.pushy = true,
        1 => app.stubborn = Some(Rect::new(300, 200, 700, 500)),
        2 => app.least = (900, 700),
        3 => app.most = (500, 400),
        4 => app.denied = true,
        5 => app.seen.elevated = true,
        6 => app.seen.on_top = true,
        7 => app.asks_first = true,
        _ => {}
    }
    app
}

#[test]
fn the_rules_hold_whatever_happens() {
    walk(&[84, 114, 160, 333, 934, 961, 1703], false, false);
    walk(&[1, 2, 3, 4, 276, 315, 1491, 2731], false, true);
}

#[test]
fn an_exclusive_surface_has_the_keyboard_whatever_happens() {
    under_surfaces(&[1, 2, 3, 4, 5, 6, 1772], false);
    under_surfaces(&[1, 2, 3, 4, 1859, 2370], true);
}

#[test]
fn it_goes_quiet_whatever_the_apps_do() {
    walk(&[2, 4, 5, 14, 80, 84, 94, 342, 697, 3027], true, false);
    walk(
        &[
            1, 2, 3, 4, 100, 231, 388, 463, 541, 2084, 2454, 2894, 709841,
        ],
        true,
        true,
    );
}

#[test]
fn a_moment_with_nobody_in_front_changes_nothing() {
    for seed in 1..5 {
        println!("seed {seed}");
        assert_eq!(tale(seed, true), tale(seed, false));
    }
}

#[test]
fn whom_windows_puts_in_front_for_a_closed_window_changes_nothing() {
    for seed in 1..5 {
        println!("seed {seed}");
        assert_eq!(views(seed, true), views(seed, false));
    }
}

/// What the stand-in sees and which focus calls are made on a walk whose every step is
/// waited for, with or without a moment after each focus call when nobody is in front. A call
/// made twice counts once: when the one that was in front has closed, nobody can tell whether
/// Windows still knows of it.
fn tale(seed: u64, gap: bool) -> Vec<(View, Vec<Focus>)> {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
    let mut rig = three_monitors();
    rig.desk_mut().gap = gap;
    let turns = (0..150).map(|_| {
        turn(&mut dice, &mut rig, false);
        rig.settle();
        let mut calls = rig.focus_calls();
        calls.dedup();
        (rig.view(), calls)
    });
    turns.collect()
}

/// What the stand-in sees on the same walk, where Windows puts somebody in front for a window
/// that has closed or was minimised when we have asked for another already, or at once.
fn views(seed: u64, late: bool) -> Vec<View> {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
    let mut rig = three_monitors();
    rig.desk_mut().picks_late = late;
    let turns = (0..150).map(|_| {
        turn(&mut dice, &mut rig, false);
        rig.settle();
        rig.view()
    });
    turns.collect()
}

#[test]
fn it_starts_well_in_whatever_order_it_hears_of_things() {
    (1..60).for_each(begin);
}

/// Noren starts on a desk with windows on it, and the look, the rules and what they ask
/// for come in any order and at any time, or not at all.
fn begin(seed: u64) {
    println!("start {seed}");
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
    let mut rig = Rig::unstarted();
    let windows: Vec<WinId> = (0..dice.roll(6))
        .map(|_| {
            let mut app = app("app");
            app.seen.rect.x += dice.roll(3) as i32 * 1920;
            rig.desk_mut().open(app)
        })
        .collect();
    let set = vec![monitor("1", 0), monitor("2", 1920), monitor("3", 3840)];
    rig.noren.monitors(rig.now, rig.now, set.clone());
    rig.step();
    let end = rig.now + 15_000;
    let (mut known, mut opened) = (false, false);
    while rig.now < end {
        match dice.roll(12) {
            0 if !known => {
                known = true;
                let off = dice.roll(4);
                let disabled: Vec<String> = (off > 0)
                    .then(|| format!("Acme {off}"))
                    .into_iter()
                    .collect();
                println!("look without {disabled:?}");
                let left = set.iter().filter(|m| !m.begins_with(&disabled));
                let left: Vec<_> = left.cloned().collect();
                rig.say(Ask::Style(Style {
                    disabled,
                    ..Style::default()
                }))
                .unwrap();
                rig.noren.monitors(rig.now, rig.now, left);
            }
            1..=4 => {
                if let Some(win) = dice.pick(&windows) {
                    println!("admit {win:?}");
                    rig.say(Ask::Admit(win)).unwrap();
                }
            }
            5 | 6 => {
                if let Some(ask) = ask(&mut dice, &[]) {
                    println!("{ask:?}");
                    let _ = rig.say(ask);
                }
            }
            7 if dice.roll(5) == 0 => {
                println!("open");
                opened = true;
                rig.desk_mut().open(app("late"));
            }
            _ => {}
        }
        if !known && !opened {
            let calls = rig.fake().calls.iter();
            let touched = calls.filter(|call| !matches!(call, Call::Focus(_) | Call::Insist(_)));
            assert_eq!(touched.count(), 0, "{:?}", rig.fake().calls);
        }
        rig.pass(dice.roll(90));
    }
    if !known {
        rig.say(Ask::Style(Style::default())).unwrap();
    }
    rig.admits = true;
    rig.settle();
    assert!(rig.view().windows.iter().all(|w| w.placed));
}

/// The front window has the active colour. Fullscreen windows have a black edge.
/// All are square. A game has none, and nothing changes beneath one.
fn have_their_edges(rig: &mut Rig) {
    if rig.noren.core().shaken() {
        return; // There is no monitor to see them on.
    }
    let view = rig.view();
    let front = rig.noren.core().foreground();
    for w in view.windows.iter().filter(|w| w.placed) {
        let left_alone = matches!(
            w.unmanaged,
            Some(Reason::Elevated | Reason::Theirs | Reason::AlwaysOnTop)
        );
        let denied = rig.desk_mut().app(w.win).denied;
        if denied || left_alone || rig.is_let_out(&view, &w.workspace) {
            continue;
        }
        let (line, square) = rig.fake().edges[&w.win];
        if w.state == WindowState::Fullscreen {
            assert_eq!(line, Outline::Of([0; 3]), "{w:?}");
        } else if let Foreground::Known(on) = front {
            let active = on == Focus::Win(w.win);
            assert_eq!(line, if active { ACTIVE } else { INACTIVE }, "{w:?}");
        }
        assert!(square, "{w:?}");
    }
}

/// If we were killed now, the next one of us would have it all as it is.
/// Only a workspace whose monitor is away can have another number, its own again.
fn comes_back(rig: &Rig, look: Style) {
    let old = rig.view();
    if old.monitors.is_empty() {
        return;
    }
    let all = [monitor("1", 0), monitor("2", 1920), monitor("3", 3840)];
    let there = |device: &String| old.monitors.iter().find(|m| m.device == *device);
    let monitors = all.into_iter().filter(|m| there(&m.device).is_some());
    let rig = rig.again(monitors.collect(), look);
    let new = rig.view();
    let windows = &old.windows;
    let up = |w: &&WindowView| w.state != WindowState::Minimized;
    let mut names: BTreeMap<&str, &str> = BTreeMap::new();
    // One in the dock that was typed into comes out of it if Windows gives the keyboard to no other.
    let dock = "special:minimized";
    let open = |m: &MonitorView| m.special.as_deref() == Some(dock);
    let typed_into = old.monitors.iter().any(open);
    for old in &old.windows {
        if typed_into && old.workspace == dock {
            continue;
        }
        // There can be more of them now: dialogs come back with a window that was minimised.
        let new = new.windows.iter().find(|new| new.win == old.win);
        let new = new.expect("the same window");
        let name = names.entry(&old.workspace).or_insert(&new.workspace);
        assert_eq!(*name, new.workspace, "{old:?}");
        assert_eq!(old.pinned, new.pinned, "{old:?}");
        // Only one that had the keyboard can go on filling the screen over it.
        let fills = |state| matches!(state, WindowState::Fullscreen | WindowState::Maximized);
        if !fills(old.state) {
            assert_eq!(
                old.state,
                new.state,
                "{old:?} {new:?} {:?}",
                rig.fake().calls
            );
        }
    }
    let changed = names.iter().any(|(old, new)| old != new);
    assert!(old.monitors.len() < 3 || !changed, "{names:?}");
    let apart: BTreeSet<&&str> = names.values().collect();
    assert_eq!(apart.len(), names.len(), "two have become one: {names:?}");
    let shown = |name: &String| old.monitors.iter().any(|m| m.displayed == *name);
    for old in &old.monitors {
        let new = new.monitors.iter().find(|new| new.device == old.device);
        // One that floats can lie on another monitor than its workspace. With no tile there nothing
        // says which that was, so it is shown where the window lies, and what was there is not.
        let floats = |w: &WindowView| up(&w) && w.state == WindowState::Floating;
        // They stand side by side.
        let guest = |w: &WindowView| {
            let there = (old.rect.x..old.rect.right()).contains(&(w.rect.x + w.rect.w / 2));
            floats(w) && there && shown(&w.workspace) && w.workspace != old.displayed
        };
        if windows.iter().any(guest) {
            continue;
        }
        let tile = |w: &WindowView| up(&w) && w.state != WindowState::Floating;
        if windows
            .iter()
            .any(|w| tile(w) && w.workspace == old.displayed)
        {
            let displayed = &new.expect("the same").displayed;
            assert_eq!(displayed, names[&*old.displayed]);
        }
    }
}

fn three_monitors() -> Rig {
    Rig::on(vec![
        monitor("1", 0),
        monitor("2", 1920),
        monitor("3", 3840),
    ])
}

/// One thing that somebody does.
fn turn(dice: &mut Dice, rig: &mut Rig, wild: bool) {
    let listed = rig.view().windows.into_iter().map(|w| w.win);
    // One that has just closed is listed until the next look.
    let windows: Vec<WinId> = listed.filter(|win| rig.fake().is_open(*win)).collect();
    match dice.roll(10) {
        0 | 1 if windows.len() < 9 => {
            println!("open");
            let new = if wild { any_app(dice) } else { app("app") };
            rig.desk_mut().open(new);
        }
        2 | 3 => event(dice, rig, &windows),
        4 if wild && dice.roll(3) == 0 => {
            if let Some(win) = dice.pick(&windows) {
                let on = dice.roll(3) > 0;
                println!("answers {win:?} {on}");
                rig.desk_mut().answers(win, on);
            }
        }
        _ => {
            if let Some(ask) = ask(dice, &windows) {
                println!("{ask:?}");
                // Some of it makes no sense, and must then do nothing.
                let _ = rig.hold(ask);
            }
        }
    }
}

/// For after a change to the core, the reconciler or the runner:
/// `cargo test -p noren-core --release --offline -- --ignored`.
#[test]
#[ignore = "takes minutes, and a release build"]
fn thousands_of_others() {
    let seeds: Vec<u64> = (1..3000).collect();
    let seeds = seeds.as_slice();
    std::thread::scope(|scope| {
        for (wild, menus) in [(false, false), (false, true), (true, false), (true, true)] {
            scope.spawn(move || walk(seeds, wild, menus));
        }
        for rough in [false, true] {
            scope.spawn(move || under_surfaces(seeds, rough));
        }
        scope.spawn(|| (1..5000).for_each(begin));
        scope.spawn(|| {
            for seed in 1..500 {
                // A window comes back with two dialogs, one that had the keyboard and one that
                // opened meanwhile. Which of them has it then goes by which Windows shows first.
                assert!(
                    tale(seed, true) == tale(seed, false) || seed == 231,
                    "{seed}"
                );
                assert_eq!(views(seed, true), views(seed, false), "{seed}");
            }
        });
    });
}

/// It is open, and its workspace is on screen with no special one over it.
fn is_on_top(rig: &Rig, win: WinId) -> bool {
    let view = rig.view();
    let window = view.windows.iter().find(|w| w.win == win);
    window.is_some_and(|w| {
        let there = |m: &MonitorView| m.special.as_ref().unwrap_or(&m.displayed) == &w.workspace;
        w.state != WindowState::Minimized && view.monitors.iter().any(there)
    })
}

/// A walk on which the shell has surfaces of its own that want the keyboard. While one wants it
/// for itself alone no other window becomes the active one, whoever asks, as long as the active
/// one is on screen.
///
/// On a `rough` one Windows refuses the keyboard as on any other walk, several things happen to
/// the surfaces between two looks, a new one can have the number of an old one, and the user
/// opens Start as one goes.
fn under_surfaces(seeds: &[u64], rough: bool) {
    for &seed in seeds {
        println!("seed {seed} {rough}");
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let mut shell = Dice(dice.0.rotate_left(32));
        let mut start = Dice(dice.0.rotate_left(16));
        let mut rig = three_monitors();
        let mut active: Option<WinId> = None;
        rig.desk_mut().reuses = rough;
        for _ in 0..150 {
            turn(&mut dice, &mut rig, false);
            active = active.filter(|win| is_on_top(&rig, *win));
            for _ in 0..if rough { shell.roll(4) } else { 1 } {
                surface(&mut shell, &mut rig);
            }
            let desk = rig.desk_mut();
            if !rough {
                (desk.no_focus, desk.empty_yes, desk.no_key) = (false, false, false);
            }
            let refuses = desk.no_focus || desk.empty_yes;
            desk.pointer = (shell.roll(5760) as i32, shell.roll(1080) as i32);
            // One that Windows has refused stops nobody.
            let refused = !rig.view().refused.is_empty();
            let alone = rig.fake().has_exclusive() && !refused && !refuses;
            if !alone {
                active = None;
            }
            if dice.roll(3) == 0 {
                rig.pass(dice.0 % 40);
                active = active.filter(|win| is_on_top(&rig, *win));
                continue;
            }
            rig.settle();
            active = active.filter(|win| is_on_top(&rig, *win));
            let view = rig.view();
            if active.is_some() && view.refused.is_empty() {
                assert_eq!(rig.focused(), active);
            }
            // Only a wish that stands has been refused, and the shell is told of no other.
            let stand = ["menu", "panel"].map(|name| rig.fake().wished(name));
            let stands = |on: &Wished| stand.contains(&Some(*on)) && on.number != 0;
            assert!(view.refused.iter().all(stands), "{:?}", view.refused);
            // The one that keeps the keyboard from everybody has it.
            let theirs = matches!(
                rig.fake().foreground(),
                Foreground::Other(_) | Foreground::Desktop
            );
            if view.keys_kept && !theirs && !rig.noren.core().shaken() {
                let front = rig.fake().foreground();
                assert!(
                    matches!(front, Foreground::Known(Focus::Panel(_))),
                    "{front:?}"
                );
            }
            // Nobody is asked for anything until the monitors have settled.
            let quiet = alone && !rig.noren.core().shaken();
            active = rig.focused().filter(|_| quiet);
            // Windows takes a dialog off the screen with its window, for a moment when a monitor
            // goes, and it is not the active one then.
            let owned = |win: &WinId| rig.fake().owner_of(*win).is_some();
            active = active.filter(|win| !owned(win));
            if rough && start.roll(4) == 0 {
                start_opens(&mut start, &mut rig);
                active = None;
            }
        }
    }
}

/// While Start is in front nobody takes the keyboard from it, whatever goes in the same moment.
fn start_opens(dice: &mut Dice, rig: &mut Rig) {
    println!("Start opens");
    for name in ["menu", "panel"] {
        if rig.fake().has_panel(name) && dice.roll(2) == 0 {
            println!("{name} closes");
            rig.desk_mut().panel_closes(name);
        }
    }
    if dice.roll(3) == 0 {
        rig.desk_mut().open_behind(app("app"));
    }
    rig.desk_mut().look_away();
    rig.forget_calls();
    rig.settle();
    rig.mouse(dice.roll(5760) as i32, dice.roll(1080) as i32);
    rig.settle();
    let asked = rig.fake().calls.iter();
    let asked = asked.filter(|call| matches!(call, Call::Focus(_) | Call::Insist(_)));
    assert_eq!(asked.collect::<Vec<_>>(), Vec::<&Call>::new());
    // It closes, and Windows says so at once or leaves it in front.
    if dice.roll(2) == 0 {
        rig.desk_mut().is_in_sight(false);
        rig.settle();
        let front = rig.fake().foreground();
        let deaf = rig.view().keys_kept && rig.fake().is_left_in_front();
        let nobody = deaf && !rig.noren.core().shaken();
        assert!(!nobody, "{front:?}");
    }
    rig.desk_mut().look_back();
    rig.settle();
}

/// Each of these seeds has found a fault.
///
/// With `menus` the shell and the mouse walk along, on dice of their own.
fn walk(seeds: &[u64], wild: bool, menus: bool) {
    for &seed in seeds {
        println!("seed {seed}");
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let mut others = Dice(dice.0.rotate_left(32));
        let mut wallpaper = Dice(dice.0.rotate_left(16));
        let mut games = Dice(dice.0.rotate_left(48));
        let mut hands = Dice(dice.0.rotate_left(8));
        let mut bars = Dice(dice.0.rotate_left(24));
        let mut rig = three_monitors();
        // Windows can keep any order here. One that is given up on is a fault of ours.
        let lines = listen(&mut rig);
        rig.desk_mut().backwards = seed % 2 == 0;
        rig.tiles_fill = !wild;
        rig.ask(Ask::Style(Style {
            follow_mouse: menus,
            jumps: menus,
            jumps_on_switch: menus,
            takes_over: menus,
            ..look()
        }));
        for _ in 0..150 {
            turn(&mut dice, &mut rig, wild);
            // Every other walk is without.
            if wild && seed % 2 == 0 && games.roll(8) == 0 {
                a_game(&mut games, &mut rig);
            }
            // Those that are without a game.
            if seed % 2 == 1 && bars.roll(8) == 0 {
                drag(&mut bars, &mut rig, wild);
            }
            if menus {
                shell(&mut others, &mut rig);
                if hands.roll(3) == 0 {
                    carry(&mut hands, &mut rig);
                }
            }
            if wallpaper.roll(7) == 0 {
                println!("the shell's wallpaper comes up");
                rig.desk_mut().wallpaper_comes_up();
            }
            for w in rig.view().windows {
                assert!(wild || w.unmanaged.is_none(), "nobody misbehaves: {w:?}");
            }
            // Sometimes the next thing happens before this one is done.
            if dice.roll(3) > 0 {
                rig.settle();
                have_their_edges(&mut rig);
            } else {
                rig.pass(dice.0 % 40);
            }
        }
        rig.settle();
        have_their_edges(&mut rig);
        let covered = odd(&lines)
            .into_iter()
            .find(|line| line.contains("covered"));
        assert_eq!(covered, None);
        if !wild {
            let follow_mouse = menus;
            let look = Style {
                follow_mouse,
                ..look()
            };
            comes_back(&rig, look);
        }
    }
}
