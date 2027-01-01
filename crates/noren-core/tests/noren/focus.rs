//! Focus is asked for once and expires, and Noren chooses who has it next.

use crate::rig::{A, B, Rig, app, monitor};
use noren_core::fake::{App, FakeDesk};
use noren_core::{
    AGAIN, Ask, Call, Desk, Direction, FOCUS_WINDOW, Focus, Foreground, Gaps, Held, Hold, Rect,
    Style, UNMOVED, WinId, Wish,
};
use std::sync::{Arc, Mutex};

#[test]
fn it_is_reported_as_asked_and_then_as_it_is() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    assert_eq!(rig.focused(), Some(one), "the stand-in sees what it did");
    let next = rig.step();
    assert_eq!(next.again, Some(rig.now + UNMOVED), "one more try");
    assert!(!rig.pass(FOCUS_WINDOW - 1).pulse);
    assert_eq!(rig.focused(), Some(one));

    let next = rig.pass(1);
    assert!(next.pulse, "the stand-in has to hear that it did not work");
    assert_eq!(next.again, None);
    assert_eq!(rig.focused(), Some(three));
    // Windows would allow it now, but the moment has passed.
    rig.desk_mut().no_focus = false;
    rig.settle();
    assert_eq!(rig.focus_calls(), [Focus::Win(one)]);
    assert_eq!(rig.focused(), Some(three));
}

/// Windows says no, or it says yes and does nothing, and our key does not help either. Then
/// the window that has the keyboard is the one that is reported, and it is on screen.
#[test]
fn a_request_that_comes_to_nothing_ends_with_the_window_that_has_the_keyboard() {
    let requests = [
        Ask::FocusWindow(WinId(1)),
        // On a workspace that is hidden, and is hidden again afterwards.
        Ask::FocusWindow(WinId(5)),
        Ask::FocusWorkspace("3".into()),
        // Empty, so it is our own window that does not get it.
        Ask::FocusWorkspace("7".into()),
        Ask::FocusMonitor(B),
        Ask::FocusDirection(Direction::Left),
        // The focus is to stay here, and the window that has it is to go.
        Ask::MoveToWorkspace {
            window: WinId(3),
            workspace: "3".into(),
        },
    ];
    for ask in requests {
        for says_yes in [false, true] {
            println!("{ask:?}, and Windows says {says_yes}");
            let (mut rig, [_, two, three, ..]) = Rig::desk();
            let desk = rig.desk_mut();
            (desk.no_focus, desk.empty_yes, desk.no_key) = (!says_yes, says_yes, true);
            rig.ask(ask.clone());
            assert_eq!(rig.focus_calls().len(), 1);
            assert_eq!(
                rig.fake().foreground(),
                Foreground::Known(Focus::Win(three))
            );
            assert_eq!(rig.focused(), Some(three));
            assert_eq!(rig.view().focused_monitor, Some(A));
            assert_eq!(rig.displayed(A), rig.workspace_of(three));
            assert!(rig.fake().on_screen(three));

            // Meanwhile a third one comes to the front, and nobody hears of it.
            let (mut rig, _) = Rig::desk();
            let desk = rig.desk_mut();
            (desk.no_focus, desk.empty_yes, desk.no_key) = (!says_yes, says_yes, true);
            rig.say(ask.clone()).unwrap();
            rig.step();
            rig.desk_mut().activate(two);
            rig.pass(FOCUS_WINDOW);
            assert_eq!(rig.focused(), Some(two));
            rig.settle();
            assert_eq!(rig.focused(), Some(two));
            assert!(rig.fake().on_screen(two));
        }
    }
}

#[test]
fn a_click_elsewhere_ends_a_request_that_is_still_open() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.desk_mut().no_focus = false;
    rig.desk_mut().activate(two);
    assert!(rig.pass(20).pulse);
    assert_eq!(rig.focused(), Some(two));
    rig.settle();
    assert_eq!(rig.focus_calls(), [Focus::Win(one)]);
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(two)));
}

#[test]
fn a_request_carried_out_too_late_is_not_carried_out() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.pass(FOCUS_WINDOW);
    assert_eq!(rig.focus_calls(), []);
}

#[test]
fn the_keyboard_stays_with_a_window_until_it_has_closed() {
    let (mut rig, [_, two, three, _, five]) = Rig::desk();
    // The hidden one had the foreground just before.
    rig.ask(Ask::FocusWindow(five));
    rig.ask(Ask::FocusWindow(three));
    rig.forget_calls();
    rig.ask(Ask::Close(three));
    let calls = &rig.fake().calls;
    let commands: Vec<&Call> = {
        let commands = calls.iter();
        let place = |call: &&Call| !matches!(call, Call::Place { .. });
        commands.filter(place).collect()
    };
    assert_eq!(
        commands,
        [&Call::Close(three), &Call::Focus(Focus::Win(two))]
    );
    assert_eq!(rig.focused(), Some(two));
    assert_eq!(rig.displayed(A), "1");
    // Windows picked that one, and it is out of sight again.
    assert!(!rig.fake().on_screen(five));
}

/// Nobody picks a window by closing it. A terminal on a hidden workspace came to the front for
/// that, and the screen went to its workspace and stayed there when it was gone.
#[test]
fn a_hidden_window_that_comes_to_the_front_to_close_is_not_shown() {
    for (restarted, leaves_late) in [(false, false), (false, true), (true, false), (true, true)] {
        let (mut rig, [_, _, three, _, five]) = Rig::desk();
        let mut pinned = app("pinned");
        pinned.seen.on_top = true;
        rig.open_app(pinned);
        rig.desk_mut().activate(three);
        rig.settle();
        if restarted {
            rig = rig.again(vec![monitor("1", 0), monitor("2", 1920)], Style::default());
        }
        rig.forget_calls();
        // What it believes before anything is asked of it.
        assert_eq!(
            (rig.displayed(A).as_str(), rig.focused()),
            ("1", Some(three))
        );
        rig.desk_mut().app(five).leaves_late = leaves_late;
        rig.ask(Ask::Close(five));
        let on = Foreground::Known(Focus::Win(three));
        assert_eq!(rig.fake().is_open(five), leaves_late);
        assert_eq!(
            (rig.displayed(A).as_str(), rig.fake().foreground()),
            ("1", on)
        );
        if leaves_late {
            rig.desk_mut().quit(five);
            rig.settle();
        }
        assert_eq!(
            (rig.displayed(A).as_str(), rig.fake().foreground()),
            ("1", on)
        );
        assert_eq!((rig.focused(), rig.announcements()), (Some(three), 0));
        let back = [Focus::Win(three)];
        assert_eq!(rig.focus_calls(), back[..usize::from(leaves_late)]);
        let new = rig.open("new");
        assert_eq!(rig.workspace_of(new), "1");
    }
}

/// As a terminal with several tabs does. It hears the answer, as on Hyprland. The user can also
/// go elsewhere and come back to answer: by a click, with a key or with the mouse.
#[test]
fn one_that_asks_in_its_own_window_before_it_closes_keeps_the_keyboard() {
    for way in ["click", "key", "mouse"] {
        let mut rig = Rig::new();
        rig.style(Default::default(), true);
        let one = rig.open("one");
        let two = rig.open("two");
        rig.desk_mut().app(two).leaves_late = true;
        let (x, y) = rig.fake().rect(one).center();
        rig.mouse(x, y);
        rig.ask(Ask::FocusWindow(two));
        rig.forget_calls();
        rig.ask(Ask::Close(two));
        assert_eq!(rig.focused(), Some(two), "{way}");
        let front = Foreground::Known(Focus::Win(two));
        assert_eq!(rig.fake().foreground(), front, "{way}");
        assert_eq!(rig.fake().calls, [Call::Close(two)], "{way}");
        rig.ask(Ask::FocusWindow(one));
        assert_eq!(rig.focused(), Some(one), "{way}");
        match way {
            "click" => rig.desk_mut().activate(two),
            "key" => rig.ask(Ask::FocusDirection(Direction::Right)),
            _ => {
                let (x, y) = rig.fake().rect(two).center();
                rig.mouse(x, y);
            }
        }
        rig.settle();
        assert_eq!(rig.focused(), Some(two), "{way}");
        assert_eq!(rig.fake().foreground(), front, "{way}");
    }
}

