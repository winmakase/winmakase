//! One of us stops or is killed, and another starts on what is there. Nothing the user had
//! arranged changes for that.

use crate::rig::{A, B, Rig, app, monitor};
use crate::walk::Dice;
use noren_core::fake::{App, FakeDesk};
use noren_core::{
    Ask, Berth, Direction, Gaps, Heard, MonitorSeen, Nonsense, Odd, Rect, Settling, Spoiled, Spot,
    Style, Surface, WinId, WindowState,
};

const AGENT: &str = "special:agent";

/// Omarchy's gaps, and agents' windows float.
fn look() -> Style {
    Style {
        gaps: Gaps {
            between: 10,
            edges: [10; 4],
        },
        floating: vec![AGENT.into()],
        ..Style::default()
    }
}

fn two_monitors() -> Vec<MonitorSeen> {
    vec![monitor("1", 0), monitor("2", 1920)]
}

fn went(rig: &mut Rig, window: WinId, workspace: &str) {
    let workspace = workspace.into();
    rig.ask(Ask::MoveToWorkspace { window, workspace });
}

/// A Noren that starts on this desk, with the look above.
fn start(desk: FakeDesk, monitors: Vec<MonitorSeen>) -> Rig {
    let mut rig = Rig::unstarted();
    (rig.admits, rig.tiles_fill) = (true, false);
    *rig.desk_mut() = desk;
    rig.say(Ask::Style(look())).expect("a look");
    rig.start(monitors);
    rig
}

/// Each window's workspace, what it is there and its place, and whether it can be seen.
fn arranged(rig: &Rig) -> Vec<(WinId, String, WindowState, Rect, bool)> {
    let windows = rig.view().windows.into_iter();
    let all = windows.map(|w| {
        let seen = rig.fake().on_screen(w.win);
        (w.win, w.workspace, w.state, rig.rect(w.win), seen)
    });
    all.collect()
}

/// What each monitor shows, by the monitor's name.
fn shown(rig: &Rig) -> Vec<(String, String)> {
    let monitors = rig.view().monitors.into_iter();
    monitors.map(|m| (m.device, m.displayed)).collect()
}

/// Workspaces 1 and 3 on the first monitor, 3 shown, and 2 on the other. The tiles of 3 were
/// turned, traded and resized.
fn arrangement() -> Rig {
    let mut rig = start(FakeDesk::new(), two_monitors());
    for name in ["a", "b", "c"] {
        rig.open(name);
    }
    rig.ask(Ask::FocusMonitor(B));
    for name in ["d", "e"] {
        rig.open(name);
    }
    rig.ask(Ask::FocusMonitor(A));
    rig.ask(Ask::FocusWorkspace("3".into()));
    let four: Vec<WinId> = ["f", "g", "h", "i"].map(|name| rig.open(name)).to_vec();
    rig.ask(Ask::ToggleSplit(four[1]));
    rig.ask(Ask::MoveDirection {
        window: four[3],
        direction: Direction::Left,
    });
    let window = four[0];
    rig.ask(Ask::ResizeBy {
        window,
        w: 217,
        h: 0,
    });
    rig
}

#[test]
fn every_window_is_where_it_was_and_none_is_asked_for_much() {
    let old = arrangement();
    let mut new = old.again(two_monitors(), look());
    assert_eq!(arranged(&new), arranged(&old));
    assert_eq!(shown(&new), shown(&old));
    assert_eq!(new.focused(), old.focused());
    for w in new.view().windows {
        assert!(w.kept, "{w:?}");
        assert!(new.position_calls_for(w.win) <= 1, "{w:?}");
    }
    assert_eq!(new.fake().kept, 0, "it says that already");
    // And it goes on from there as the other would have. Which one was used last on a
    // workspace nobody sees is not known any more.
    let mut old = old;
    let hidden = old.view().windows[1].win;
    for rig in [&mut old, &mut new] {
        rig.ask(Ask::FocusWindow(hidden));
        rig.open("new");
    }
    let at = |rig: &Rig| {
        let all = arranged(rig).into_iter();
        all.map(|w| (w.0, w.1, w.3)).collect::<Vec<_>>()
    };
    assert_eq!(at(&new), at(&old));
}

#[test]
fn what_floats_or_fills_the_screen_does_so_again() {
    let mut old = arrangement();
    let windows: Vec<WinId> = old.view().windows.iter().map(|w| w.win).collect();
    old.ask(Ask::Float {
        window: windows[0],
        on: true,
    });
    for (window, maximized) in [(windows[3], false), (windows[6], true)] {
        old.ask(Ask::FocusWindow(window));
        old.ask(Ask::Fullscreen { window, maximized });
    }
    let new = old.again(two_monitors(), look());
    assert_eq!(arranged(&new), arranged(&old));
    let states = [0, 3, 6].map(|at| new.state_of(windows[at]));
    let expected = [
        WindowState::Floating,
        WindowState::Fullscreen,
        WindowState::Maximized,
    ];
    assert_eq!(states, expected);
}

