//! A key behind a chord is about the window that chord leaves in front: the four steps that
//! `Backend` asks of a window manager with a thread of its own.

use crate::rig::{Rig, app, handle};
use noren_core::{Call, FOCUS_WINDOW, Focus, Foreground, WinId};
use winmakase_hypr::backend::{Action, Direction};
use winmakase_hypr::hook;

/// Window 1.
const ON: Focus = Focus::Win(WinId(1));

#[test]
fn what_moves_the_focus_says_that_it_is_on_its_way_and_nothing_else_does() {
    let mut rig = Rig::desk();
    let window = handle(1);
    let quiet = [
        Action::ToggleSplit(window),
        Action::Float { window, on: true },
        Action::Admit(window),
        Action::MoveDirection {
            window,
            direction: Direction::Right,
        },
    ];
    for action in quiet {
        rig.say(action).unwrap();
        assert_eq!(rig.holds(), 0);
    }
    rig.say(Action::FocusWindow(window)).unwrap();
    assert_eq!(rig.holds(), 1);
}

/// As on Hyprland it stays with that one until it has closed, so nothing is on its way, and what
/// is typed meanwhile goes to its question.
#[test]
fn closing_a_window_takes_the_keyboard_from_nobody() {
    let mut rig = Rig::desk();
    let front = rig.focused().expect("a window");
    rig.fake().app(noren_core::WinId(2)).leaves_late = true;
    rig.say(Action::Close(front)).unwrap();
    rig.step();
    assert_eq!(closed(&mut rig), [2]);
    assert_eq!(rig.holds(), 0);
    assert_eq!(rig.in_front(), Some(front));
    rig.settle();
    assert_eq!((rig.focused(), rig.in_front()), (Some(front), Some(front)));
}

/// The windows that were asked to close.
fn closed(rig: &mut Rig) -> Vec<u32> {
    let calls = rig.fake().calls.iter();
    let closed = calls.filter_map(|call| match call {
        Call::Close(win) => Some(win.0),
        _ => None,
    });
    closed.collect()
}

/// Windows tells nobody when a window comes to the front that is the active one of its own
/// thread already. Whoever names a window means that one all the same: the stand-in has
/// asked Windows at the key which window it is about.
#[test]
fn what_names_a_window_is_done_to_that_one_whoever_is_in_front() {
    // The one that was in front when the stand-in last looked, and the one that is now.
    for (named, left) in [(2, 1), (1, 2)] {
        let mut rig = Rig::desk();
        assert_eq!(rig.focused(), Some(handle(2)));
        rig.comes_unheard(1);
        rig.run(Action::Close(handle(named)));
        assert_eq!(closed(&mut rig), [named as u32]);
        assert_eq!(rig.focused(), Some(handle(left)));
    }
    // As the stand-in does it: the focus goes to the next one first.
    let mut rig = Rig::desk();
    rig.open(app("four", 4));
    rig.comes_unheard(1);
    rig.say(Action::FocusWindow(handle(2))).unwrap();
    rig.run(Action::Close(handle(4)));
    assert_eq!(closed(&mut rig), [4]);
    assert_eq!(rig.focused(), Some(handle(2)));
}

/// Window 1 is left of window 2, and right of that is another monitor.
#[test]
fn what_names_no_window_starts_from_the_one_in_front() {
    let mut rig = Rig::desk();
    assert_eq!(rig.focused(), Some(handle(2)));
    rig.comes_unheard(1);
    rig.run(Action::FocusDirection(Direction::Right));
    assert_eq!(rig.focused(), Some(handle(2)));
}

#[test]
fn a_window_on_its_way_to_the_front_counts_as_in_front() {
    let mut rig = Rig::desk();
    assert_eq!(rig.in_front(), Some(handle(2)));
    rig.fake().slow = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    assert_eq!(rig.in_front(), Some(handle(1)), "nothing is done yet");
    rig.step();
    assert_eq!(rig.in_front(), Some(handle(1)), "Windows has nobody");
    rig.fake().arrives();
    rig.settle();
    assert_eq!(rig.in_front(), Some(handle(1)));
}

#[test]
fn a_window_that_never_gets_to_the_front_counts_until_its_time_is_up() {
    let mut rig = Rig::desk();
    (rig.fake().refuses, rig.fake().no_key) = (true, true);
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    rig.pass(FOCUS_WINDOW - 1);
    assert_eq!(rig.in_front(), Some(handle(1)));
    // Until the desk has got round to it nobody is meant.
    rig.clock.now.set(rig.clock.now.get() + 1);
    assert_eq!(rig.in_front(), None);
    rig.settle();
    assert_eq!(rig.in_front(), Some(handle(2)));
}

/// The second monitor has no window. The one that is left behind stays on screen.
#[test]
fn on_the_way_to_an_empty_workspace_no_window_is_in_front() {
    let mut rig = Rig::desk();
    let second = rig.monitor(1).id;
    rig.say(Action::FocusMonitor(second)).unwrap();
    assert_eq!(rig.in_front(), None);
    rig.settle();
    assert_eq!(rig.in_front(), None);
}

#[test]
fn it_goes_on_when_the_new_window_is_in_front() {
    let mut rig = Rig::desk();
    // Windows has nobody in front for a moment on the way.
    rig.fake().gap = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    assert_eq!(rig.holds(), 1, "run came back long before that");
    rig.step();
    assert_eq!(rig.fake().calls.last(), Some(&Call::Focus(ON)));
    assert_eq!(rig.holds(), 1, "nobody in front is no refusal");
    rig.pass(1);
    assert_eq!(rig.holds(), 0);
}