/// It has a question in its own window, say, and goes on being there.
#[test]
fn one_that_was_to_close_and_did_not_can_be_picked() {
    let (mut rig, [.., five]) = Rig::desk();
    rig.desk_mut().app(five).leaves_late = true;
    rig.ask(Ask::Close(five));
    assert_eq!(rig.displayed(A), "1");
    rig.desk_mut().activate(five);
    rig.settle();
    assert_eq!(
        (rig.displayed(A).as_str(), rig.focused()),
        ("3", Some(five))
    );
}

#[test]
fn a_window_that_asks_before_closing_keeps_its_place_and_its_question_gets_focus() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    let mut editor = app("editor");
    editor.asks_first = true;
    let editor = rig.open_app(editor);
    rig.ask(Ask::Close(editor));
    let closes = rig.fake().calls.iter();
    let closes = closes.filter(|call| **call == Call::Close(editor));
    assert_eq!(closes.count(), 1);
    assert!(rig.fake().is_open(one) && rig.fake().is_open(editor));
    let question = rig.focused().unwrap();
    assert_ne!(question, editor);
    // Going to the editor goes to the question it is waiting on.
    rig.ask(Ask::FocusWindow(one));
    rig.ask(Ask::FocusWindow(editor));
    assert_eq!(rig.focused(), Some(question));
    // The answer is no.
    rig.desk_mut().quit(question);
    rig.settle();
    assert_eq!(rig.focused(), Some(editor));
}

#[test]
fn when_an_app_closes_itself_what_windows_picks_goes_back_into_hiding() {
    let (mut rig, [_, two, three, _, five]) = Rig::desk();
    rig.ask(Ask::FocusWindow(five));
    rig.ask(Ask::FocusWindow(three));
    rig.forget_calls();
    rig.desk_mut().quit(three);
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(five)));
    assert!(rig.fake().on_screen(five));
    rig.settle();
    assert_eq!(rig.displayed(A), "1", "nobody chose workspace 3");
    assert_eq!(rig.focused(), Some(two));
    assert_eq!(rig.focus_calls(), [Focus::Win(two)]);
    assert!(!rig.fake().on_screen(five));
    assert_eq!(rig.position_calls_for(five), 1);
}

#[test]
fn what_windows_picks_after_us_is_overruled_once() {
    let (mut rig, [_, two, three, _, five]) = Rig::desk();
    rig.forget_calls();
    // The window is gone first and the foreground arrives a look later.
    rig.desk_mut().no_focus = true;
    rig.desk_mut().quit(three);
    rig.desk_mut().nobody();
    rig.step();
    assert_eq!(rig.focus_calls(), [Focus::Win(two)]);
    rig.desk_mut().activate(five);
    rig.pass(10);
    assert_eq!(rig.displayed(A), "1");
    assert_eq!(rig.focus_calls(), [Focus::Win(two); 2]);
    // Windows will not have it. Noren leaves it there, and on screen: nobody should
    // type into a window they cannot see.
    rig.settle();
    assert_eq!(rig.focus_calls().len(), 2);
    assert_eq!(rig.focused(), Some(five));
    assert_eq!(rig.displayed(A), "3");
}

#[test]
fn picking_a_hidden_window_shows_its_workspace() {
    let (mut rig, [one, .., five]) = Rig::desk();
    rig.desk_mut().activate(five);
    assert!(rig.step().pulse);
    assert_eq!(rig.displayed(A), "3");
    assert_eq!(rig.focused(), Some(five));
    rig.settle();
    assert!(!rig.fake().on_screen(one));
    assert_eq!(rig.focus_calls(), [], "it has the focus already");
}

#[test]
fn a_quick_change_of_mind_does_not_flash_the_first_choice() {
    let (mut rig, [_, _, three, _, five]) = Rig::desk();
    // Windows gets round to the first request only after the second was made.
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWorkspace("3".into())).unwrap();
    rig.step();
    rig.now += 5;
    rig.say(Ask::FocusWorkspace("1".into())).unwrap();
    rig.desk_mut().activate(five);
    rig.step();
    assert_eq!(rig.displayed(A), "1");
    assert_eq!(rig.focused(), Some(three));
    rig.now += 5;
    rig.desk_mut().activate(three);
    rig.settle();
    assert_eq!(rig.displayed(A), "1");
    assert_eq!(rig.focused(), Some(three));
}

#[test]
fn a_focus_request_replaced_before_it_was_made_is_never_made() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    // "Move the window to workspace 3 and follow it": the focus is to go to window 2
    // and then back to 3, which never lost it.
    rig.say(Ask::MoveToWorkspace {
        window: three,
        workspace: "3".into(),
    })
    .unwrap();
    rig.say(Ask::FocusWindow(three)).unwrap();
    rig.settle();
    assert_eq!(rig.focus_calls(), []);
    assert_eq!(rig.focused(), Some(three));
    assert_eq!(rig.displayed(A), "3");
}

/// Not when the user has left it with a key and the mouse goes on over it. What a window has
/// opened under it, or gone from under it, is no movement either.
#[test]
fn the_mouse_gives_the_keyboard_to_the_window_it_comes_onto() {
    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    rig.mouse(100, 500);
    rig.style(Default::default(), true);
    let mut point = |x, y| {
        rig.mouse(x, y);
        rig.settle();
        rig.focused()
    };
    assert_eq!(point(300, 600), Some(three), "it lay there already");
    assert_eq!(point(1000, 100), Some(two));
    assert_eq!(point(100, 500), Some(one));
    assert_eq!(point(2500, 100), Some(four));
    rig.ask(Ask::FocusWindow(one));
    for x in [2501, 3000, 3500] {
        rig.mouse(x, 100);
        rig.settle();
        assert_eq!(rig.focused(), Some(one));
    }
    // It opens under the mouse, which lies still. Then the user goes elsewhere with a key.
    rig.ask(Ask::FocusWindow(four));
    let new = rig.open("new");
    assert!(rig.rect(new).contains(3500, 100));
    rig.ask(Ask::FocusWindow(one));
    rig.mouse(3501, 100);
    rig.settle();
    assert_eq!(rig.focused(), Some(one));
}

/// Real Hyprland does so: tests/hyprkey, the sheet click, #33. The next window opens there.
#[test]
fn on_an_empty_monitor_the_mouse_takes_the_keyboard_from_nobody() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    rig.style(Default::default(), true);
    rig.mouse(10, 500);
    rig.settle();
    rig.forget_calls();
    rig.mouse(2500, 500);
    rig.settle();
    assert_eq!(rig.view().focused_monitor, Some(B));
    assert_eq!(rig.focused(), Some(one));
    assert_eq!(rig.focus_calls(), []);
    let new = rig.open("new");
    assert!(rig.rect(new).x >= 1920);
    // With no window anywhere the empty desk has it, on the monitor of the mouse.
    let mut rig = Rig::new();
    rig.style(Default::default(), true);
    rig.mouse(2500, 500);
    rig.settle();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Empty(B)));
}

