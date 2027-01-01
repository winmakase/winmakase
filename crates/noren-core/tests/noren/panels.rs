//! The surfaces of the shell and the keyboard. Every answer here is one that real Hyprland gave:
//! tests/hyprkey, whose sheets are played whole in winmakase-hypr.

use crate::profile::listen;
use crate::rig::{A, Rig, app, monitor};
use noren_core::{
    Ask, Call, Direction, FOCUS_WINDOW, Focus, Foreground, Panel, Rect, Span, WinId, Wish,
};

const WHOLE: Rect = Rect::new(0, 0, 1920, 1080);
const CORNER: Rect = Rect::new(0, 900, 300, 180);

fn opens(rig: &mut Rig, name: &str, wish: Wish) {
    rig.desk_mut().panel_opens(name, Some(wish), WHOLE);
    rig.settle();
}

fn front(rig: &Rig) -> Option<&str> {
    rig.fake().panel_in_front()
}

#[test]
fn nobody_gets_the_keyboard_beside_a_surface_that_has_it_for_itself_alone() {
    type Happens = fn(&mut Rig, [WinId; 5]);
    let all: [(&str, Happens); 12] = [
        ("a request", |rig, [one, ..]| rig.ask(Ask::FocusWindow(one))),
        ("a chord", |rig, _| {
            rig.ask(Ask::FocusDirection(Direction::Left));
        }),
        ("the mouse", |rig, _| {
            rig.style(Default::default(), true);
            rig.mouse(1000, 900);
            rig.mouse(100, 500);
        }),
        ("a new window in front", |rig, _| {
            rig.desk_mut().open(app("new"));
        }),
        ("a new window behind", |rig, _| {
            rig.desk_mut().open_behind(app("new"));
        }),
        ("a program that Windows lets", |rig, [one, ..]| {
            rig.desk_mut().activate(one);
        }),
        ("Alt+Tab", |rig, [_, _, three, ..]| {
            rig.ask(Ask::Raise {
                window: three,
                top: true,
            });
        }),
        ("one without the keyboard comes and goes", |rig, _| {
            rig.desk_mut().panel_opens("toast", None, CORNER);
            rig.settle();
            rig.desk_mut().panel_closes("toast");
        }),
        ("one on demand that never had it goes", |rig, _| {
            rig.desk_mut().panel_opens("other", None, CORNER);
            rig.desk_mut().panel_wants("other", Some(Wish::OnDemand));
            rig.settle();
            assert_eq!(front(rig), Some("menu"));
            rig.desk_mut().panel_closes("other");
        }),
        ("another window closes", |rig, [one, ..]| {
            rig.desk_mut().quit(one);
        }),
        ("the mouse over one on demand", |rig, _| {
            rig.style(Default::default(), true);
            rig.desk_mut().panel_opens("other", None, CORNER);
            rig.desk_mut().panel_wants("other", Some(Wish::OnDemand));
            rig.settle();
            rig.mouse(100, 1000);
            rig.settle();
            assert_eq!(front(rig), Some("menu"));
            rig.desk_mut().panel_closes("other");
        }),
        ("one on demand comes and goes", |rig, _| {
            opens(rig, "other", Wish::OnDemand);
            assert_eq!(front(rig), Some("other"));
            rig.desk_mut().panel_closes("other");
        }),
    ];
    // Nor beside a small one with the mouse on the active window: corner.txt #3 to #22. Only one
    // on demand that goes gives it to that, #12.
    let small = |what: &str| what != "one on demand comes and goes";
    let all = [(WHOLE, (0, 0)), (CORNER, (1000, 900))].map(|on| all.map(|it| (on, it)));
    let all = all.into_iter().flatten();
    for ((rect, pointer), (what, happens)) in all {
        if rect == CORNER && !small(what) {
            continue;
        }
        let (mut rig, all) = Rig::desk();
        rig.desk_mut().pointer = pointer;
        rig.desk_mut()
            .panel_opens("menu", Some(Wish::Exclusive), rect);
        rig.settle();
        assert_eq!(front(&rig), Some("menu"));
        happens(&mut rig, all);
        rig.settle();
        assert_eq!(front(&rig), Some("menu"), "{what}");
        assert_eq!(rig.focused(), Some(all[2]), "{what}");

        rig.desk_mut().panel_closes("menu");
        rig.settle();
        assert_eq!(rig.fake().in_front(), Some(all[2].0.into()), "{what}");
        assert_eq!(rig.focused(), Some(all[2]), "{what}");
    }
}

/// The four that the shell writes: src/windows/panel_window.cpp in the port.
#[test]
fn a_mark_says_what_a_surface_wants_and_since_when() {
    let read = |mark| Panel::marked(7, mark, WHOLE).map(|panel| (panel.wish, panel.number));
    assert_eq!(read(0), None);
    assert_eq!(read(1 | 5 << 2), Some((Wish::Exclusive, 5)));
    assert_eq!(read(2), Some((Wish::OnDemand, 0)));
    assert_eq!(read(3 | 6 << 2), Some((Wish::SteppedDown, 6)));
}

