//! Monitors arrive as whole settled sets.

use crate::profile::{listen, odd};
use crate::rig::{A, B, Rig, monitor};
use noren_core::{Ask, Focus, Foreground, MonitorId, Rect, WindowState};

#[test]
fn a_lost_monitors_workspaces_wait_on_another_and_go_back() {
    let (mut rig, [one, _, _, four, _]) = Rig::desk();
    rig.ask(Ask::FocusMonitor(B));
    rig.ask(Ask::Float {
        window: four,
        on: true,
    });
    rig.ask(Ask::MoveTo {
        window: four,
        x: 3000,
        y: 400,
    });
    let place = rig.rect(four);

    rig.start(vec![monitor("1", 0)]);
    assert_eq!(rig.workspace_of(four), "2");
    assert_eq!(rig.displayed(A), "2", "the active window is to be seen");
    assert_eq!(rig.focused(), Some(four));
    assert!(Rect::new(0, 0, 1920, 1080).contains(rig.rect(four).x, rig.rect(four).y));
    assert_eq!(rig.view().focused_monitor, Some(A));

    // Windows gives it another name when it returns. It is still the same one.
    let mut back = monitor("2", 1920);
    back.device = r"\\.\DISPLAY17".into();
    rig.start(vec![monitor("1", 0), back]);
    assert_eq!(rig.displayed(B), "2");
    assert_eq!(rig.rect(four), place);
    assert_eq!(rig.displayed(A), "1");
    assert!(rig.fake().on_screen(one) && rig.fake().on_screen(four));
}

/// Windows gives a monitor another name each time. Ours are made once for each and wait hidden, so a
/// switch that is used all day must not make it a new one every time.
#[test]
fn a_monitor_that_goes_and_comes_back_all_day_needs_nothing_new_of_ours() {
    let (mut rig, _) = Rig::desk();
    let monitors = |rig: &Rig| -> Vec<MonitorId> {
        let view = rig.view();
        view.monitors.iter().map(|m| m.id).collect()
    };
    let first = (monitors(&rig), rig.fake().surfaces_there());
    for time in 1..=3 {
        rig.start(vec![monitor("1", 0)]);
        let mut back = monitor("2", 1920);
        back.device = format!("the name of time {time}");
        rig.start(vec![monitor("1", 0), back]);
        let now = (monitors(&rig), rig.fake().surfaces_there());
        assert_eq!(now, first, "time {time}");
    }
}

#[test]
fn a_floating_window_goes_home_to_its_own_place_from_wherever_it_has_been() {
    let mut all = [monitor("1", 0), monitor("2", 1920), monitor("3", 3840)];
    // So small that the window cannot have the same place there.
    all[0].rect = Rect::new(0, 0, 1280, 720);
    all[0].work = Rect::new(0, 40, 1280, 680);
    let without_bar = |at: usize| {
        let mut bare = all[at].clone();
        bare.work = bare.rect;
        bare
    };
    let [one, two, three] = all.clone();
    let mut rig = Rig::on(all.to_vec());
    rig.ask(Ask::FocusMonitor(B));
    let window = rig.open("clock");
    rig.ask(Ask::Float { window, on: true });
    let (x, y) = (2900, 400);
    rig.ask(Ask::MoveTo { window, x, y });
    let place = rig.rect(window);

    // Its monitor goes, and then the one it was taken to.
    rig.start(vec![one.clone(), three.clone()]);
    rig.start(vec![three.clone()]);
    assert_ne!(rig.rect(window), place);
    rig.start(all.to_vec());
    assert_eq!(rig.rect(window), place);

    // Monitors are back before their bars are, which take 40 pixels at the top.
    rig.start(vec![three]);
    rig.start((0..3).map(without_bar).collect());
    assert_eq!(rig.rect(window), place);
    rig.start(vec![one, two, all[2].clone()]);
    assert_eq!(rig.rect(window), place);
}

