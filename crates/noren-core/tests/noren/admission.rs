//! A new window waits for the rules, so that a rule never shows as a flicker.

use crate::rig::{A, B, Rig, app};
use noren_core::{Ask, Call, Focus, Foreground, Odd, Rect, Who, WindowState};

#[test]
fn a_new_window_is_listed_and_left_alone_until_it_is_let_in() {
    let mut rig = Rig::new();
    rig.admits = false;
    let win = rig.desk_mut().open(app("new"));
    rig.forget_calls();
    assert!(rig.step().pulse, "the stand-in has to run its rules");
    assert!(!rig.window(win).placed);
    assert_eq!(rig.position_calls(), 0);

    rig.say(Ask::Admit(win)).unwrap();
    assert!(rig.window(win).placed);
    rig.settle();
    assert_eq!(rig.rect(win), Rect::new(0, 40, 1920, 1040));
}

#[test]
fn a_window_nobody_lets_in_stays_where_it_is_and_that_is_said_once() {
    let mut rig = Rig::new();
    rig.admits = false;
    // One that was only there for a moment says nothing.
    let brief = rig.desk_mut().open(app("brief"));
    rig.pass(100);
    rig.desk_mut().quit(brief);
    rig.step();
    let win = rig.desk_mut().open(app("new"));
    assert_eq!(rig.step().again, None, "there is nothing to wait for");
    rig.pass(4000);
    assert!(!rig.window(win).placed);
    assert_eq!(rig.position_calls(), 0);
    assert_eq!(rig.noren.mind().wrong(), []);
    // It is still open, and nobody has done anything.
    rig.pass(1000);
    let class = "new".into();
    let said = rig.noren.mind().wrong();
    let after_ms = 5000;
    let who = Who { win, class };
    assert_eq!(said, [Odd::NotLetIn { who, after_ms }]);
    let line = format!("what=not-let-in win={} class=new after_ms=5000", win.0);
    assert_eq!(said[0].to_string(), line);
    rig.pass(60_000);
    rig.desk_mut().quit(win);
    rig.step();
    assert_eq!(rig.noren.mind().wrong(), [], "once");

    // One that goes before anybody has looked again is said, too.
    let win = rig.desk_mut().open(app("new"));
    rig.step();
    rig.now += 5000;
    rig.desk_mut().quit(win);
    rig.step();
    assert_eq!(rig.noren.mind().wrong().len(), 1);
}

/// On a busy machine the rules can take their time. A window that was placed without them
/// was moved again when they came, and the tiles beside it made room for nothing.
#[test]
fn a_window_waits_for_slow_rules_and_is_placed_once() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    rig.admits = false;
    let win = rig.desk_mut().open(app("new"));
    rig.step();
    for _ in 0..30 {
        rig.pass(100);
    }
    assert!(!rig.window(win).placed);
    let workspace = "6".into();
    let window = win;
    rig.say(Ask::MoveToWorkspace { window, workspace }).unwrap();
    rig.say(Ask::Admit(win)).unwrap();
    rig.settle();
    assert_eq!(rig.workspace_of(win), "6");
    assert_eq!(rig.position_calls_for(win), 1);
    assert_eq!(rig.position_calls_for(one), 1, "it never made room");
}

/// Also when Windows has not given it the keyboard, as it does for a program that was started
/// by one that nobody was using.
#[test]
fn a_rule_that_takes_the_user_along_does_so_to_another_monitor_too() {
    let mut rig = Rig::new();
    rig.ask(Ask::FocusMonitor(A));
    rig.open("one");
    rig.admits = false;
    let window = rig.desk_mut().open_behind(app("new"));
    rig.step();
    let workspace = "2".into();
    rig.say(Ask::FollowTo { window, workspace }).unwrap();
    rig.step();
    // Nobody sees the new one yet. What is typed is meant for it, and not for the old one.
    assert_eq!(rig.view().focused_monitor, Some(B));
    assert_eq!(rig.focused(), None);
    rig.say(Ask::Admit(window)).unwrap();
    rig.settle();
    assert_eq!(
        (rig.workspace_of(window), rig.focused()),
        ("2".into(), Some(window))
    );
    assert_eq!(rig.view().focused_monitor, Some(B));
}

