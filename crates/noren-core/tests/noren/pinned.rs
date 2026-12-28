//! A pinned window where Windows differs from Hyprland: dialogs, minimised ones, and monitors
//! that go. The rest is tests/hyprkey's recording, played in winmakase-hypr.

use crate::rig::{A, B, Rig, app, monitor};
use noren_core::{Ask, WinId};

fn floats(rig: &mut Rig, window: WinId) {
    rig.ask(Ask::Float { window, on: true });
    rig.ask(Ask::Pin { window, on: true });
}

fn go(rig: &mut Rig, workspace: &str) {
    rig.ask(Ask::FocusWorkspace(workspace.into()));
    assert_eq!(rig.displayed(A), workspace);
}

/// Windows keeps the two together, so one over a full screen would bring the other along.
#[test]
fn a_dialog_goes_with_its_window_and_is_not_pinned_by_itself() {
    let mut rig = Rig::new();
    let window = rig.open("app");
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(window);
    let dialog = rig.open_app(dialog);
    rig.ask(Ask::Pin {
        window: dialog,
        on: true,
    });
    go(&mut rig, "4");
    assert!(!rig.window(dialog).pinned && !rig.fake().on_screen(dialog));
    go(&mut rig, "1");
    floats(&mut rig, window);
    go(&mut rig, "4");
    for win in [window, dialog] {
        assert!(rig.fake().on_screen(win));
        assert_eq!(rig.workspace_of(win), "4");
    }
}

/// It is in sight on the monitor that is left, so nobody else gets the keyboard.
#[test]
fn it_keeps_the_keyboard_when_its_monitor_goes() {
    let mut rig = Rig::on(vec![monitor("1", 0), monitor("2", 1920)]);
    rig.open("left");
    rig.ask(Ask::FocusMonitor(B));
    let window = rig.open("app");
    floats(&mut rig, window);
    assert_eq!(rig.focused(), Some(window));
    rig.forget_calls();
    rig.start(vec![monitor("1", 0)]);
    assert_eq!(rig.focused(), Some(window));
    assert_eq!(rig.focus_calls(), []);
    assert_eq!(rig.workspace_of(window), rig.displayed(A));
    assert!(rig.fake().on_screen(window));
}
