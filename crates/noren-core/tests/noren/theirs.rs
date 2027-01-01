//! A program that has filled its monitor before it had a place of ours: a game, most of the time. It
//! is its program's for good. While it covers its monitor nothing of ours is touched there, as a game
//! that has the room change under it makes itself small and has lost the keyboard then.

use crate::edges::{ACTIVE, INACTIVE, look};
use crate::profile::{listen, odd};
use crate::rig::{A, B, Rig, app, monitor};
use noren_core::fake::App;
use noren_core::{
    Ask, Call, Focus, Foreground, Reason, Rect, Style, Surface, WinId, WindowState, Wish,
};

const FULL: Rect = Rect::new(0, 0, 1920, 1080);
const DOT: Rect = Rect::new(0, 0, 1, 1);
const SMALL: Rect = Rect::new(560, 240, 800, 600);

fn game(always_on_top: bool) -> App {
    let mut game = app("game");
    (game.seen.rect, game.seen.framed) = (FULL, false);
    (game.seen.on_top, game.seen.process) = (always_on_top, 7);
    game
}

/// Every call that has to do with the first monitor or with a window that lies there.
fn touches(rig: &Rig) -> Vec<Call> {
    let there = |win: WinId| rig.rect(win).center().0 < 1920;
    let calls = rig.fake().calls.iter().filter(|call| match call {
        Call::Place { moves, .. } => moves.iter().any(|m| there(m.win)),
        Call::Surfaces(stages) => stages.iter().any(|on| on.monitor == A && !on.let_out),
        _ => false,
    });
    calls.cloned().collect()
}

/// League comes as a small window and has a place of ours. Then it fills its monitor, and after that
/// it makes itself always on top.
fn grown(rig: &mut Rig) -> WinId {
    let mut small = game(false);
    (small.seen.rect, small.seen.fixed) = (SMALL, true);
    let game = rig.open_app(small);
    assert_eq!(rig.state_of(game), WindowState::Floating);
    rig.desk_mut().moves(game, FULL);
    rig.settle();
    let told = rig.window(game);
    assert_eq!(
        (told.state, told.unmanaged),
        (WindowState::Fullscreen, None)
    );
    rig.forget_calls();
    lies_over_all(rig, game, true);
    game
}

fn lies_over_all(rig: &mut Rig, win: WinId, on: bool) {
    rig.desk_mut().app(win).seen.on_top = on;
    rig.settle();
}

fn is_playing(rig: &Rig) -> bool {
    rig.noren.mind().board().is_playing()
}

/// The bar comes when the game is there. It has no place of ours that a bar could be in the way of,
/// also when it makes itself a window under the bar later, and nothing in the log is about it.
#[test]
fn a_bar_that_comes_is_nothing_to_a_game() {
    let bar = |takes: i32| {
        let mut one = monitor("1", 0);
        one.work = Rect::new(0, takes, 1920, 1080 - takes);
        vec![one]
    };
    let mut rig = Rig::on(bar(0));
    let lines = listen(&mut rig);
    let game = rig.open_app(game(false));
    let its_coming = odd(&lines);
    rig.start(bar(26));
    assert_eq!(rig.rect(game), FULL);
    let small = Rect::new(100, 5, 800, 600);
    rig.desk_mut().moves(game, small);
    rig.settle();
    rig.start(bar(0));
    rig.start(bar(26));
    assert_eq!(rig.rect(game), small);
    assert_eq!(rig.position_calls_for(game), 0);
    assert_eq!(odd(&lines), its_coming);
}