fn pointer_on_b() -> Rig {
    let mut rig = Rig::new();
    rig.mouse(2400, 400);
    rig.ask(Ask::FocusMonitor(A));
    assert_eq!(rig.fake().pointer, (2400, 400));
    assert_eq!(rig.view().focused_monitor, Some(A));
    rig
}

#[test]
fn a_still_pointer_does_not_take_a_numbered_chord_to_the_old_monitor() {
    for after in [false, true] {
        let mut rig = pointer_on_b();
        rig.admits = false;
        let mut new = app("new");
        new.seen.rect = Rect::new(2200, 200, 626, 393);
        new.dawdles = true;
        let window = rig.desk_mut().open_behind(new);
        rig.step();
        rig.desk_mut().refuses = true;
        rig.desk_mut().key_slow = true;
        rig.say(Ask::Admit(window)).unwrap();
        rig.step();
        rig.now += 728;
        rig.noren.key(rig.now);
        rig.step();
        assert_eq!(
            rig.fake().foreground(),
            Foreground::Known(Focus::Win(window))
        );
        assert_eq!(rig.workspace_of(window), "1");
        assert_eq!(rig.rect(window).x, 2200);
        assert_eq!(rig.fake().pointer, (2400, 400));
        rig.mouse(2400, 400);
        rig.desk_mut().refuses = false;
        rig.desk_mut().key_slow = false;
        rig.desk_mut().app(window).dawdles = false;
        rig.settle();
        assert_eq!(rig.rect(window).x, 0);
        assert_eq!(rig.focused(), Some(window));
        if after {
            assert_eq!(rig.fake().pointer, (2400, 400));
            rig.mouse(2400, 400);
        }
        rig.ask(Ask::FollowTo {
            window,
            workspace: "9".into(),
        });
        assert_eq!(rig.displayed(A), "9", "report after placement: {after}");
        assert_eq!(rig.displayed(B), "2");
    }
}

#[test]
fn a_window_uncovered_under_a_still_pointer_does_not_take_the_keyboard() {
    let mut rig = Rig::new();
    rig.style(Default::default(), true);
    rig.ask(Ask::FocusMonitor(B));
    let below = rig.open("below");
    rig.mouse(2400, 400);
    rig.ask(Ask::FocusMonitor(A));
    let mut new = app("new");
    new.seen.rect = Rect::new(2200, 200, 626, 393);
    let window = rig.desk_mut().open(new);
    rig.step();
    assert!(rig.rect(window).contains(2400, 400));
    rig.ask(Ask::Admit(window));
    assert_eq!(rig.rect(window).x, 0);
    assert!(rig.rect(below).contains(2400, 400));
    assert_eq!(rig.fake().pointer, (2400, 400));
    assert_eq!(rig.focused(), Some(window));
    assert_eq!(rig.view().focused_monitor, Some(A));

    assert!(!rig.noren.pointer(rig.now));
    rig.settle();
    assert_eq!(
        rig.fake().foreground(),
        Foreground::Known(Focus::Win(window))
    );
    assert_eq!(rig.focused(), Some(window));
    assert_eq!(rig.view().focused_monitor, Some(A));
}

#[test]
fn one_pixel_on_the_empty_desk_still_selects_its_monitor() {
    let mut rig = pointer_on_b();
    rig.mouse(2400, 400);
    assert_eq!(rig.view().focused_monitor, Some(A));
    rig.mouse(2401, 400);
    assert_eq!(rig.view().focused_monitor, Some(B));
}

#[test]
fn a_look_before_the_pointer_report_does_not_lose_the_move() {
    let (mut rig, [_, _, three, four, _]) = Rig::desk();
    rig.style(Default::default(), true);
    rig.mouse(1000, 900);
    rig.settle();
    rig.desk_mut().moves_mouse(2500, 500);
    rig.step();
    assert_eq!(rig.focused(), Some(three));
    assert_eq!(rig.view().focused_monitor, Some(A));
    rig.noren.pointer(rig.now);
    rig.settle();
    assert_eq!(rig.focused(), Some(four));
    assert_eq!(rig.view().focused_monitor, Some(B));
}

