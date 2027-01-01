//! One row for each thing the stand-in can ask. Expected places follow from the
//! dwindle rule: a new tile halves the focused one along its longer side and takes
//! the right or lower half.

use crate::rig::{A, B, Rig, app, monitor};
use noren_core::{
    Ask, Call, Direction, Focus, Foreground, Gaps, MonitorSeen, Nonsense, Rect, Style, WinId,
    WindowState,
};

const ONE: WinId = WinId(1);
const TWO: WinId = WinId(2);
const THREE: WinId = WinId(3);
const FOUR: WinId = WinId(4);
const FIVE: WinId = WinId(5);

const LEFT: Rect = Rect::new(0, 40, 960, 1040);
const UPPER_RIGHT: Rect = Rect::new(960, 40, 960, 520);
const LOWER_RIGHT: Rect = Rect::new(960, 560, 960, 520);
const WHOLE: Rect = Rect::new(0, 40, 1920, 1040);

fn float(window: WinId) -> Ask {
    Ask::Float { window, on: true }
}

/// What is asked first, the request itself, and what must then be so.
type Row = (Vec<Ask>, Ask, fn(&mut Rig));

fn rows() -> Vec<Row> {
    vec![
        (vec![], Ask::FocusWindow(FIVE), |rig| {
            assert_eq!(rig.focused(), Some(FIVE));
            assert_eq!(rig.displayed(A), "3");
            assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(FIVE)));
        }),
        (vec![], Ask::FocusDirection(Direction::Left), |rig| {
            assert_eq!(rig.focused(), Some(ONE));
        }),
        // Past the last tile it goes on to the next monitor.
        (vec![], Ask::FocusDirection(Direction::Right), |rig| {
            assert_eq!(rig.focused(), Some(FOUR));
            assert_eq!(rig.view().focused_monitor, Some(B));
        }),
        (vec![], Ask::FocusMonitor(B), |rig| {
            assert_eq!(rig.focused(), Some(FOUR));
        }),
        (vec![], Ask::FocusWorkspace("3".into()), |rig| {
            assert_eq!(rig.displayed(A), "3");
            assert_eq!(rig.displayed(B), "2");
            assert_eq!(rig.focused(), Some(FIVE));
        }),
        // One that does not exist opens empty where the focus is.
        (vec![], Ask::FocusWorkspace("7".into()), |rig| {
            assert_eq!(rig.displayed(A), "7");
            assert_eq!(rig.focused(), None);
            assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Empty(A)));
        }),
        (
            vec![],
            Ask::MoveToWorkspace {
                window: THREE,
                workspace: "3".into(),
            },
            |rig| {
                assert_eq!(rig.workspace_of(THREE), "3");
                assert_eq!(rig.displayed(A), "1");
                assert_eq!(rig.focused(), Some(TWO));
                assert_eq!(rig.rect(TWO), Rect::new(960, 40, 960, 1040));
            },
        ),
        (
            vec![],
            Ask::FollowTo {
                window: THREE,
                workspace: "3".into(),
            },
            |rig| {
                assert_eq!(rig.workspace_of(THREE), "3");
                assert_eq!(rig.displayed(A), "3");
                assert_eq!(rig.focused(), Some(THREE));
                assert_eq!(rig.focus_calls().len(), 0, "it has the keyboard all along");
            },
        ),
        // Beside whoever has the keyboard, who keeps it.
        (
            vec![Ask::FocusMonitor(B)],
            Ask::ShowWorkspace {
                workspace: "3".into(),
                monitor: A,
            },
            |rig| {
                assert_eq!(
                    (rig.displayed(A), rig.displayed(B)),
                    ("3".into(), "2".into())
                );
                assert_eq!(rig.focused(), Some(FOUR));
                assert_eq!(rig.focus_calls().len(), 0);
            },
        ),
        (
            vec![],
            Ask::MoveDirection {
                window: THREE,
                direction: Direction::Left,
            },
            |rig| {
                assert_eq!(rig.rect(THREE), LEFT);
                assert_eq!(rig.rect(ONE), LOWER_RIGHT);
                assert_eq!(rig.rect(TWO), UPPER_RIGHT);
                assert_eq!(rig.focused(), Some(THREE));
            },
        ),
        // It is shown where it goes, and the monitor it left shows another.
        (
            vec![],
            Ask::MoveWorkspaceToMonitor {
                workspace: "1".into(),
                monitor: B,
            },
            |rig| {
                assert_eq!(rig.displayed(B), "1");
                assert_eq!(rig.displayed(A), "3");
                assert_eq!(rig.focused(), Some(THREE));
                assert_eq!(rig.view().focused_monitor, Some(B));
                assert_eq!(rig.rect(ONE), Rect::new(1920, 40, 960, 1040));
            },
        ),
        (
            vec![],
            Ask::RenameWorkspace {
                from: "1".into(),
                to: "8".into(),
            },
            |rig| {
                assert_eq!(rig.displayed(A), "8");
                assert_eq!(rig.workspace_of(ONE), "8");
                assert_eq!(rig.position_calls(), 0);
            },
        ),
        (vec![], Ask::Close(THREE), |rig| {
            assert!(!rig.fake().is_open(THREE));
            assert_eq!(rig.focused(), Some(TWO));
            assert_eq!(rig.rect(TWO), Rect::new(960, 40, 960, 1040));
        }),
        (vec![], float(THREE), |rig| {
            assert_eq!(rig.state_of(THREE), WindowState::Floating);
            // Where the app opened it.
            assert_eq!(rig.rect(THREE), Rect::new(200, 200, 800, 600));
            assert_eq!(rig.rect(TWO), Rect::new(960, 40, 960, 1040));
        }),
        (
            vec![float(THREE), Ask::FocusWindow(TWO)],
            Ask::Float {
                window: THREE,
                on: false,
            },
            |rig| {
                assert_eq!(rig.state_of(THREE), WindowState::Tiled);
                assert_eq!(rig.rect(THREE), LOWER_RIGHT);
            },
        ),
        // It floats where it was, and the others have its room.
        (vec![], PICK_UP, |rig| {
            assert_eq!(rig.state_of(TWO), WindowState::Floating);
            assert_eq!(rig.rect(TWO), Rect::new(960, 40, 960, 520));
            assert_eq!(rig.rect(THREE), Rect::new(960, 40, 960, 1040));
            assert_eq!(rig.focused(), Some(TWO));
        }),
        (
            vec![],
            Ask::StartResize {
                at: (1160, 140),
                button: None,
            },
            |rig| {
                assert_eq!(rig.focused(), Some(TWO));
                assert_eq!(rig.rect(TWO), UPPER_RIGHT);
                assert_eq!(rig.rect(THREE), LOWER_RIGHT);
            },
        ),
        // Over the upper half of what the mouse is on then.
        (
            vec![PICK_UP],
            Ask::PutDown {
                button: None,
                at: Some((100, 60)),
            },
            |rig| {
                assert_eq!(rig.state_of(TWO), WindowState::Tiled);
                assert_eq!(rig.rect(TWO), Rect::new(0, 40, 960, 520));
                assert_eq!(rig.rect(ONE), Rect::new(0, 560, 960, 520));
                assert_eq!(rig.focused(), Some(TWO));
            },
        ),
        (
            vec![float(THREE)],
            Ask::Pin {
                window: THREE,
                on: true,
            },
            |rig| {
                rig.ask(Ask::FocusWorkspace("3".into()));
                assert_eq!(rig.window(THREE).workspace, "3");
                rig.ask(Ask::FocusWindow(FIVE));
                rig.ask(Ask::Fullscreen {
                    window: FIVE,
                    maximized: false,
                });
                assert_eq!(rig.focused(), Some(FIVE));
                assert!(rig.fake().height(THREE) < rig.fake().height(FIVE));
                rig.ask(Ask::LeaveFullscreen(FIVE));
                // A video in it that fills the monitor stays where it is.
                let screen = Rect::new(0, 0, 1920, 1080);
                rig.desk_mut().activate(THREE);
                rig.desk_mut().app(THREE).seen.framed = false;
                rig.desk_mut().moves(THREE, screen);
                rig.settle();
                assert_eq!(rig.state_of(THREE), WindowState::Fullscreen);
                rig.ask(Ask::FocusWorkspace("1".into()));
                assert_eq!(rig.window(THREE).workspace, "3");
                assert!(!rig.fake().on_screen(THREE));
            },
        ),
        (
            vec![],
            Ask::Fullscreen {
                window: THREE,
                maximized: false,
            },
            |rig| {
                assert_eq!(rig.state_of(THREE), WindowState::Fullscreen);
                assert_eq!(rig.rect(THREE), Rect::new(0, 0, 1920, 1080));
                // The others keep their places.
                assert_eq!(rig.rect(ONE), LEFT);
                assert_eq!(rig.rect(TWO), UPPER_RIGHT);
            },
        ),
        (
            vec![],
            Ask::Fullscreen {
                window: THREE,
                maximized: true,
            },
            |rig| {
                assert_eq!(rig.state_of(THREE), WindowState::Maximized);
                assert_eq!(rig.rect(THREE), WHOLE);
            },
        ),
        (
            vec![Ask::Fullscreen {
                window: THREE,
                maximized: false,
            }],
            Ask::LeaveFullscreen(THREE),
            |rig| {
                assert_eq!(rig.state_of(THREE), WindowState::Tiled);
                assert_eq!(rig.rect(THREE), LOWER_RIGHT);
            },
        ),
        (
            vec![float(THREE)],
            Ask::MoveTo {
                window: THREE,
                x: 50,
                y: 60,
            },
            |rig| assert_eq!(rig.rect(THREE), Rect::new(50, 60, 800, 600)),
        ),
        (
            vec![float(THREE)],
            Ask::ResizeTo {
                window: THREE,
                w: 640,
                h: 480,
            },
            |rig| assert_eq!(rig.rect(THREE), Rect::new(200, 200, 640, 480)),
        ),
        // A tile on the right grows to the left.
        (
            vec![],
            Ask::ResizeTo {
                window: THREE,
                w: 1200,
                h: 520,
            },
            |rig| {
                assert_eq!(rig.rect(THREE), Rect::new(720, 560, 1200, 520));
                assert_eq!(rig.rect(ONE), Rect::new(0, 40, 720, 1040));
            },
        ),
        (
            vec![float(THREE)],
            Ask::ResizeBy {
                window: THREE,
                w: -100,
                h: 50,
            },
            // Around its middle.
            |rig| assert_eq!(rig.rect(THREE), Rect::new(250, 175, 700, 650)),
        ),
        // Omarchy's "expand window left" on the window on the right.
        (
            vec![],
            Ask::ResizeBy {
                window: THREE,
                w: -100,
                h: 0,
            },
            |rig| {
                assert_eq!(rig.rect(THREE), Rect::new(860, 560, 1060, 520));
                assert_eq!(rig.rect(ONE), Rect::new(0, 40, 860, 1040));
            },
        ),
        (vec![float(THREE)], Ask::Center(THREE), |rig| {
            assert_eq!(rig.rect(THREE), Rect::new(560, 260, 800, 600));
        }),
        (vec![], Ask::ToggleSplit(THREE), |rig| {
            assert_eq!(rig.rect(TWO), Rect::new(960, 40, 480, 1040));
            assert_eq!(rig.rect(THREE), Rect::new(1440, 40, 480, 1040));
        }),
        (
            vec![float(TWO), float(THREE)],
            Ask::Raise {
                window: TWO,
                top: true,
            },
            |rig| {
                assert!(rig.fake().height(TWO) < rig.fake().height(THREE));
            },
        ),
        // The bottom is the bottom of the floating ones: still over the tiles.
        (
            vec![float(TWO), float(THREE)],
            Ask::Raise {
                window: THREE,
                top: false,
            },
            |rig| {
                assert!(rig.fake().height(TWO) < rig.fake().height(THREE));
                assert!(rig.fake().height(THREE) < rig.fake().height(ONE));
            },
        ),
        (
            vec![],
            Ask::Style(Style {
                gaps: Gaps {
                    between: 10,
                    edges: [20; 4],
                },
                ..Style::default()
            }),
            |rig| {
                // 1920 less two edges and a gap leaves 1870, and 1040 leaves 990.
                assert_eq!(rig.rect(ONE), Rect::new(20, 60, 935, 1000));
                assert_eq!(rig.rect(TWO), Rect::new(965, 60, 935, 495));
                assert_eq!(rig.rect(THREE), Rect::new(965, 565, 935, 495));
            },
        ),
        (
            vec![],
            Ask::WorkspaceGaps {
                workspace: "2".into(),
                gaps: Some(Gaps {
                    between: 0,
                    edges: [0, 480, 520, 480],
                }),
            },
            |rig| {
                assert_eq!(rig.rect(FOUR), Rect::new(2400, 40, 960, 520));
                assert_eq!(rig.rect(ONE), LEFT);
            },
        ),
        (
            vec![],
            Ask::KeepPainting {
                workspace: "3".into(),
                on: true,
            },
            |rig| {
                let sheet = rig.fake().height_of(noren_core::Surface::Sheet(A));
                assert!(!rig.fake().on_screen(FIVE));
                assert!(Some(rig.fake().height(FIVE)) < sheet);
            },
        ),
    ]
}