#[test]
fn the_shell_taking_the_keyboard_leaves_the_focus_where_it_was() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    let before = rig.view();
    rig.desk_mut().look_away();
    rig.step();
    assert_eq!((rig.focused(), rig.view()), (Some(three), before));
}

/// Real Hyprland does so whatever lies there (misc:mouse_move_focuses_monitor), and says so at
/// once. Omarchy's launcher opens on the monitor that its shell was told of last: a user clicked
/// it on the bar of the left one, and it came in the middle.
#[test]
fn the_monitor_that_the_mouse_comes_onto_is_the_active_one_and_is_told_at_once() {
    let bar = Rect::new(1920, 0, 1920, 26);
    for (what, workspace, y) in [
        ("the empty desk", "5", 500),
        ("the bar there", "5", 10),
        ("the bar with a window below it", "2", 10),
        ("the edge beside a window", "2", 35),
    ] {
        let x = 2500;
        let (mut rig, [_, _, three, ..]) = Rig::desk();
        rig.desk_mut().panel_opens("bar", None, bar);
        rig.style(Default::default(), true);
        rig.ask(Ask::FocusMonitor(B));
        rig.ask(Ask::FocusWorkspace(workspace.into()));
        rig.ask(Ask::FocusWindow(three));
        rig.mouse(1000, 900);
        rig.settle();
        rig.forget_calls();
        assert_eq!(rig.view().focused_monitor, Some(A), "{what}");
        assert!(rig.mouse(x, y), "{what}: that takes a step");
        assert!(rig.step().pulse, "{what}: and is told");
        assert_eq!(rig.view().focused_monitor, Some(B), "{what}");
        // Nothing more for the rest of the way.
        for further in 1..5 {
            assert!(!rig.mouse(x + further, y), "{what}");
        }
        rig.settle();
        assert_eq!((rig.focused(), rig.focus_calls()), (Some(three), vec![]));
        let new = rig.open("new");
        assert!(rig.rect(new).x >= 1920, "{what}: the next one opens there");
    }
}

/// Nor does it matter whether what lies there may have the keyboard. An administrator's window
/// may not, a game's neither.
#[test]
fn a_window_that_gets_no_keyboard_from_the_mouse_still_makes_its_monitor_the_active_one() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    rig.style(Default::default(), true);
    let mut admin = app("admin");
    (admin.seen.elevated, admin.seen.rect) = (true, Rect::new(2200, 300, 800, 600));
    rig.open_app(admin);
    rig.desk_mut().activate(three);
    rig.mouse(100, 500);
    rig.settle();
    rig.desk_mut().activate(three);
    rig.settle();
    assert_eq!(rig.view().focused_monitor, Some(A));
    rig.mouse(2500, 500);
    rig.settle();
    let view = rig.view();
    assert_eq!(
        (view.focused_monitor, view.focused_window),
        (Some(B), Some(three))
    );
    // Nor when nobody has it but the empty desk, which goes along.
    rig.mouse(100, 500);
    rig.ask(Ask::FocusWorkspace("7".into()));
    rig.mouse(101, 500);
    rig.settle();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Empty(A)));
    rig.mouse(2500, 500);
    rig.settle();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Empty(B)));
}

/// It counts wherever the mouse is but on a window, also when something else than the mouse has
/// made another monitor the active one meanwhile: the next click is on that bar. On a window a
/// movement within it changes nothing, as with the keyboard.
#[test]
fn a_small_movement_makes_a_monitor_the_active_one_on_its_bar_and_not_on_its_window() {
    for (y, then) in [(10, B), (500, A)] {
        let (mut rig, [_, _, three, ..]) = Rig::desk();
        rig.style(Default::default(), true);
        rig.mouse(100, 500);
        rig.mouse(2500, y);
        rig.settle();
        assert_eq!(rig.view().focused_monitor, Some(B));
        rig.desk_mut().activate(three);
        rig.settle();
        assert_eq!(rig.view().focused_monitor, Some(A));
        rig.mouse(2501, y);
        rig.settle();
        let view = rig.view();
        assert_eq!(
            (view.focused_monitor, view.focused_window),
            (Some(then), Some(three))
        );
    }
}

/// Whoever is in front, also a program that nobody ever saw there, as after a sign-in. Who has the
/// keyboard keeps it.
#[test]
fn the_monitor_under_the_mouse_is_the_active_one_whoever_is_in_front() {
    for seen in [true, false] {
        let mut rig = Rig::unstarted();
        rig.desk_mut().pointer = (500, 500);
        rig.load(vec![monitor("1", 0), monitor("2", 1920)]);
        rig.style(Default::default(), true);
        rig.desk_mut().look_away();
        rig.desk_mut().is_in_sight(seen);
        rig.settle();
        rig.forget_calls();
        for (x, on) in [(2500, B), (500, A), (2600, B)] {
            rig.mouse(x, 500);
            rig.settle();
            assert_eq!(rig.view().focused_monitor, Some(on), "in sight: {seen}");
            assert_eq!(rig.focus_calls(), []);
            assert!(matches!(rig.fake().foreground(), Foreground::Other(_)));
        }
    }
}

/// Whoever was in front leaves the keyboard to the empty desk that had it before, and the mouse is
/// on another monitor by then. The same goes for a request that was on its way there.
#[test]
fn an_empty_desk_that_gets_the_keyboard_back_is_the_one_under_the_mouse() {
    for asked in [false, true] {
        let mut rig = Rig::new();
        rig.style(Default::default(), true);
        rig.mouse(500, 500);
        rig.settle();
        rig.desk_mut().look_away();
        rig.settle();
        if asked {
            rig.hold(Ask::FocusMonitor(A)).unwrap();
        }
        rig.mouse(2500, 500);
        rig.settle();
        rig.desk_mut().look_back();
        rig.settle();
        assert_eq!(rig.view().focused_monitor, Some(B), "asked for: {asked}");
        let front = rig.fake().foreground();
        assert_eq!(front, Foreground::Known(Focus::Empty(B)));
    }
}

#[test]
fn an_open_menu_keeps_the_keyboard_wherever_the_mouse_goes() {
    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    rig.style(Default::default(), true);
    rig.mouse(1000, 900);
    rig.settle();
    rig.desk_mut().look_away();
    rig.settle();
    rig.forget_calls();
    let mut before = rig.view();
    // Over windows 1 and 2, and over 4 on the other monitor, which is the active one then.
    for (x, y, on) in [(100, 500, A), (1000, 100, A), (2500, 500, B)] {
        rig.mouse(x, y);
        rig.settle();
        before.focused_monitor = Some(on);
        assert_eq!(rig.view(), before);
        assert_eq!(rig.fake().calls, []);
        assert!(matches!(rig.fake().foreground(), Foreground::Other(_)));
    }

    rig.desk_mut().look_back();
    rig.settle();
    assert_eq!(rig.focused(), Some(three));
    assert_eq!(rig.focus_calls(), [], "it is back already");
    for (x, y, win) in [(100, 500, one), (1000, 100, two), (2500, 500, four)] {
        rig.mouse(x, y);
        rig.settle();
        assert_eq!(rig.focused(), Some(win));
    }
}

