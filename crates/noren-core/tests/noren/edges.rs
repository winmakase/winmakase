//! The line around each window and its corners.

use crate::rig::{A, B, Rig, app, monitor};
use noren_core::fake::FakeDesk;
use noren_core::{Ask, Focus, Foreground, ONCE_MORE, Outline, Style, WinId};

pub const ACTIVE: Outline = Outline::Of([0x33, 0xCC, 0xFF]);
pub const INACTIVE: Outline = Outline::Of([0x59, 0x59, 0x59]);

pub fn look() -> Style {
    Style {
        active: ACTIVE,
        inactive: INACTIVE,
        square: true,
        ..Style::default()
    }
}

/// [`Rig::desk`] with an outline: five tiles on two monitors, the third in front.
fn desk() -> (Rig, [WinId; 5]) {
    let (mut rig, wins) = Rig::desk();
    rig.ask(Ask::Style(look()));
    rig.desk_mut().trims = 0;
    (rig, wins)
}

/// Who has the active colour. All the others have the other one.
fn lit(rig: &Rig) -> Vec<WinId> {
    let edges = rig.fake().edges.iter();
    let edges = edges.filter(|(win, _)| rig.fake().is_open(**win));
    let (lit, others): (Vec<_>, Vec<_>) = edges.partition(|(_, (line, _))| *line == ACTIVE);
    assert!(
        others.iter().all(|(_, (line, _))| *line == INACTIVE),
        "{others:?}"
    );
    lit.into_iter().map(|(win, _)| *win).collect()
}

#[test]
fn the_window_in_front_has_the_active_colour_and_the_others_the_other() {
    let (mut rig, [one, two, three, four, _]) = desk();
    assert_eq!(rig.fake().edges.len(), 5, "hidden ones as well");
    assert!(rig.fake().edges.values().all(|(_, square)| *square));
    assert_eq!(lit(&rig), [three]);

    // Whoever brings it there, it is two calls, and the same two once more with the corners.
    rig.ask(Ask::FocusWindow(two));
    assert_eq!((lit(&rig), rig.fake().trims), (vec![two], 6));
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!((lit(&rig), rig.fake().trims), (vec![one], 12));
    rig.ask(Ask::FocusMonitor(B));
    assert_eq!((lit(&rig), rig.fake().trims), (vec![four], 18));

    // Nor does it cost more to go to another workspace, and there is none on an empty one.
    rig.ask(Ask::FocusMonitor(A));
    rig.desk_mut().trims = 0;
    rig.ask(Ask::FocusWorkspace("3".into()));
    assert_eq!(rig.fake().trims, 6);
    rig.ask(Ask::FocusWorkspace("9".into()));
    assert_eq!((lit(&rig), rig.fake().trims), (vec![], 9));
}

/// Windows Terminal and VS Code do, for the window that comes and the one that goes, and only once
/// Windows has told everybody. Ours written at once was gone each time, and written once more later
/// it stayed. ChatGPT's window rounds its corners after we have squared them.
#[test]
fn a_program_that_writes_an_edge_of_its_own_does_not_keep_it() {
    let (mut rig, [one, _, three, ..]) = desk();
    // A menu comes and goes over the same window.
    type Goes = fn(&mut FakeDesk, WinId);
    let turns: [(Goes, Vec<WinId>); 3] = [
        (FakeDesk::activate, vec![one, three]),
        (|desk, _| desk.look_away(), vec![one]),
        (|desk, _| desk.look_back(), vec![one]),
    ];
    for (go, writes) in turns {
        go(rig.desk_mut(), one);
        rig.step();
        let at_once = rig.now;
        for win in writes {
            let edge = rig.desk_mut().edges.get_mut(&win).expect("it has one");
            *edge = (Outline::Own, false);
        }
        let next = rig.pass(ONCE_MORE - 1).again;
        assert_eq!(next, Some(at_once + ONCE_MORE));
        rig.pass(1);
        let both = [one, three].map(|win| rig.fake().edges[&win]);
        assert_eq!(both, [(ACTIVE, true), (INACTIVE, true)]);
        rig.settle();
    }
}

#[test]
fn it_changes_when_the_window_is_seen_in_front_and_not_when_it_is_asked_for() {
    let (mut rig, [_, two, three, ..]) = desk();
    rig.desk_mut().slow = true;
    rig.ask(Ask::FocusWindow(two));
    assert_eq!(lit(&rig), [three], "nobody is there yet");
    rig.desk_mut().arrives();
    rig.settle();
    assert_eq!(lit(&rig), [two]);
}