/// The rules run on every window again at a start, and by then the user can have moved it.
#[test]
fn the_rules_do_not_undo_what_the_user_did_since() {
    let mut old = start(FakeDesk::new(), two_monitors());
    let [taken_out, agents] = ["taken out", "agent's"].map(|name| old.open(name));
    for win in [taken_out, agents] {
        went(&mut old, win, AGENT);
    }
    went(&mut old, taken_out, "1");
    assert_eq!(old.state_of(taken_out), WindowState::Tiled);

    let mut new = old.again(two_monitors(), look());
    let mut early = Rig::unstarted();
    early.tiles_fill = false;
    *early.desk_mut() = old.fake().after_us();
    early.noren.monitors(early.now, early.now, two_monitors());
    early.step();
    for window in [taken_out, agents] {
        assert_eq!(early.workspace_of(window), old.workspace_of(window));
        let workspace = AGENT.into();
        early
            .say(Ask::MoveToWorkspace { window, workspace })
            .unwrap();
        early.say(Ask::Float { window, on: true }).unwrap();
    }
    early.say(Ask::Style(look())).unwrap();
    early.admits = true;
    early.settle();
    for rig in [&mut new, &mut early] {
        assert_eq!(arranged(rig), arranged(&old));
        // One that floats only because it is there does not when it is taken out.
        went(rig, agents, "1");
        assert_eq!(rig.state_of(agents), WindowState::Tiled);
    }
}

#[test]
fn a_window_larger_than_its_tile_is_on_the_same_monitor_again() {
    // One monitor on its end, with a wide one beside it on either side.
    for portrait in [0, 3840] {
        let mut narrow = monitor("1", portrait);
        narrow.rect = Rect::new(portrait, 0, 1200, 1920);
        narrow.work = Rect::new(portrait, 40, 1200, 1880);
        let mut wide = monitor("2", if portrait == 0 { 1200 } else { 0 });
        (wide.rect.w, wide.rect.h) = (3840, 1600);
        (wide.work.w, wide.work.h) = (3840, 1560);
        let monitors = vec![narrow, wide];
        for (many, beside) in [(1, false), (2, false), (2, true)] {
            for least in [1250, 1400, 2500] {
                let mut old = Rig::on(monitors.clone());
                old.tiles_fill = false;
                old.ask(Ask::FocusMonitor(A));
                let open = |_| {
                    let mut app = app("app");
                    app.least = (least, 100);
                    old.open_app(app)
                };
                let windows: Vec<WinId> = (0..many).map(open).collect();
                if beside {
                    old.ask(Ask::ToggleSplit(windows[1]));
                }
                let new = old.again(monitors.clone(), Style::default());
                assert_eq!(arranged(&new), arranged(&old), "{portrait} {many} {least}");
                assert!(windows.iter().all(|win| new.workspace_of(*win) == "1"));
            }
        }
    }
}

#[test]
fn one_that_floats_is_where_most_of_it_is() {
    let mut old = Rig::on(two_monitors());
    old.ask(Ask::FocusMonitor(B));
    let ours = old.open("ours");
    old.ask(Ask::Float {
        window: ours,
        on: true,
    });
    // A little over the edge of the other one.
    let over = Rect::new(1820, 300, 800, 600);
    old.desk_mut().moves(ours, over);
    old.settle();
    // And one that nobody ever had.
    let mut desk = old.fake().after_us();
    let mut other = App::new("other", over);
    other.seen.fixed = true;
    let other = desk.open(other);
    let new = start(desk, two_monitors());
    for win in [ours, other] {
        assert_eq!((new.workspace_of(win), new.rect(win)), ("2".into(), over));
    }
    assert!(new.window(ours).kept && !new.window(other).kept);
}

/// Somebody has taken it to the other monitor since. The port alone tells the two apart.
#[test]
fn what_is_on_a_window_counts_only_on_the_monitor_it_lay_on() {
    let twins = || {
        let mut twins = two_monitors();
        for twin in &mut twins {
            (twin.model, twin.serial) = ("Twin".into(), String::new());
        }
        twins
    };
    let start_after = |does: fn(&mut App)| {
        let mut old = Rig::on(twins());
        old.ask(Ask::FocusMonitor(A));
        let [one, two] = ["one", "two"].map(|name| old.open(name));
        went(&mut old, two, "3");
        let mut desk = old.fake().after_us();
        does(desk.app(two));
        let new = start(desk, twins());
        assert_eq!(new.workspace_of(one), "1");
        (new.workspace_of(two), new.window(two).kept)
    };
    assert_eq!(start_after(|_| {}), ("3".into(), true));
    let moved = |app: &mut App| app.seen.rect.x += 1920;
    assert_eq!(start_after(moved), ("2".into(), false));
    // What an older one of us has left says nothing of a monitor, and is believed.
    let older = |app: &mut App| {
        app.seen.rect.x += 1920;
        let Some(Ok(berth)) = &mut app.left else {
            panic!("it has a word on it");
        };
        berth.on = None;
    };
    assert_eq!(start_after(older), ("3".into(), true));
}