/// That of the second window, where nothing else is.
const PICK_UP: Ask = Ask::PickUp {
    at: (1160, 140),
    button: None,
};

/// Which variant a request is. No `_`: a new one needs a row in the table.
fn number(ask: &Ask) -> usize {
    match ask {
        Ask::FocusWindow(_) => 0,
        Ask::FocusDirection(_) => 1,
        Ask::FocusMonitor(_) => 2,
        Ask::FocusWorkspace(_) => 3,
        Ask::MoveToWorkspace { .. } => 4,
        Ask::MoveDirection { .. } => 5,
        Ask::MoveWorkspaceToMonitor { .. } => 6,
        Ask::RenameWorkspace { .. } => 7,
        Ask::Close(_) => 8,
        Ask::Float { .. } => 9,
        Ask::Fullscreen { .. } => 10,
        Ask::LeaveFullscreen(_) => 11,
        Ask::MoveTo { .. } => 12,
        Ask::ResizeTo { .. } => 13,
        Ask::ResizeBy { .. } => 14,
        Ask::Center(_) => 15,
        Ask::ToggleSplit(_) => 16,
        Ask::Raise { .. } => 17,
        Ask::Style(_) => 18,
        Ask::WorkspaceGaps { .. } => 19,
        Ask::KeepPainting { .. } => 20,
        // Has tests of its own, in admission.rs.
        Ask::Admit(_) => 21,
        Ask::FollowTo { .. } => 22,
        Ask::ShowWorkspace { .. } => 23,
        Ask::Pin { .. } => 24,
        Ask::PickUp { .. } => 25,
        Ask::PutDown { .. } => 26,
        // So has this one, there too.
        Ask::StartResize { .. } => 27,
        Ask::Leave(_) => 28,
    }
}