/// With the window that was active closed there is none, and the next chord takes one.
#[test]
fn no_window_is_active_when_the_active_one_closes_under_an_exclusive_surface() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    opens(&mut rig, "menu", Wish::Exclusive);
    rig.desk_mut().quit(three);
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (Some("menu"), None));
    rig.ask(Ask::FocusWindow(one));
    assert_eq!((front(&rig), rig.focused()), (Some("menu"), None));
}

/// The keyboard goes by what lies under the pointer, though that does not move: the surface, the
/// active window, or any other.
#[test]
fn one_that_wants_less_gives_the_keyboard_to_the_active_window_under_the_pointer() {
    let corner = Rect::new(0, 900, 300, 180);
    for (pointer, gets) in [
        ((100, 1000), Some("menu")),
        ((1000, 900), None),
        ((1000, 100), Some("menu")),
    ] {
        let (mut rig, [_, _, three, ..]) = Rig::desk();
        rig.desk_mut().pointer = pointer;
        let wish = Some(Wish::Exclusive);
        rig.desk_mut().panel_opens("menu", wish, corner);
        rig.settle();
        assert_eq!(front(&rig), Some("menu"));
        rig.desk_mut().panel_wants("menu", Some(Wish::OnDemand));
        rig.settle();
        assert_eq!((front(&rig), rig.focused()), (gets, Some(three)));
    }
}

/// The active window has closed under it. The next one is the one under the pointer, or none.
#[test]
fn after_a_surface_only_a_window_under_the_pointer_becomes_the_active_one() {
    for (pointer, gets) in [((100, 500), Some(0)), ((5000, 500), None)] {
        let (mut rig, all) = Rig::desk();
        rig.desk_mut().pointer = pointer;
        opens(&mut rig, "menu", Wish::Exclusive);
        rig.desk_mut().quit(all[2]);
        rig.settle();
        rig.desk_mut().panel_closes("menu");
        rig.settle();
        let gets = gets.map(|at: usize| all[at]);
        assert_eq!(rig.focused(), gets, "{pointer:?}");
        assert_eq!(rig.fake().in_front(), gets.map(|win| win.0.into()));
    }
}

/// When a surface goes, Windows puts whatever window was used last in front, here one of a
/// workspace that is not shown, and that one lies under the pointer then. It covers what lies there
/// in truth, which has the keyboard at once, or what the user asks for right then. An
/// administrator's window gets nothing: Windows takes the keyboard from it for nobody but the user.
#[test]
fn after_a_surface_a_hidden_window_is_not_what_lies_under_the_pointer() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum There {
        Surface,
        LeftAlone,
        OnTop,
        Administrators,
        Floating,
    }
    use There::*;
    for there in [Surface, LeftAlone, OnTop, Administrators, Floating] {
        for chord in [false, true] {
            let (mut rig, [_, two, three, _, five]) = Rig::desk();
            let mut new = app("new");
            new.denied = there == LeftAlone;
            new.seen.on_top = there == OnTop;
            new.seen.elevated = there == Administrators;
            let new = rig.open_app(new);
            if there == Floating {
                rig.ask(Ask::Float {
                    window: new,
                    on: true,
                });
            }
            let mut at = rig.fake().rect(new);
            if there == Surface {
                rig.desk_mut().quit(new);
                at = Rect::new(0, 900, 300, 180);
                let wish = Some(Wish::OnDemand);
                rig.desk_mut().panel_opens("popup", wish, at);
                rig.settle();
            }
            // The last that was used, and then its workspace is put away again.
            rig.ask(Ask::FocusWindow(five));
            rig.ask(Ask::FocusWindow(three));
            rig.desk_mut().pointer = (at.x + 10, at.y + 10);
            opens(&mut rig, "menu", Wish::Exclusive);
            rig.desk_mut().quit(three);
            rig.settle();
            rig.desk_mut().panel_closes("menu");
            rig.desk_mut().activate(five);
            if chord {
                rig.step();
                rig.ask(Ask::FocusWindow(two));
            }
            rig.settle();
            let (popup, active) = match there {
                _ if chord => (None, Some(two)),
                Surface => (Some("popup"), None),
                Administrators => (None, None),
                LeftAlone | OnTop | Floating => (None, Some(new)),
            };
            let what = format!("{there:?}, a chord: {chord}");
            assert_eq!((front(&rig), rig.focused()), (popup, active), "{what}");
        }
    }
}

/// A small one, with the mouse over it and beside it. One pixel is enough for the surface and
/// for the active window. Any other window has to be come onto.
#[test]
fn the_mouse_goes_between_a_surface_on_demand_and_the_windows() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.style(Default::default(), true);
    rig.mouse(1000, 900);
    let corner = Rect::new(0, 900, 300, 180);
    let wish = Some(Wish::OnDemand);
    rig.desk_mut().panel_opens("popup", wish, corner);
    rig.settle();
    let mut point = |x, y| {
        rig.mouse(x, y);
        rig.settle();
        (front(&rig).is_some(), rig.focused())
    };
    assert_eq!(point(1001, 900), (false, Some(three)));
    assert_eq!(point(100, 1000), (true, Some(three)));
    assert_eq!(point(1001, 900), (false, Some(three)));
    assert_eq!(point(100, 1000), (true, Some(three)));
    assert_eq!(point(100, 500), (false, Some(one)));
    assert_eq!(point(100, 1000), (true, Some(one)));
    rig.ask(Ask::FocusWindow(three));
    assert_eq!((front(&rig), rig.focused()), (None, Some(three)));
    rig.mouse(101, 1000);
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (Some("popup"), Some(three)));
}

