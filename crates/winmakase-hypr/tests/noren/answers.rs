//! What Noren says to what it cannot do.

use crate::rig::{Rig, app, handle};
use noren_core::{Call, Outline};
use winmakase_hypr::backend::{Action, Backend, Direction, FLOATS, Gaps, Look, Refused};
use winmakase_hypr::model::{Reason, Rect, WindowState};

fn look() -> Look {
    Look {
        border_size: 0,
        frame: false,
        square: false,
        ..Look::default()
    }
}

#[test]
fn the_pinned_look_reaches_both_stops_and_zero_takes_away_the_whole_border() {
    let config = r#"dofile(omarchy .. "/looknfeel.lua")"#;
    let mut start = crate::start::Start::new(
        "frame",
        config,
        vec![crate::rig::monitor(1, 96)],
        &[(0, false), (0, false)],
    );
    start.settle();
    {
        let desk = start.desk.borrow();
        let rings = &desk.desk().rings;
        assert_eq!(rings.len(), 2);
        let active = rings[&crate::start::in_front(&desk).unwrap()];
        assert_eq!(active.width, 2);
        assert_eq!(
            active.colour,
            noren_core::Gradient {
                from: 0xee33ccff,
                to: 0xee00ff99,
                millidegrees: 45000
            }
        );
        assert!(
            rings
                .values()
                .any(|r| r.colour == noren_core::Gradient::solid(0xaa595959))
        );
    }
    start
        .server
        .answer("eval hl.config({ general = { border_size = 0 } })");
    start.server.settle();
    start.settle();
    let desk = start.desk.borrow();
    assert!(desk.desk().rings.is_empty());
    assert!(
        desk.desk()
            .edges
            .values()
            .all(|(line, _)| *line == Outline::Without)
    );
    assert_eq!(desk.desk().rect(noren_core::WinId(1)).x, 10);
}

fn says(answer: Result<(), Refused>, reason: Reason) {
    let Err(Refused::Failed(why)) = &answer else {
        panic!("{answer:?}");
    };
    assert!(why.contains(&reason.to_string()), "{why}");
}

/// Everything that would put this window somewhere.
fn placing(window: u64) -> Vec<Action> {
    let direction = Direction::Left;
    vec![
        Action::MoveToWorkspace {
            window,
            workspace: "3".into(),
        },
        Action::MoveDirection { window, direction },
        Action::Float { window, on: true },
        Action::Float { window, on: false },
        Action::Fullscreen {
            window,
            maximized: false,
        },
        Action::Fullscreen {
            window,
            maximized: true,
        },
        Action::LeaveFullscreen(window),
        Action::MoveTo { window, x: 0, y: 0 },
        Action::ResizeTo { window, w: 9, h: 9 },
        Action::ResizeBy { window, w: 9, h: 9 },
        Action::Center(window),
        Action::ToggleSplit(window),
        Action::Raise { window, top: true },
    ]
}

#[test]
fn a_window_it_may_not_place_is_listed_with_the_reason_and_can_have_the_focus() {
    let mut rig = Rig::desk();
    let mut admin = app("regedit", 4);
    admin.seen.elevated = true;
    let mut clock = app("clock", 5);
    clock.seen.on_top = true;
    rig.open(admin);
    rig.open(clock);
    let window = |number| handle(number);
    for (number, reason) in [(4, Reason::Elevated), (5, Reason::AlwaysOnTop)] {
        assert_eq!(rig.window(number).unmanaged, Some(reason));
        rig.fake().calls.clear();
        for action in placing(window(number)) {
            says(rig.say(action), reason);
        }
        assert_eq!(rig.holds(), 0, "nobody waits for a refusal");
        rig.say(Action::Admit(window(number))).unwrap();
        rig.settle();
        let calls = &rig.fake().calls;
        let places = |call: &Call| matches!(call, Call::Place { moves, .. } if !moves.is_empty());
        assert!(!calls.iter().any(places), "{calls:?}");
        rig.focus(number);
        assert_eq!(rig.focused(), Some(window(number)));
    }
    says(rig.say(Action::Close(window(4))), Reason::Elevated);
    rig.run(Action::Close(window(5)));
    assert_eq!(rig.state().windows.len(), 4, "that one may close");
}

#[test]
fn one_that_refuses_its_size_is_a_tile_like_any_other() {
    let mut rig = Rig::desk();
    let mut wide = app("wide", 4);
    wide.least = (2500, 900);
    rig.open(wide);
    assert_eq!(rig.window(4).unmanaged, Some(Reason::RefusesSize));
    let window = handle(4);
    let direction = Direction::Left;
    rig.say(Action::MoveDirection { window, direction })
        .unwrap();
    let Rect { x, y, .. } = rig.window(4).rect;
    assert_eq!((x, y), (0, 40));
    let workspace = "3".to_owned();
    rig.say(Action::MoveToWorkspace { window, workspace })
        .unwrap();
    assert_eq!(rig.window(4).workspace, "3");
}

