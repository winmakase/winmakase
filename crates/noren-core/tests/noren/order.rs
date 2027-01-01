//! The stacking order: what is over what, whichever call lands first.

use crate::profile::{listen, odd};
use crate::rig::{A, B, Rig, app, stacked};
use noren_core::{Ask, Call, PATIENCE, Rect, Slot, Surface, UNDONE};

#[test]
fn it_is_one_order_for_all_monitors() {
    let (mut rig, [one, two, three, four, five]) = Rig::desk();
    rig.ask(Ask::Float {
        window: two,
        on: true,
    });
    rig.ask(Ask::KeepPainting {
        workspace: "3".into(),
        on: true,
    });
    rig.ask(Ask::MoveToWorkspace {
        window: three,
        workspace: "9".into(),
    });
    let ours = |surface: fn(_) -> Surface| [A, B].map(|m| Slot::Ours(surface(m)));
    let mut expected = Vec::new();
    expected.extend(ours(Surface::Anchor));
    expected.extend(ours(Surface::Dimmer));
    // The one that floats, then the tiles, the one used last first.
    expected.extend([two, four, one].map(Slot::Win));
    expected.extend(ours(Surface::Backdrop));
    expected.push(Slot::Win(five));
    expected.extend(ours(Surface::Sheet));
    expected.push(Slot::Win(three));
    assert_eq!(rig.noren.core().wanted().order, expected);
}

#[test]
fn a_click_on_a_tile_does_not_bury_what_floats_over_it() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    rig.ask(Ask::Float {
        window: two,
        on: true,
    });
    // More often than an app may do it by itself, and than our calls may undo each other. In
    // the second half another program hangs and is not where it belongs.
    for time in 0..24 {
        if time == 12 {
            let rect = rig.rect(three);
            let x = rect.x + 9;
            rig.desk_mut().moves(three, Rect { x, ..rect });
            rig.desk_mut().answers(three, false);
        }
        rig.forget_calls();
        rig.desk_mut().activate(one);
        rig.settle();
        assert_eq!(rig.focused(), Some(one));
        assert!(rig.fake().height(two) < rig.fake().height(one));
        // Windows put the tile over our surfaces, so it goes back under them first.
        assert_eq!(rig.position_calls_for(one), 1);
        assert_eq!(rig.position_calls_for(two), 1);
        assert_eq!(rig.position_calls(), 2);
    }
}

#[test]
fn a_late_move_under_the_backdrop_starts_the_way_back_up_again() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.ask(Ask::FocusWorkspace("3".into()));
    rig.desk_mut().app(one).dawdles = true;
    rig.say(Ask::KeepPainting {
        workspace: "1".into(),
        on: true,
    })
    .unwrap();
    rig.step();
    rig.forget_calls();
    rig.say(Ask::FocusWorkspace("1".into())).unwrap();
    rig.step();
    for _ in 0..4 {
        rig.pass(PATIENCE);
    }
    assert_eq!(rig.position_calls_for(one), 2);
    rig.forget_calls();
    rig.pass(PATIENCE);
    assert_eq!(rig.position_calls_for(one), 0);
    // Only the old call lands. It has left the sheet but is still out of sight.
    rig.desk_mut().app(one).heeds = 1;
    rig.step();
    assert!(rig.fake().height(one) < rig.fake().height_of(Surface::Sheet(A)).unwrap());
    assert!(!rig.fake().uncovered(one));
    assert_eq!(rig.position_calls_for(one), 1);
    rig.desk_mut().app(one).dawdles = false;
    rig.settle();
    assert!(rig.fake().on_screen(one));
}

#[test]
fn the_order_comes_out_right_when_the_calls_land_backwards() {
    let mut rig = Rig::new();
    let mut windows = Vec::new();
    for name in ["tile", "low", "mid", "high"] {
        windows.push(rig.open(name));
    }
    let [tile, low, mid, high] = windows[..] else {
        unreachable!()
    };
    for window in [low, mid, high] {
        rig.ask(Ask::Float { window, on: true });
        rig.ask(Ask::Raise { window, top: true });
    }
    rig.ask(Ask::FocusWorkspace("5".into()));
    rig.forget_calls();
    rig.desk_mut().backwards = true;
    rig.ask(Ask::FocusWorkspace("1".into()));
    assert_eq!(stacked(&rig)[..4], [high, mid, low, tile]);
    // Once at first, and once more for each that landed under another.
    for win in [tile, low, mid, high] {
        assert!(rig.position_calls_for(win) <= 2);
        assert_eq!(rig.window(win).unmanaged, None);
    }
}

/// On 24 December 2026 (noren-hypr-desktops-1224-231523) Noren called for two windows 600
/// times a second and never came to an end: the dialog's call took its owner up with it, over
/// the floating window, whose call covered the dialog.
#[test]
fn a_dialog_goes_over_a_floating_window_that_is_over_its_owner() {
    for backwards in [false, true] {
        let mut rig = Rig::new();
        let [tile, floats] = ["tile", "floats"].map(|name| rig.open(name));
        rig.ask(Ask::Float {
            window: floats,
            on: true,
        });
        rig.ask(Ask::FocusWindow(tile));
        rig.forget_calls();
        rig.desk_mut().backwards = backwards;
        let mut dialog = app("dialog");
        dialog.seen.owner = Some(tile);
        let dialog = rig.open_app(dialog);
        assert_eq!(stacked(&rig), [dialog, floats, tile]);
        assert!(rig.position_calls() <= 6, "{:?}", rig.fake().calls);
        assert_eq!(rig.window(floats).unmanaged, None);
        // The owner takes it along when he uses that.
        rig.forget_calls();
        rig.desk_mut().activate(tile);
        rig.settle();
        assert_eq!(stacked(&rig), [dialog, floats, tile]);
        assert!(rig.position_calls() <= 6, "{:?}", rig.fake().calls);
    }
}