/// Over an administrator's window we hear no chord and Windows gives us nothing back, so the
/// mouse passing over it is not enough, and a click beside it is the way out.
#[test]
fn an_administrators_window_gets_the_keyboard_from_the_user_only_and_a_click_beside_it_ends_that() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    let mut admin = app("admin");
    admin.seen.elevated = true;
    let at = admin.seen.rect;
    let admin = rig.open_app(admin);
    rig.ask(Ask::FocusWindow(one));
    rig.style(Default::default(), true);
    let free = (at.x + at.w + 50, 900);
    rig.forget_calls();
    assert!(
        !rig.noren.click(rig.now, free.0, free.1),
        "it has it already"
    );

    // The user clicks into it, or into Windows' own menu, and then beside it.
    for menu in [false, true] {
        match menu {
            true => rig.desk_mut().look_away(),
            false => rig.desk_mut().activate(admin),
        }
        rig.settle();
        assert_eq!(rig.focus_calls(), []);
        assert!(rig.noren.click(rig.now, free.0, free.1));
        rig.settle();
        assert_eq!(rig.focus_calls(), [Focus::Win(one)]);
        assert_eq!(rig.focused(), Some(one));
        rig.forget_calls();
    }
    // On a workspace without a window of ours, too.
    rig.ask(Ask::FocusWorkspace("5".into()));
    rig.desk_mut().activate(admin);
    rig.settle();
    rig.forget_calls();
    assert!(rig.noren.click(rig.now, free.0, free.1));
    rig.settle();
    assert_eq!(rig.focus_calls(), [Focus::Empty(A)]);
    rig.forget_calls();
    for (x, y) in [free, (at.x + 10, at.y + 10)] {
        rig.mouse(x, y);
        rig.settle();
        assert_eq!(rig.focus_calls(), [], "it only passed over it");
    }
}

/// Such as the box of our own that says what went wrong. It had the keyboard as it appeared, and
/// as the window in front of it closed. The next Return pressed its button, and nobody had read it
/// (session-taken).
#[test]
fn a_window_that_asks_not_to_be_activated_gets_the_keyboard_from_the_user_only() {
    let shy = || {
        let mut message = app("message");
        (message.seen.no_activate, message.seen.fixed) = (true, true);
        message
    };
    for (first, tile) in [(false, false), (false, true), (true, false), (true, true)] {
        let case = format!("first {first}, tile {tile}");
        let mut rig = Rig::new();
        rig.style(Default::default(), true);
        rig.mouse(5, 1000);
        let tile = tile.then(|| rig.open("tile"));
        let first = first.then(|| rig.open("first"));
        rig.settle();
        rig.forget_calls();

        // It appears.
        let win = rig.desk_mut().open_behind(shy());
        rig.settle();
        assert_eq!(rig.focus_calls(), [], "{case}: it appeared");
        assert_eq!(rig.focused(), first.or(tile), "{case}");

        // Who was in front closes.
        if let Some(first) = first {
            rig.desk_mut().quit(first);
            rig.settle();
            let next = Foreground::Known(tile.map_or(Focus::Empty(A), Focus::Win));
            assert_eq!(
                rig.fake().foreground(),
                next,
                "{case}: the first has closed"
            );
            assert_eq!(rig.focused(), tile, "{case}");
        }

        // The mouse passes over it, and a menu closes over it.
        let (x, y) = rig.fake().rect(win).center();
        rig.forget_calls();
        rig.mouse(x, y);
        rig.settle();
        assert_eq!(rig.focus_calls(), [], "{case}: the mouse is over it");
        let whole = rig.view().monitors[0].work;
        let menu = |rig: &mut Rig, opens: bool| {
            rig.desk_mut()
                .panel_opens("menu", Some(Wish::Exclusive), whole);
            rig.settle();
            if opens {
                rig.open("meanwhile");
            }
            rig.desk_mut().panel_closes("menu");
            rig.settle();
        };
        menu(&mut rig, false);
        assert_eq!(rig.focused(), tile, "{case}: a menu has closed over it");

        // The user asks for it, and has it until he goes away.
        rig.ask(Ask::FocusWindow(win));
        assert_eq!(rig.focused(), Some(win), "{case}: the user's word");
        menu(&mut rig, true);
        assert_eq!(rig.focused(), Some(win), "{case}: it had it");
        let front = Foreground::Known(Focus::Win(win));
        assert_eq!(rig.fake().foreground(), front, "{case}: it had it");
    }
}

/// One that opens in the background while a menu has the keyboard has never been in front.
/// The first click on it changes nothing else, so that is all there is to go by.
#[test]
fn the_first_click_on_a_window_opened_in_the_background_is_noticed() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    rig.desk_mut().look_away();
    rig.settle();
    let mut quiet = app("quiet");
    quiet.seen.fixed = true;
    let quiet = rig.desk_mut().open_behind(quiet);
    rig.settle();
    assert_eq!(rig.focused(), Some(three));
    assert_eq!(rig.focus_calls(), [], "somebody else has the keyboard");

    let before = rig.desk_mut().seen().stack;
    rig.desk_mut().activate(quiet);
    assert_eq!(rig.desk_mut().seen().stack, before);
    assert!(rig.step().pulse);
    assert_eq!(rig.focused(), Some(quiet));
    let front = rig.focused().expect("the clicked one");
    rig.ask(Ask::Close(front));
    assert_eq!(
        rig.fake().foreground(),
        Foreground::Known(Focus::Win(three))
    );
}

/// A Noren that was ended hard on an empty workspace leaves the keyboard with the taskbar, and
/// Windows then gives it to no window that opens.
#[test]
fn after_a_start_the_workspace_shown_has_the_keyboard() {
    for there in [false, true] {
        let mut rig = Rig::unstarted();
        let window = there.then(|| rig.desk_mut().open(app("editor")));
        rig.desk_mut().look_away();
        rig.load(vec![monitor("one", 0)]);
        rig.settle();
        let on = window.map_or(Focus::Empty(rig.view().monitors[0].id), Focus::Win);
        assert_eq!(rig.focus_calls(), [on]);
        assert_eq!(rig.fake().foreground(), Foreground::Known(on));

        let quiet = rig.desk_mut().open_behind(app("quiet"));
        rig.settle();
        assert_eq!(rig.focused(), Some(quiet));
    }
}

/// Windows lets us take the keyboard from it no more, and we hear no chord while it has it.
#[test]
fn a_start_gives_the_keyboard_to_no_administrators_window() {
    for explorers in [false, true] {
        let mut rig = Rig::unstarted();
        let mut admin = app("admin");
        admin.seen.elevated = true;
        rig.desk_mut().open(admin);
        match explorers {
            true => rig.desk_mut().show_desktop(),
            false => rig.desk_mut().look_away(),
        }
        rig.load(vec![monitor("one", 0)]);
        rig.settle();
        let empty = Focus::Empty(rig.view().monitors[0].id);
        assert_eq!(rig.focus_calls(), [empty]);
        assert_eq!(rig.fake().foreground(), Foreground::Known(empty));
    }
}

#[test]
fn a_start_takes_the_keyboard_from_no_window_and_later_from_nothing() {
    let mut rig = Rig::unstarted();
    let editor = rig.desk_mut().open(app("editor"));
    rig.load(vec![monitor("one", 0)]);
    rig.settle();
    assert_eq!(rig.focused(), Some(editor));
    // Start, say.
    rig.desk_mut().look_away();
    rig.settle();
    assert_eq!(rig.focus_calls(), []);
}