#[test]
fn nothing_is_touched_on_a_monitor_that_a_game_covers() {
    for always_on_top in [false, true] {
        let (mut rig, [one, two, three, four, _]) = Rig::desk();
        let tiles = [one, two, three].map(|win| rig.rect(win));
        let game = rig.open_app(game(always_on_top));
        assert_eq!(touches(&rig), [], "it came");
        let told = rig.window(game);
        assert_eq!(told.unmanaged, Some(Reason::Theirs));
        assert_eq!(
            (told.state, &*told.workspace),
            (WindowState::Fullscreen, "1")
        );
        assert_eq!(told.rect, FULL);
        assert_eq!(rig.focused(), Some(game));

        // Another window comes over it, and what Windows gave it, it has.
        let place = Rect::new(300, 300, 640, 480);
        let mut new = app("new");
        new.seen.rect = place;
        let new = rig.open_app(new);
        assert_eq!((rig.rect(new), rig.focused()), (place, Some(new)));
        rig.desk_mut().quit(new);
        rig.settle();
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(game)));
        assert_eq!(touches(&rig), [], "a window came and went");

        // Another workspace there, and the other monitor goes on as ever.
        rig.ask(Ask::FocusWorkspace("3".into()));
        rig.ask(Ask::FocusWorkspace("1".into()));
        assert_eq!(touches(&rig), [], "another workspace and back");
        assert_eq!(rig.focused(), Some(game));
        rig.ask(Ask::FocusMonitor(B));
        let beside = rig.open("beside");
        assert_eq!(rig.rect(beside), Rect::new(2880, 40, 960, 1040));
        assert_eq!(rig.rect(four), Rect::new(1920, 40, 960, 1040));
        assert_eq!(touches(&rig), [], "the other monitor");

        // As a dot, like League behind another window, it leaves the monitor to us.
        rig.desk_mut().moves(game, DOT);
        rig.settle();
        assert_eq!(rig.window(game).state, WindowState::Floating);
        assert_eq!([one, two, three].map(|win| rig.rect(win)), tiles);
        rig.ask(Ask::FocusMonitor(A));
        let late = rig.open("late");
        assert_eq!(rig.state_of(late), WindowState::Tiled);
        assert_ne!(rig.rect(late), app("late").seen.rect);
        rig.forget_calls();
        rig.desk_mut().moves(game, FULL);
        rig.desk_mut().activate(game);
        rig.settle();
        assert_eq!(touches(&rig), [], "it is back");
        assert_eq!(rig.window(game).state, WindowState::Fullscreen);

        // And when it has ended, all that is there has its place.
        rig.desk_mut().quit(game);
        rig.settle();
        assert!(rig.position_calls() == 0 || rig.fake().on_screen(late));
        assert_eq!(rig.focused(), Some(late));
    }
}

/// In both matches of 31 December it was a floating window for Omarchy from the moment it was on top,
/// which showed its notices over it.
#[test]
fn a_game_that_grows_and_then_lies_over_all_has_its_monitor() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    let game = grown(&mut rig);
    let is_game = |rig: &Rig, when: &str| {
        let told = rig.window(game);
        let is = (told.state, told.unmanaged, told.rect);
        let full = (WindowState::Fullscreen, Some(Reason::Theirs), FULL);
        assert_eq!(is, full, "{when}");
        assert!(is_playing(rig), "{when}");
        assert_eq!(touches(rig), [], "{when}");
    };
    is_game(&rig, "it is on top");
    let mut new = app("new");
    new.seen.rect = SMALL;
    let new = rig.desk_mut().open_behind(new);
    rig.settle();
    assert_eq!(rig.rect(new), SMALL);
    is_game(&rig, "a window came");

    // The monitor is ours as soon as it is small, and as long as it is minimised.
    rig.desk_mut().moves(game, SMALL);
    rig.settle();
    let told = rig.window(game);
    let floats = (WindowState::Floating, Some(Reason::AlwaysOnTop));
    assert_eq!((told.state, told.unmanaged), floats);
    assert!(!is_playing(&rig));
    assert_eq!(rig.state_of(new), WindowState::Tiled);
    assert_ne!(rig.rect(new), SMALL);
    let tiles = [one, two, three, new].map(|win| rig.rect(win));
    rig.forget_calls();
    rig.desk_mut().moves(game, FULL);
    rig.settle();
    is_game(&rig, "it is large again");
    rig.desk_mut().minimize(game);
    rig.settle();
    assert_eq!(rig.state_of(game), WindowState::Minimized);
    assert!(!is_playing(&rig));
    rig.forget_calls();
    rig.desk_mut().activate(game);
    rig.settle();
    is_game(&rig, "it is up again");

    // The next of us finds it as it is.
    let mut rig = rig.again(vec![monitor("1", 0), monitor("2", 1920)], Style::default());
    is_game(&rig, "Winmakase has started again");
    rig.desk_mut().quit(game);
    rig.settle();
    assert_eq!([one, two, three, new].map(|win| rig.rect(win)), tiles);
}

