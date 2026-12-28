//! What the stand-in sees: the desktop as it is, with what it just asked already in it.

use crate::rig::{Rig, app, handle, monitor};
use std::collections::HashMap;
use winmakase_hypr::backend::{Action, Backend, Direction};
use winmakase_hypr::model::{RawState, Rect, WindowState};

#[test]
fn everything_has_its_real_name() {
    let mut rig = Rig::desk();
    let state = rig.state();
    let [left, right] = &state.monitors[..] else {
        panic!("{:?}", state.monitors);
    };
    assert_eq!(left.device, r"\\.\DISPLAY1");
    assert_eq!(right.device, r"\\.\DISPLAY2");
    assert_eq!((left.scale, right.scale), (1.0, 1.5));
    assert_eq!(right.rect, Rect::new(1920, 0, 1920, 1080));
    assert_eq!(right.work, Rect::new(1920, 40, 1920, 1040));
    assert_eq!(state.focused_monitor.as_ref(), Some(&left.id));
    assert_eq!(state.focused_window, Some(handle(2)));

    let names = |w: &winmakase_hypr::model::RawWorkspace| (w.name.clone(), w.monitor.clone());
    let mut workspaces: Vec<_> = state.workspaces.iter().map(names).collect();
    workspaces.sort();
    let on = |name: &str, id: &String| (name.to_owned(), id.clone());
    let expected = [on("1", &left.id), on("2", &right.id), on("3", &left.id)];
    assert_eq!(workspaces, expected);

    let one = rig.window(1);
    assert_eq!((one.process.as_str(), one.pid), ("one", 101));
    assert_eq!(
        (one.title.as_str(), one.workspace.as_str()),
        ("one's title", "1")
    );
    assert_eq!(one.state, WindowState::Tiled);
    // Half of what is under the bar.
    assert_eq!(one.rect, Rect::new(0, 40, 960, 1040));
    assert!(!one.unplaced && !one.modal && one.unmanaged.is_none());
}

#[test]
fn it_looks_straight_after_an_action_and_sees_what_that_did() {
    let mut rig = Rig::desk();
    let one = handle(1);
    // The desk has done nothing yet, each time.
    rig.say(Action::FocusWindow(one)).unwrap();
    assert_eq!(rig.focused(), Some(one));
    rig.say(Action::FocusDirection(Direction::Right)).unwrap();
    assert_eq!(rig.focused(), Some(handle(2)));
    rig.say(Action::FocusWorkspace("3".into())).unwrap();
    assert_eq!(rig.displayed(), "3");
    assert_eq!(rig.focused(), Some(handle(3)));
    let right = rig.monitor(1).id;
    rig.say(Action::FocusMonitor(right.clone())).unwrap();
    assert_eq!(rig.state().focused_monitor, Some(right.clone()));
    assert_eq!(rig.focused(), None);

    let workspace = "3".to_owned();
    let monitor = right.clone();
    rig.say(Action::MoveWorkspaceToMonitor { workspace, monitor })
        .unwrap();
    let state = rig.state();
    let third = state.workspaces.iter().find(|w| w.name == "3").unwrap();
    assert_eq!(third.monitor, right);
    let (from, to) = ("3".into(), "mail".into());
    rig.say(Action::RenameWorkspace { from, to }).unwrap();
    assert_eq!(rig.window(3).workspace, "mail");

    let workspace = "7".to_owned();
    rig.say(Action::MoveToWorkspace {
        window: one,
        workspace,
    })
    .unwrap();
    assert_eq!(rig.window(1).workspace, "7");
    assert_eq!(
        rig.window(2).rect,
        Rect::new(0, 40, 1920, 1040),
        "alone now"
    );
}