/// What the user has in hand is out of it before anything else becomes of it.
#[test]
fn a_request_about_the_window_in_hand_ends_that() {
    let window = TWO;
    for ask in [
        Ask::ResizeTo {
            window,
            w: 300,
            h: 200,
        },
        Ask::MoveTo { window, x: 0, y: 0 },
        Ask::Center(window),
        Ask::FollowTo {
            window,
            workspace: "3".into(),
        },
        Ask::Fullscreen {
            window,
            maximized: true,
        },
        Ask::Float { window, on: false },
    ] {
        let (mut rig, _) = Rig::desk();
        rig.ask(PICK_UP);
        assert!(rig.noren.core().carries());
        rig.ask(ask.clone());
        assert!(!rig.noren.core().carries(), "{ask:?}");
        assert_ne!(rig.state_of(TWO), WindowState::Floating, "{ask:?}");
    }
    let (mut rig, _) = Rig::desk();
    rig.ask(PICK_UP);
    rig.ask(Ask::FocusWindow(ONE));
    rig.ask(Ask::Center(THREE));
    assert!(rig.noren.core().carries());
}

#[test]
fn every_request_does_what_it_says() {
    let mut covered = vec![21];
    for (first, ask, holds) in rows() {
        let (mut rig, _) = Rig::desk();
        // With gaps the tiles leave room, as they should.
        rig.tiles_fill = !matches!(ask, Ask::Style(_) | Ask::WorkspaceGaps { .. });
        covered.push(number(&ask));
        for ask in first {
            rig.ask(ask);
        }
        rig.forget_calls();
        println!("{ask:?}");
        rig.ask(ask);
        holds(&mut rig);
    }
    covered.sort_unstable();
    covered.dedup();
    assert_eq!(covered, (0..=27).collect::<Vec<_>>());
}