#[test]
fn a_rule_that_sends_a_window_away_never_shows_it_here() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    rig.admits = false;
    let win = rig.desk_mut().open(app("new"));
    rig.step();
    rig.say(Ask::MoveToWorkspace {
        window: win,
        workspace: "6".into(),
    })
    .unwrap();
    rig.say(Ask::Admit(win)).unwrap();
    rig.settle();
    assert_eq!(rig.workspace_of(win), "6");
    // It opened with the foreground, and still nobody is taken to it.
    assert_eq!(rig.displayed(A), "1");
    assert_eq!(rig.focused(), Some(one));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
    assert_eq!(rig.position_calls_for(one), 1, "it never made room");
}

#[test]
fn one_that_opens_while_the_desktop_is_in_front_gets_the_keyboard() {
    // Explorer's desktop had it when Noren started, or got it from the last window.
    for left in [false, true] {
        let mut rig = Rig::new();
        if left {
            let one = rig.open("one");
            rig.desk_mut().no_focus = true;
            rig.desk_mut().quit(one);
            rig.settle();
            rig.desk_mut().no_focus = false;
        } else {
            rig.desk_mut().show_desktop();
            rig.settle();
        }
        assert_eq!(rig.fake().foreground(), Foreground::Desktop);
        // Windows keeps it from a program that nobody used last.
        let win = rig.desk_mut().open_behind(app("new"));
        rig.settle();
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(win)));
        assert_eq!(rig.focused(), Some(win));
    }
}

#[test]
fn one_that_is_let_in_while_nobody_is_in_front_keeps_the_keyboard_it_had() {
    let mut rig = Rig::new();
    rig.open("one");
    rig.forget_calls();
    rig.admits = false;
    let win = rig.desk_mut().open(app("new"));
    rig.step();
    rig.desk_mut().blink();
    rig.step();
    rig.say(Ask::Admit(win)).unwrap();
    rig.settle();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(win)));
    assert_eq!(rig.focused(), Some(win));
    assert_eq!(rig.focus_calls(), []);
}

#[test]
fn one_that_comes_to_an_empty_workspace_gets_the_keyboard() {
    let mut rig = Rig::new();
    for (workspace, moment) in [("4", true), ("5", false)] {
        rig.ask(Ask::FocusWorkspace(workspace.into()));
        // Windows does not let every new window have the foreground.
        let late = rig.desk_mut().open_behind(app("late"));
        if moment {
            rig.desk_mut().blink();
        }
        rig.settle();
        assert_eq!(rig.focused(), Some(late));
    }
    // With somebody there already, too, as on Hyprland. Not while the user is in Start.
    let next = rig.desk_mut().open_behind(app("next"));
    rig.settle();
    assert_eq!(rig.focused(), Some(next));
    rig.ask(Ask::FocusWorkspace("6".into()));
    rig.desk_mut().look_away();
    rig.settle();
    rig.forget_calls();
    rig.desk_mut().open_behind(app("other"));
    rig.settle();
    assert_eq!(rig.focus_calls(), []);
    assert!(!rig.fake().on_screen(next));
}

/// Super+6 from Start changed the workspace, and what was typed after it went on into Start: 0 of 4
/// on Windows (tmp-own-1227-185624). It refuses whoever asks until Start has closed.
#[test]
fn a_chord_from_start_closes_it_and_the_window_it_went_to_has_the_keyboard() {
    let (mut rig, _) = Rig::desk();
    rig.ask(Ask::FocusWorkspace("6".into()));
    let there = rig.open("there");
    rig.ask(Ask::FocusWorkspace("1".into()));
    let told = |rig: &Rig| {
        let calls = rig.fake().calls.iter();
        calls.filter(|call| **call == Call::Dismiss).count()
    };
    rig.desk_mut().look_away();
    rig.desk_mut().shut = true;
    rig.settle();
    rig.forget_calls();
    rig.say(Ask::FocusWorkspace("6".into())).unwrap();
    rig.pass(5);
    assert_eq!(told(&rig), 0, "a request that no chord made");
    rig.say(leave(&rig)).unwrap();
    rig.forget_calls();
    rig.pass(300);
    assert_eq!(told(&rig), 1);
    let calls = rig.fake().calls.len();
    rig.pass(300);
    assert!(
        !rig.fake().calls[calls..]
            .iter()
            .any(|c| matches!(c, Call::Focus(_) | Call::Insist(_)))
    );
    rig.desk_mut().closes();
    rig.settle();
    assert_eq!(
        rig.fake().foreground(),
        Foreground::Known(Focus::Win(there))
    );
    assert_eq!(told(&rig), 1);
}