/// The shell's bar comes seconds after us and goes just before we do. What it pushed at every
/// start would never come back. Only one that would lie under it goes out from there, once, and
/// Windows has done that already.
#[test]
fn a_bar_moves_tiles_and_a_floating_window_only_out_from_under_it() {
    let bar = |takes: i32| {
        let mut one = monitor("1", 0);
        one.work = Rect::new(0, takes, 1920, 1080 - takes);
        vec![one, monitor("2", 1920)]
    };
    let mut rig = Rig::on(bar(0));
    // One in sight, one that is not, and one where the bar will be.
    let hidden = rig.open("hidden");
    rig.ask(Ask::FocusWorkspace("3".into()));
    let [shown, high, tile] = ["shown", "high", "tile"].map(|name| rig.open(name));
    let places = [(hidden, 300, 66), (shown, 700, 66), (high, 100, 5)];
    for (window, x, y) in places {
        rig.ask(Ask::Float { window, on: true });
        rig.ask(Ask::MoveTo { window, x, y });
    }
    rig.ask(Ask::FocusWorkspace("3".into()));
    let floating = places.map(|(window, ..)| window);
    let mut at = floating.map(|win| rig.rect(win));
    assert_eq!(at.map(|rect| rect.y), [66, 66, 5]);
    rig.desk_mut().app(high).seen.rect.y = 26;
    at[2].y = 26;
    for _ in 0..10 {
        for takes in [26, 0] {
            rig.forget_calls();
            rig.start(bar(takes));
            assert_eq!(rig.rect(tile), Rect::new(0, takes, 1920, 1080 - takes));
            assert_eq!(floating.map(|win| rig.rect(win)), at);
            assert_eq!(floating.map(|win| rig.position_calls_for(win)), [0; 3]);
        }
    }
}

/// It is no floating window in sight when the bar comes, and is one again later.
#[test]
fn a_window_that_floats_again_later_does_not_come_back_under_a_bar() {
    let bar = |takes: i32| {
        let mut one = monitor("1", 0);
        one.work = Rect::new(0, takes, 1920, 1080 - takes);
        vec![one]
    };
    let whole = Rect::new(0, 0, 1920, 1080);
    for now in [
        "asked to be full",
        "full by itself",
        "a tile",
        "out of sight",
    ] {
        let mut rig = Rig::on(bar(0));
        let lines = listen(&mut rig);
        let window = rig.open("one");
        let full = Ask::Fullscreen {
            window,
            maximized: false,
        };
        rig.ask(Ask::Float { window, on: true });
        rig.ask(Ask::MoveTo {
            window,
            x: 100,
            y: 5,
        });
        let place = rig.rect(window);
        assert_eq!(place.y, 5);
        match now {
            "asked to be full" => rig.ask(full),
            "full by itself" => {
                rig.desk_mut().app(window).seen.framed = false;
                rig.desk_mut().moves(window, whole);
                rig.settle();
            }
            "a tile" => rig.ask(Ask::Float { window, on: false }),
            _ => rig.ask(Ask::FocusWorkspace("2".into())),
        }
        let film = rig.state_of(window) == WindowState::Fullscreen;
        assert_eq!(film, now.contains("full"), "{now}");
        rig.forget_calls();
        rig.start(bar(26));
        if film {
            assert_eq!(rig.rect(window), whole, "{now}");
            assert_eq!(rig.position_calls_for(window), 0, "{now}");
        }
        match now {
            "asked to be full" => rig.ask(Ask::LeaveFullscreen(window)),
            "full by itself" => {
                rig.desk_mut().moves(window, place);
                rig.settle();
            }
            "a tile" => rig.ask(Ask::Float { window, on: true }),
            _ => rig.ask(Ask::FocusWorkspace("1".into())),
        }
        assert_eq!(rig.state_of(window), WindowState::Floating, "{now}");
        assert_eq!(rig.rect(window), Rect { y: 26, ..place }, "{now}");
        assert!(odd(&lines).is_empty(), "{now}: {:?}", odd(&lines));
    }
}

#[test]
fn a_floating_window_goes_with_its_monitor() {
    let mut rig = Rig::on(vec![monitor("1", 0), monitor("2", 1920)]);
    rig.ask(Ask::FocusMonitor(B));
    let [window, over] = ["clock", "over the edge"].map(|name| rig.open(name));
    for (window, x) in [(window, 2900), (over, 3500)] {
        rig.ask(Ask::Float { window, on: true });
        rig.ask(Ask::MoveTo { window, x, y: 400 });
    }
    let places = [window, over].map(|win| rig.rect(win));
    assert!(places[1].right() > 3840);
    // It is elsewhere on the desk now, and has a bar.
    let mut there = monitor("2", 3120);
    there.work = Rect::new(3120, 100, 1920, 980);
    rig.start(vec![monitor("1", 0), there.clone()]);
    let moved = places.map(|rect| Rect {
        x: rect.x + 1200,
        ..rect
    });
    assert_eq!([window, over].map(|win| rig.rect(win)), moved);
    // It is smaller, and nothing is lost over its edge.
    (there.rect, there.work) = (
        Rect::new(3120, 0, 1280, 720),
        Rect::new(3120, 40, 1280, 680),
    );
    rig.start(vec![monitor("1", 0), there.clone()]);
    for win in [window, over] {
        assert_eq!(rig.rect(win).within(&there.rect), rig.rect(win));
    }
}