#[test]
fn a_popup_gets_the_keyboard_back_even_if_the_report_precedes_the_cursor() {
    let mut rig = Rig::new();
    let program = rig.open("program");
    rig.mouse(100, 1000);
    opens(&mut rig, "popup", Wish::OnDemand);
    assert_eq!(front(&rig), Some("popup"));
    rig.desk_mut().activate(program);
    rig.settle();
    assert_eq!(
        rig.fake().foreground(),
        Foreground::Known(Focus::Win(program))
    );
    assert!(rig.fake().has_panel("popup"));

    // Raw input can be the only report, with the cursor still at the old pixel.
    rig.mouse(100, 1000);
    rig.settle();
    assert_eq!(front(&rig), Some("popup"));
}

#[test]
fn a_popup_can_take_the_keyboard_on_hover_even_when_a_window_cannot() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    rig.style(Default::default(), false);
    rig.mouse(1000, 900);
    rig.mouse(100, 500);
    rig.settle();
    assert_eq!(rig.focused(), Some(three));

    let corner = Rect::new(0, 900, 300, 180);
    rig.desk_mut()
        .panel_opens("popup", Some(Wish::OnDemand), corner);
    rig.settle();
    rig.ask(Ask::FocusWindow(three));
    assert_eq!(front(&rig), None);
    rig.mouse(100, 1000);
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (Some("popup"), Some(three)));
}

/// Of two that want it for themselves alone the upper one goes, and the other lies elsewhere.
#[test]
fn the_mouse_gives_the_keyboard_to_an_exclusive_surface_that_does_not_have_it() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    rig.mouse(100, 500);
    rig.style(Default::default(), true);
    let corner = Rect::new(0, 900, 300, 180);
    let wish = Some(Wish::Exclusive);
    rig.desk_mut().panel_opens("menu", wish, corner);
    rig.settle();
    opens(&mut rig, "other", Wish::Exclusive);
    rig.desk_mut().panel_closes("other");
    rig.settle();
    assert_eq!((front(&rig), rig.fake().in_front()), (None, None));
    // Not to a window, be it the active one.
    for (x, y) in [(101, 500), (1000, 900)] {
        rig.mouse(x, y);
        rig.settle();
        assert_eq!((front(&rig), rig.fake().in_front()), (None, None));
    }
    rig.mouse(100, 1000);
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (Some("menu"), Some(three)));
}

/// Hyprland keeps the window of the workspace that was left. With us the active window is one
/// the user sees: see `CHOSEN` beside the sheets.
#[test]
fn beside_a_surface_another_workspace_brings_its_own_window() {
    let (mut rig, [_, _, three, _, five]) = Rig::desk();
    opens(&mut rig, "menu", Wish::Exclusive);
    for (workspace, active) in [("3", Some(five)), ("7", None), ("1", Some(three))] {
        rig.ask(Ask::FocusWorkspace(workspace.into()));
        assert_eq!((front(&rig), rig.focused()), (Some("menu"), active));
    }
    rig.desk_mut().panel_closes("menu");
    rig.settle();
    assert_eq!(rig.fake().in_front(), Some(three.0.into()));
}

/// Omarchy's Alt+Tab moves the focus and raises the window. The popup over it all is under the
/// pointer again then.
#[test]
fn a_surface_on_demand_has_the_keyboard_again_when_a_window_is_raised_beneath_it() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().pointer = (100, 500);
    opens(&mut rig, "popup", Wish::OnDemand);
    rig.ask(Ask::FocusWindow(one));
    assert_eq!((front(&rig), rig.focused()), (None, Some(one)));
    rig.ask(Ask::Raise {
        window: one,
        top: true,
    });
    assert_eq!((front(&rig), rig.focused()), (Some("popup"), Some(one)));
}

/// No line for each, as a program can do that for ever.
#[test]
fn a_program_that_fights_an_exclusive_surface_is_counted() {
    let (mut rig, [one, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    for wish in [Wish::OnDemand, Wish::Exclusive] {
        opens(&mut rig, "menu", wish);
        for _ in 0..3 {
            rig.desk_mut().activate(one);
            rig.settle();
        }
        rig.desk_mut().panel_closes("menu");
        rig.settle();
    }
    let lines = lines.lock().unwrap();
    let back = lines.iter().filter(|(_, _, span)| *span == Span::GivenBack);
    assert_eq!(back.count(), 2);
}

/// A program that comes a third time has it, whoever came in between. Else this would go on for
/// ever.
#[test]
fn a_surface_that_loses_the_keyboard_a_third_time_has_lost_it() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    opens(&mut rig, "menu", Wish::Exclusive);
    for (win, gets) in [
        (one, Some("menu")),
        (two, Some("menu")),
        (one, Some("menu")),
        (one, None),
        // Nothing more is done until it wishes again.
        (two, None),
    ] {
        rig.desk_mut().activate(win);
        rig.settle();
        let active = if gets.is_some() { three } else { win };
        assert_eq!((front(&rig), rig.focused()), (gets, Some(active)));
    }
    rig.desk_mut().panel_wants("menu", Some(Wish::OnDemand));
    rig.desk_mut().panel_wants("menu", Some(Wish::Exclusive));
    rig.settle();
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (Some("menu"), Some(two)));
}