#[test]
fn a_request_that_makes_no_sense_changes_nothing() {
    let gone = WinId(99);
    let rows = [
        (Ask::FocusWindow(gone), Nonsense::NoWindow(gone)),
        (Ask::Close(gone), Nonsense::NoWindow(gone)),
        (
            Ask::FocusMonitor(noren_core::MonitorId(9)),
            Nonsense::NoMonitor(noren_core::MonitorId(9)),
        ),
        (
            Ask::MoveWorkspaceToMonitor {
                workspace: "9".into(),
                monitor: B,
            },
            Nonsense::NoWorkspace("9".into()),
        ),
        (
            Ask::RenameWorkspace {
                from: "1".into(),
                to: "2".into(),
            },
            Nonsense::NameTaken("2".into()),
        ),
        // Not on screen, but with a window on it that is up.
        (
            Ask::RenameWorkspace {
                from: "1".into(),
                to: "3".into(),
            },
            Nonsense::NameTaken("3".into()),
        ),
        (
            Ask::RenameWorkspace {
                from: "1".into(),
                to: "special:x".into(),
            },
            Nonsense::OtherKind("special:x".into()),
        ),
    ];
    let (mut rig, _) = Rig::desk();
    let before = (rig.view(), rig.noren.core().wanted().clone());
    for (ask, error) in rows {
        assert_eq!(rig.say(ask), Err(error));
        assert_eq!((rig.view(), rig.noren.core().wanted().clone()), before);
    }
    assert_eq!(rig.step().again, None);
    assert_eq!(rig.fake().calls, []);
}

