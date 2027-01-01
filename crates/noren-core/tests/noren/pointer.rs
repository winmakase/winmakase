//! The mouse goes along with the keyboard. Where it goes for each key is in the sheets of real
//! Hyprland, which the stand-in's tests play. Here is what only Windows does: it refuses, or it
//! takes its time.

use crate::rig::{A, B, Rig, monitor};
use noren_core::{Ask, Rect, Style, WinId};

const THERE: (i32, i32) = (100, 500);

fn desk() -> (Rig, [WinId; 5]) {
    let (mut rig, windows) = Rig::desk();
    let (jumps, follow_mouse) = (true, true);
    rig.ask(Ask::Style(Style {
        jumps,
        follow_mouse,
        ..Style::default()
    }));
    rig.mouse(THERE.0, THERE.1);
    rig.settle();
    rig.ask(Ask::FocusWindow(windows[2]));
    rig.desk_mut().pointer = THERE;
    (rig, windows)
}

fn middle(rig: &Rig, win: WinId) -> (i32, i32) {
    rig.window(win).rect.center()
}

/// Nothing is under the mouse before that, and a window that never gets the keyboard has not
/// moved it either.
#[test]
fn it_goes_when_windows_has_agreed_and_not_before() {
    let (mut rig, [one, ..]) = desk();
    rig.desk_mut().slow = true;
    rig.hold(Ask::FocusWindow(one)).unwrap();
    rig.step();
    assert_eq!(rig.fake().pointer, THERE);
    rig.desk_mut().arrives();
    rig.settle();
    assert_eq!(rig.fake().pointer, middle(&rig, one));

    let (mut rig, [one, ..]) = desk();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    rig.ask(Ask::FocusWindow(one));
    rig.settle();
    assert_eq!(rig.fake().pointer, THERE);
}

/// Windows puts it into the middle of the main monitor when that is back. No hand has moved it
/// there, and yet the window there got the keyboard with the first sign of the mouse: on lane1, on
/// 27 December, w5 in one round and w6 in another, whichever lay at 1920,800.
#[test]
fn it_takes_the_keyboard_nowhere_when_windows_has_moved_it() {
    let (mut rig, windows) = desk();
    let [one, two, ..] = windows;
    rig.ask(Ask::FocusWindow(one));
    let before = rig.view();
    let (alone, both) = (
        vec![monitor("2", 0)],
        vec![monitor("1", 0), monitor("2", 1920)],
    );
    for (set, further, mouse) in [(alone, -1920, None), (both, 1920, Some((1000, 540)))] {
        let rects: Vec<Rect> = set.iter().map(|m| m.rect).collect();
        rig.noren.changing(rig.now);
        // Windows takes along what is on a monitor that gets another place.
        for win in windows {
            let desk = rig.desk_mut();
            let its = desk.on_screen(win) && (further > 0 || desk.rect(win).x >= 1920);
            desk.app(win).seen.rect.x += if its { further } else { 0 };
        }
        rig.desk_mut().screens(&rects, true);
        rig.pass(100);
        let (x, y) = mouse.unwrap_or(rig.fake().pointer);
        rig.desk_mut().pointer = (x, y);
        rig.start(set);
        for further in [0, 1, 2] {
            rig.mouse(x + further, y);
            rig.settle();
            assert_eq!(rig.focused(), Some(one));
        }
    }
    assert_eq!(rig.view(), before);
    // A hand that goes on to another window takes the keyboard along as ever.
    for win in [one, two] {
        let (x, y) = middle(&rig, win);
        rig.mouse(x, y);
        rig.settle();
        assert_eq!(rig.focused(), Some(win));
    }
}