/// Ours is a word in our book. That it lies over all others is its program's doing.
#[test]
fn a_pin_of_the_users_is_there_when_the_game_is_small_again() {
    let (mut rig, _) = Rig::desk();
    let mut small = game(false);
    (small.seen.rect, small.seen.fixed) = (SMALL, true);
    let game = rig.open_app(small);
    let on = true;
    rig.ask(Ask::Pin { window: game, on });
    assert!(rig.window(game).pinned);
    rig.desk_mut().moves(game, FULL);
    lies_over_all(&mut rig, game, true);
    assert_eq!(rig.window(game).unmanaged, Some(Reason::Theirs));
    rig.desk_mut().moves(game, SMALL);
    lies_over_all(&mut rig, game, false);
    let told = rig.window(game);
    let was = (WindowState::Floating, true, None, SMALL);
    assert_eq!((told.state, told.pinned, told.unmanaged, told.rect), was);
}

/// Counters, the mouse cursor of an agent and what a screenshot is taken with lie over everything and
/// are as large as the monitor. Were one a game, nothing there would be moved any more.
#[test]
fn what_only_lies_over_everything_is_no_game() {
    type Way = (&'static str, fn(&mut App));
    let ways: [Way; 4] = [
        ("it is not activated", |app| app.seen.no_activate = true),
        ("the mouse goes through it", |app| app.seen.through = true),
        ("it has a title bar", |app| app.seen.framed = true),
        // What noren-win leaves out: a tool window, or one that is cloaked.
        ("it is not listed", |app| app.tucked = true),
    ];
    for (what, set) in ways {
        for later in [false, true] {
            let (mut rig, [one, ..]) = Rig::desk();
            if later {
                let over = grown(&mut rig);
                assert!(is_playing(&rig));
                rig.desk_mut().activate(one);
                set(rig.desk_mut().app(over));
            } else {
                let mut over = game(true);
                set(&mut over);
                rig.desk_mut().open_behind(over);
            }
            rig.settle();
            rig.ask(Ask::FocusWindow(one));
            let new = rig.open("new");
            assert_eq!(rig.state_of(new), WindowState::Tiled, "{what}, {later}");
            assert_ne!(rig.rect(new), app("new").seen.rect, "{what}, {later}");
            assert!(!is_playing(&rig), "{what}, {later}");
        }
    }
}

#[test]
fn nothing_is_made_on_the_monitor_of_a_game_that_was_there_before_us() {
    let mut rig = Rig::unstarted();
    let mut under = app("under");
    under.seen.rect = Rect::new(100, 100, 700, 500);
    let under = rig.desk_mut().open(under);
    let playing = rig.desk_mut().open(game(true));
    rig.load(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(touches(&rig), []);
    assert_eq!(rig.rect(under), Rect::new(100, 100, 700, 500));
    let ours = rig.fake().surfaces_there();
    assert!(
        ours.iter().all(|surface| surface.monitor() == B),
        "{ours:?}"
    );
    assert!(ours.contains(&Surface::Backdrop(B)));
    assert_eq!((rig.focused(), rig.focus_calls()), (Some(playing), vec![]));

    rig.desk_mut().moves(playing, DOT);
    rig.settle();
    assert_eq!(rig.rect(under), Rect::new(0, 40, 1920, 1040));
    assert!(rig.fake().surfaces_there().contains(&Surface::Backdrop(A)));
}

/// What our rules do takes the keyboard from no game. What the user asks for does, and a menu.
#[test]
fn only_the_user_and_a_menu_take_the_keyboard_from_a_game() {
    let (mut rig, [one, .., four, _]) = Rig::desk();
    rig.ask(Ask::Style(Style {
        follow_mouse: true,
        jumps: true,
        ..Style::default()
    }));
    let game = rig.open_app(game(false));
    rig.mouse(960, 540);
    rig.settle();
    rig.forget_calls();

    // The hook of the keyboard asks, as Super by itself does nothing then.
    assert!(is_playing(&rig));

    let quiet = rig.desk_mut().open_behind(app("quiet"));
    rig.settle();
    assert_eq!(rig.focus_calls(), [], "a window that opens");
    rig.mouse(2400, 500);
    rig.settle();
    assert_eq!(rig.focus_calls(), [], "the mouse on the other monitor");
    let corner = Rect::new(2400, 400, 200, 200);
    rig.desk_mut()
        .panel_opens("notice", Some(Wish::OnDemand), corner);
    rig.settle();
    assert_eq!(rig.focus_calls(), [], "a surface that would like it");
    rig.desk_mut().panel_closes("notice");
    rig.desk_mut().quit(quiet);
    rig.settle();
    assert_eq!(rig.focus_calls(), [], "a window that closes behind it");
    assert_eq!(rig.focused(), Some(game));

    rig.desk_mut()
        .panel_opens("menu", Some(Wish::Exclusive), FULL);
    rig.settle();
    assert_eq!(rig.fake().panel_in_front(), Some("menu"));
    assert!(!is_playing(&rig), "Super by itself closes what it opened");
    rig.desk_mut().panel_closes("menu");
    rig.settle();
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(game)));
    assert!(is_playing(&rig));

    rig.ask(Ask::FocusMonitor(B));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(four)));
    assert!(!is_playing(&rig));
    // And back to it, with the mouse left where it is.
    rig.forget_calls();
    let pointer = rig.fake().pointer;
    rig.ask(Ask::FocusMonitor(A));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(game)));
    assert_eq!((touches(&rig), rig.fake().pointer), (vec![], pointer));
    rig.ask(Ask::FocusWindow(one));
    assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
}