/// Which workspaces were on it is known by nothing else, and Omarchy's own script gives them
/// numbers of the monitor they are on.
#[test]
fn without_its_monitor_a_workspace_is_whole_where_its_windows_are() {
    let old = arrangement();
    let mut after = old.fake().after_us();
    let left = two_monitors().remove(0);
    after.screens(&[left.rect], false);
    let new = start(after, vec![left]);
    let on = |rig: &Rig| arranged(rig).into_iter().map(|w| (w.0, w.1));
    assert!(on(&new).eq(on(&old)), "{:?}", arranged(&new));
    let two = new.view().workspaces.into_iter().find(|ws| ws.name == "2");
    assert_eq!(two.expect("it has windows").monitor, A);
}

#[test]
fn a_name_a_monitor_is_given_to_begin_with_is_no_claim_to_it() {
    let mut old = Rig::on(two_monitors());
    old.ask(Ask::FocusMonitor(B));
    old.ask(Ask::FocusWorkspace("12".into()));
    old.open("over there");
    old.ask(Ask::FocusMonitor(A));
    old.ask(Ask::FocusWorkspace("2".into()));
    let win = old.open("here");
    let new = old.again(two_monitors(), Style::default());
    assert_eq!(shown(&new), shown(&old));
    assert_eq!(
        (new.displayed(A), new.displayed(B)),
        ("2".into(), "12".into())
    );
    assert!(new.fake().on_screen(win));
}

/// The one thing that cannot be seen afterwards.
#[test]
fn for_an_empty_workspace_one_with_windows_is_shown() {
    let mut old = arrangement();
    old.ask(Ask::FocusWorkspace("4".into()));
    assert_eq!(old.displayed(A), "4");
    let new = old.again(two_monitors(), look());
    assert_eq!(new.displayed(A), "3");
}

#[test]
fn what_opened_meanwhile_is_new_and_a_dialog_is_with_its_window() {
    let old = arrangement();
    let hidden = old.view().windows[0].win;
    let mut desk = old.fake().after_us();
    let mut dialog = app("dialog");
    (dialog.seen.owner, dialog.seen.modal) = (Some(hidden), true);
    let dialog = desk.open_behind(dialog);
    let new = desk.open(app("new"));
    let rig = start(desk, two_monitors());
    assert_eq!(rig.workspace_of(hidden), "1");
    assert_eq!(rig.workspace_of(dialog), "1");
    assert_eq!(
        (rig.workspace_of(new), rig.displayed(A)),
        ("3".into(), "3".into())
    );
    assert!(!rig.window(new).kept && rig.fake().on_screen(new));
}

#[test]
fn what_makes_no_sense_is_not_believed_and_is_said() {
    let old = arrangement();
    let windows: Vec<WinId> = old.view().windows.iter().map(|w| w.win).collect();
    let mut desk = old.fake().after_us();
    // One that says nothing we could have said, and one that has another's tile.
    desk.app(windows[0]).left = Some(Err(0xbad));
    let stolen = desk.app(windows[8]).left.clone();
    desk.app(windows[7]).left = stolen.clone();
    let new = start(desk, two_monitors());
    // The first is a new one. The other is still on its workspace, with a new tile.
    assert_eq!(new.workspace_of(windows[0]), "3");
    assert!(!new.window(windows[0]).kept);
    assert_eq!(new.workspace_of(windows[7]), "3");
    assert_eq!(new.state_of(windows[7]), WindowState::Tiled);
    let said: Vec<(WinId, Spoiled, u64)> = new
        .noren
        .mind()
        .wrong()
        .into_iter()
        .map(|odd| match odd {
            Odd::NotPutBack { who, why, left } => (who.win, why, left),
            odd => panic!("{odd:?}"),
        })
        .collect();
    let number = stolen.map(|left: Result<Berth, u64>| left.unwrap().spot.bits());
    let (first, second) = (said[0], said[1]);
    assert_eq!(first, (windows[0], Spoiled::Unreadable, 0xbad));
    assert!(second.0 == windows[7] || second.0 == windows[8]);
    assert_eq!((second.1, Some(second.2)), (Spoiled::Taken, number));
    assert_eq!(said.len(), 2);
}

/// Only what can have come from us. The word is one number, and any program can write one.
#[test]
fn a_number_is_read_only_if_it_is_one_of_ours() {
    // From the right: two bits for each split and a one before them, what it fills, whether
    // it floats, one that is not used any more, and whether it is pinned.
    let mut dice = Dice(7);
    for splits in 0..=21 {
        dice.roll(2);
        let one = 1 << (2 * splits);
        for rest in [0, 1 << 43, 2 << 43, 1 << 45, 1 << 47, 0b10110 << 43] {
            let bits = rest | one | dice.0 & (one - 1);
            let spot = Spot::of(bits).unwrap_or_else(|| panic!("{bits:#x}"));
            assert_eq!(spot.bits(), bits, "{spot:?}");
            let flags = [spot.floating, spot.pinned];
            assert_eq!(flags, [45, 47].map(|bit| rest & 1 << bit != 0));
            assert_eq!(
                Spot::of(bits | 1 << 46),
                Some(spot),
                "one of ours from before"
            );
        }
    }
    for bits in [0, 2, 0b1010, 3 << 43 | 1, 1 << 48 | 1, 1 << 43, u64::MAX] {
        assert_eq!(Spot::of(bits), None, "{bits:#x}");
    }
}