/// step4-screen: a program changed the size twice, and the window was 600 pixels from its place.
#[test]
fn a_floating_window_is_where_it_was_put_when_its_monitor_has_its_size_again() {
    let of = |w: i32, h: i32| {
        let mut one = monitor("1", 0);
        (one.rect, one.work) = (Rect::new(0, 0, w, h), Rect::new(0, 40, w, h - 40));
        vec![one, monitor("2", 1920)]
    };
    let mut rig = Rig::on(of(1920, 1080));
    let window = rig.open("clock");
    rig.ask(Ask::Float { window, on: true });
    let (x, y) = (1000, 440);
    rig.ask(Ask::MoveTo { window, x, y });
    let place = rig.rect(window);
    for sizes in [&[(1280, 720)][..], &[(1280, 720), (1024, 768)]] {
        for (w, h) in sizes {
            rig.start(of(*w, *h));
            assert_ne!(rig.rect(window), place);
        }
        rig.start(of(1920, 1080));
        assert_eq!(rig.rect(window), place);
    }
    // The monitor goes while it is small.
    rig.start(of(1280, 720));
    rig.start(vec![monitor("2", 1920)]);
    rig.start(of(1280, 720));
    rig.start(of(1920, 1080));
    assert_eq!(rig.rect(window), place);
    // Moved meanwhile, it belongs where that was.
    rig.start(of(1280, 720));
    rig.ask(Ask::MoveTo {
        window,
        x: 0,
        y: 40,
    });
    rig.start(of(1920, 1080));
    assert_eq!((rig.rect(window).x, rig.rect(window).y < 100), (0, true));
}

#[test]
fn a_floating_window_that_is_taken_to_another_monitor_is_under_no_bar_there() {
    let mut other = monitor("2", 1920);
    (other.rect, other.work) = (
        Rect::new(1920, 0, 1920, 1080),
        Rect::new(1920, 100, 1920, 980),
    );
    let mut rig = Rig::on(vec![monitor("1", 0), other]);
    let window = rig.open("clock");
    rig.ask(Ask::Float { window, on: true });
    for (y, there) in [(45, 100), (400, 400)] {
        rig.ask(Ask::MoveTo { window, x: 500, y });
        let to = |workspace: &str| Ask::MoveToWorkspace {
            window,
            workspace: workspace.into(),
        };
        rig.ask(to("2"));
        let rect = rig.rect(window);
        assert_eq!((rect.x, rect.y), (2420, there));
        rig.ask(to("1"));
    }
}

#[test]
fn the_keyboard_does_not_go_with_an_empty_monitor() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    rig.ask(Ask::FocusMonitor(B));
    assert_eq!(rig.focused(), None);
    rig.start(vec![monitor("1", 0)]);
    assert_eq!(rig.focused(), Some(one));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
}

#[test]
fn a_renamed_workspace_goes_home_and_has_its_own_number_there() {
    let (mut rig, [.., four, _]) = Rig::desk();
    rig.start(vec![monitor("1", 0)]);
    // What Omarchy's monitor-workspaces.lua does with a guest.
    rig.ask(Ask::RenameWorkspace {
        from: "2".into(),
        to: "4".into(),
    });
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(rig.displayed(B), "2");
    assert_eq!(rig.workspace_of(four), "2");
}

#[test]
fn one_moved_by_hand_stays_where_it_was_put() {
    let mut three = Rig::on(vec![
        monitor("1", 0),
        monitor("2", 1920),
        monitor("3", 3840),
    ]);
    three.ask(Ask::FocusMonitor(B));
    let win = three.open("one");
    three.start(vec![monitor("1", 0), monitor("3", 3840)]);
    three.ask(Ask::MoveWorkspaceToMonitor {
        workspace: "2".into(),
        monitor: MonitorId(3),
    });
    three.start(vec![
        monitor("1", 0),
        monitor("2", 1920),
        monitor("3", 3840),
    ]);
    assert_eq!(three.displayed(MonitorId(3)), "2");
    assert_eq!(three.workspace_of(win), "2");
    assert_ne!(three.displayed(B), "2");
}