#[test]
fn nobody_in_front_is_on_its_way_however_long_that_takes() {
    let mut rig = Rig::desk();
    rig.fake().slow = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    for _ in 0..4 {
        rig.pass(20);
        assert_eq!(rig.holds(), 1);
    }
    rig.fake().arrives();
    rig.step();
    assert_eq!((rig.holds(), rig.focused()), (0, Some(handle(1))));
    assert_eq!(rig.fake().calls.last(), Some(&Call::Focus(ON)));
    assert!(!rig.fake().calls.contains(&Call::Insist(ON)));
}

#[test]
fn it_goes_on_when_the_time_is_up_and_the_stand_in_hears_of_it() {
    let mut rig = Rig::desk();
    rig.fake().slow = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    assert!(!rig.pass(FOCUS_WINDOW - 1).pulse);
    assert_eq!((rig.holds(), rig.focused()), (1, Some(handle(1))));
    assert!(rig.pass(1).pulse);
    assert_eq!((rig.holds(), rig.focused()), (0, None), "nobody has it");
    rig.settle();
    assert!(!rig.fake().calls.contains(&Call::Insist(ON)));
}

#[test]
fn it_goes_on_with_the_request_that_took_its_place() {
    let mut rig = Rig::desk();
    rig.fake().slow = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    rig.say(Action::FocusWorkspace("3".into())).unwrap();
    assert_eq!(rig.holds(), 1, "the new one's, and the old one's is gone");
    rig.fake().slow = false;
    rig.settle();
    assert_eq!((rig.holds(), rig.focused()), (0, Some(handle(3))));
}

/// Or what a program asks for would come with a hold that holds nothing, and end a chord's.
#[test]
fn there_is_a_hold_only_while_a_chord_is_being_handled() {
    assert!(hook::hold().is_none());
    hook::begin();
    assert!(hook::hold().is_some());
    hook::done(0);
    assert!(hook::hold().is_none());
}

/// The dock, say, or a rule of the config. The focus goes where that says, and the next chord
/// waits until it is there. It is not about the window before.
#[test]
fn what_a_program_asks_for_does_not_end_what_a_chord_waits_for() {
    let mut rig = Rig::desk();
    rig.fake().slow = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    rig.pass(500);
    rig.clock.program.set(true);
    rig.say(Action::FocusWorkspace("3".into())).unwrap();
    rig.step();
    assert_eq!(rig.holds(), 1);
    rig.pass(FOCUS_WINDOW - 501);
    assert_eq!(rig.holds(), 1);
    rig.fake().arrives();
    rig.step();
    assert_eq!((rig.holds(), rig.focused()), (0, Some(handle(3))));
    // Its own request keeps nobody waiting, and one that never gets there does not either.
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    assert_eq!(rig.holds(), 0);
}

/// And the chord's time runs on: a program cannot make it longer.
#[test]
fn a_program_does_not_lengthen_what_a_chord_waits_for() {
    let mut rig = Rig::desk();
    rig.fake().slow = true;
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    rig.pass(500);
    rig.clock.program.set(true);
    rig.say(Action::FocusWorkspace("3".into())).unwrap();
    rig.pass(FOCUS_WINDOW - 501);
    assert_eq!(rig.holds(), 1);
    rig.pass(1);
    assert_eq!(rig.holds(), 0);
}

#[test]
fn it_is_still_on_its_way_behind_the_spare_key_when_the_call_says_no() {
    let mut rig = Rig::desk();
    rig.fake().refuses = true;
    rig.fake().calls.clear();
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    // A key now would otherwise be about the window that is left.
    assert_eq!((rig.holds(), rig.in_front()), (1, Some(handle(1))));
    assert_eq!(rig.fake().calls, [Call::Focus(ON), Call::Insist(ON)]);
    rig.settle();
    assert_eq!(rig.holds(), 0);
    assert_eq!(rig.fake().foreground(), Foreground::Known(ON));
}

#[test]
fn it_is_still_on_its_way_behind_the_spare_key_when_the_old_window_stays_in_front() {
    let mut rig = Rig::desk();
    rig.fake().empty_yes = true;
    rig.fake().calls.clear();
    rig.say(Action::FocusWindow(handle(1))).unwrap();
    rig.step();
    rig.pass(19);
    assert_eq!(rig.holds(), 1);
    assert_eq!(rig.fake().calls, [Call::Focus(ON)]);
    rig.pass(1);
    assert_eq!((rig.holds(), rig.in_front()), (1, Some(handle(1))));
    assert_eq!(rig.fake().calls, [Call::Focus(ON), Call::Insist(ON)]);
    rig.settle();
    assert_eq!(rig.holds(), 0);
    assert_eq!(rig.fake().foreground(), Foreground::Known(ON));
}

#[test]
fn a_window_sent_away_leaves_nothing_waiting() {
    let mut rig = Rig::desk();
    // One that has no focus to lose, and then the one that has it.
    for number in [1, 2] {
        rig.say(Action::MoveToWorkspace {
            window: handle(number),
            workspace: "3".into(),
        })
        .unwrap();
        rig.settle();
        assert_eq!(rig.holds(), 0);
    }
}