/// Each program that starts at sign-in opens its window, and none of them fights with anybody.
#[test]
fn programs_that_open_a_window_each_leave_a_surface_the_keyboard() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    opens(&mut rig, "menu", Wish::Exclusive);
    for name in ["mail", "chat", "music", "notes", "backup"] {
        rig.desk_mut().open(app(name));
        rig.settle();
        let has = (front(&rig), rig.focused());
        assert_eq!(has, (Some("menu"), Some(three)), "{name}");
    }
    assert_eq!(rig.view().refused, []);
}

/// As that, with a program that brings another window each time.
#[test]
fn a_surface_does_not_fight_with_new_windows_for_ever() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    opens(&mut rig, "menu", Wish::Exclusive);
    let menu = rig.fake().wished("menu").unwrap();
    for gets in [Some("menu"), Some("menu"), None] {
        let win = rig.desk_mut().open(app("box"));
        rig.settle();
        let active = if gets.is_some() { three } else { win };
        assert_eq!((front(&rig), rig.focused()), (gets, Some(active)));
    }
    assert_eq!(rig.view().refused, [menu]);
}

/// Windows may leave nobody in front when a surface goes, and our request may come to nothing.
/// It ends then as any other does, and nobody goes on looking.
#[test]
fn a_request_after_a_surface_ends_though_nobody_is_in_front() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, [one, ..]) = Rig::desk();
        opens(&mut rig, "menu", wish);
        (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
        rig.desk_mut().panel_closes("menu");
        rig.desk_mut().nobody();
        rig.step();
        assert!(rig.noren.core().awaiting().is_some());
        rig.pass(FOCUS_WINDOW);
        rig.goes_quiet();
        assert_eq!(rig.noren.core().awaiting(), None);
        (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (false, false);
        rig.ask(Ask::FocusWindow(one));
        assert_eq!(rig.fake().in_front(), Some(one.0.into()));
    }
}

/// The user opens Start in the moment in which a menu goes. What is in front then is not what the
/// menu has left there.
#[test]
fn start_that_opens_as_a_menu_goes_keeps_the_keyboard() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, [_, _, three, ..]) = Rig::desk();
        opens(&mut rig, "menu", wish);
        rig.forget_calls();
        rig.desk_mut().panel_closes("menu");
        rig.desk_mut().look_away();
        rig.settle();
        assert_eq!(rig.focus_calls(), [], "{wish:?}");
        rig.desk_mut().look_back();
        rig.settle();
        assert_eq!(rig.fake().in_front(), Some(three.0.into()));
    }
}

/// The shell takes the mark off before it hides the window, which is in front for that long.
#[test]
fn a_surface_that_wants_nothing_any_more_has_lost_the_keyboard() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, [_, _, three, ..]) = Rig::desk();
        opens(&mut rig, "menu", wish);
        rig.desk_mut().panel_wants("menu", None);
        rig.settle();
        assert_eq!(rig.fake().in_front(), Some(three.0.into()), "{wish:?}");
    }
}

/// A menu opens over Start, never has the keyboard and closes. No key of ours is for what has
/// gone, as it would be pressed into Start.
#[test]
fn what_was_asked_for_a_surface_goes_with_it_though_start_is_open() {
    let (mut rig, _) = Rig::desk();
    rig.desk_mut().look_away();
    rig.settle();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    let wish = Some(Wish::Exclusive);
    rig.desk_mut().panel_opens("menu", wish, WHOLE);
    rig.step();
    rig.forget_calls();
    rig.desk_mut().panel_closes("menu");
    rig.settle();
    assert_eq!(
        (rig.noren.core().awaiting(), &rig.fake().calls),
        (None, &vec![])
    );
}

/// Start can leave Explorer's desktop in front when it closes, which nobody types into.
#[test]
fn a_surface_has_the_keyboard_back_from_the_desktop() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, _) = Rig::desk();
        opens(&mut rig, "menu", wish);
        rig.desk_mut().look_away();
        rig.settle();
        rig.desk_mut().show_desktop();
        rig.settle();
        assert_eq!(front(&rig), Some("menu"), "{wish:?}");
    }
}

/// A window comes in front before Windows has given the menu the keyboard. The call that was made is
/// worth nothing then, and nobody presses a key against somebody new.
#[test]
fn a_request_is_made_again_when_another_window_comes_between() {
    let (mut rig, [one, ..]) = Rig::desk();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    let wish = Some(Wish::Exclusive);
    rig.desk_mut().panel_opens("menu", wish, WHOLE);
    rig.step();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (false, false);
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!((front(&rig), rig.view().refused), (Some("menu"), vec![]));
}