/// After that Windows tells of the mouse once more when a new window goes from under it, and it has
/// not moved. On lane1, on 31 December, Super+Shift+9 then sent a window to the main monitor, while
/// the shell still showed the one on the right, with the keyboard, as the active one.
#[test]
fn it_makes_no_other_monitor_the_active_one_when_windows_has_moved_it() {
    // A chord takes the mouse along, and then no hand has moved it since.
    for by_chord in [false, true] {
        let mut rig = Rig::new();
        rig.ask(Ask::Style(Style {
            jumps: true,
            ..Style::default()
        }));
        if by_chord {
            rig.mouse(100, 400);
            rig.ask(Ask::FocusMonitor(B));
            assert_eq!(rig.fake().pointer, (2880, 540));
        } else {
            rig.mouse(2400, 400);
        }
        let kept = rig.open("kept");
        rig.noren.changing(rig.now);
        rig.pass(100);
        rig.desk_mut().pointer = (960, 540);
        rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
        rig.mouse(960, 540);
        rig.settle();
        assert_eq!(rig.focused(), Some(kept), "{by_chord}");
        assert_eq!(rig.view().focused_monitor, Some(B), "{by_chord}");
        // It opens under the mouse, and its place is on the active monitor.
        let new = rig.open("new");
        assert!(rig.rect(new).x >= 1920, "{by_chord}");
        rig.mouse(960, 540);
        rig.settle();
        assert_eq!(rig.view().focused_monitor, Some(B), "{by_chord}");
        let next = rig.open("next");
        assert!(rig.rect(next).x >= 1920, "{by_chord}");
        // One pixel further it is a hand.
        rig.mouse(961, 540);
        assert_eq!(rig.view().focused_monitor, Some(A), "{by_chord}");
    }
}

/// The hand has the last word, also when it has moved only a little since.
#[test]
fn it_stays_where_the_hand_has_taken_it_meanwhile() {
    let (mut rig, [one, two, ..]) = desk();
    rig.desk_mut().slow = true;
    rig.hold(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.desk_mut().slow = false;
    let (x, y) = middle(&rig, two);
    rig.mouse(x + 9, y);
    rig.settle();
    assert_eq!((rig.focused(), rig.fake().pointer), (Some(two), (x + 9, y)));
}

/// A game holds the mouse. A request for its own window leaves that alone, and one that takes
/// the keyboard from it does not.
#[test]
fn a_window_in_front_that_holds_it_keeps_it() {
    let (mut rig, [one, _, three, ..]) = desk();
    rig.desk_mut().keeps_mouse = Some(three);
    rig.ask(Ask::FocusWindow(three));
    assert_eq!(rig.fake().pointer, THERE);
    rig.ask(Ask::FocusWindow(one));
    assert_eq!(rig.fake().pointer, middle(&rig, one));
}

/// The monitors change while the request is on its way, and then nobody knows where the middle is.
#[test]
fn it_stays_when_the_monitors_change_meanwhile() {
    let (mut rig, [one, ..]) = desk();
    rig.desk_mut().slow = true;
    rig.hold(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.noren.changing(rig.now);
    rig.step();
    rig.desk_mut().arrives();
    rig.settle();
    assert_eq!(rig.fake().pointer, THERE);
}

/// The screen of a remote desktop sends the places that Noren has put the mouse at back as movements,
/// when the next request has been carried out already. The keyboard went to the window before then, and
/// from there back or not.
#[test]
fn a_place_it_was_put_at_that_comes_back_is_no_hand() {
    let (mut rig, [one, two, ..]) = desk();
    rig.ask(Ask::FocusWindow(one));
    rig.ask(Ask::FocusWindow(two));
    let ((x, y), last) = (middle(&rig, one), middle(&rig, two));
    assert_eq!(rig.fake().pointer, last);
    for (x, y) in [(x, y), last, (x, y)] {
        assert!(!rig.mouse(x, y));
        rig.settle();
        assert_eq!(rig.focused(), Some(two));
    }
    // A hand takes it on from there, and from then on that place is as any other.
    rig.mouse(x + 1, y);
    rig.settle();
    assert_eq!(rig.focused(), Some(one));
    rig.mouse(last.0, last.1);
    rig.settle();
    assert_eq!(rig.focused(), Some(two));
}