#[test]
fn a_menu_changes_nothing() {
    let (mut rig, [.., three, _, _]) = desk();
    for shell in [
        FakeDesk::look_away,
        FakeDesk::show_desktop,
        FakeDesk::nobody,
    ] {
        shell(rig.desk_mut());
        rig.settle();
        // Once more, as that one is no longer in front.
        assert_eq!((lit(&rig), rig.fake().trims), (vec![three], 2));
    }
}

#[test]
fn a_new_window_gets_its_colour_and_the_next_one_when_it_closes() {
    let (mut rig, [.., three, _, _]) = desk();
    let six = rig.open("six");
    assert_eq!(lit(&rig), [six]);
    rig.ask(Ask::Close(six));
    assert_eq!(
        rig.noren.core().foreground(),
        Foreground::Known(Focus::Win(three))
    );
    assert_eq!(lit(&rig), [three]);
}

#[test]
fn a_new_look_reaches_every_window_and_the_same_one_none() {
    let (mut rig, [.., three, _, _]) = desk();
    rig.ask(Ask::Style(look()));
    assert_eq!(rig.fake().trims, 0);
    let (red, none) = (Outline::Of([255, 0, 0]), Outline::Without);
    rig.ask(Ask::Style(Style {
        active: red,
        inactive: none,
        square: false,
        ..look()
    }));
    for (win, (line, square)) in &rig.fake().edges {
        assert_eq!((*line == red, *square), (*win == three, false));
        assert!(*line == red || *line == none);
    }
}

#[test]
fn one_that_floats_has_the_corners_of_a_tile() {
    let (mut rig, [.., three, _, _]) = desk();
    let window = three;
    for on in [true, false] {
        rig.ask(Ask::Float { window, on });
        assert_eq!(rig.fake().edges[&three], (ACTIVE, true));
    }
}

#[test]
fn every_window_has_its_own_edge_back_when_noren_ends() {
    let (mut rig, [one, ..]) = desk();
    rig.desk_mut().app(one).seen.on_top = true;
    rig.settle();
    let own = (Outline::Own, false);
    assert_eq!(rig.fake().edges[&one], own, "no longer ours");
    rig.noren.untrim();
    assert!(rig.fake().edges.values().all(|edge| *edge == own));
}

/// One of us was killed and has left its colours, and what is there now has no outline.
#[test]
fn what_one_that_was_killed_has_left_goes_at_the_next_start() {
    let mut rig = Rig::unstarted();
    rig.admits = true;
    let old = ["one", "two"].map(|name| rig.desk_mut().open(app(name)));
    for win in old {
        rig.desk_mut().edges.insert(win, (ACTIVE, true));
    }
    rig.say(Ask::Style(Style::default())).unwrap();
    rig.start(vec![monitor("1", 0)]);
    let new = rig.open("new");
    let own = (Outline::Own, false);
    assert_eq!(old.map(|win| rig.fake().edges[&win]), [own; 2]);
    assert!(
        !rig.fake().edges.contains_key(&new),
        "nobody has been at it"
    );
}

#[test]
fn one_that_windows_denies_us_is_asked_once() {
    let (mut rig, [.., three, _, _]) = desk();
    let mut admin = app("admin");
    admin.seen.elevated = true;
    let admin = rig.open_app(admin);
    let asked = rig.fake().trims;
    for win in [three, admin, three, admin] {
        rig.desk_mut().activate(win);
        rig.settle();
    }
    assert_eq!(rig.fake().trims, asked + 12, "the other one only");
    assert!(!rig.fake().edges.contains_key(&admin));
    assert_eq!(lit(&rig), []);
}

/// Nothing is said while the monitors change, and what has changed meanwhile afterwards.
#[test]
fn it_waits_for_the_monitors() {
    let (mut rig, [one, ..]) = desk();
    let now = rig.now;
    rig.noren.changing(now);
    rig.desk_mut().activate(one);
    rig.step();
    assert_eq!(rig.fake().trims, 0);
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    let Foreground::Known(Focus::Win(front)) = rig.noren.core().foreground() else {
        panic!("somebody is in front");
    };
    assert_eq!(lit(&rig), [front]);
}