/// In -235327 the notification centre was still in front at expiry. When
/// it gave up the keyboard after 2.1 s, the hidden window received our w.
#[test]
fn a_panel_outlasting_the_request_does_not_take_us_back_to_a_hidden_window() {
    for (visible, chord) in [(false, false), (true, false), (false, true)] {
        let (mut rig, [_, _, old, _, target]) = Rig::desk();
        rig.desk_mut().look_away();
        rig.desk_mut().shut = true;
        rig.settle();
        let ask = if visible {
            Ask::FocusMonitor(B)
        } else {
            Ask::FocusWorkspace("3".into())
        };
        rig.say(ask).unwrap();
        rig.pass(5);
        rig.say(leave(&rig)).unwrap();
        rig.pass(5);
        assert!(rig.fake().calls.contains(&Call::Dismiss));
        rig.forget_calls();
        rig.pass(2101);
        assert!(rig.focus_calls().is_empty());
        assert!(!rig.fake().calls.contains(&Call::Dismiss));
        if chord {
            rig.noren.mind().chord();
        }
        rig.desk_mut().closes();
        rig.settle();
        if visible || chord {
            assert_eq!(rig.displayed(A), "1");
            assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(old)));
            assert!(rig.focus_calls().is_empty());
        } else {
            assert_eq!(rig.displayed(A), "3");
            assert_eq!(
                rig.fake().foreground(),
                Foreground::Known(Focus::Win(target))
            );
            assert_eq!(rig.focus_calls(), [Focus::Win(target)]);
        }
    }
}

/// In noren-hypr-panels-1227-233023 Start gave the keyboard back to the old
/// workspace, the new window got it, then the old one got it again 28 ms later.
#[test]
fn a_second_return_from_start_is_not_a_choice_of_the_hidden_workspace() {
    for (visible, chord) in [(false, false), (false, true), (true, false)] {
        let (mut rig, [_, _, old, other, hidden]) = Rig::desk();
        let (request, target) = if visible {
            (Ask::FocusMonitor(B), other)
        } else {
            (Ask::FocusWorkspace("3".into()), hidden)
        };
        rig.desk_mut().look_away();
        rig.desk_mut().shut = true;
        rig.settle();
        rig.say(request).unwrap();
        rig.pass(5);
        rig.say(leave(&rig)).unwrap();
        rig.pass(5);
        rig.desk_mut().closes();
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(old)));
        rig.goes_quiet();
        assert_eq!(
            rig.fake().foreground(),
            Foreground::Known(Focus::Win(target))
        );
        assert!(rig.fake().calls.contains(&Call::Dismiss));
        if chord {
            // The user can choose the old window even with a bind that makes
            // no focus request of its own.
            rig.noren.mind().chord();
        }
        rig.forget_calls();
        rig.desk_mut().activate(old);
        rig.pass(28);
        rig.settle();
        if chord || visible {
            assert_eq!(rig.displayed(A), "1");
            assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(old)));
            assert!(rig.focus_calls().is_empty());
        } else {
            assert_eq!(rig.displayed(A), "3");
            assert_eq!(
                rig.fake().foreground(),
                Foreground::Known(Focus::Win(target))
            );
            assert_eq!(rig.focus_calls(), [Focus::Win(target)]);
            // Only once.
            rig.desk_mut().activate(old);
            rig.settle();
            assert_eq!(rig.displayed(A), "1");
        }
    }
}