#[test]
fn a_moment_with_no_monitors_forgets_nothing() {
    let (mut rig, windows) = Rig::desk();
    let before = rig.view();
    rig.start(Vec::new());
    let view = rig.view();
    assert_eq!(view.monitors, []);
    assert_eq!(view.workspaces, before.workspaces);
    let listed: Vec<_> = view.windows.iter().map(|w| (w.win, &w.workspace)).collect();
    let was: Vec<_> = before
        .windows
        .iter()
        .map(|w| (w.win, &w.workspace))
        .collect();
    assert_eq!(listed, was);
    assert_eq!(rig.position_calls(), 0);

    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(rig.view(), before);
    for win in windows {
        assert!(rig.position_calls_for(win) <= 1);
    }
}

#[test]
fn two_monitors_that_look_alike_do_not_trade_places() {
    let twin = |port: &str, x| {
        let mut twin = monitor("1", x);
        twin.serial = String::new();
        twin.path = port.into();
        twin
    };
    let mut rig = Rig::on(vec![twin("left", 0), twin("right", 1920)]);
    rig.ask(Ask::FocusMonitor(B));
    let win = rig.open("one");
    // They come back in the other order, and then through other ports as well. What is
    // left of one of them is where it stands.
    for [left, right] in [["left", "right"], ["fifth", "sixth"], ["seventh", "fifth"]] {
        rig.start(Vec::new());
        rig.start(vec![twin(right, 1920), twin(left, 0)]);
        if left != "seventh" {
            assert_eq!(rig.view().focused_monitor, Some(B), "{left} {right}");
            assert_eq!(rig.rect(win), Rect::new(1920, 40, 1920, 1040));
        }
    }
    // The one that was on the left is on the right now. Its port says so.
    assert_eq!(rig.view().focused_monitor, Some(B));
    assert_eq!(rig.rect(win), Rect::new(0, 40, 1920, 1040));
}

#[test]
fn the_keyboard_goes_where_the_user_put_it_and_not_where_windows_did() {
    let (mut rig, [_, _, three, four, five]) = Rig::desk();
    let both = vec![monitor("1", 0), monitor("2", 1920)];
    // A window that is hidden, and then one that can be seen and may have been clicked.
    for (front, focused) in [(five, three), (four, four)] {
        rig.noren.changing(rig.now);
        rig.desk_mut().activate(front);
        rig.pass(100);
        rig.start(both.clone());
        assert_eq!(rig.displayed(A), "1");
        assert_eq!(rig.focused(), Some(focused));
        assert_eq!(
            rig.fake().foreground(),
            Foreground::Known(Focus::Win(focused))
        );
    }
}

#[test]
fn what_windows_minimised_comes_back() {
    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    rig.ask(Ask::FocusWindow(four));
    let before = rig.view();
    rig.noren.changing(rig.now);
    rig.desk_mut().screens(&[Rect::new(0, 0, 1920, 1080)], true);
    rig.pass(100);
    // Its monitor is gone for a second, and the one of the others stays.
    assert_eq!(
        rig.fake().foreground(),
        Foreground::Known(Focus::Win(three))
    );
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(rig.view(), before);
    assert!(
        [one, two, three, four]
            .iter()
            .all(|win| rig.fake().on_screen(*win))
    );
}

/// Seen in the Sandbox, in `display.rec` of noren-monitors-1223-204950: at 477801 a window
/// that had been minimised was placed without being activated, and at 477816 it was in front,
/// in the very look that first had it up.
#[test]
fn a_window_we_bring_up_is_not_taken_as_chosen_and_the_next_one_is() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.noren.changing(rig.now);
    rig.desk_mut().minimize(one);
    rig.pass(100);
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert!(rig.fake().on_screen(one));
    assert_eq!(rig.focused(), Some(three));
    // That is over with the change after it, and no clock says so.
    for win in [two, one] {
        rig.desk_mut().activate(win);
        rig.settle();
        assert_eq!(rig.focused(), Some(win));
    }
    assert!(odd(&lines).is_empty(), "nothing odd about it");
}