/// Windows does not always tell. Whoever asks for something says who is in front.
#[test]
fn who_is_in_front_is_known_without_a_look() {
    let (mut rig, [one, _, three, _, five]) = Rig::desk();
    let front =
        |rig: &Rig, win: WinId, up| rig.noren.mind().front(rig.now, &[win.0.into()], |_| up);
    assert!(!front(&rig, three, true), "that is known");
    assert!(!front(&rig, WinId(99), true), "that is nobody Noren lists");
    rig.desk_mut().activate(one);
    assert!(front(&rig, one, true));
    assert_eq!(rig.focused(), Some(one));
    assert!(!front(&rig, one, true));
    rig.settle();
    assert_eq!(rig.focused(), Some(one));
    assert_eq!(rig.focus_calls(), []);

    // It closes, and Windows picks one that is hidden. Nobody chose that.
    rig.desk_mut().quit(one);
    rig.desk_mut().activate(five);
    assert!(!front(&rig, five, false));
    assert_eq!(rig.displayed(A), "1");
    rig.settle();
    assert_eq!(rig.displayed(A), "1");
    // Somebody does choose it, with the taskbar.
    rig.desk_mut().activate(five);
    assert!(front(&rig, five, true));
    assert_eq!(rig.displayed(A), "3");
}

#[test]
fn a_key_takes_the_keyboard_from_a_menu() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().look_away();
    rig.settle();
    rig.ask(Ask::FocusWindow(one));
    assert_eq!(rig.focus_calls(), [Focus::Win(one)]);
    assert_eq!(rig.focused(), Some(one));
}

#[test]
fn nobody_in_front_after_a_focus_call_is_part_of_it() {
    let (mut rig, [one, .., five]) = Rig::desk();
    rig.desk_mut().gap = true;
    // One on screen, and one whose workspace has to be shown.
    for win in [one, five] {
        rig.forget_calls();
        rig.say(Ask::FocusWindow(win)).unwrap();
        rig.step();
        let before = rig.view();
        assert_eq!(before.focused_window, Some(win));
        // This look finds nobody, and the next one the window.
        for awaiting in [Some(Focus::Win(win)), None] {
            rig.pass(1);
            assert_eq!(rig.noren.core().awaiting(), awaiting);
            assert_eq!(rig.view(), before);
        }
        rig.settle();
        assert_eq!(rig.focus_calls(), [Focus::Win(win)]);
        assert_eq!(rig.focused(), Some(win));
    }
}

#[test]
fn nobody_in_front_does_not_make_the_old_window_a_new_choice() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    // Window 3 has the keyboard, then nobody, then window 3 again.
    rig.desk_mut().blink();
    for _ in 0..3 {
        rig.pass(1);
        assert_eq!(rig.focused(), Some(one), "the request is still open");
    }
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!(rig.focus_calls(), [Focus::Win(one)]);
    assert_eq!(rig.focused(), Some(one));
    assert_ne!(rig.focused(), Some(three));
}

#[test]
fn a_request_still_runs_out_while_nobody_is_in_front() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.desk_mut().nobody();
    rig.pass(FOCUS_WINDOW - 1);
    assert_eq!(rig.focused(), Some(one));
    assert!(rig.pass(1).pulse);
    assert_eq!(rig.focused(), None);
    assert_eq!(rig.focus_calls(), [Focus::Win(one)]);
    // Whoever comes then has it, the window from before the request as well.
    rig.desk_mut().activate(three);
    rig.settle();
    assert_eq!(rig.focused(), Some(three));
}

#[test]
fn what_windows_picks_for_a_closed_window_is_nobodys_choice_after_a_moment_either() {
    for moment in [false, true] {
        let (mut rig, [one, _, three, _, five]) = Rig::desk();
        rig.desk_mut().no_focus = true;
        rig.say(Ask::FocusWindow(one)).unwrap();
        rig.step();
        // The window that still has the keyboard closes, and Windows gives it to a
        // hidden one.
        rig.desk_mut().quit(three);
        if moment {
            rig.desk_mut().nobody();
            rig.pass(1);
        }
        rig.desk_mut().no_focus = false;
        rig.desk_mut().activate(five);
        rig.pass(1);
        assert_eq!(rig.displayed(A), "1", "nobody chose workspace 3");
        rig.settle();
        assert_eq!(rig.focused(), Some(one));
        assert_eq!(rig.displayed(A), "1");
        assert!(!rig.fake().on_screen(five));
    }
}

#[test]
fn when_a_box_closes_its_window_has_the_keyboard_whoever_windows_puts_in_front() {
    for refused in [false, true] {
        let (mut rig, [one, two, ..]) = Rig::desk();
        let mut find = app("find");
        find.seen.owner = Some(two);
        let find = rig.open_app(find);
        rig.ask(Ask::FocusWindow(one));
        rig.ask(Ask::FocusWindow(find));
        rig.forget_calls();
        // It closes itself, for a moment nobody is in front, and then Windows puts the tile
        // beside its window there.
        rig.desk_mut().picks_late = true;
        rig.desk_mut().no_focus = refused;
        rig.desk_mut().quit(find);
        rig.step();
        assert_eq!(rig.focus_calls(), [Focus::Win(two)]);
        rig.desk_mut().no_focus = false;
        rig.settle();
        assert_eq!(rig.focused(), Some(two));
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(two)));
        // Once. Whoever comes next was picked.
        rig.desk_mut().activate(one);
        rig.settle();
        assert_eq!(rig.focused(), Some(one));
    }
}

/// The mouse leaves a box that closes when it loses the keyboard. Windows says yes to our call
/// and forgets it over that, and then nobody is in front until somebody asks again.
#[test]
fn a_request_is_made_again_when_the_one_in_front_closes_over_it() {
    let (mut rig, [_, two, ..]) = Rig::desk();
    let mut find = app("find");
    find.seen.owner = Some(two);
    let find = rig.open_app(find);
    rig.ask(Ask::FocusWindow(find));
    rig.forget_calls();
    rig.desk_mut().empty_yes = true;
    rig.say(Ask::FocusWindow(two)).unwrap();
    rig.step();
    rig.desk_mut().empty_yes = false;
    rig.desk_mut().quit(find);
    rig.desk_mut().nobody();
    let on = Focus::Win(two);
    rig.pass(1);
    assert_eq!(rig.focus_calls(), [on, on], "at the first look without it");
    rig.settle();
    assert_eq!(rig.focus_calls(), [on, on], "and once");
    assert_eq!(rig.fake().foreground(), Foreground::Known(on));
    assert_eq!(rig.focused(), Some(two));
}

#[test]
fn a_tile_that_gets_focus_ends_the_fullscreen_over_it() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.ask(Ask::Fullscreen {
        window: three,
        maximized: false,
    });
    rig.ask(Ask::FocusWindow(one));
    assert_eq!(rig.state_of(three), noren_core::WindowState::Tiled);
    assert_eq!(rig.rect(three), Rect::new(960, 560, 960, 520));
}

/// What the stand-in has been told of the focus that is on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    Nothing,
    Over,
    NeverCame,
}

struct OnItsWay(Arc<Mutex<Told>>);

impl Hold for OnItsWay {
    fn never_came(self: Box<Self>) {
        *self.0.lock().unwrap() = Told::NeverCame;
    }
}

impl Drop for OnItsWay {
    fn drop(&mut self) {
        let mut told = self.0.lock().unwrap();
        if *told == Told::Nothing {
            *told = Told::Over;
        }
    }
}

/// Asks, and says what became of the hold that went along.
fn ask_and_hold(rig: &Rig, ask: Ask) -> impl Fn() -> Told + use<> {
    let told = Arc::new(Mutex::new(Told::Nothing));
    let held: Held = Box::new(OnItsWay(told.clone()));
    let mind = rig.noren.mind();
    mind.ask(rig.now, None, Some(held), ask).unwrap();
    move || *told.lock().unwrap()
}