#[test]
fn a_switch_costs_one_call_a_window_and_one_focus() {
    for each in [3, 10] {
        let mut rig = Rig::new();
        for name in ["5", "1"] {
            rig.ask(Ask::FocusWorkspace(name.into()));
            for _ in 0..each {
                rig.open("app");
            }
        }
        rig.forget_calls();
        rig.ask(Ask::FocusWorkspace("5".into()));
        assert_eq!(rig.position_calls(), 2 * each);
        assert_eq!(rig.focus_calls().len(), 1);
        // The windows are placed before the focus moves.
        assert!(matches!(rig.fake().calls[0], Call::Place { .. }));
    }
}

#[test]
fn a_window_that_was_just_minimised_goes_where_it_is_asked_to() {
    let send = |workspace: &str| Ask::MoveToWorkspace {
        window: TWO,
        workspace: workspace.into(),
    };
    // Also to where it is already.
    for (ask, workspace) in [(Ask::FocusWindow(TWO), "1"), (send("1"), "1")] {
        let (mut rig, _) = Rig::desk();
        rig.desk_mut().minimize(TWO);
        rig.step();
        println!("{ask:?}");
        let focused = matches!(ask, Ask::FocusWindow(_)).then_some(TWO);
        rig.say(ask).unwrap();
        assert_eq!(rig.state_of(TWO), WindowState::Tiled, "said at once");
        assert_eq!(rig.workspace_of(TWO), workspace);
        rig.settle();
        assert_eq!(rig.focused(), focused.or(Some(THREE)));
        assert!(rig.fake().on_screen(TWO));
        assert_eq!(rig.state_of(TWO), WindowState::Tiled);
    }
}