#[test]
fn a_window_can_be_put_anywhere_and_back() {
    let mut rig = Rig::desk();
    let window = handle(1);
    let half = Rect::new(0, 40, 960, 1040);
    let direction = Direction::Right;
    rig.say(Action::MoveDirection { window, direction })
        .unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(960, 40, 960, 1040));
    let direction = Direction::Left;
    rig.say(Action::MoveDirection { window, direction })
        .unwrap();
    assert_eq!(rig.window(1).rect, half);
    rig.say(Action::ToggleSplit(window)).unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(0, 40, 1920, 520));
    rig.say(Action::ToggleSplit(window)).unwrap();

    rig.say(Action::Fullscreen {
        window,
        maximized: false,
    })
    .unwrap();
    assert_eq!(rig.window(1).state, WindowState::Fullscreen);
    assert_eq!(rig.window(1).rect, Rect::new(0, 0, 1920, 1080));
    rig.say(Action::LeaveFullscreen(window)).unwrap();
    rig.say(Action::Fullscreen {
        window,
        maximized: true,
    })
    .unwrap();
    assert_eq!(rig.window(1).state, WindowState::Maximized);
    assert_eq!(rig.window(1).rect, Rect::new(0, 40, 1920, 1040));
    rig.say(Action::LeaveFullscreen(window)).unwrap();
    assert_eq!(rig.window(1).rect, half);

    rig.say(Action::Float { window, on: true }).unwrap();
    assert_eq!(rig.window(1).state, WindowState::Floating);
    rig.say(Action::ResizeTo {
        window,
        w: 600,
        h: 400,
    })
    .unwrap();
    rig.say(Action::MoveTo {
        window,
        x: 100,
        y: 90,
    })
    .unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(100, 90, 600, 400));
    rig.say(Action::ResizeBy {
        window,
        w: 20,
        h: -30,
    })
    .unwrap();
    let Rect { w, h, .. } = rig.window(1).rect;
    assert_eq!((w, h), (620, 370));
    rig.say(Action::Center(window)).unwrap();
    assert_eq!(rig.window(1).rect, Rect::new(650, 375, 620, 370));
    rig.say(Action::Float { window, on: false }).unwrap();
    assert_eq!(rig.window(1).state, WindowState::Tiled);
}

#[test]
fn a_new_window_waits_for_the_rules() {
    let mut rig = Rig::desk();
    let there = rig.window(1).rect;
    rig.fake().open(app("new", 4));
    let next = rig.step();
    assert!(next.pulse, "nobody here asked for it");
    let new = rig.window(4);
    assert!(new.unplaced);
    assert_eq!(new.workspace, "1");
    assert_eq!(rig.window(1).rect, there, "nobody makes room yet");

    // A rule that sends it away comes first, and it never makes room here.
    let (window, workspace) = (handle(4), "5".to_owned());
    rig.say(Action::MoveToWorkspace { window, workspace })
        .unwrap();
    rig.say(Action::Admit(window)).unwrap();
    rig.settle();
    let new = rig.window(4);
    assert!(!new.unplaced);
    assert_eq!(new.workspace, "5");
    assert_eq!(rig.window(1).rect, there);
}

/// Nobody sees it on a hidden workspace, and Omarchy has nothing to do with it.
#[test]
fn a_window_that_was_minimised_is_said_to_be_where_it_belongs() {
    let mut rig = Rig::desk();
    let window = handle(3);
    rig.fake().minimize(noren_core::WinId(3));
    rig.settle();
    assert_eq!(rig.window(3).state, WindowState::Tiled);
    assert_eq!(rig.window(3).workspace, "3");
    // As Omarchy's dock brings one back: to where it is already, and with the focus.
    let workspace = "3".to_owned();
    rig.say(Action::MoveToWorkspace { window, workspace })
        .unwrap();
    assert_eq!(rig.window(3).state, WindowState::Tiled);
    rig.say(Action::FocusWindow(window)).unwrap();
    rig.settle();
    assert_eq!(rig.window(3).state, WindowState::Tiled);
    assert_eq!(rig.focused(), Some(window));
    assert!(rig.fake().on_screen(noren_core::WinId(3)));
}

#[test]
fn a_special_workspace_is_over_the_regular_one() {
    let mut rig = Rig::desk();
    let pad = "special:pad".to_owned();
    let window = handle(1);
    rig.run(Action::MoveToWorkspace {
        window,
        workspace: pad.clone(),
    });
    assert_eq!(rig.monitor(0).special, None);

    let open = |rig: &mut Rig| {
        rig.run(Action::FocusWorkspace(pad.clone()));
        let monitor = rig.monitor(0);
        assert_eq!(monitor.special, Some(pad.clone()));
        assert_eq!(monitor.displayed.as_deref(), Some("1"));
        assert_eq!(rig.focused(), Some(window));
    };
    open(&mut rig);
    let names: Vec<_> = rig.state().workspaces.into_iter().map(|w| w.name).collect();
    assert!(
        names.contains(&pad) && names.contains(&"1".into()),
        "{names:?}"
    );
    // Among the windows of that one, and there is no other.
    let _ = rig.say(Action::FocusDirection(Direction::Right));
    assert_eq!(rig.focused(), Some(window));

    // Asking for the regular one closes it, and so does a window that is under it.
    rig.run(Action::FocusWorkspace("1".into()));
    assert_eq!(rig.monitor(0).special, None);
    open(&mut rig);
    rig.focus(2);
    assert_eq!(rig.monitor(0).special, None);
    assert_eq!(rig.focused(), Some(handle(2)));
}