/// By a key or by the mouse. It may pass over the game while the user has it by the mouse, as Windows
/// would have it, and changes nothing of the game's.
#[test]
fn a_window_sent_to_a_game_goes_beneath_it_and_the_game_has_the_keyboard() {
    for by_mouse in [false, true] {
        let (mut rig, [.., four, _]) = Rig::desk();
        let game = rig.open_app(game(false));
        rig.ask(Ask::FocusWindow(four));
        if by_mouse {
            rig.ask(Ask::PickUp {
                at: (2800, 500),
                button: None,
            });
            assert!(rig.mouse(900, 500));
            rig.settle();
            assert_eq!(rig.rect(four), Rect::new(20, 40, 1920, 1040));
            assert_eq!(rig.rect(game), FULL);
            assert!(rig.fake().height(four) < rig.fake().height(game));
            rig.ask(Ask::PutDown {
                button: None,
                at: None,
            });
        } else {
            rig.ask(Ask::FollowTo {
                window: four,
                workspace: "1".into(),
            });
        }
        let (told, now) = (rig.window(four), rig.fake().foreground());
        assert_eq!((told.state, &*told.workspace), (WindowState::Tiled, "1"));
        assert_eq!(now, Foreground::Known(Focus::Win(game)));
        assert!(rig.fake().height(game) < rig.fake().height(four));
        assert_eq!(rig.rect(game), FULL);
    }
}

/// Even a bound press cannot move a window that belongs to somebody else.
#[test]
fn a_window_that_is_not_ours_is_not_taken_up() {
    let mut administrators = app("administrators");
    administrators.seen.elevated = true;
    for (theirs, other) in [
        (false, app("tile")),
        (true, game(false)),
        (true, administrators),
    ] {
        let (mut rig, _) = Rig::desk();
        let win = rig.open_app(other);
        let (was, at) = (rig.rect(win), rig.rect(win).center());
        rig.mouse(at.0, at.1);
        rig.settle();
        rig.forget_calls();
        rig.ask(Ask::PickUp { at, button: None });
        rig.mouse(at.0 + 300, at.1 + 100);
        rig.settle();
        assert_eq!(rig.rect(win) == was, theirs);
        assert_eq!(rig.position_calls() == 0, theirs);
        assert_eq!(rig.noren.core().carries(), !theirs);
    }
}

/// The question is asked once, before it has a place, and by the marks on it when we start again.
#[test]
fn a_window_that_has_had_a_place_of_ours_stays_ours() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    let tile = rig.rect(one);
    let full = |rig: &mut Rig, on: bool| {
        rig.desk_mut().app(one).seen.framed = !on;
        rig.desk_mut().moves(one, if on { FULL } else { tile });
        rig.settle();
    };
    rig.ask(Ask::FocusWindow(one));
    full(&mut rig, true);
    assert_eq!(rig.window(one).unmanaged, None);
    assert_eq!(rig.state_of(one), WindowState::Fullscreen);

    let mut rig = rig.again(vec![monitor("1", 0), monitor("2", 1920)], Style::default());
    assert_eq!(rig.window(one).unmanaged, None);
    assert_eq!(rig.state_of(one), WindowState::Fullscreen);
    full(&mut rig, false);
    assert_eq!(rig.state_of(one), WindowState::Tiled);
    assert_eq!(rig.state_of(two), WindowState::Tiled);
}