/// As Hyprland does it, and what belongs to a window goes along.
#[test]
fn a_tile_trades_places_with_one_on_the_next_monitor() {
    let trade = |window, direction| Ask::MoveDirection { window, direction };
    let (mut rig, [one, two, three, four, five]) = Rig::desk();
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(three);
    let dialog = rig.open_app(dialog);
    rig.ask(Ask::MoveTo {
        window: dialog,
        x: 1000,
        y: 600,
    });
    rig.ask(Ask::FocusWindow(three));
    let all = [one, two, three, four, five, dialog];
    let before = all.map(|win| (rig.workspace_of(win), rig.rect(win)));

    rig.ask(trade(three, Direction::Right));
    let far = Rect::new(1920, 40, 1920, 1040);
    assert_eq!(
        (rig.rect(three), rig.workspace_of(three)),
        (far, "2".into())
    );
    assert_eq!(rig.rect(four), LOWER_RIGHT);
    assert_eq!(rig.workspace_of(four), "1");
    assert_eq!([rig.rect(one), rig.rect(two)], [LEFT, UPPER_RIGHT]);
    assert_eq!(rig.workspace_of(dialog), "2");
    assert_eq!(
        rig.rect(dialog),
        Rect::new(2920, 600, 800, 600).within(&far)
    );
    assert_eq!(rig.focused(), Some(three));
    assert_eq!(rig.view().focused_monitor, Some(B));

    // The one it traded with was used last there, and is nearest.
    rig.ask(trade(three, Direction::Left));
    let after = all.map(|win| (rig.workspace_of(win), rig.rect(win)));
    assert_eq!(after[..5], before[..5]);
    assert_eq!(rig.view().focused_monitor, Some(A));

    // Not with one that nobody sees, nor with what is not a tile, nor out of a special one.
    rig.ask(Ask::Float {
        window: four,
        on: true,
    });
    rig.forget_calls();
    rig.ask(trade(three, Direction::Right));
    assert_eq!(rig.position_calls(), 0);
    rig.ask(Ask::Float {
        window: four,
        on: false,
    });
    rig.ask(Ask::MoveToWorkspace {
        window: three,
        workspace: "special:s".into(),
    });
    rig.ask(Ask::FocusWorkspace("special:s".into()));
    rig.forget_calls();
    rig.ask(trade(three, Direction::Right));
    assert_eq!(rig.position_calls(), 0);
}

/// The user maximises a window that is just being given another place, or something minimises it:
/// when we have looked and not yet placed it, or before that call lands.
#[test]
fn what_the_user_does_to_a_window_as_it_is_moved_is_not_undone() {
    for lands in [false, true] {
        for (work, expected) in [
            (None, WindowState::Tiled),
            (Some(WHOLE), WindowState::Maximized),
        ] {
            let mut rig = Rig::new();
            rig.tiles_fill = false;
            let [left, right] = ["left", "right"].map(|name| rig.open(name));
            rig.pass(5000);
            rig.settle();
            if !lands {
                rig.desk_mut().meanwhile = Some((right, work));
            }
            rig.press(right);
            // Both tiles become smaller.
            let gaps = Gaps {
                between: 30,
                ..Gaps::default()
            };
            rig.say(Ask::Style(Style {
                gaps,
                ..Style::default()
            }))
            .unwrap();
            rig.step();
            if lands {
                match work {
                    Some(work) => rig.desk_mut().maximize(right, work),
                    None => rig.desk_mut().minimize(right),
                }
            }
            rig.settle();
            assert_eq!(rig.state_of(right), expected, "lands {lands}");
            assert_eq!(rig.state_of(left), WindowState::Tiled);
            // Its button was pressed.
            let away = rig.workspace_of(right) == "special:minimized";
            assert_eq!(away, work.is_none());
        }
    }
}