/// Windows without `SWP_NOOWNERZORDER` stands for any order that it does not keep. The next
/// one has a line in the log and no storm behind it.
#[test]
fn an_order_that_windows_does_not_keep_is_left_as_it_is() {
    let mut rig = Rig::new();
    let lines = listen(&mut rig);
    let [tile, floats] = ["tile", "floats"].map(|name| rig.open(name));
    rig.ask(Ask::Float {
        window: floats,
        on: true,
    });
    rig.ask(Ask::FocusWindow(tile));
    rig.desk_mut().drags_owners = true;
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(tile);
    let dialog = rig.desk_mut().open(dialog);
    rig.step();
    rig.say(Ask::Admit(dialog)).unwrap();
    let calls = |rig: &mut Rig| {
        rig.forget_calls();
        rig.goes_quiet();
        rig.position_calls()
    };
    let some = calls(&mut rig);
    assert!((10..40).contains(&some), "{some}");
    let said = odd(&lines);
    let said: Vec<&String> = said
        .iter()
        .filter(|line| line.contains("covered"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(" by="), "{said:?}");
    // Nobody but the user begins it again, and then it ends as soon.
    rig.now += 60_000;
    assert_eq!(calls(&mut rig), 0);
    rig.desk_mut().activate(tile);
    let some = calls(&mut rig);
    assert!(some < 40, "{some}");
}

#[test]
fn a_window_across_two_monitors_is_whole_while_shown_and_on_one_while_hidden() {
    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    rig.ask(Ask::Float {
        window: three,
        on: true,
    });
    let across = Rect::new(1500, 300, 800, 600);
    rig.ask(Ask::MoveTo {
        window: three,
        x: across.x,
        y: across.y,
    });
    assert_eq!(rig.rect(three), across);
    for under in [two, four] {
        assert!(rig.fake().height(three) < rig.fake().height(under));
    }
    rig.ask(Ask::FocusWorkspace("3".into()));
    assert_eq!(rig.rect(three), Rect::new(1120, 300, 800, 600));
    rig.ask(Ask::FocusWorkspace("1".into()));
    assert_eq!(rig.rect(three), across);
    assert!(rig.fake().on_screen(one));
}

#[test]
fn a_fullscreen_window_is_over_the_floating_ones_until_they_are_used() {
    let (mut rig, [_, two, three, ..]) = Rig::desk();
    rig.ask(Ask::Float {
        window: two,
        on: true,
    });
    rig.ask(Ask::FocusWindow(three));
    rig.ask(Ask::Fullscreen {
        window: three,
        maximized: false,
    });
    assert!(rig.fake().height(three) < rig.fake().height(two));
    rig.ask(Ask::FocusWindow(two));
    assert!(rig.fake().height(two) < rig.fake().height(three));
}

#[test]
fn a_new_app_opens_where_the_focus_is() {
    let (mut rig, [.., four, _]) = Rig::desk();
    rig.ask(Ask::FocusMonitor(B));
    // Windows opens it on the first monitor all the same.
    let new = rig.open_app(app("new"));
    assert_eq!(rig.workspace_of(new), "2");
    assert_eq!(rig.rect(four), Rect::new(1920, 40, 960, 1040));
    assert_eq!(rig.rect(new), Rect::new(2880, 40, 960, 1040));
}

/// So it was after three of nine starts, on every build (next-back-packed-1225-021434).
#[test]
fn all_we_place_lies_over_the_shells_wallpaper() {
    let (mut rig, [.., five]) = Rig::desk();
    let lines = listen(&mut rig);
    assert!(!rig.fake().on_screen(five), "it is on another workspace");
    rig.desk_mut().wallpaper_comes_up();
    let left = rig.fake().after_us();
    assert!(!left.uncovered(five), "nor would it be seen if we ended");
    rig.desk_mut().calls.clear();
    rig.settle();
    let surfaces = |rig: &Rig| {
        let calls = rig.fake().calls.iter();
        calls
            .filter(|call| matches!(call, Call::Surfaces(_)))
            .count()
    };
    assert_eq!(surfaces(&rig), 1, "{:?}", rig.fake().calls);
    assert_eq!(rig.position_calls_for(five), 1);
    assert!(rig.fake().after_us().uncovered(five));
    assert_eq!(odd(&lines), [""; 0]);
}

/// A window has two tries to come to the screen, and each time the wallpaper comes up before we
/// look again. The window has refused nothing.
#[test]
fn a_try_that_the_wallpaper_undid_does_not_count() {
    let (mut rig, [.., five]) = Rig::desk();
    rig.hold(Ask::FocusWorkspace("3".into())).unwrap();
    for _ in 0..3 {
        rig.pass(PATIENCE + 1);
        rig.desk_mut().wallpaper_comes_up();
        rig.pass(PATIENCE + 1);
    }
    rig.settle();
    assert!(rig.fake().on_screen(five));
}

#[test]
fn a_wallpaper_that_stays_over_ours_is_said_once_and_left() {
    let (mut rig, _) = Rig::desk();
    let lines = listen(&mut rig);
    rig.desk_mut().stays_sunk = true;
    rig.desk_mut().wallpaper_comes_up();
    rig.desk_mut().calls.clear();
    for _ in 0..2 * UNDONE {
        rig.pass(500);
    }
    let calls = rig.fake().calls.iter();
    let surfaces = calls.filter(|call| matches!(call, Call::Surfaces(_)));
    assert_eq!(surfaces.count(), UNDONE.into(), "{:?}", rig.fake().calls);
    assert_eq!(odd(&lines), ["what=under-wallpaper tries=8"]);
}