/// Three Notepads started by a key heard nothing, as the notification centre was open (27 December
/// 2026). One that nobody has started now takes nothing from what is typed into Start.
#[test]
fn what_a_chord_starts_beside_start_has_the_keyboard_and_what_comes_by_itself_has_not() {
    for (chord, first) in [(true, true), (true, false), (false, true)] {
        let (mut rig, _) = Rig::desk();
        rig.desk_mut().look_away();
        rig.desk_mut().shut = true;
        rig.settle();
        rig.forget_calls();
        if chord {
            rig.say(leave(&rig)).unwrap();
            rig.pass(5);
        }
        // Before Start has closed, or after.
        if !first {
            rig.desk_mut().closes();
        }
        let new = rig.desk_mut().open_behind(app("new"));
        rig.step();
        rig.say(Ask::Admit(new)).unwrap();
        rig.pass(150);
        if chord && first {
            rig.desk_mut().closes();
        }
        rig.settle();
        let has = rig.fake().foreground() == Foreground::Known(Focus::Win(new));
        assert_eq!(has, chord, "{chord} {first}");
        let calls = &rig.fake().calls;
        assert_eq!(calls.contains(&Call::Dismiss), chord, "{chord} {first}");
        assert!(calls.iter().filter(|c| **c == Call::Dismiss).count() <= 1);
    }
    // A program's menu goes when somebody else is in front, and nobody has to tell it.
    let (mut rig, _) = Rig::desk();
    rig.desk_mut().look_away();
    rig.settle();
    rig.ask(leave(&rig));
    assert!(!rig.fake().calls.contains(&Call::Dismiss));
    assert!(matches!(rig.fake().foreground(), Foreground::Known(_)));
}

fn leave(rig: &Rig) -> Ask {
    Ask::Leave(rig.fake().fronts()[0])
}

#[test]
fn neither_a_listed_window_nor_its_unlisted_popup_is_told_to_close_on_refusal() {
    for popup in [false, true] {
        let (mut rig, [one, _, three, ..]) = Rig::desk();
        if popup {
            rig.desk_mut().pops_up(three);
            rig.settle();
        }
        rig.desk_mut().no_focus = true;
        rig.say(Ask::FocusWindow(one)).unwrap();
        rig.say(leave(&rig)).unwrap();
        rig.settle();
        let calls = &rig.fake().calls;
        assert!(calls.contains(&Call::Insist(Focus::Win(one))));
        assert!(!calls.contains(&Call::Dismiss), "popup={popup}");
    }
}

#[test]
fn a_rule_can_float_and_size_a_window_before_it_is_placed() {
    let mut rig = Rig::new();
    rig.admits = false;
    let win = rig.desk_mut().open(app("new"));
    rig.step();
    rig.forget_calls();
    for ask in [
        Ask::Float {
            window: win,
            on: true,
        },
        Ask::ResizeTo {
            window: win,
            w: 500,
            h: 400,
        },
        Ask::Center(win),
        Ask::Admit(win),
    ] {
        rig.say(ask).unwrap();
    }
    // The stand-in sees what it did at once.
    assert_eq!(rig.window(win).rect, Rect::new(710, 360, 500, 400));
    rig.settle();
    assert_eq!(rig.state_of(win), WindowState::Floating);
    assert_eq!(rig.rect(win), Rect::new(710, 360, 500, 400));
    assert_eq!(rig.position_calls(), 1);
}

#[test]
fn windows_open_before_noren_stay_on_their_monitor() {
    let mut rig = Rig::unstarted();
    (rig.now, rig.admits) = (0, true);
    let left = rig.desk_mut().open(app("left"));
    let mut other = app("right");
    other.seen.rect.x = 2500;
    let right = rig.desk_mut().open(other);
    rig.say(Ask::Style(Default::default())).unwrap();
    rig.start(vec![
        crate::rig::monitor("1", 0),
        crate::rig::monitor("2", 1920),
    ]);
    assert_eq!(rig.workspace_of(left), "1");
    assert_eq!(rig.workspace_of(right), "2");
    assert_eq!(rig.focused(), Some(right));
    assert_eq!(rig.focus_calls(), [], "the user may be typing");
}