/// The mouse goes on moving over a menu that has just opened. What is on its way for the menu is
/// not asked for anew each time, or nobody would ever wait long enough to press a key.
#[test]
fn a_moving_mouse_changes_nothing_about_a_request() {
    for says_yes in [true, false] {
        let (mut rig, _) = Rig::desk();
        rig.style(Default::default(), true);
        rig.mouse(100, 500);
        rig.settle();
        // It does nothing, or it refuses until a key is pressed that takes its time.
        let desk = rig.desk_mut();
        (desk.empty_yes, desk.refuses, desk.key_slow) = (says_yes, !says_yes, !says_yes);
        rig.desk_mut()
            .panel_opens("menu", Some(Wish::Exclusive), WHOLE);
        rig.step();
        for n in 1..=5 {
            rig.now += 8;
            rig.mouse(100 + 3 * n, 500);
            rig.step();
        }
        let keys = rig.fake().calls.iter();
        let keys = keys.filter(|call| matches!(call, Call::Insist(_)));
        assert_eq!(keys.count(), 1, "{says_yes}");
        rig.noren.key(rig.now);
        rig.settle();
        assert_eq!(front(&rig), Some("menu"));
    }
}

/// When a surface goes, Windows may put a window of a hidden workspace in front. Whoever asks for
/// something right then says who is in front, and has not looked at the rest.
#[test]
fn nobody_chose_what_is_in_front_when_a_surface_has_gone() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, [_, _, three, _, five]) = Rig::desk();
        opens(&mut rig, "menu", wish);
        rig.desk_mut().panel_closes("menu");
        rig.desk_mut().activate(five);
        assert!(!rig.noren.mind().front(rig.now, &[five.0.into()], |_| true));
        assert_eq!(rig.displayed(A), "1", "{wish:?}");
        rig.settle();
        assert_eq!((rig.displayed(A), rig.focused()), ("1".into(), Some(three)));
    }
    // What is asked for right then has it.
    let (mut rig, [one, _, _, _, five]) = Rig::desk();
    opens(&mut rig, "popup", Wish::OnDemand);
    rig.desk_mut().panel_closes("popup");
    rig.desk_mut().activate(five);
    assert!(!rig.noren.mind().front(rig.now, &[five.0.into()], |_| true));
    rig.ask(Ask::FocusWindow(one));
    assert_eq!((rig.displayed(A), rig.focused()), ("1".into(), Some(one)));
}

/// Windows gives the number of a window that has gone to a new one. What was asked for the first
/// is not for the second, which may want less.
#[test]
fn a_new_surface_with_the_number_of_an_old_one_is_another() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    rig.desk_mut().reuses = true;
    // Our own key for it is on its way, and with that the call is made without another look.
    (rig.desk_mut().refuses, rig.desk_mut().key_slow) = (true, true);
    let wish = Some(Wish::Exclusive);
    rig.desk_mut().panel_opens("menu", wish, WHOLE);
    rig.step();
    rig.desk_mut().panel_closes("menu");
    rig.desk_mut().panel_opens("toast", None, WHOLE);
    rig.desk_mut().panel_wants("toast", Some(Wish::OnDemand));
    rig.noren.key(rig.now);
    assert_eq!(rig.fake().in_front(), Some(three.0.into()));

    // Nor is what Windows has refused the first refused to the second.
    let (mut rig, _) = Rig::desk();
    rig.desk_mut().reuses = true;
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    opens(&mut rig, "menu", Wish::Exclusive);
    rig.pass(FOCUS_WINDOW);
    rig.settle();
    let refused = rig.fake().wished("menu").expect("it is open");
    assert_eq!(rig.view().refused, [refused]);
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (false, false);
    rig.desk_mut().panel_closes("menu");
    opens(&mut rig, "menu", Wish::Exclusive);
    let menu = rig.fake().wished("menu").expect("it is open");
    assert_eq!(menu.handle, refused.handle);
    assert_eq!((front(&rig), rig.view().refused), (Some("menu"), vec![]));
}

/// Else a surface that Windows gives nothing to would keep the keyboard from everybody.
#[test]
fn a_surface_that_windows_refuses_keeps_the_keyboard_from_nobody() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.desk_mut().no_focus = true;
    rig.desk_mut().no_key = true;
    opens(&mut rig, "menu", Wish::Exclusive);
    rig.pass(FOCUS_WINDOW);
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (None, Some(three)));
    rig.desk_mut().no_focus = false;
    rig.ask(Ask::FocusWindow(one));
    assert_eq!((front(&rig), rig.focused()), (None, Some(one)));

    // Its next wish is another matter.
    rig.desk_mut().panel_wants("menu", Some(Wish::OnDemand));
    rig.settle();
    rig.desk_mut().panel_wants("menu", Some(Wish::Exclusive));
    rig.settle();
    assert_eq!((front(&rig), rig.focused()), (Some("menu"), Some(one)));
}

#[test]
fn each_surface_that_windows_refuses_is_remembered() {
    let (mut rig, [one, ..]) = Rig::desk();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    for name in ["menu", "other"] {
        opens(&mut rig, name, Wish::Exclusive);
        rig.pass(FOCUS_WINDOW);
        rig.settle();
    }
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (false, false);
    rig.ask(Ask::FocusWindow(one));
    assert_eq!((front(&rig), rig.focused()), (None, Some(one)));
}