#[test]
fn the_focus_is_on_its_way_until_the_new_window_is_seen_in_front() {
    let (mut rig, [one, .., five]) = Rig::desk();
    rig.desk_mut().gap = true;
    // On screen, and on a workspace that has to be shown first.
    for win in [one, five] {
        let waits = ask_and_hold(&rig, Ask::FocusWindow(win));
        rig.step();
        assert_eq!(waits(), Told::Nothing, "asked for, and not there yet");
        // It comes to the front while we look, and this look still finds nobody there. What
        // was typed behind the chord does not wait for the next.
        rig.pass(1);
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(win)));
        assert_eq!(waits(), Told::Over);
        rig.pass(1);
        assert_eq!(rig.focused(), Some(win));
    }
}

/// What has gone wrong, as the logs have it.
fn said(rig: &Rig) -> Vec<String> {
    let wrong = rig.noren.mind().wrong();
    wrong.iter().map(|odd| odd.to_string()).collect()
}

/// A user's launcher closed unheard, and the log said of the window that had kept the keyboard only
/// that it was none of ours.
#[test]
fn whoever_keeps_the_keyboard_from_us_is_in_the_log_by_its_class() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().look_away();
    rig.settle();
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    for _ in 0..=FOCUS_WINDOW {
        rig.step();
        rig.now += 1;
    }
    let said = said(&rig);
    let [line] = &said[..] else {
        panic!("{said:?}");
    };
    assert!(line.starts_with("what=focus-refused win=1 class=one after_ms=900"));
    assert!(line.ends_with(" front=unmanaged:Menu"), "{line}");
}

/// The first end of a hold. On a busy machine it can take longer than anybody would guess,
/// and what was typed meanwhile is meant for the window that was asked for.
#[test]
fn however_slow_the_focus_is_on_its_way_until_it_is_seen_there() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().slow = true;
    let there = [
        (Ask::FocusWindow(one), Focus::Win(one)),
        // With nothing on it the focus goes to a window of ours.
        (Ask::FocusWorkspace("7".into()), Focus::Empty(A)),
    ];
    for (ask, on) in there {
        let waits = ask_and_hold(&rig, ask);
        rig.step();
        for _ in 0..8 {
            rig.pass(100);
            assert_eq!(waits(), Told::Nothing, "{on:?} after {}", rig.now);
        }
        rig.desk_mut().arrives();
        rig.step();
        assert_eq!(rig.fake().foreground(), Foreground::Known(on));
        assert_eq!(waits(), Told::Over);
        assert!(said(&rig).is_empty());
    }
}

/// The second end.
#[test]
fn the_focus_is_on_its_way_until_something_else_is_asked_for() {
    let (mut rig, [one, two, _, four, _]) = Rig::desk();
    let waits = ask_and_hold(&rig, Ask::ToggleSplit(one));
    assert_eq!(waits(), Told::Over, "that moves no focus");

    rig.desk_mut().slow = true;
    let out = |rig: &mut Rig| {
        let waits = ask_and_hold(rig, Ask::FocusWindow(one));
        rig.step();
        rig.pass(600);
        assert_eq!(waits(), Told::Nothing);
        waits
    };
    let waits = out(&mut rig);
    let new = ask_and_hold(&rig, Ask::FocusWindow(two));
    assert_eq!(waits(), Told::Over, "another chord took its place");
    assert_eq!(new(), Told::Nothing);
    // The same again or something else, by the mouse or whoever holds nothing. What was
    // typed is still not for the window that is left.
    let waits = out(&mut rig);
    for win in [one, two] {
        rig.say(Ask::FocusWindow(win)).unwrap();
        rig.step();
        assert_eq!(waits(), Told::Nothing);
    }
    // The user picks another.
    rig.desk_mut().activate(four);
    rig.step();
    assert_eq!(waits(), Told::Over);
    assert_eq!(rig.focused(), Some(four));
    // It closes, and Noren picks the next. Nobody has asked for anything else, and that one
    // is not there yet either.
    let waits = out(&mut rig);
    rig.desk_mut().quit(one);
    rig.step();
    assert_eq!(waits(), Told::Nothing);
    rig.desk_mut().arrives();
    rig.step();
    assert_eq!(waits(), Told::Over);
    assert_eq!(
        rig.fake().foreground(),
        Foreground::Known(Focus::Win(rig.focused().unwrap()))
    );
    assert!(said(&rig).is_empty());
}

/// The third end. The stand-in waits for a second in all, so this is a little less.
#[test]
fn the_focus_is_on_its_way_for_a_bounded_time_and_then_that_is_said() {
    let (mut rig, [one, ..]) = Rig::desk();
    assert_eq!(FOCUS_WINDOW, 900);
    rig.desk_mut().slow = true;
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    rig.pass(FOCUS_WINDOW - 1);
    assert_eq!(waits(), Told::Nothing);
    assert_eq!(said(&rig), [""; 0]);
    rig.pass(1);
    assert_eq!(waits(), Told::NeverCame);
    let rest = format!("win={} class=one after_ms=900 key=no front=nobody", one.0);
    assert_eq!(said(&rig), [format!("what=hold-ran-out {rest}")]);
    // Nobody waits for this one.
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.pass(FOCUS_WINDOW);
    assert_eq!(said(&rig), [format!("what=focus-refused {rest}")]);

    // What Noren asks for in its place has time of its own, and the hold gets no more.
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    rig.pass(600);
    rig.desk_mut().quit(one);
    rig.step();
    let next = rig.pass(299);
    assert_eq!(waits(), Told::Nothing);
    assert_eq!(next.again, Some(rig.now + 1));
    rig.pass(1);
    assert_eq!(waits(), Told::NeverCame);
    let line = said(&rig).remove(0);
    assert!(line.starts_with("what=hold-ran-out"), "{line}");
    assert!(line.contains("after_ms=900"), "{line}");
}

/// The stand-in asks Windows as well, and tells Noren before it looks again. What waited is
/// for the window that is there, late as it is.
#[test]
fn a_window_that_comes_as_the_time_runs_out_has_come() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().slow = true;
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    rig.desk_mut().arrives();
    rig.now += FOCUS_WINDOW;
    assert_eq!(waits(), Told::Nothing);
    assert!(rig.noren.mind().front(rig.now, &[one.0.into()], |_| true));
    assert_eq!(waits(), Told::Over);
    assert!(said(&rig).is_empty());
}

#[test]
fn the_focus_is_on_its_way_behind_a_key_of_ours_too() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().refuses = true;
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    assert_eq!(waits(), Told::Nothing);
    rig.settle();
    assert_eq!(waits(), Told::Over);
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
    let calls = [Call::Focus(Focus::Win(one)), Call::Insist(Focus::Win(one))];
    assert_eq!(rig.fake().calls, calls);
}

/// It can get lost on a busy machine. Until the request is over there is time for more.
#[test]
fn a_key_of_ours_that_does_nothing_is_pressed_again() {
    let (mut rig, [one, ..]) = Rig::desk();
    (rig.desk_mut().refuses, rig.desk_mut().key_lost) = (true, true);
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    let (on, key) = (Call::Focus(Focus::Win(one)), Call::Insist(Focus::Win(one)));
    rig.pass(AGAIN - 1);
    assert_eq!(rig.fake().calls, [on.clone(), key.clone()]);
    rig.desk_mut().key_lost = false;
    rig.pass(1);
    assert_eq!(rig.fake().calls, [on, key.clone(), key]);
    rig.settle();
    assert_eq!(waits(), Told::Over);
    assert_eq!(rig.focused(), Some(one));
    assert!(said(&rig).is_empty());
}