/// One that will not stay up is minimised for the shell, which knows of nobody on 3 then.
#[test]
fn a_number_that_only_minimised_windows_have_can_be_given_away() {
    let (mut rig, _) = Rig::desk();
    rig.ask(Ask::FocusWorkspace("3".into()));
    rig.desk_mut().app(FIVE).sinks = usize::MAX;
    rig.settle();
    rig.ask(Ask::FocusWorkspace("1".into()));
    rig.desk_mut().app(FIVE).sinks = 0;
    rig.forget_calls();
    rig.ask(Ask::RenameWorkspace {
        from: "1".into(),
        to: "3".into(),
    });
    assert_eq!(rig.displayed(A), "3");
    assert!(!rig.has_workspace("1"));
    let named = |ws: &&noren_core::WorkspaceView| ws.name == "3";
    assert_eq!(rig.view().workspaces.iter().filter(named).count(), 1);
    assert_eq!(rig.position_calls(), 0);
    // It stays with the number.
    assert_eq!(rig.workspace_of(FIVE), "3");
    assert_eq!(rig.state_of(FIVE), WindowState::Minimized);
    rig.ask(Ask::FocusWindow(FIVE));
    assert_eq!(rig.displayed(A), "3");
    assert!(
        [ONE, TWO, THREE, FIVE]
            .iter()
            .all(|win| rig.fake().on_screen(*win))
    );
}

#[test]
fn a_tile_that_goes_gives_its_room_away() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    assert_eq!(rig.rect(two), UPPER_RIGHT);
    assert_eq!(rig.rect(three), LOWER_RIGHT);
    rig.desk_mut().quit(one);
    rig.settle();
    assert_eq!(rig.rect(two), Rect::new(0, 40, 1920, 520));
}

/// GlazeWM gives the same pictures, on the same shapes, in the stand-in's tests.
#[test]
fn a_new_window_takes_the_second_half_along_the_longer_side_of_the_one_in_front() {
    // On an ultrawide the third is beside the second and the fourth below the third. On a
    // monitor of 16 to 9 the third is below already.
    let wide = [
        [0, 0, 1920, 1600],
        [1920, 0, 960, 1600],
        [2880, 0, 960, 800],
        [2880, 800, 960, 800],
    ];
    let usual = [
        [0, 0, 1280, 1440],
        [1280, 0, 1280, 720],
        [1280, 720, 640, 720],
        [1920, 720, 640, 720],
    ];
    for (size, expected) in [((3840, 1600), wide), ((2560, 1440), usual)] {
        let whole = Rect::new(0, 0, size.0, size.1);
        let mut rig = Rig::on(vec![MonitorSeen {
            rect: whole,
            work: whole,
            ..monitor("1", 0)
        }]);
        let wins = ["a", "b", "c", "d"].map(|name| rig.open(name));
        let expected = expected.map(|[x, y, w, h]| Rect::new(x, y, w, h));
        assert_eq!(wins.map(|win| rig.rect(win)), expected, "{size:?}");
    }
}

#[test]
fn gaps_grow_with_the_monitors_scale() {
    let mut big = crate::rig::monitor("1", 0);
    big.dpi = 144;
    let mut rig = Rig::on(vec![big]);
    rig.tiles_fill = false;
    let win = rig.open_app(app("one"));
    rig.style(
        Gaps {
            between: 0,
            edges: [10; 4],
        },
        false,
    );
    assert_eq!(rig.rect(win), Rect::new(15, 55, 1890, 1010));
}