/// It is asked for anew, and not only as long as the last one had left.
#[test]
fn another_wish_of_the_same_surface_has_its_own_time() {
    let (mut rig, _) = Rig::desk();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    let wish = Some(Wish::Exclusive);
    rig.desk_mut().panel_opens("menu", wish, WHOLE);
    rig.step();
    rig.pass(FOCUS_WINDOW - 100);
    rig.desk_mut().panel_wants("menu", Some(Wish::OnDemand));
    rig.desk_mut().panel_wants("menu", wish);
    rig.pass(0);
    rig.pass(100);
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (false, false);
    rig.settle();
    assert_eq!(front(&rig), Some("menu"));
}

/// Windows can put any window in front, one of the shell's as well.
#[test]
fn an_older_surface_takes_the_keyboard_from_no_exclusive_one() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, _) = Rig::desk();
        opens(&mut rig, "older", wish);
        opens(&mut rig, "menu", Wish::Exclusive);
        rig.desk_mut().panel_activates("older");
        rig.settle();
        assert_eq!(front(&rig), Some("menu"), "{wish:?}");
    }
    // corner.txt #89.
    let (mut rig, _) = Rig::desk();
    opens(&mut rig, "older", Wish::Exclusive);
    opens(&mut rig, "menu", Wish::Exclusive);
    for wish in [Wish::OnDemand, Wish::Exclusive] {
        rig.desk_mut().panel_wants("older", Some(wish));
        rig.settle();
        assert_eq!(front(&rig), Some("menu"), "{wish:?}");
    }
}

/// What is typed into one of those can do anything, so only the user puts one in front, or
/// Windows itself.
#[test]
fn no_rule_of_ours_gives_the_keyboard_to_an_administrators_window() {
    let start = || {
        let (mut rig, _) = Rig::desk();
        let mut admin = app("admin");
        admin.seen.elevated = true;
        admin.seen.rect = Rect::new(400, 100, 600, 400);
        let admin = rig.open_app(admin);
        rig.desk_mut().pointer = (500, 200);
        assert_eq!(rig.focused(), Some(admin));
        let wish = Some(Wish::Exclusive);
        rig.desk_mut().panel_opens("menu", wish, CORNER);
        rig.settle();
        rig.forget_calls();
        (rig, admin)
    };
    let (mut rig, admin) = start();
    rig.desk_mut().panel_wants("menu", Some(Wish::OnDemand));
    rig.settle();
    assert_eq!((front(&rig), rig.focus_calls()), (Some("menu"), vec![]));

    let (mut rig, admin_too) = start();
    assert_eq!(admin, admin_too);
    rig.desk_mut().panel_closes("menu");
    rig.desk_mut().nobody();
    rig.goes_quiet();
    assert_eq!(rig.focus_calls(), []);
    rig.desk_mut().activate(admin);
    rig.settle();
    assert_eq!((rig.focused(), rig.focus_calls()), (Some(admin), vec![]));
}

/// After corner.txt #55: a window is the active one, and nobody has the keyboard.
#[test]
fn a_new_window_has_the_keyboard_when_nobody_had_it() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    rig.desk_mut().pointer = (5000, 500);
    opens(&mut rig, "menu", Wish::Exclusive);
    opens(&mut rig, "popup", Wish::OnDemand);
    for name in ["popup", "menu"] {
        rig.desk_mut().panel_closes(name);
        rig.settle();
    }
    assert_eq!((rig.fake().in_front(), rig.focused()), (None, Some(three)));
    let new = rig.open("new");
    assert_eq!(rig.fake().in_front(), Some(new.0.into()));
    assert_eq!(rig.focused(), Some(new));
    assert!(!rig.view().keys_elsewhere);
}

/// A key opens it, and so the user wants it now. Start goes when it is no longer in front.
#[test]
fn a_menu_that_opens_takes_the_keyboard_from_start() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let (mut rig, [.., five]) = Rig::desk();
        rig.desk_mut().look_away();
        rig.settle();
        // Also right after a chord, whose window is still on its way.
        rig.say(Ask::FocusWindow(five)).unwrap();
        opens(&mut rig, "menu", wish);
        assert_eq!((front(&rig), rig.focused()), (Some("menu"), Some(five)));
    }
}

/// Start opens over a menu that has the keyboard, and goes. How long it was there makes no
/// difference: the menu has the keyboard again.
#[test]
fn a_menu_has_the_keyboard_again_however_long_start_was_open() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        for long in [20, 300, FOCUS_WINDOW - 1, FOCUS_WINDOW + 1, 5000] {
            let (mut rig, _) = Rig::desk();
            opens(&mut rig, "menu", wish);
            assert_eq!(front(&rig), Some("menu"));
            rig.desk_mut().look_away();
            rig.step();
            rig.pass(long);
            rig.settle();
            assert_eq!(rig.view().refused, [], "{wish:?}, after {long} ms");
            rig.desk_mut().look_back();
            rig.settle();
            assert_eq!(front(&rig), Some("menu"), "{wish:?}, after {long} ms");
        }
    }
}

/// Something of Windows' own is in front, a notification that has the keyboard, and Windows gives
/// it to nobody else. The shell is told so and closes the menu, which would stay open and hear
/// nothing.
#[test]
fn a_menu_that_never_gets_the_keyboard_is_refused_whoever_is_in_front() {
    let (mut rig, _) = Rig::desk();
    rig.desk_mut().look_away();
    rig.settle();
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    rig.desk_mut()
        .panel_opens("menu", Some(Wish::Exclusive), WHOLE);
    rig.step();
    rig.pass(FOCUS_WINDOW + 100);
    rig.settle();
    assert_eq!(rig.view().refused.len(), 1);
}