/// Windows minimises what is on a monitor that goes. When that is back, what is on a hidden
/// workspace stays down until somebody goes there.
#[test]
fn what_windows_minimised_comes_up_with_its_workspace() {
    let mut old = arrangement();
    old.ask(Ask::FocusMonitor(B));
    old.ask(Ask::FocusWorkspace("5".into()));
    old.open("in sight");
    let hidden: Vec<WinId> = old.view().windows[3..5].iter().map(|w| w.win).collect();
    let since = old.now;
    old.noren.changing(since);
    old.desk_mut().screens(&[two_monitors()[0].rect], true);
    old.step();
    old.noren.monitors(old.now, since, two_monitors());
    old.settle();
    let mut new = old.again(two_monitors(), look());
    assert_eq!(arranged(&new), arranged(&old));
    for rig in [&mut old, &mut new] {
        rig.ask(Ask::FocusWorkspace("2".into()));
        assert!(hidden.iter().all(|win| rig.fake().on_screen(*win)));
    }
    assert_eq!(arranged(&new), arranged(&old));
}

/// The monitors went when none of us was there, and the next one starts before they are back. What
/// Windows minimised then comes up, whether Windows brings it up itself or leaves that to us, which
/// it does now and then (lane1, 27 December: 8 of 13 stayed down).
#[test]
fn what_windows_minimised_while_none_of_us_was_there_comes_up_again() {
    // The old one may see the first of them go, and end after that.
    for (sees, by_itself) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut old = arrangement();
        old.ask(Ask::FocusMonitor(B));
        old.ask(Ask::FocusWorkspace("7".into()));
        let [six, _] = ["six", "seven"].map(|name| old.open(name));
        old.ask(Ask::FocusMonitor(A));
        let (was, shows) = (arranged(&old), shown(&old));
        if sees {
            old.start(vec![monitor("1", 0)]);
        }
        // The switch's own screen is none, and one of the two may come before the other.
        for before in [vec![vec![]], vec![vec![], vec![monitor("1", 0)]]] {
            let mut desk = old.fake().after_us();
            // What is in sight is on the first one by then, and that goes as well.
            let x = if sees { 9000 } else { 0 };
            desk.screens(&[monitor("9", x).rect], true);
            let swept = was.iter().map(|w| w.0);
            let swept = swept.filter(|win| desk.app(*win).seen.minimized);
            let swept: Vec<WinId> = swept.collect();
            assert!(swept.len() >= 3 && swept.contains(&six), "{swept:?}");
            let mut new = Rig::unstarted();
            new.tiles_fill = false;
            *new.desk_mut() = desk;
            new.say(Ask::Style(look())).expect("a look");
            let stages = before.len();
            for (at, monitors) in before.into_iter().enumerate() {
                new.noren.monitors(new.now, new.now, monitors);
                new.admits = at > 0;
                new.settle();
            }
            if stages == 2 {
                // It is only waiting for its monitor, so nobody else gets its number, and with that
                // its windows (monitors/1227-0543-soft-means2: 8 of 13 on the wrong monitor).
                let (from, to) = ("3".into(), "2".into());
                let taken = new.say(Ask::RenameWorkspace { from, to });
                assert_eq!(taken, Err(Nonsense::NameTaken("2".into())));
            }
            if by_itself {
                for win in swept.iter().rev() {
                    new.desk_mut().app(*win).seen.minimized = false;
                }
            }
            new.admits = true;
            new.start(two_monitors());
            let at = format!("sees {sees}, by itself {by_itself}, stages {stages}");
            if !sees {
                assert_eq!(shown(&new), shows, "{at}");
            }
            for (win, workspace, ..) in &was {
                new.ask(Ask::FocusWorkspace(workspace.clone()));
                assert!(new.fake().on_screen(*win), "{at} {win:?}");
            }
            for (_, workspace) in &shows {
                new.ask(Ask::FocusWorkspace(workspace.clone()));
            }
            // How the tiles share their room is read from where they lie, and one that is minimised
            // lies nowhere.
            let place = |all: &[(WinId, String, WindowState, Rect, bool)]| -> Vec<_> {
                let all = all.iter().cloned();
                all.map(|w| (w.0, w.1, w.2, (!sees).then_some(w.3), w.4))
                    .collect()
            };
            assert_eq!(place(&arranged(&new)), place(&was), "{at}");
        }
    }
}

/// The first start after one of us that left nothing on the windows.
#[test]
fn windows_with_nothing_on_them_are_taken_in_as_at_any_first_start() {
    let old = arrangement();
    let was = arranged(&old);
    let mut desk = old.fake().after_us();
    for (win, ..) in &was {
        desk.app(*win).left = None;
    }
    let new = start(desk, two_monitors());
    let names = shown(&new).into_iter().map(|(_, workspace)| workspace);
    assert_eq!(names.collect::<Vec<_>>(), ["1", "2"]);
    for (win, _, state, rect, _) in &was {
        let on = if rect.center().0 < 1920 { "1" } else { "2" };
        let window = new.window(*win);
        assert_eq!(window.workspace, on, "{win:?} was {state:?} at {rect:?}");
        assert!(new.position_calls_for(*win) <= 1);
    }
    assert_eq!(new.fake().kept, was.len(), "the next one knows them");
}