/// It came up behind the others, and somebody picks it later. That is a choice like any.
#[test]
fn what_came_up_and_was_not_in_front_is_nothing_special_after_the_next_change() {
    let (mut rig, [_, two, .., five]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.noren.changing(rig.now);
    rig.desk_mut().minimize(five);
    rig.pass(100);
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    rig.desk_mut().app(five).seen.minimized = false;
    rig.settle();
    for win in [two, five] {
        rig.desk_mut().activate(win);
        rig.settle();
        assert_eq!(rig.focused(), Some(win));
    }
    assert!(odd(&lines).is_empty(), "{:?}", odd(&lines));
}

/// Nobody knows how often that is, and whether it is the user or Windows.
#[test]
fn one_that_comes_up_in_front_without_us_is_shown_and_that_is_said() {
    let (mut rig, [.., five]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.noren.changing(rig.now);
    rig.desk_mut().minimize(five);
    rig.pass(100);
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(rig.displayed(A), "1");
    let settled = rig.now;
    rig.pass(700);
    rig.desk_mut().activate(five);
    let settled_ms = rig.now - settled;
    rig.settle();
    assert_eq!((rig.focused(), rig.displayed(A)), (Some(five), "3".into()));
    let said = odd(&lines);
    let line = format!("what=came-up-in-front win={} class=five", five.0);
    assert!(said.len() == 1 && said[0].starts_with(&line), "{said:?}");
    let ms: u64 = said[0].rsplit('=').next().unwrap().parse().unwrap();
    assert!(ms >= settled_ms, "{said:?}");
    assert!(said[0].contains(r#"on="Acme 1 at 0,0""#), "{said:?}");
}

#[test]
fn a_floating_window_that_changes_monitor_by_itself_stays_and_that_is_said() {
    let (mut rig, [one, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    let window = one;
    rig.ask(Ask::Float { window, on: true });
    let there = Rect::new(2500, 300, 800, 600);
    let back = Rect::new(300, 300, 800, 600);
    // By a request, by hand and back, and at last by itself.
    let (x, y) = (there.x, there.y);
    rig.ask(Ask::MoveTo { window, x, y });
    rig.desk_mut().grab(one, true);
    rig.settle();
    rig.desk_mut().moves(one, Rect::new(1700, 300, 800, 600));
    rig.pass(5);
    // The last of it is seen when the button is up already.
    rig.desk_mut().moves(one, back);
    rig.desk_mut().grab(one, false);
    rig.settle();
    assert_eq!((rig.rect(one), rig.workspace_of(one)), (back, "1".into()));
    assert!(odd(&lines).is_empty());

    rig.desk_mut().moves(one, there);
    rig.settle();
    assert_eq!((rig.rect(one), rig.workspace_of(one)), (there, "2".into()));
    let said = odd(&lines);
    assert_eq!(said.len(), 1, "{said:?}");
    let id = one.0;
    let line = format!(
        r#"what=moved-by-itself win={id} class=one from="Acme 1 at 0,0" to="Acme 2 at 1920,0""#
    );
    assert!(said[0].starts_with(&line), "{said:?}");
}

/// Windows pushes in what sticks out of the room a bar leaves, and says nothing before.
#[test]
fn a_bar_that_comes_leaves_a_window_over_the_edge_where_the_user_put_it() {
    let mut rig = Rig::new();
    let window = rig.open("one");
    rig.ask(Ask::Float { window, on: true });
    let (x, y) = (300, 700);
    rig.ask(Ask::MoveTo { window, x, y });
    for top in [70, 40] {
        rig.desk_mut().app(window).seen.rect.y = 480;
        let mut all = vec![monitor("1", 0), monitor("2", 1920)];
        all[0].work = Rect::new(0, top, 1920, 1080 - top);
        rig.start(all);
    }
    assert_eq!(
        (rig.fake().rect(window).x, rig.fake().rect(window).y),
        (x, y)
    );
}

#[test]
fn nobody_chose_what_comes_to_the_front_once_the_monitors_have_settled() {
    for moment in [false, true] {
        let (mut rig, [_, _, three, _, five]) = Rig::desk();
        let set = vec![monitor("1", 0), monitor("2", 1920)];
        rig.noren.changing(rig.now);
        rig.pass(10);
        rig.noren.monitors(rig.now, rig.now, set);
        if moment {
            rig.desk_mut().nobody();
            rig.pass(1);
        }
        rig.desk_mut().activate(five);
        rig.pass(1);
        assert_eq!(rig.displayed(A), "1");
        rig.settle();
        assert_eq!(rig.focused(), Some(three));
        assert!(!rig.fake().on_screen(five));
    }
}

#[test]
fn a_window_minimised_before_its_monitor_went_comes_up_on_another() {
    let (mut rig, [.., four, _]) = Rig::desk();
    let (x, y) = (3000, 400);
    rig.ask(Ask::Float {
        window: four,
        on: true,
    });
    rig.ask(Ask::MoveTo { window: four, x, y });
    rig.desk_mut().minimize(four);
    rig.settle();
    rig.start(vec![monitor("1", 0)]);
    rig.desk_mut().activate(four);
    rig.settle();
    assert_eq!(rig.displayed(A), "2");
    let work = Rect::new(0, 40, 1920, 1040);
    assert_eq!(rig.rect(four).within(&work), rig.rect(four));
}
