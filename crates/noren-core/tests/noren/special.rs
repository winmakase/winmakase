//! Special workspaces: the scratchpad and the console.

use crate::rig::{A, B, Rig};
use noren_core::{Ask, Direction, Focus, Foreground, Rect, Style, Surface, WinId, WindowState};

const PAD: &str = "special:scratchpad";

/// The usual desk with one window on an open scratchpad.
fn with_pad() -> (Rig, [WinId; 5], WinId) {
    let (mut rig, windows) = Rig::desk();
    rig.ask(Ask::FocusWorkspace(PAD.into()));
    let pad = rig.open("pad");
    rig.forget_calls();
    (rig, windows, pad)
}

#[test]
fn it_opens_over_the_regular_one_which_stays_on_screen() {
    let (rig, [one, ..], pad) = with_pad();
    assert_eq!(rig.special(A).as_deref(), Some(PAD));
    assert_eq!(rig.displayed(A), "1");
    assert_eq!(rig.focused(), Some(pad));
    let dimmer = rig.fake().height_of(Surface::Dimmer(A)).unwrap();
    assert!(rig.fake().height(pad) < dimmer);
    assert!(dimmer < rig.fake().height(one));
    let stages = rig.noren.core().wanted().stages.clone();
    assert_eq!(
        stages.iter().map(|s| s.dim).collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn asking_for_what_is_beneath_closes_it() {
    for (ask, focused) in [
        (Ask::FocusWorkspace("1".into()), WinId(3)),
        (Ask::FocusWindow(WinId(1)), WinId(1)),
        (Ask::FocusWorkspace("3".into()), WinId(5)),
    ] {
        let (mut rig, _, pad) = with_pad();
        rig.ask(ask);
        assert_eq!(rig.special(A), None);
        assert_eq!(rig.focused(), Some(focused));
        assert!(!rig.fake().on_screen(pad));
    }
}

#[test]
fn it_keeps_the_mouse_and_the_direction_keys_to_itself() {
    let (mut rig, _, pad) = with_pad();
    rig.style(Default::default(), true);
    let float = |window| Ask::Float { window, on: true };
    rig.ask(float(pad));
    for direction in [Direction::Left, Direction::Right] {
        rig.ask(Ask::FocusDirection(direction));
        assert_eq!(rig.focused(), Some(pad));
    }
    // Window 1 is under the first point, window 4 on the other monitor under the last.
    for x in [10, 20, 2500] {
        rig.mouse(x, 1000);
        rig.settle();
        assert_eq!(rig.focused(), Some(pad));
        assert_eq!(rig.special(A).as_deref(), Some(PAD));
        assert_eq!(rig.view().focused_monitor, Some(A));
    }
}

#[test]
fn where_the_look_says_so_windows_float_and_are_not_resized() {
    const AGENT: &str = "special:agent";
    let (mut rig, [one, two, ..]) = Rig::desk();
    rig.ask(Ask::Style(Style {
        floating: vec![AGENT.into()],
        ..Style::default()
    }));
    let send = |window, workspace: &str| Ask::MoveToWorkspace {
        window,
        workspace: workspace.into(),
    };
    // As it opened. A third and a fourth would not get their halves either.
    let own = Rect::new(200, 200, 800, 600);
    for win in [one, two] {
        rig.ask(send(win, AGENT));
        assert_eq!(rig.state_of(win), WindowState::Floating);
        assert_eq!(rig.rect(win), own);
    }
    rig.ask(Ask::FocusWorkspace(AGENT.into()));
    let new = rig.open("new");
    assert_eq!(rig.state_of(new), WindowState::Floating);
    // Elsewhere it is a tile, unless somebody made it float.
    rig.ask(send(one, "1"));
    assert_eq!(rig.state_of(one), WindowState::Tiled);
    rig.ask(send(one, AGENT));
    assert_eq!(rig.state_of(one), WindowState::Floating);
    rig.ask(Ask::Float {
        window: two,
        on: true,
    });
    rig.ask(send(two, "1"));
    assert_eq!(rig.state_of(two), WindowState::Floating);
}

#[test]
fn it_can_open_empty_and_closes_when_its_last_window_leaves() {
    let (mut rig, [.., three, _, _]) = Rig::desk();
    rig.ask(Ask::FocusWorkspace(PAD.into()));
    assert_eq!(rig.special(A).as_deref(), Some(PAD));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Empty(A)));
    let pad = rig.open("pad");
    rig.desk_mut().quit(pad);
    rig.settle();
    assert_eq!(rig.special(A), None);
    assert!(!rig.has_workspace(PAD));
    assert_eq!(rig.focused(), Some(three));

    // The same when it is sent away, to where nobody sees it.
    rig.ask(Ask::FocusWorkspace(PAD.into()));
    let window = rig.open("pad");
    let workspace = "3".into();
    rig.ask(Ask::MoveToWorkspace { window, workspace });
    assert_eq!((rig.special(A), rig.has_workspace(PAD)), (None, false));
    assert_eq!(rig.focused(), Some(three));
}

#[test]
fn a_window_can_be_put_away_there_without_opening_it() {
    let (mut rig, [.., three, _, _]) = Rig::desk();
    rig.ask(Ask::MoveToWorkspace {
        window: three,
        workspace: PAD.into(),
    });
    assert_eq!(rig.special(A), None);
    assert!(!rig.fake().on_screen(three));
    // It comes to the monitor in use, as the stand-in asks for it.
    rig.ask(Ask::FocusMonitor(B));
    rig.ask(Ask::MoveWorkspaceToMonitor {
        workspace: PAD.into(),
        monitor: B,
    });
    rig.ask(Ask::FocusWorkspace(PAD.into()));
    assert_eq!(rig.special(B).as_deref(), Some(PAD));
    assert_eq!(rig.focused(), Some(three));
}