#[test]
fn a_window_stays_listed_from_open_to_close() {
    let mut rig = Rig::desk();
    // Every monitor goes off for a moment, as when they sleep.
    rig.desk
        .monitors(rig.clock.now.get(), rig.clock.now.get(), Vec::new());
    rig.settle();
    let state = rig.state();
    assert!(state.monitors.is_empty());
    assert_eq!(state.windows.len(), 3);
    assert!(state.workspaces.iter().any(|w| w.name == "3"));

    let mut rig = Rig::desk();
    rig.run(Action::Close(handle(3)));
    assert_eq!(rig.state().windows.len(), 2);
}

#[test]
fn looking_tells_nobody_to_look() {
    let mut rig = Rig::desk();
    let told = rig.clock.told.get();
    for _ in 0..5 {
        rig.state();
    }
    assert_eq!(rig.clock.told.get(), told);
    assert!(!rig.step().pulse);
    // A title that changed is news once.
    let one = noren_core::WinId(1);
    rig.fake().app(one).seen.title = noren_core::Title::new("another");
    assert!(rig.step().pulse);
    assert_eq!(rig.window(1).title, "another");
    assert!(!rig.step().pulse);
}

/// The id of each workspace by its name.
fn workspaces(state: &RawState) -> HashMap<String, String> {
    let all = state.workspaces.iter();
    all.map(|ws| (ws.name.clone(), ws.id.clone())).collect()
}

/// The stand-in tells a renamed workspace from a new one by its id. Omarchy renumbers them
/// when a monitor goes and comes back, and forgets where one belongs that it hears is new.
#[test]
fn a_workspace_is_the_same_one_under_another_name() {
    let mut rig = Rig::desk();
    let rename = |rig: &mut Rig, from: &str, to: &str| {
        let (from, to) = (from.to_owned(), to.to_owned());
        rig.run(Action::RenameWorkspace { from, to });
    };
    let before = workspaces(&rig.state());
    // One with nothing on it, one that is hidden and the one in use.
    for (from, to) in [("2", "12"), ("3", "13"), ("1", "11")] {
        rename(&mut rig, from, to);
        let now = workspaces(&rig.state());
        assert_eq!(now.len(), before.len());
        assert_eq!(now[to], before[from]);
        assert!(!now.contains_key(from));
    }
    assert_eq!(rig.displayed(), "11");
    assert_eq!(rig.window(3).workspace, "13");

    // The monitor of 12 goes, and its guest is renumbered there. It has its own number again
    // on its return.
    rig.run(Action::FocusWorkspace("12".into()));
    rig.open(app("four", 4));
    rig.monitors(vec![monitor(1, 96)]);
    rename(&mut rig, "12", "14");
    assert_eq!(workspaces(&rig.state())["14"], before["2"]);
    rig.monitors(vec![monitor(1, 96), monitor(2, 144)]);
    assert_eq!(workspaces(&rig.state())["12"], before["2"]);
    assert_eq!(rig.monitor(1).displayed.as_deref(), Some("12"));
}

#[test]
fn a_monitor_keeps_its_id_and_no_other_gets_it() {
    let mut rig = Rig::new();
    let three = [1, 2, 3].map(|number| monitor(number, 96));
    rig.monitors(three.to_vec());
    let ids = |rig: &mut Rig| {
        let all = rig.state().monitors.into_iter();
        all.map(|m| (m.rect.x, m.id)).collect::<HashMap<_, _>>()
    };
    let before = ids(&mut rig);
    assert_eq!(before.len(), 3);

    // Another screen has the first one's name, port and place meanwhile.
    let mut other = monitor(1, 96);
    other.make = "KVM".into();
    rig.monitors(vec![other]);
    let meanwhile = ids(&mut rig);
    assert_eq!(meanwhile.len(), 1);
    assert!(before.values().all(|id| *id != meanwhile[&0]));

    // They return in another order, each with a name that another of them had.
    let mut back: Vec<_> = three.iter().rev().cloned().collect();
    for (monitor, device) in back.iter_mut().zip([1, 3, 2]) {
        monitor.device = format!(r"\\.\DISPLAY{device}");
    }
    rig.monitors(back);
    assert_eq!(ids(&mut rig), before);
}

#[test]
fn a_desk_that_broke_down_is_said_to_be_gone() {
    let mut rig = Rig::desk();
    rig.noren.release();
    assert!(rig.noren.state().is_err());
    assert!(rig.say(Action::FocusWindow(handle(1))).is_err());
    assert_eq!(rig.holds(), 0);
}