/// A window with a title bar is only that big, and nobody sits in one that asks not to be activated.
#[test]
fn a_large_window_is_no_game() {
    for shy in [false, true] {
        let (mut rig, _) = Rig::desk();
        let mut large = game(false);
        (large.seen.framed, large.seen.no_activate) = (!shy, shy);
        let large = rig.desk_mut().open_behind(large);
        rig.settle();
        assert_eq!(rig.window(large).unmanaged, None, "shy: {shy}");
    }
}

/// It has no line of ours, and while it covers its monitor nobody there gets another one.
#[test]
fn a_game_has_no_line_and_changes_none_beneath_it() {
    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    rig.ask(Ask::Style(look()));
    let line = |rig: &Rig, win: WinId| rig.fake().edges.get(&win).map(|(line, _)| *line);
    rig.desk_mut().trims = 0;
    let game = rig.open_app(game(false));
    assert_eq!(rig.fake().trims, 0);
    // At once, and once more with the corners, and none for the game that is left.
    rig.ask(Ask::FocusMonitor(B));
    assert_eq!((rig.fake().trims, line(&rig, four)), (3, Some(ACTIVE)));
    assert_eq!(line(&rig, game), None);
    rig.ask(Ask::FocusMonitor(A));

    rig.desk_mut().moves(game, DOT);
    rig.settle();
    let beneath = [one, two, three].map(|win| line(&rig, win));
    assert_eq!((beneath, line(&rig, game)), ([Some(INACTIVE); 3], None));
}

/// The user sends a window to the game's monitor. It goes there, out of sight if nobody sees its
/// workspace, and those that lie there stay as they are.
#[test]
fn what_is_sent_to_the_monitor_of_a_game_goes_there() {
    let (mut rig, [one, two, three, four, five]) = Rig::desk();
    let game = rig.open_app(game(false));
    rig.ask(Ask::FocusMonitor(B));
    let new = rig.open("new");
    let there = [one, two, three, five].map(|win| rig.rect(win));
    for (window, workspace) in [(four, "1"), (new, "3")] {
        let workspace = workspace.into();
        rig.ask(Ask::MoveToWorkspace { window, workspace });
        assert!(rig.rect(window).right() <= 1920, "{:?}", rig.window(window));
        assert_eq!([one, two, three, five].map(|win| rig.rect(win)), there);
    }
    assert!(rig.fake().height(game) < rig.fake().height(new));
    rig.desk_mut().moves(game, DOT);
    rig.settle();
    assert_eq!(rig.state_of(four), WindowState::Tiled);
    let now = [one, two, three].map(|win| rig.rect(win));
    assert_ne!(now[..], there[..3], "one of them makes room");
}

/// Winmakase is updated or ends and starts while the game runs. Nothing of ours is ever left on its
/// window, as that would say to the next of us that it had a place.
#[test]
fn a_game_is_its_programs_for_the_next_of_us_as_well() {
    for always_on_top in [false, true] {
        let (mut rig, _) = Rig::desk();
        let game = rig.open_app(game(always_on_top));
        for ask in [
            Ask::FocusWorkspace("3".into()),
            Ask::FocusWorkspace("1".into()),
            Ask::FocusWindow(game),
        ] {
            rig.ask(ask);
            assert_eq!(rig.desk_mut().app(game).left, None);
        }
        let monitors = vec![monitor("1", 0), monitor("2", 1920)];
        for time in 1..=2 {
            rig = rig.again(monitors.clone(), Style::default());
            let told = rig.window(game);
            assert_eq!(told.unmanaged, Some(Reason::Theirs), "time {time}");
            assert_eq!((told.rect, rig.focused()), (FULL, Some(game)));
            assert_eq!(rig.desk_mut().app(game).left, None);
            assert_eq!(touches(&rig), [], "time {time}");
        }
    }
}

/// At our start Windows' taskbar is hidden already and our bar has no strip yet, so a maximised
/// window fills the monitor. Some have neither title bar nor border then.
#[test]
fn a_maximised_window_is_no_game() {
    let mut bare = monitor("1", 0);
    bare.work = bare.rect;
    let mut app = app("bare");
    (app.seen.rect, app.seen.framed, app.seen.maximized) = (FULL, false, true);
    let mut rig = Rig::unstarted();
    let early = rig.desk_mut().open(app.clone());
    rig.load(vec![bare]);
    let late = rig.open_app(app);
    for win in [early, late] {
        assert_eq!(rig.window(win).unmanaged, None);
    }
}