/// Letters typed in one piece with the chord gave the last input back to the window in front.
/// On 24 December 2026 our key came back within 2 ms then, and 56 times in 80 the call moved
/// nobody, whatever Windows said to it. The next key came after 250 ms, and that one did.
#[test]
fn a_key_of_ours_that_came_and_moved_nobody_is_followed_by_another_soon_and_then_seldom() {
    for says_no in [false, true] {
        let (mut rig, [one, ..]) = Rig::desk();
        let desk = rig.desk_mut();
        (desk.refuses, desk.key_slow) = (true, true);
        (desk.no_focus, desk.no_key) = (says_no, true);
        let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
        rig.step();
        let keys = |rig: &Rig| {
            let calls = rig.fake().calls.iter();
            calls.filter(|call| matches!(call, Call::Insist(_))).count()
        };
        for (soon, pressed) in [(UNMOVED, 1), (AGAIN, 2), (AGAIN, 3)] {
            rig.pass(2);
            rig.noren.key(rig.now);
            let next = rig.step();
            assert_eq!(next.again, Some(rig.now + soon), "after {pressed}");
            rig.pass(soon - 1);
            assert_eq!(keys(&rig), pressed);
            rig.pass(1);
            assert_eq!(keys(&rig), pressed + 1);
        }
        assert_eq!(waits(), Told::Nothing);
        (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (false, false);
        rig.noren.key(rig.now);
        rig.settle();
        assert_eq!(waits(), Told::Over);
        assert_eq!(rig.focused(), Some(one));
        assert!(said(&rig).is_empty());
    }
}

#[test]
fn a_late_key_leaves_a_newer_click_alone_before_noren_sees_it() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    rig.desk_mut().activate(three);
    rig.settle();
    (rig.desk_mut().refuses, rig.desk_mut().key_slow) = (true, true);
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    assert!(rig.fake().calls.contains(&Call::Insist(Focus::Win(one))));
    rig.desk_mut().activate(two);
    rig.noren.key(rig.now);
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(two)));
    rig.settle();
    assert_eq!(rig.focused(), Some(two));
}

/// The window in front was minimised by its own program, and nobody was in front. Windows put its
/// taskbar there while our key was on its way, which is no wish of the user's. On 31 December
/// 2026 the call was left out then, and the window came back without the keyboard.
#[test]
fn a_late_key_still_counts_when_windows_has_put_the_taskbar_in_front() {
    let (mut rig, [one, ..]) = Rig::desk();
    (rig.desk_mut().refuses, rig.desk_mut().key_slow) = (true, true);
    rig.desk_mut().nobody();
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    assert!(rig.fake().calls.contains(&Call::Insist(Focus::Win(one))));
    rig.desk_mut().look_away();
    rig.noren.key(rig.now);
    // That key is Windows' leave for the next call.
    rig.desk_mut().refuses = false;
    rig.settle();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
    assert_eq!(rig.focused(), Some(one));
}

/// With no key free for us the second call follows the first in the same turn, and nobody comes
/// back to it. So it is made whoever has come in front since the look.
#[test]
fn without_a_key_of_ours_the_second_call_is_made_at_once() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().refuses = true;
    rig.desk_mut().blink();
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
    rig.settle();
    assert_eq!(rig.focused(), Some(one));
}

#[test]
fn a_front_that_never_rests_gives_a_request_no_more_time() {
    let (mut rig, [one, ..]) = Rig::desk();
    (rig.desk_mut().refuses, rig.desk_mut().key_slow) = (true, true);
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    for turn in 0..FOCUS_WINDOW / 10 {
        assert_eq!(waits(), Told::Nothing);
        match turn % 2 {
            0 => rig.desk_mut().look_away(),
            _ => rig.desk_mut().nobody(),
        }
        rig.noren.key(rig.now);
        rig.pass(10);
    }
    assert_eq!(waits(), Told::NeverCame);
    rig.forget_calls();
    rig.desk_mut().look_away();
    rig.noren.key(rig.now);
    rig.pass(10);
    assert_eq!(rig.fake().calls, []);
}

#[test]
fn a_key_of_ours_counts_however_late_but_not_when_the_request_is_over() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    (rig.desk_mut().refuses, rig.desk_mut().key_slow) = (true, true);
    for elsewhere in [false, true] {
        rig.desk_mut().activate(two);
        rig.settle();
        rig.say(Ask::FocusWindow(one)).unwrap();
        rig.step();
        rig.pass(600);
        let on = if elsewhere {
            // The user has gone somewhere else, and is left alone there.
            rig.open("new")
        } else {
            one
        };
        rig.noren.key(rig.now);
        rig.settle();
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(on)));
        assert_eq!(rig.focused(), Some(on));
    }
}

/// Its thread broke down, and nobody will ever see where the focus is.
#[test]
fn nothing_is_on_its_way_once_the_desk_has_ended() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    rig.desk_mut().slow = true;
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    assert_eq!(waits(), Told::Nothing);
    rig.noren.mind().end();
    assert_eq!(waits(), Told::Over);
    // Whoever asks may not know it yet.
    let waits = ask_and_hold(&rig, Ask::FocusWindow(two));
    assert_eq!(waits(), Told::Over);
}

#[test]
fn a_yes_that_moves_nobody_is_a_refusal_and_one_that_leaves_nobody_is_not() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    let on = Focus::Win(one);
    rig.desk_mut().empty_yes = true;
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    let next = rig.step();
    assert_eq!(next.again, Some(rig.now + UNMOVED), "nothing else says so");
    rig.pass(UNMOVED - 1);
    assert_eq!(waits(), Told::Nothing);
    assert_eq!(rig.fake().calls, [Call::Focus(on)]);
    rig.pass(1);
    assert_eq!(waits(), Told::Nothing, "it still is to come");
    assert_eq!(rig.fake().calls, [Call::Focus(on), Call::Insist(on)]);
    rig.settle();
    assert_eq!(waits(), Told::Over);
    assert_eq!(rig.fake().foreground(), Foreground::Known(on));
    assert_eq!(rig.fake().calls.len(), 2, "one press is enough");

    // Nobody first, and then the old window again.
    rig.ask(Ask::FocusWindow(three));
    rig.desk_mut().empty_yes = false;
    rig.desk_mut().slow = true;
    rig.forget_calls();
    let waits = ask_and_hold(&rig, Ask::FocusWindow(one));
    rig.step();
    rig.pass(3 * UNMOVED);
    assert_eq!(waits(), Told::Nothing);
    rig.desk_mut().activate(three);
    rig.step();
    assert_eq!(waits(), Told::Nothing);
    assert_eq!(rig.fake().calls, [Call::Focus(on), Call::Insist(on)]);
}

#[test]
fn the_mouse_goes_to_a_pinned_window_that_is_over_the_others() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.style(Default::default(), true);
    let mut clock = app("clock");
    clock.seen.on_top = true;
    clock.seen.rect = Rect::new(100, 100, 300, 300);
    let clock = rig.open_app(clock);
    let mut point = |x, y| {
        rig.mouse(x, y);
        rig.settle();
        rig.focused()
    };
    point(100, 800);
    assert_eq!(point(110, 800), Some(one));
    assert_eq!(point(200, 200), Some(clock));
    assert_eq!(point(200, 800), Some(one));
    // An open special workspace keeps the mouse to itself.
    rig.ask(Ask::FocusWorkspace("special:pad".into()));
    rig.mouse(210, 210);
    rig.settle();
    assert_eq!(rig.focused(), None);
}

/// A message box of a window, which takes no input until it is answered.
fn question(owner: WinId) -> App {
    let mut question = app("question");
    (question.seen.owner, question.seen.modal) = (Some(owner), true);
    question
}