#[test]
fn what_makes_no_sense_failed_and_changes_nothing() {
    let mut rig = Rig::desk();
    let before = rig.state();
    let nowhere = 0xBAD;
    let mut all = placing(nowhere);
    all.extend([
        Action::FocusWindow(nowhere),
        Action::Admit(nowhere),
        Action::Close(nowhere),
        Action::FocusMonitor("77".into()),
        Action::FocusMonitor("DP-1".into()),
        Action::MoveWorkspaceToMonitor {
            workspace: "1".into(),
            monitor: "77".into(),
        },
    ]);
    for action in all {
        let answer = rig.say(action.clone());
        assert!(
            matches!(answer, Err(Refused::Failed(_))),
            "{action:?}: {answer:?}"
        );
    }
    assert_eq!(rig.holds(), 0);
    let after = rig.state();
    assert_eq!(format!("{after:?}"), format!("{before:?}"));
}

#[test]
fn it_does_what_the_look_says() {
    let mut rig = Rig::desk();
    let gaps = Gaps {
        between: 10,
        edges: [20, 20, 20, 20],
    };
    rig.noren.look(&Look { gaps, ..look() }).unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(20, 60, 935, 1000));
    assert_eq!(rig.window(2).rect, Rect::new(965, 60, 935, 1000));

    for (border_size, line) in [(2, Outline::Of([51, 204, 255])), (0, Outline::Without)] {
        let look = Look {
            border_size,
            active_border: noren_core::Gradient::solid(0xee33ccff),
            inactive_border: noren_core::Gradient::solid(0xee33ccff),
            square: true,
            ..look()
        };
        rig.noren.look(&look).unwrap();
        rig.settle();
        let edges = &rig.fake().edges;
        assert_eq!(edges.len(), 3);
        assert!(
            edges.values().all(|edge| *edge == (line, true)),
            "{edges:?}"
        );
    }
}

#[test]
fn it_floats_what_belongs_to_the_agents_and_says_so() {
    let mut rig = Rig::desk();
    let agent = "special:agent".to_owned();
    let apart = vec![agent.clone()];
    let answer = rig.noren.look(&Look { apart, ..look() });
    assert_eq!(answer, Err(Refused::Cannot(FLOATS)));
    let send = |workspace: &str| Action::MoveToWorkspace {
        window: handle(1),
        workspace: workspace.into(),
    };
    rig.run(send(&agent));
    assert_eq!(rig.window(1).state, WindowState::Floating);
    rig.run(send("1"));
    assert_eq!(rig.window(1).state, WindowState::Tiled);
}

#[test]
fn a_workspace_may_have_gaps_of_its_own_and_paint_while_hidden() {
    let mut rig = Rig::desk();
    let gaps = Some(Gaps {
        between: 0,
        edges: [0, 100, 400, 100],
    });
    let own = |workspace: &str, gaps| Action::WorkspaceGaps {
        workspace: workspace.into(),
        gaps,
    };
    // On a workspace that is not there yet, and on one that is.
    rig.say(own("special:console", gaps)).unwrap();
    rig.say(own("1", gaps)).unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(100, 40, 860, 640));
    rig.say(own("1", None)).unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(0, 40, 960, 1040));
    for on in [true, false] {
        let workspace = "special:agent".to_owned();
        rig.say(Action::KeepPainting { workspace, on }).unwrap();
    }
}

/// The stand-in asks this each time it wakes, and ends when there is an answer.
#[test]
fn it_says_that_it_has_broken_down_and_not_when_the_panic_chord_ends_it() {
    let rig = Rig::desk();
    assert_eq!(rig.noren.broken(), None);
    rig.clock.gone.set(true);
    let why = rig.noren.broken().unwrap();
    assert!(why.contains("broken down"), "{why}");
    // For the whole process, so no other test can ask.
    rig.noren.way_out()();
    assert_eq!(rig.noren.broken(), None);
}

#[test]
fn the_mouse_brings_the_focus_only_when_the_look_says_so() {
    let mut rig = Rig::desk();
    // Window 1 is on the left, window 2 on the right.
    let point = |rig: &mut Rig, x| {
        rig.fake().pointer = (x, 500);
        rig.desk.pointer(rig.clock.now.get());
        rig.settle();
        rig.focused()
    };
    assert_eq!(point(&mut rig, 300), Some(handle(2)));
    assert_eq!(point(&mut rig, 1500), Some(handle(2)));
    let follow_mouse = true;
    rig.noren
        .look(&Look {
            follow_mouse,
            ..look()
        })
        .unwrap();
    assert_eq!(point(&mut rig, 300), Some(handle(1)));
    // A menu that is not listed has the keyboard.
    rig.focus(2);
    point(&mut rig, 1500);
    rig.fake().look_away();
    rig.settle();
    rig.fake().pointer = (320, 500);
    rig.desk.pointer(rig.clock.now.get());
    rig.settle();
    assert!(matches!(
        rig.fake().foreground(),
        noren_core::Foreground::Other(_)
    ));
}