/// The menu gets it back from nobody but a window.
#[test]
fn start_over_a_menu_stays_open_when_a_window_opens() {
    let (mut rig, _) = Rig::desk();
    opens(&mut rig, "menu", Wish::Exclusive);
    rig.desk_mut().look_away();
    rig.settle();
    rig.desk_mut().open_behind(app("new"));
    rig.settle();
    assert!(matches!(rig.fake().foreground(), Foreground::Other(_)));
    rig.desk_mut().look_back();
    rig.settle();
    assert_eq!(front(&rig), Some("menu"));
}

/// The window beneath is the active one, and it is the one that has the keyboard afterwards.
#[test]
fn at_our_start_the_window_under_an_open_surface_is_the_active_one() {
    let mut rig = Rig::unstarted();
    let one = rig.desk_mut().open(app("one"));
    rig.desk_mut().pointer = (5000, 500);
    let wish = Some(Wish::Exclusive);
    rig.desk_mut().panel_opens("menu", wish, WHOLE);
    rig.desk_mut().panel_activates("menu");
    rig.load(vec![monitor("1", 0)]);
    assert_eq!((front(&rig), rig.focused()), (Some("menu"), Some(one)));
    rig.desk_mut().panel_closes("menu");
    rig.settle();
    assert_eq!(rig.fake().in_front(), Some(one.0.into()));
}

/// Nobody has said yet who was used last, but the one that was lies over the others.
#[test]
fn at_our_start_the_active_window_under_a_surface_is_the_one_that_lies_on_top() {
    for last in [0, 1, 2] {
        let mut rig = Rig::unstarted();
        let all = ["one", "two", "three"].map(|name| rig.desk_mut().open(app(name)));
        rig.desk_mut().activate(all[last]);
        rig.desk_mut().pointer = (5000, 500);
        let wish = Some(Wish::Exclusive);
        rig.desk_mut().panel_opens("menu", wish, WHOLE);
        rig.desk_mut().panel_activates("menu");
        rig.load(vec![monitor("1", 0)]);
        assert_eq!(rig.focused(), Some(all[last]), "{last}");
        rig.desk_mut().panel_closes("menu");
        rig.settle();
        assert_eq!(rig.fake().in_front(), Some(all[last].0.into()), "{last}");
    }
}

/// What was there before us has what Windows gave it. Only one that wants all of the keyboard
/// gets it now.
#[test]
fn at_our_start_an_exclusive_surface_gets_the_keyboard_and_no_other_does() {
    for (wish, gets) in [(Wish::OnDemand, None), (Wish::Exclusive, Some("menu"))] {
        let mut rig = Rig::unstarted();
        let one = rig.desk_mut().open(app("one"));
        rig.desk_mut().panel_opens("menu", Some(wish), WHOLE);
        rig.load(vec![monitor("1", 0)]);
        assert_eq!((front(&rig), rig.focused()), (gets, Some(one)), "{wish:?}");
    }
}

/// What is typed into an administrator's window can do anything, so it is for the user to give.
#[test]
fn the_mouse_on_an_administrators_window_leaves_the_keyboard_with_the_surface() {
    let mut rig = Rig::new();
    rig.open("one");
    let mut admin = app("admin");
    admin.seen.elevated = true;
    let admin = rig.open_app(admin);
    rig.style(Default::default(), true);
    rig.desk_mut().activate(admin);
    rig.settle();
    assert_eq!(rig.focused(), Some(admin));
    let desk = rig.desk_mut();
    desk.panel_opens("panel", Some(Wish::OnDemand), CORNER);
    desk.pointer = (10, 1000);
    rig.settle();
    let still = |rig: &Rig| {
        assert_eq!(front(rig), Some("panel"));
        assert!(rig.view().keys_elsewhere);
    };
    still(&rig);
    let on = rig.fake().rect(admin);
    let (x, y) = on.center();
    rig.mouse(x, y);
    rig.settle();
    still(&rig);
    // Something comes to the top, and the mouse lies still.
    let one = rig.view().windows[0].win;
    rig.ask(Ask::Raise {
        window: one,
        top: false,
    });
    still(&rig);
}

/// A toast, say, or the bar. Windows passes over a window that waits for its dialog, to whatever
/// is beneath, and never to what lies on it.
#[test]
fn the_mouse_on_a_toast_is_not_on_the_window_beneath_it() {
    let mut rig = Rig::new();
    rig.style(Default::default(), true);
    let one = rig.open("one");
    let two = rig.open("two");
    let mut dialog = app("dialog");
    (dialog.seen.owner, dialog.seen.modal) = (Some(two), true);
    let dialog = rig.open_app(dialog);
    // Its dialog lies elsewhere.
    rig.mouse(5, 1000);
    rig.ask(Ask::FocusWindow(one));
    let on = rig.fake().rect(two);
    let toast = Rect::new(on.x + 800, on.y + 900, 100, 60);
    rig.desk_mut().panel_opens("toast", None, toast);
    rig.settle();
    rig.forget_calls();
    rig.mouse(toast.x + 5, toast.y + 5);
    rig.settle();
    assert_eq!((rig.focus_calls(), rig.focused()), (vec![], Some(one)));
    // Beside the toast the window itself is meant, and it says who has its keyboard.
    rig.mouse(toast.x - 5, toast.y);
    rig.settle();
    assert_eq!(rig.focused(), Some(dialog));
}