/// Wipes what was left on the windows, and has them lie over each other in another order.
fn wiped(rig: &Rig, stir: u64) -> FakeDesk {
    let mut desk = rig.fake().after_us();
    let all: Vec<WinId> = rig.view().windows.iter().map(|w| w.win).collect();
    for win in &all {
        desk.app(*win).left = None;
    }
    for at in 0..stir {
        let win = all[(stir * 7 + at * 5) as usize % all.len()];
        desk.raise(win);
    }
    desk
}

/// Those a look at the tiles alone can give back: no window is hidden, and none floats.
#[test]
fn tiles_with_nothing_on_them_are_read_from_where_they_stand() {
    for seed in 0..300_u64 {
        let mut old = start(FakeDesk::new(), two_monitors());
        let mut dice = seed * 7919 + 1;
        let mut roll = |sides: u64| {
            dice = dice * 48271 % 2_147_483_647;
            dice % sides
        };
        let mut tiles = Vec::new();
        for _ in 0..2 + roll(5) {
            if !tiles.is_empty() {
                let win = tiles[roll(tiles.len() as u64) as usize];
                old.ask(Ask::FocusWindow(win));
            }
            tiles.push(old.open("tile"));
        }
        for _ in 0..roll(6) {
            let window = tiles[roll(tiles.len() as u64) as usize];
            let by = [-160, -40, 40, 160][roll(4) as usize];
            old.ask(match roll(3) {
                0 => Ask::ToggleSplit(window),
                1 => Ask::ResizeBy {
                    window,
                    w: by,
                    h: 0,
                },
                _ => Ask::ResizeBy {
                    window,
                    w: 0,
                    h: by,
                },
            });
        }
        let new = start(wiped(&old, roll(9)), two_monitors());
        for win in &tiles {
            assert_eq!(new.rect(*win), old.rect(*win), "{seed}: {win:?}");
            assert_eq!(new.position_calls_for(*win), 0, "{seed}: {win:?}");
        }
    }
}

/// Nobody can tell the workspaces apart. The one that was seen has its tiles, and what was
/// hidden goes behind its last one.
#[test]
fn what_was_hidden_does_not_disturb_the_tiles_that_were_seen() {
    let old = arrangement();
    let was = arranged(&old);
    let new = start(wiped(&old, 0), two_monitors());
    let seen = was.iter().filter(|w| w.4 && w.3.x < 1920);
    let kept = seen.filter(|w| new.rect(w.0) == w.3);
    assert_eq!(kept.count(), 3);
    assert!(
        new.view()
            .windows
            .iter()
            .all(|w| w.state == WindowState::Tiled)
    );
}

/// One lies over the tiles, as a floating window does. They are tiles all the same, and it goes
/// behind the last of them, whichever was used last.
#[test]
fn what_lies_over_the_tiles_leaves_them_as_they_are() {
    let mut desk = FakeDesk::new();
    let tiles = [
        (10, 50, 945, 1020),
        (965, 50, 945, 505),
        (965, 565, 945, 505),
    ];
    let tiles = tiles.map(|(x, y, w, h)| Rect::new(x, y, w, h));
    let windows = tiles.map(|rect| {
        let mut one = app("tile");
        one.seen.rect = rect;
        desk.open(one)
    });
    let mut over = app("over");
    over.seen.rect = Rect::new(500, 300, 900, 500);
    let over = desk.open(over);
    for front in [over, windows[0], windows[1]] {
        let mut desk = desk.clone();
        desk.activate(front);
        desk.raise(over);
        let rig = start(desk, two_monitors());
        assert_eq!([rig.rect(windows[0]), rig.rect(windows[1])], tiles[..2]);
        let (last, new) = (rig.rect(windows[2]), rig.rect(over));
        assert_eq!((last.x, last.y, last.h), (965, 565, 505), "{front:?}");
        assert_eq!((new.right(), new.y, new.h), (1910, 565, 505), "{front:?}");
    }
}

/// They lie as Windows put them. The order they lie over each other in is no order of tiles.
#[test]
fn windows_that_were_no_tiles_come_in_the_same_order_every_time() {
    let mut desk = FakeDesk::new();
    let places = [(700, 90), (80, 500), (80, 60), (300, 300)];
    let windows = places.map(|(x, y)| {
        let mut one = app("app");
        one.seen.rect = Rect::new(x, y, 800, 500);
        desk.open(one)
    });
    let mut again = desk.clone();
    for at in [2, 0, 3] {
        again.raise(windows[at]);
    }
    let [first, second] = [desk, again].map(|desk| start(desk, two_monitors()));
    let at = |rig: &Rig| windows.map(|win| rig.rect(win));
    assert_eq!(at(&first), at(&second));
    let mut order = windows;
    order.sort_by_key(|win| (first.rect(*win).x, first.rect(*win).y));
    assert_eq!(
        order[..2],
        [windows[2], windows[1]],
        "left to right, then down"
    );
    let third = start(wiped(&first, 5), two_monitors());
    assert_eq!(at(&third), at(&first));

    // Each was alone on a workspace, so the one on top is a tile by its size and no more.
    let mut desk = FakeDesk::new();
    let alone = ["one", "two"].map(|class| {
        let mut one = app(class);
        one.seen.rect = Rect::new(10, 50, 1900, 1020);
        desk.open(one)
    });
    let at = alone.map(|top| {
        let mut desk = desk.clone();
        desk.raise(top);
        let rig = start(desk, two_monitors());
        alone.map(|win| rig.rect(win))
    });
    assert_eq!(at[0], at[1]);
}