#[test]
fn the_focus_goes_to_the_last_question_whichever_way_it_comes_back() {
    // An installer's second question belongs to its first, or both to its window.
    for nested in [true, false] {
        let (mut rig, [one, two, _, _, five]) = Rig::desk();
        rig.style(Gaps::default(), true);
        rig.ask(Ask::FocusWindow(one));
        let first = rig.open_app(question(one));
        let second = rig.open_app(question(if nested { first } else { one }));
        assert_eq!(rig.focused(), Some(second));
        let front = |rig: &Rig| match rig.fake().foreground() {
            Foreground::Known(Focus::Win(win)) => win,
            other => panic!("{other:?} in front"),
        };

        rig.ask(Ask::FocusWindow(two));
        rig.ask(Ask::FocusWindow(one));
        assert_eq!(front(&rig), second, "by name");

        rig.ask(Ask::FocusWindow(two));
        rig.ask(Ask::FocusDirection(Direction::Left));
        assert_eq!(front(&rig), second, "by direction");

        rig.ask(Ask::FocusWorkspace("3".into()));
        assert_eq!(front(&rig), five);
        rig.ask(Ask::FocusWorkspace("1".into()));
        assert_eq!(front(&rig), second, "with its workspace");

        rig.ask(Ask::FocusWindow(two));
        // Over the window, where neither question is.
        for x in [100, 101] {
            rig.mouse(x, 1000);
        }
        rig.settle();
        assert_eq!(front(&rig), second, "by the mouse");

        rig.desk_mut().quit(second);
        rig.settle();
        assert_eq!(front(&rig), first);
        rig.desk_mut().quit(first);
        rig.settle();
        rig.ask(Ask::FocusWindow(two));
        rig.ask(Ask::FocusWindow(one));
        assert_eq!(front(&rig), one, "nothing keeps input from it any more");
    }
}

#[test]
fn a_window_that_asks_as_it_opens_does_not_take_the_focus_from_its_question() {
    for behind in [true, false] {
        for question_first in [true, false] {
            let (mut rig, _) = Rig::desk();
            rig.admits = false;
            let desk = rig.desk_mut();
            let open = if behind {
                FakeDesk::open_behind
            } else {
                FakeDesk::open
            };
            let installer = open(desk, app("installer"));
            let asks = open(desk, question(installer));
            rig.step();
            let mut both = [installer, asks];
            if question_first {
                both.reverse();
            }
            for win in both {
                rig.say(Ask::Admit(win)).unwrap();
            }
            rig.settle();
            let front = rig.fake().foreground();
            assert_eq!(front, Foreground::Known(Focus::Win(asks)), "{both:?}");
            assert_eq!(rig.focused(), Some(asks));
        }
    }
}

#[test]
fn a_window_that_waits_for_an_answer_is_not_left_in_front() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    rig.ask(Ask::FocusWindow(one));
    let asks = rig.open_app(question(one));
    rig.ask(Ask::FocusWindow(two));
    rig.forget_calls();
    // Some program puts it there, and it hears no key.
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!(rig.focus_calls(), [Focus::Win(asks)]);
    assert_eq!(rig.focused(), Some(asks));

    // Windows may not let us, and then it is asked once and no more.
    rig.ask(Ask::FocusWindow(two));
    rig.forget_calls();
    rig.desk_mut().no_focus = true;
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!(rig.focus_calls(), [Focus::Win(asks)]);
    assert_eq!(rig.focused(), Some(one), "as it is");
}

/// Windows does not name a window whose dialog is open, but what is beneath it. The mouse is on
/// that window all the same.
#[test]
fn the_mouse_on_a_window_that_waits_for_its_dialog_goes_through_to_nobody() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.style(Default::default(), true);
    let mut over = app("over");
    over.seen.rect = Rect::new(100, 100, 700, 700);
    let over = rig.open_app(over);
    let on = true;
    rig.ask(Ask::Float { window: over, on });
    let at = rig.fake().rect(over);
    let mut question = app("question");
    (question.seen.owner, question.seen.modal) = (Some(over), true);
    question.seen.rect = Rect::new(at.x, at.y, 100, 100);
    let question = rig.open_app(question);
    assert_eq!(rig.focused(), Some(question));
    rig.ask(Ask::FocusWindow(three));
    rig.mouse(1900, 1000);
    rig.mouse(at.x + at.w - 50, at.y + at.h - 50);
    rig.settle();
    assert_ne!(rig.focused(), Some(one));
    assert_eq!(rig.focused(), Some(question));
}

/// A finger, or a program that puts the mouse somewhere, tells of no movement. But the mouse is
/// there, and when it goes back to where it was it has come from elsewhere.
#[test]
fn a_click_without_a_movement_says_where_the_mouse_is() {
    for moves in [true, false] {
        let mut rig = Rig::new();
        let [left, right] = ["left", "right"].map(|name| rig.open(name));
        rig.style(Default::default(), true);
        let at = [left, right].map(|win| rig.rect(win).center());
        rig.mouse(at[0].0, at[0].1);
        rig.settle();
        assert_eq!(rig.focused(), Some(left));
        match moves {
            true => {
                rig.mouse(at[1].0, at[1].1);
            }
            false => rig.desk_mut().pointer = at[1],
        }
        rig.desk_mut().activate(right);
        rig.settle();
        rig.ask(Ask::FocusWindow(left));
        let mut dialog = app("box");
        dialog.seen.owner = Some(left);
        let dialog = rig.open_app(dialog);
        rig.settle();
        assert_eq!(rig.focused(), Some(dialog));
        rig.mouse(at[0].0 - 400, at[0].1 + 400);
        rig.settle();
        assert_eq!(rig.focused(), Some(left), "moves: {moves}");
    }
}

/// Its program can put it in front whenever it likes, and then nobody has clicked it.
#[test]
fn the_dialog_of_an_administrators_window_is_for_the_user_to_choose() {
    for elevated in [false, true] {
        let mut rig = Rig::new();
        rig.open("one");
        let mut owner = app("owner");
        owner.seen.elevated = elevated;
        let owner = rig.open_app(owner);
        let mut asks = app("asks");
        (asks.seen.owner, asks.seen.modal) = (Some(owner), true);
        asks.seen.elevated = elevated;
        let asks = rig.open_app(asks);
        rig.ask(Ask::FocusDirection(Direction::Left));
        rig.forget_calls();
        rig.desk_mut().activate(owner);
        rig.settle();
        let asked = [Focus::Win(asks)];
        assert_eq!(rig.focus_calls(), if elevated { &[][..] } else { &asked });
    }
}

/// The box closes, and for a moment something that Noren does not list is in front before Windows
/// puts the tile there. Nobody chose that one either, as long as our request stands.
#[test]
fn what_windows_puts_in_front_by_way_of_somebody_else_is_nobodys_choice() {
    let (mut rig, [one, two, _, _, five]) = Rig::desk();
    let closes = |rig: &mut Rig| {
        let mut find = app("find");
        find.seen.owner = Some(two);
        let find = rig.open_app(find);
        rig.ask(Ask::FocusWindow(find));
        rig.desk_mut().no_focus = true;
        rig.desk_mut().quit(find);
        rig.desk_mut().look_away();
        rig.step();
        rig.pass(5);
    };
    closes(&mut rig);
    rig.desk_mut().activate(one);
    rig.step();
    rig.desk_mut().no_focus = false;
    rig.settle();
    assert_eq!(rig.focused(), Some(two));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(two)));
    // When it is over, whoever comes was picked, on another workspace too.
    closes(&mut rig);
    rig.pass(FOCUS_WINDOW + 100);
    rig.desk_mut().no_focus = false;
    rig.desk_mut().activate(five);
    rig.settle();
    assert_eq!(rig.focused(), Some(five));
}