/// It stands there and Windows does not let it have the keyboard. So the mouse gives it none.
#[test]
fn the_mouse_gives_the_keyboard_to_no_surface_that_windows_has_refused() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let mut rig = Rig::new();
        rig.style(Default::default(), true);
        let one = rig.open("one");
        let desk = rig.desk_mut();
        (desk.no_focus, desk.no_key) = (true, true);
        desk.pointer = (1000, 300);
        desk.panel_opens("menu", Some(wish), CORNER);
        rig.settle();
        assert_eq!(rig.view().refused.len(), 1);
        rig.forget_calls();
        rig.mouse(100, 1000);
        rig.settle();
        assert_eq!(rig.focus_calls(), []);
        assert_eq!((front(&rig), rig.focused()), (None, Some(one)));
        assert!(!rig.view().keys_elsewhere, "{wish:?}");
    }
}

/// A program's window has taken the keyboard from the menu for the third time. The user then
/// clicks the menu, that is still open, and it is a menu like any other again.
#[test]
fn a_menu_that_was_given_up_and_is_clicked_has_the_keyboard_for_itself_again() {
    let mut rig = Rig::new();
    let [one, two] = ["one", "two"].map(|name| rig.open(name));
    opens(&mut rig, "menu", Wish::Exclusive);
    for _ in 0..3 {
        rig.desk_mut().activate(one);
        rig.settle();
    }
    assert_eq!((front(&rig), rig.view().refused.len()), (None, 1));
    let said: Vec<String> = rig
        .noren
        .mind()
        .wrong()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(said, ["what=given-up by=one times=3"]);
    rig.desk_mut().panel_activates("menu");
    rig.settle();
    let menu = rig.fake().wished("menu").unwrap().handle;
    let typing = rig.noren.mind().board().read();
    assert_eq!((typing.window, typing.alone), (menu, true));
    assert_eq!(rig.view().refused, []);
    rig.ask(Ask::FocusWindow(two));
    assert_eq!(front(&rig), Some("menu"));
}

/// Windows has refused it, and then puts it in front by itself as another window closes. A window
/// that opens takes nothing from it.
#[test]
fn a_surface_that_was_refused_and_has_the_keyboard_after_all_is_not_refused_any_more() {
    for wish in [Wish::Exclusive, Wish::OnDemand] {
        let mut rig = Rig::new();
        rig.open("one");
        let desk = rig.desk_mut();
        (desk.no_focus, desk.no_key) = (true, true);
        desk.panel_opens("menu", Some(wish), WHOLE);
        rig.settle();
        assert_eq!((front(&rig), rig.view().refused.len()), (None, 1));
        let desk = rig.desk_mut();
        (desk.no_focus, desk.no_key) = (false, false);
        desk.panel_activates("menu");
        rig.settle();
        assert_eq!(rig.view().refused, []);
        rig.open("new");
        assert_eq!(front(&rig), Some("menu"), "{wish:?}");
    }
}

/// A program in the tray has a hidden window in front before its menu opens, and leaves it there
/// when the menu closes (port-tray). Start is in front before it can be seen, and can be left there
/// too. A window that has not been seen may be one that is about to be, and nothing is asked.
#[test]
fn what_was_seen_in_front_and_is_not_any_more_keeps_the_keyboard_from_nobody() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    opens(&mut rig, "menu", Wish::Exclusive);
    let menu = Focus::Panel(rig.fake().wished("menu").unwrap());
    rig.forget_calls();
    // Not even the third time, as nobody has taken it from the menu.
    for _ in 0..4 {
        rig.desk_mut().look_away();
        for sees in [false, true] {
            rig.desk_mut().is_in_sight(sees);
            rig.settle();
            assert_eq!(rig.focus_calls(), []);
        }
        rig.desk_mut().is_in_sight(false);
        rig.settle();
        assert_eq!(rig.focus_calls(), [menu]);
        assert_eq!(front(&rig), Some("menu"));
        rig.forget_calls();
    }

    // Windows says no, and the shell is told.
    rig.desk_mut().look_away();
    rig.settle();
    let desk = rig.desk_mut();
    (desk.no_focus, desk.no_key) = (true, true);
    desk.is_in_sight(false);
    rig.goes_quiet();
    assert_eq!(rig.view().refused.len(), 1);
    let desk = rig.desk_mut();
    (desk.no_focus, desk.no_key) = (false, false);
    desk.panel_closes("menu");
    rig.desk_mut().activate(one);
    rig.settle();

    // Without a surface Windows sees to it, and may be about to give it to what was picked there.
    rig.forget_calls();
    rig.desk_mut().look_away();
    rig.settle();
    rig.desk_mut().is_in_sight(false);
    rig.settle();
    assert_eq!(rig.focus_calls(), []);
}