fn starting(raw: Vec<MonitorSeen>, room: &[MonitorSeen]) -> (Settling, Vec<MonitorSeen>) {
    let mut settling = Settling::new(raw);
    let first = settling.starting(|m| {
        let bar = room.iter().find(|bar| bar.device == m.device)?;
        Some((m.rect, bar.work))
    });
    (settling, first)
}

fn report(rig: &mut Rig, settling: &mut Settling, raw: Vec<MonitorSeen>) {
    settling.look(rig.now, raw, Heard::Devices);
    if let Some(next) = settling.settled(rig.now) {
        rig.start(next.set);
    }
}

#[test]
fn the_first_window_at_sign_in_is_placed_once_below_the_bar() {
    let mut desk = FakeDesk::new();
    let win = desk.open(app("editor"));
    let bar = with_bars([26, 0, 0, 0]);
    let (mut settling, first) = starting(with_bars([0, 0, 48, 0]), &bar);
    let mut rig = start(desk, first);
    report(&mut rig, &mut settling, with_bars([0; 4]));
    report(&mut rig, &mut settling, bar);
    assert_eq!(rig.rect(win), Rect::new(10, 36, 1900, 1034));
    assert_eq!(rig.position_calls_for(win), 1);
}

/// The shell goes when we do and comes back later than we do. The lines between tiles are
/// where they were all the same.
#[test]
fn without_a_bar_yet_the_tiles_are_as_they_were_with_it() {
    let bars = |top, bottom| with_bars([top, 0, bottom, 0]);
    for (top, bottom) in [(26, 0), (0, 40), (26, 40)] {
        for forgets in [false, true] {
            let mut old = start(FakeDesk::new(), bars(top, bottom));
            let [one, two, three] = ["one", "two", "three"].map(|name| old.open(name));
            for (window, w, h) in [(one, 130, 0), (three, 0, 90)] {
                old.ask(Ask::ResizeBy { window, w, h });
            }
            let (mut settling, first) = starting(bars(0, 0), &bars(top, bottom));
            let mut new = if forgets {
                start(wiped(&old, 4), first)
            } else {
                old.again(first, look())
            };
            let all = [one, two, three];
            let calls = |rig: &Rig| all.map(|win| rig.position_calls_for(win));
            assert_eq!(calls(&new), [0; 3], "there is no bar yet");
            report(&mut new, &mut settling, bars(top, bottom));
            for win in all {
                assert_eq!(new.rect(win), old.rect(win), "{top} {bottom} {forgets}");
            }
            assert_eq!(calls(&new), [0; 3], "it is back as it was");
        }
    }
}

#[test]
fn a_taskbar_that_stays_at_startup_keeps_its_room() {
    for top in [26, 0] {
        let mut desk = FakeDesk::new();
        let win = desk.open(app("editor"));
        let taskbar = with_bars([0, 0, 48, 0]);
        let expected = with_bars([top, 0, 0, 0]);
        let actual = with_bars([top, 0, 48, 0]);
        let (mut settling, first) = starting(taskbar, &expected);
        let mut rig = start(desk, first);
        settling.shell(rig.now, true);
        report(&mut rig, &mut settling, actual.clone());
        // The keeper has finished starting the shell. Windows kept its taskbar.
        settling.rooms_ready();
        report(&mut rig, &mut settling, actual);
        assert_eq!(rig.rect(win), Rect::new(10, top + 10, 1900, 1012 - top));
        assert_eq!(rig.position_calls_for(win), 2);
    }
}

/// No layout for the taskbar at stop. At the next start Windows can report either bar first.
#[test]
fn an_update_moves_no_tile_whichever_bar_is_reported_first() {
    let room = |top, bottom| with_bars([top, 0, bottom, 0]);
    let (nothing, taskbar, both, bar) = (room(0, 0), room(0, 48), room(26, 48), room(26, 0));
    let orders = [
        vec![&nothing, &bar],
        vec![&taskbar, &nothing, &bar],
        vec![&taskbar, &both, &bar],
        vec![&taskbar, &bar],
    ];
    for (n, order) in orders.iter().enumerate() {
        for forgets in [false, true] {
            let mut old = start(FakeDesk::new(), bar.clone());
            let all = ["one", "two", "three"].map(|name| old.open(name));
            for (window, w, h) in [(all[0], 130, 0), (all[2], 0, 90)] {
                old.ask(Ask::ResizeBy { window, w, h });
            }
            let was = all.map(|win| old.rect(win));
            let (mut settling, first) = starting(order[0].clone(), &bar);
            let mut new = if forgets {
                start(wiped(&old, 4), first)
            } else {
                old.again(first, look())
            };
            for seen in &order[1..] {
                report(&mut new, &mut settling, (*seen).clone());
            }
            settling.rooms_ready();
            report(&mut new, &mut settling, bar.clone());
            assert_eq!(all.map(|win| new.rect(win)), was, "order {n}, {forgets}");
            let calls = all.map(|win| new.position_calls_for(win));
            assert_eq!(calls, [0; 3], "order {n}, {forgets}");
        }
    }
}

/// So many pixels taken from the two monitors at the top, the right, the bottom and the left.
fn with_bars(bars: [i32; 4]) -> Vec<MonitorSeen> {
    let [top, right, bottom, left] = bars;
    let mut all = two_monitors();
    for m in &mut all {
        let (w, h) = (m.rect.w - left - right, m.rect.h - top - bottom);
        m.work = Rect::new(m.rect.x + left, m.rect.y + top, w, h);
    }
    all
}

/// At its end one of us lays the tiles in the room that is left once Windows has its taskbar
/// back. Five updates in a row change nothing by that, not by a pixel.
#[test]
fn an_uneven_split_is_the_same_after_five_stops_and_starts() {
    for taskbar in [34, 48, 72] {
        let bar = with_bars([26, 0, 0, 0]);
        let mut rig = start(FakeDesk::new(), bar.clone());
        let all = ["one", "two", "three"].map(|name| rig.open(name));
        for (window, w, h) in [(all[0], 131, 0), (all[2], 0, 137)] {
            rig.ask(Ask::ResizeBy { window, w, h });
        }
        let was = all.map(|win| rig.rect(win));
        for turn in 0..5 {
            rig.start(with_bars([26, 0, taskbar, 0]));
            let hangs = all
                .iter()
                .any(|win| rig.rect(*win).bottom() > 1080 - taskbar);
            assert!(!hangs, "{taskbar} {turn}");
            rig = rig.again(bar.clone(), look());
            assert_eq!(all.map(|win| rig.rect(win)), was, "{taskbar} {turn}");
        }
    }
}

/// Even with some windows moved by hand, keeping the known strip saves placements.
#[test]
fn a_strip_that_is_kept_free_moves_nothing_by_itself() {
    let mut spared = 0;
    for seed in 0..120_u64 {
        let mut dice = seed * 7919 + 1;
        let mut roll = |sides: usize| {
            dice = dice * 48271 % 2_147_483_647;
            dice as usize % sides
        };
        let bars = |roll: &mut dyn FnMut(usize) -> usize| {
            [(); 4].map(|()| [0, 0, 0, 10, 26, 40, 119, 130][roll(8)])
        };
        let known = with_bars(bars(&mut roll));
        let mut old = start(FakeDesk::new(), known.clone());
        for name in ["1", "2", "3"] {
            old.ask(Ask::FocusWorkspace(name.into()));
            for _ in 0..2 + roll(3) {
                let window = old.open("tile");
                let (w, h) = ([0, 90][roll(2)], [0, 70][roll(2)]);
                old.ask(Ask::ResizeBy { window, w, h });
            }
        }
        let all: Vec<WinId> = old.view().windows.iter().map(|w| w.win).collect();
        let mut desk = old.fake().after_us();
        // One has been moved here and there, and now and then all that are on a workspace, so
        // that two on a monitor say different things about it.
        for name in ["1", "2", "3"] {
            let down = [0, 0, 0, 30][roll(4)];
            for win in all.iter().filter(|win| old.workspace_of(**win) == name) {
                let more = if roll(5) == 0 { 7 * roll(9) } else { 0 };
                desk.app(*win).seen.rect.y += down + more as i32;
            }
        }
        let there: Vec<Rect> = all.iter().map(|win| desk.rect(*win)).collect();
        // Most of the time there is none yet.
        let now = with_bars(if roll(3) > 0 { [0; 4] } else { bars(&mut roll) });
        let (mut settling, first) = starting(now.clone(), &known);
        let mut new = start(desk, first);
        let moved = |rig: &Rig| {
            let is = all.iter().map(|win| rig.rect(*win));
            is.zip(&there).filter(|(is, was)| is != *was).count()
        };
        let with = moved(&new);
        for win in &all {
            let rect = new.rect(*win);
            let inside = known.iter().any(|m| rect.within(&m.work) == rect);
            assert!(inside, "{seed}: {rect:?} is out of {known:?}");
        }
        // The shell failed, so the room is given back.
        if let Some(real) = settling.shell(new.now, false) {
            new.start(real.set);
        }
        let without = moved(&new);
        assert!(with <= without, "{seed}: {with} moved, and not {without}");
        spared += without - with;
    }
    assert!(spared > 100, "only {spared}");
}

/// The user has switched it off, or the shell does not start. Its strip is no hole for ever.
#[test]
fn the_strip_of_a_bar_that_never_comes_is_filled_when_the_shell_ends() {
    let mut old = start(FakeDesk::new(), with_bars([26, 0, 0, 0]));
    let windows = ["one", "two"].map(|name| old.open(name));
    let tops = |rig: &Rig| windows.map(|win| rig.rect(win).y);
    let (mut settling, first) = starting(with_bars([0; 4]), &with_bars([26, 0, 0, 0]));
    let mut new = old.again(first.clone(), look());
    assert_eq!(tops(&new), [36, 36]);
    // Something about the other monitor is no news here.
    new.ask(Ask::FocusMonitor(B));
    new.open("there");
    assert_eq!(tops(&new), [36, 36]);
    new.ask(Ask::FocusMonitor(A));
    new.open("three");
    assert_eq!(tops(&new), [36, 36]);
    new.start(settling.shell(new.now, false).unwrap().set);
    assert_eq!(tops(&new), [10, 10]);

    // Or there is another bar now.
    let (mut settling, first) = starting(with_bars([0; 4]), &first);
    let mut new = old.again(first, look());
    report(&mut new, &mut settling, with_bars([40, 0, 0, 0]));
    assert_eq!(tops(&new), [50, 50]);
}

/// The first monitor has gone, the other's turn has not come yet, and that is when we end.
#[test]
fn a_new_one_knows_that_from_one_that_ended_while_the_monitors_changed() {
    let mut old = arrangement();
    let was = arranged(&old);
    let since = old.now;
    old.noren.changing(since);
    old.desk_mut().screens(&[two_monitors()[0].rect], true);
    old.step();
    let mut new = old.again(two_monitors(), look());
    let on = |all: &[(WinId, String, WindowState, Rect, bool)]| -> Vec<(WinId, String)> {
        all.iter().map(|w| (w.0, w.1.clone())).collect()
    };
    assert_eq!(on(&arranged(&new)), on(&was));
    for (win, workspace, state, ..) in was {
        new.ask(Ask::FocusWorkspace(workspace));
        let up = state != WindowState::Minimized;
        assert_eq!(new.fake().on_screen(win), up, "{win:?}");
    }
}

/// It will not stay up, its workspace went to the other monitor meanwhile, and Windows would bring it
/// up on the one it came from.
#[test]
fn a_minimised_window_does_not_take_its_workspace_elsewhere() {
    let mut old = start(FakeDesk::new(), two_monitors());
    let [small, tile] = ["small", "tile"].map(|name| old.open(name));
    old.desk_mut().app(small).sinks = usize::MAX;
    old.settle();
    old.ask(Ask::MoveWorkspaceToMonitor {
        workspace: "1".into(),
        monitor: B,
    });
    let there = old.rect(tile);
    assert!(there.x >= 1920 && old.fake().rect(small).x < 1920);
    old.desk_mut().raise(small);
    old.settle();
    let new = old.again(two_monitors(), look());
    assert_eq!(new.rect(tile), there);
    assert_eq!(new.workspace_of(small), "1");
}

/// More tiles beside each other than a way has room for.
#[test]
fn however_many_tiles_there_are_all_come_back() {
    let mut old = start(FakeDesk::new(), two_monitors());
    let windows: Vec<WinId> = (0..27).map(|_| old.open("app")).collect();
    let new = old.again(two_monitors(), look());
    let near = windows[..20].iter();
    assert!(near.clone().all(|win| new.rect(*win) == old.rect(*win)));
    for win in windows {
        assert_eq!(new.workspace_of(win), "1");
        assert_eq!(new.state_of(win), WindowState::Tiled);
    }
}

/// One call for each window whose word has changed, and none at rest.
#[test]
fn a_new_tile_changes_the_word_on_its_neighbour_and_on_no_other() {
    let mut rig = Rig::on(two_monitors());
    for name in ["a", "b", "c", "d", "e", "f"] {
        rig.open(name);
    }
    let kept = |rig: &mut Rig, act: &dyn Fn(&mut Rig)| {
        rig.desk_mut().kept = 0;
        act(rig);
        rig.settle();
        rig.fake().kept
    };
    let windows: Vec<WinId> = rig.view().windows.iter().map(|w| w.win).collect();
    assert_eq!(
        kept(&mut rig, &|rig| assert!(rig.open("g").0 > 0)),
        2,
        "it and the one it halves"
    );
    let trade = |rig: &mut Rig| {
        rig.ask(Ask::MoveDirection {
            window: windows[0],
            direction: Direction::Right,
        });
    };
    assert_eq!(kept(&mut rig, &trade), 2);
    let go = |rig: &mut Rig| rig.ask(Ask::FocusWorkspace("5".into()));
    assert_eq!(kept(&mut rig, &go), 0, "a switch is no news to any");
    let rename = |rig: &mut Rig| {
        let (from, to) = ("1".into(), "11".into());
        rig.ask(Ask::RenameWorkspace { from, to });
    };
    assert_eq!(kept(&mut rig, &rename), 7, "each has the name on it");
    // One that is alone among the tiles has the whole tree under it.
    let quit = |rig: &mut Rig| rig.desk_mut().quit(windows[0]);
    println!("one of seven closes: {}", kept(&mut rig, &quit));
    assert_eq!(kept(&mut rig, &|_| {}), 0);
    assert!(rig.fake().surfaces_there().contains(&Surface::Backdrop(A)));
}
