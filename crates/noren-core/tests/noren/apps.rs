//! Each badly behaved app costs a counted number of calls, and then none:
//! `settle` asserts the "then none" every time.

use crate::profile::{listen, odd};
use crate::rig::{A, B, Rig, app, stacked};
use noren_core::fake::App;
use noren_core::{
    Ask, CALM, Call, Desk, Direction, Millis, PATIENCE, Place, Reason, Rect, STRIKES, Span,
    Surface, WinId, WindowState,
};

const STRIKES_: usize = STRIKES as usize;

#[test]
fn one_too_big_for_its_tile_is_asked_twice_and_no_more() {
    // The second is as wide as both tiles together.
    for least in [(1200, 100), (1900, 900)] {
        let mut rig = Rig::new();
        rig.tiles_fill = false;
        let one = rig.open("one");
        let mut big = app("big");
        big.least = least;
        rig.forget_calls();
        let big = rig.open_app(big);
        assert_eq!(rig.rect(big), Rect::new(960, 40, least.0, 1040));
        assert_eq!(rig.rect(one), Rect::new(0, 40, 960, 1040));
        assert_eq!(rig.state_of(big), WindowState::Tiled);
        assert_eq!(rig.window(big).unmanaged, Some(Reason::RefusesSize));
        assert_eq!(rig.position_calls_for(big), 2);
        assert_eq!(rig.position_calls_for(one), 1);
        // Now that it is known, it is only hidden and shown.
        rig.forget_calls();
        rig.ask(Ask::FocusWorkspace("5".into()));
        rig.ask(Ask::FocusWorkspace("1".into()));
        assert_eq!(rig.position_calls_for(big), 2);
        // With the whole workspace to itself it has room, and is like any other.
        rig.ask(Ask::Close(one));
        assert_eq!(rig.rect(big), Rect::new(0, 40, 1920, 1040));
        assert_eq!(rig.window(big).unmanaged, None);
    }
}

#[test]
fn one_that_stays_small_keeps_its_tile_and_its_size() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    let mut small = app("calculator");
    small.most = (400, 500);
    rig.tiles_fill = false;
    rig.forget_calls();
    let small = rig.open_app(small);
    assert_eq!(rig.state_of(small), WindowState::Tiled);
    assert_eq!(rig.rect(small), Rect::new(960, 40, 400, 500));
    assert_eq!(rig.rect(one), Rect::new(0, 40, 960, 1040));
    assert_eq!(rig.position_calls_for(small), 2);
}

/// It has been asked for the room it has now, and before it is clear that it stays small its program
/// maximises it, which happens to fill that room.
#[test]
fn a_small_one_that_is_maximised_meanwhile_is_a_tile_again() {
    for looks in 1..15 {
        let mut rig = Rig::new();
        rig.tiles_fill = false;
        let mut small = app("calculator");
        small.most = (400, 500);
        let small = rig.open_app(small);
        let other = rig.open("other");
        rig.desk_mut().close(other);
        for _ in 0..looks {
            rig.pass(PATIENCE / 5);
        }
        rig.desk_mut().maximize(small, Rect::new(0, 40, 1920, 1040));
        rig.settle();
        assert_eq!(rig.rect(small), Rect::new(0, 40, 400, 500), "{looks}");
    }
}

#[test]
fn a_terminal_that_rounds_its_size_is_not_taken_for_a_large_one() {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    rig.open("one");
    let mut terminal = app("terminal");
    terminal.least = (966, 100);
    let terminal = rig.open_app(terminal);
    assert_eq!(rig.state_of(terminal), WindowState::Tiled);
    assert_eq!(rig.rect(terminal), Rect::new(960, 40, 966, 1040));
    assert_eq!(rig.window(terminal).unmanaged, None);
}

/// What makes a hidden window come to the top again and again.
#[derive(Clone, Copy, Debug)]
enum Riser {
    /// It has a clock of its own, and does it once in so many ms.
    Clock(Millis),
    /// It answers each of our calls with that, so many ms later.
    Answer(Millis),
}

/// How it ends does not depend on why it comes up or on how soon we see it, so a busy PC does
/// not end otherwise than an idle one. In noren-hypr-rises-1224-232115 one that came up every
/// 400 ms was let go, and lay over the workspace that was shown from then on.
#[test]
fn a_hidden_one_that_keeps_coming_up_is_under_whenever_it_stops() {
    let risers = [
        Riser::Clock(90),
        Riser::Clock(400),
        Riser::Clock(900),
        Riser::Clock(1700),
        // So soon that we never see it where it belongs.
        Riser::Answer(0),
        Riser::Answer(30),
        Riser::Answer(700),
        Riser::Answer(1500),
    ];
    for riser in risers {
        println!("{riser:?}");
        let (mut rig, [.., five]) = Rig::desk();
        let lines = listen(&mut rig);
        let (began, seconds) = (rig.now, 20);
        rig.desk_mut().app(five).springs = matches!(riser, Riser::Answer(0));
        let mut due = Some(began);
        let mut asked = 0;
        while rig.now < began + 1000 * seconds {
            if due.is_some_and(|due| rig.now >= due) {
                rig.desk_mut().raise(five);
                due = match riser {
                    Riser::Clock(every) => Some(rig.now + every),
                    Riser::Answer(_) => None,
                };
            }
            rig.step();
            let calls = rig.position_calls();
            if let Riser::Answer(after @ 1..) = riser
                && calls > asked
            {
                due = Some(rig.now + after);
            }
            asked = calls;
            rig.now += 10;
        }
        // Three times a second, and the first few.
        assert!(asked <= 3 * 20 + 5, "{asked} calls in {seconds} s");
        let odd = odd(&lines);
        assert!(odd.len() <= 1, "{odd:#?}");
        rig.desk_mut().app(five).springs = false;
        for _ in 0..150 {
            rig.step();
            rig.now += 10;
        }
        assert!(!rig.fake().on_screen(five));
        assert_eq!(rig.window(five).unmanaged, None);
    }
}

#[test]
fn one_that_raises_itself_now_and_then_is_put_back_every_time() {
    let (mut rig, [.., five]) = Rig::desk();
    for _ in 0..2 * STRIKES_ {
        rig.now += CALM + 1;
        rig.forget_calls();
        rig.desk_mut().raise(five);
        rig.settle();
        assert_eq!(rig.position_calls(), 1);
    }
    assert_eq!(rig.window(five).unmanaged, None);
}

/// Windows puts a tile that is clicked over the floating window, where it does not belong. That
/// is the user's doing and is not held against it, however often.
#[test]
fn a_tile_that_is_clicked_again_and_again_is_under_the_floating_one_at_once() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    rig.ask(Ask::Float {
        window: two,
        on: true,
    });
    rig.desk_mut().moves(two, Rect::new(200, 200, 800, 600));
    rig.settle();
    for click in 1..=12 {
        rig.desk_mut().activate(one);
        for _ in 0..4 {
            rig.pass(10);
        }
        let (tile, floating) = (rig.fake().height(one), rig.fake().height(two));
        assert!(floating < tile, "click {click}");
        rig.desk_mut().activate(two);
        rig.pass(20);
    }
}

/// To give up on a window is to stop calling for it. What the user arranged stays, and with
/// the next change of the layout it is asked again.
#[test]
fn a_tile_that_keeps_moving_back_is_let_be_and_keeps_its_tile() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    let (own, tile) = (Rect::new(300, 300, 700, 500), rig.rect(three));
    let others = [rig.rect(one), rig.rect(two)];
    rig.desk_mut().app(three).stubborn = Some(own);
    rig.settle();
    assert_eq!(rig.window(three).unmanaged, Some(Reason::Fights));
    assert_eq!(rig.state_of(three), WindowState::Tiled);
    // It is said to be where it is, and nobody has its room.
    assert_eq!((rig.rect(three), rig.window(three).rect), (own, own));
    assert_eq!([rig.rect(one), rig.rect(two)], others);
    assert_eq!(rig.position_calls_for(three), STRIKES_);
    assert_eq!(rig.position_calls_for(one), 0);
    let Rect { x, y, w, h } = tile;
    let said = format!(
        "what=let-go win={} class=three how=moved-back over=place asked={w}x{h}+{x}+{y} found=700x500+300+300 calls={STRIKES_}",
        three.0
    );
    assert_eq!(odd(&lines), [said]);

    // Nothing is asked of it for as long as the layout stays.
    rig.forget_calls();
    rig.ask(Ask::FocusDirection(Direction::Left));
    assert_eq!(rig.position_calls_for(three), 0);
    let four = rig.open("four");
    assert_eq!(rig.position_calls_for(three), 0, "its tile is what it was");
    rig.ask(Ask::ToggleSplit(three));
    let calls = rig.position_calls_for(three);
    assert!((1..=STRIKES_ + 1).contains(&calls), "{calls} calls");
    assert_eq!(rig.state_of(three), WindowState::Tiled);
    assert_eq!(rig.window(three).unmanaged, Some(Reason::Fights));

    // Whenever it stays where it was put, it is a window like any other.
    rig.desk_mut().app(three).stubborn = None;
    rig.ask(Ask::Close(four));
    rig.ask(Ask::ToggleSplit(three));
    assert_eq!(rig.window(three).unmanaged, None);
    assert_eq!([rig.rect(three), rig.rect(two)], [tile, others[1]]);
}

/// What others do is no reason to ask it again, and when it does the same as before that is
/// not said again.
#[test]
fn one_that_was_let_go_is_asked_again_only_for_what_concerns_itself() {
    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    let lines = listen(&mut rig);
    let own = Rect::new(300, 300, 700, 500);
    rig.desk_mut().app(three).stubborn = Some(own);
    rig.settle();
    assert_eq!(odd(&lines).len(), 1);
    // Five requests about the other monitor and what is on it.
    let calls = |rig: &mut Rig, ask: Ask| {
        rig.forget_calls();
        rig.ask(ask);
        assert_eq!(rig.window(three).unmanaged, Some(Reason::Fights));
        rig.position_calls_for(three)
    };
    let to = |name: &str| Ask::FocusWorkspace(name.into());
    let float = |on| Ask::Float { window: four, on };
    let away = |window, workspace: &str| Ask::MoveToWorkspace {
        window,
        workspace: workspace.into(),
    };
    rig.ask(Ask::FocusMonitor(B));
    for ask in [float(true), float(false), to("7"), away(four, "7"), to("2")] {
        let about = format!("{ask:?}");
        assert_eq!(calls(&mut rig, ask), 0, "{about}");
    }
    // One on its own that leaves its tile as it is.
    assert_eq!(calls(&mut rig, Ask::FocusWindow(one)), 0);
    assert_eq!(odd(&lines).len(), 1);

    // It is named, its workspace is shown again, and its tile is another.
    let again = 1..=STRIKES_ + 1;
    assert!(again.contains(&calls(&mut rig, Ask::ToggleSplit(three))));
    assert!(again.contains(&calls(&mut rig, Ask::FocusWindow(three))));
    rig.ask(to("9"));
    assert!(again.contains(&calls(&mut rig, to("1"))));
    let said = odd(&lines).len();
    assert_eq!(calls(&mut rig, Ask::FocusWindow(two)), 0);
    assert!(again.contains(&calls(&mut rig, away(two, "8"))));
    let odd = odd(&lines);
    assert_eq!(odd.len(), said + 1, "{odd:#?}");
    let mut each = odd.clone();
    each.dedup();
    assert_eq!(each, odd, "no two in a row say the same");
    rig.noren.sum_up(rig.now);
    let lines = lines.lock().unwrap();
    let counts = lines.iter().filter_map(|(_, _, span)| match span {
        Span::Sum { as_before, .. } => Some(*as_before),
        _ => None,
    });
    assert_eq!(
        counts.sum::<usize>(),
        3,
        "the focus, going under and coming up"
    );
}

/// Its tile is what it is, and still somebody may wonder why a window is not.
#[test]
fn a_size_of_its_own_is_said_once() {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    let lines = listen(&mut rig);
    let one = rig.open("one");
    let mut terminal = app("terminal");
    // Too wide for the half of the screen and then too high for the other.
    terminal.least = (966, 600);
    let terminal = rig.open_app(terminal);
    for _ in 0..3 {
        rig.ask(Ask::ToggleSplit(terminal));
        rig.ask(Ask::FocusWindow(one));
    }
    let lines = lines.lock().unwrap();
    let said = lines.iter().filter_map(|(_, _, span)| match span {
        Span::OwnSize { .. } => Some(span.to_string()),
        _ => None,
    });
    let said: Vec<String> = said.collect();
    let expected = format!(
        "own-size win={} class=\"terminal\" asked=960x1040 found=966x1040",
        terminal.0
    );
    assert_eq!(said, [expected]);
}

/// It goes to its tile by itself, long after it was given up on. Late is not never.
#[test]
fn one_that_was_let_be_and_comes_after_all_is_like_any_other() {
    let (mut rig, [.., three, _, _]) = Rig::desk();
    let tile = rig.rect(three);
    rig.desk_mut().app(three).stubborn = Some(Rect::new(300, 300, 700, 500));
    rig.settle();
    assert_eq!(rig.window(three).unmanaged, Some(Reason::Fights));
    rig.forget_calls();
    rig.desk_mut().app(three).stubborn = None;
    rig.desk_mut().app(three).seen.rect = tile;
    rig.settle();
    assert_eq!(rig.window(three).unmanaged, None);
    assert_eq!((rig.window(three).rect, rig.position_calls()), (tile, 0));
}

#[test]
fn one_that_does_not_answer_is_left_alone_and_holds_up_nobody() {
    let (mut rig, [one, two, three, _, five]) = Rig::desk();
    rig.desk_mut().answers(two, false);
    rig.ask(Ask::FocusWorkspace("3".into()));
    assert_eq!(rig.position_calls_for(two), 0);
    for win in [one, three, five] {
        assert_eq!(rig.position_calls_for(win), 1);
    }
    rig.forget_calls();
    rig.desk_mut().answers(two, true);
    rig.settle();
    assert_eq!(rig.position_calls_for(two), 1);
    assert_eq!(rig.position_calls(), 1);
    assert!(!rig.fake().on_screen(two));
}

#[test]
fn a_call_that_was_on_its_way_when_an_app_froze_still_counts() {
    let (mut rig, [_, two, ..]) = Rig::desk();
    rig.say(Ask::FocusWorkspace("3".into())).unwrap();
    rig.step();
    rig.desk_mut().answers(two, false);
    for _ in 0..5 {
        rig.pass(PATIENCE);
    }
    assert_eq!(rig.position_calls_for(two), 1);
    rig.desk_mut().answers(two, true);
    rig.settle();
    assert_eq!(rig.position_calls_for(two), 1, "it had landed by then");
}

/// Busy for a while, then it answers, and only some time later does what it was asked.
#[test]
fn one_that_answers_late_is_placed_once_and_refuses_nothing() {
    let mut rig = Rig::new();
    let (one, two) = (rig.open("one"), rig.open("two"));
    rig.forget_calls();
    let workspace = "5".into();
    let away = Ask::MoveToWorkspace {
        window: one,
        workspace,
    };
    rig.say(away).unwrap();
    rig.step();
    rig.desk_mut().answers(two, false);
    for _ in 0..5 {
        rig.pass(60);
    }
    rig.desk_mut().app(two).dawdles = true;
    rig.desk_mut().answers(two, true);
    rig.step();
    rig.pass(PATIENCE / 2);
    rig.desk_mut().app(two).dawdles = false;
    rig.settle();
    assert_eq!(rig.position_calls_for(two), 1);
    assert_eq!(rig.window(two).unmanaged, None);
    assert_eq!(rig.rect(two), Rect::new(0, 40, 1920, 1040));
}

/// It takes messages and does nothing about its window for so long that it is taken for
/// one that will not. That is by the clock alone, so it is said, and it is not for good.
#[test]
fn one_that_was_only_slow_has_its_tile_again() {
    let mut rig = Rig::new();
    let lines = listen(&mut rig);
    let (one, two) = (rig.open("one"), rig.open("two"));
    rig.tiles_fill = false;
    let workspace = "5".into();
    let away = Ask::MoveToWorkspace {
        window: one,
        workspace,
    };
    rig.desk_mut().app(two).dawdles = true;
    rig.say(away).unwrap();
    rig.step();
    for _ in 0..5 {
        rig.pass(PATIENCE);
    }
    let after_ms = 2 * PATIENCE;
    let said = format!(
        "what=not-moved win={} class=two over=place asked=1920x1040+0+40 found=960x1040+960+40 calls=2 after_ms={after_ms}",
        two.0
    );
    assert_eq!(odd(&lines), [said]);
    // The request is done with, and says that one is not in place.
    let left = |span: &Span| matches!(span, Span::Settled { left: 1, .. });
    assert!(lines.lock().unwrap().iter().any(|(_, _, span)| left(span)));
    // Now it does something, if only what it had in mind itself. So it can be asked again.
    rig.forget_calls();
    rig.pass(PATIENCE);
    assert_eq!(rig.position_calls_for(two), 0);
    rig.desk_mut().app(two).seen.rect = Rect::new(300, 200, 700, 600);
    rig.step();
    assert_eq!(rig.position_calls_for(two), 1);
    rig.desk_mut().app(two).dawdles = false;
    rig.tiles_fill = true;
    rig.settle();
    assert_eq!(rig.window(two).unmanaged, None);
    assert_eq!(rig.rect(two), Rect::new(0, 40, 1920, 1040));
    rig.pass(CALM);
    let arrived = "how=asked-again over=place at=1920x1040+0+40 after_ms=600";
    let arrived = format!("what=arrived win={} class=two {arrived}", two.0);
    assert_eq!(odd(&lines)[1..], [arrived]);
}

/// It gets there seconds later, with nobody asking again. The first time that is said, and
/// from then on only counted. One that goes there and back all the time has not arrived.
#[test]
fn one_that_arrives_after_all_is_said_to_have() {
    let mut rig = Rig::new();
    let lines = listen(&mut rig);
    let (one, two) = (rig.open("one"), rig.open("two"));
    let tile = Rect::new(960, 40, 960, 1040);
    let whole = Rect::new(0, 40, 1920, 1040);
    let to = |workspace: &str| Ask::MoveToWorkspace {
        window: one,
        workspace: workspace.into(),
    };
    rig.tiles_fill = false;
    for before in [1, 2] {
        rig.desk_mut().app(two).dawdles = true;
        rig.say(to("5")).unwrap();
        for _ in 0..5 {
            rig.step();
            rig.pass(PATIENCE);
        }
        assert_eq!(rig.fake().rect(two), tile);
        rig.pass(10_000);
        rig.forget_calls();
        rig.desk_mut().app(two).seen.rect = whole;
        let next = rig.step();
        assert_eq!(next.again, Some(rig.now + CALM), "and it can be said then");
        rig.pass(CALM - 1);
        assert_eq!(odd(&lines).len(), before);
        rig.pass(1);
        assert_eq!(odd(&lines).len(), 2);
        assert_eq!(rig.position_calls_for(two), 0);
        rig.desk_mut().app(two).dawdles = false;
        rig.ask(to("1"));
        rig.ask(Ask::MoveDirection {
            window: two,
            direction: Direction::Right,
        });
        rig.pass(CALM);
    }
    let said = &odd(&lines)[1];
    assert!(
        said.starts_with(&format!(
            "what=arrived win={} class=two how=by-itself over=place at=1920x1040+0+40 after_ms=1",
            two.0
        )),
        "{said}"
    );

    rig.desk_mut().app(two).stubborn = Some(Rect::new(300, 300, 700, 500));
    for _ in 0..5 {
        rig.ask(Ask::ToggleSplit(two));
        rig.pass(CALM);
    }
    let arrived = odd(&lines)
        .iter()
        .filter(|line| line.contains("arrived"))
        .count();
    assert_eq!(arrived, 1);
}

/// What it is asked for changes before it has moved at all.
#[test]
fn one_that_arrives_somewhere_else_was_late_since_the_first_asking() {
    let mut rig = Rig::new();
    let lines = listen(&mut rig);
    let (one, two) = (rig.open("one"), rig.open("two"));
    rig.desk_mut().app(two).dawdles = true;
    let workspace = "5".into();
    rig.say(Ask::MoveToWorkspace {
        window: one,
        workspace,
    })
    .unwrap();
    let asked = rig.now;
    rig.step();
    for _ in 0..5 {
        rig.pass(PATIENCE);
    }
    assert_eq!(odd(&lines).len(), 1);
    rig.desk_mut().app(two).dawdles = false;
    rig.pass(3000);
    rig.ask(Ask::Fullscreen {
        window: two,
        maximized: false,
    });
    rig.pass(CALM);
    let after = odd(&lines)[1].rsplit_once("after_ms=").unwrap().1.parse();
    let after: u64 = after.unwrap();
    assert!((3000..=rig.now - asked - CALM).contains(&after), "{after}");
    let arrived = "how=asked-again over=place at=1920x1080+0+0";
    assert!(odd(&lines)[1].contains(arrived), "{:?}", odd(&lines));
}

/// The same for a size alone, which looks as if it would not take it.
#[test]
fn one_that_takes_a_size_after_all_has_it_for_good() {
    let mut rig = Rig::new();
    let (one, two) = (rig.open("one"), rig.open("two"));
    rig.tiles_fill = false;
    rig.desk_mut().app(one).dawdles = true;
    rig.ask(Ask::Close(two));
    assert_eq!(rig.rect(one), Rect::new(0, 40, 960, 1040));
    rig.desk_mut().app(one).dawdles = false;
    rig.tiles_fill = true;
    rig.settle();
    assert_eq!(rig.window(one).unmanaged, None);
    assert_eq!(rig.rect(one), Rect::new(0, 40, 1920, 1040));
}

/// Two are to go under and one of them is slow. The other waits for nobody, and the slow
/// one is not let go: it is asked again until it is there, and comes up again with the next.
#[test]
fn one_that_goes_under_late_is_still_one_of_ours() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.desk_mut().app(one).dawdles = true;
    rig.say(Ask::FocusWorkspace("3".into())).unwrap();
    for _ in 0..6 {
        rig.step();
        rig.now += PATIENCE;
    }
    assert!(!rig.fake().uncovered(two));
    let said = format!(
        "what=stays-over win={} class=one over=order asked=960x1040+0+40 found=960x1040+0+40 calls=2",
        one.0
    );
    assert_eq!(odd(&lines), [said]);
    rig.desk_mut().app(one).dawdles = false;
    rig.settle();
    assert!(!rig.fake().uncovered(one));
    assert_eq!(rig.window(one).unmanaged, None);
    rig.pass(CALM);
    let arrived = "how=asked-again over=order at=960x1040+0+40 after_ms=600";
    let arrived = format!("what=arrived win={} class=one {arrived}", one.0);
    assert_eq!(odd(&lines)[1..], [arrived]);
    rig.ask(Ask::FocusWorkspace("1".into()));
    assert!(rig.fake().uncovered(one));
    assert_eq!(odd(&lines).len(), 2);
}

#[test]
fn an_elevated_one_is_never_touched() {
    let mut rig = Rig::new();
    let mut admin = app("admin");
    admin.seen.elevated = true;
    let place = admin.seen.rect;
    let admin = rig.open_app(admin);
    let one = rig.open("one");
    assert_eq!(rig.window(admin).unmanaged, Some(Reason::Elevated));
    assert_eq!(rig.rect(one), Rect::new(0, 40, 1920, 1040));
    rig.ask(Ask::FocusWorkspace("5".into()));
    assert_eq!(rig.workspace_of(admin), "5", "it is on every workspace");
    assert_eq!(rig.rect(admin), place);
    assert_eq!(rig.position_calls_for(admin), 0);
}

#[test]
fn one_that_windows_denies_us_is_asked_once() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    let mut sealed = app("sealed");
    sealed.denied = true;
    let sealed = rig.open_app(sealed);
    assert_eq!(rig.position_calls_for(sealed), 1);
    assert_eq!(rig.window(sealed).unmanaged, Some(Reason::Elevated));
    assert_eq!(rig.rect(one), Rect::new(0, 40, 1920, 1040));
    rig.ask(Ask::FocusWorkspace("5".into()));
    assert_eq!(rig.position_calls_for(sealed), 1);
}

#[test]
fn an_always_on_top_one_keeps_its_flag_and_shows_everywhere() {
    let mut rig = Rig::new();
    let mut player = app("player");
    player.seen.on_top = true;
    let player = rig.open_app(player);
    rig.open("one");
    for name in ["5", "1"] {
        rig.ask(Ask::FocusWorkspace(name.into()));
        assert_eq!(rig.workspace_of(player), name);
    }
    assert_eq!(rig.window(player).unmanaged, Some(Reason::AlwaysOnTop));
    assert_eq!(rig.position_calls_for(player), 0);
    assert!(rig.desk_mut().app(player).seen.on_top);
    // When it gives that up it becomes a tile like any other.
    rig.desk_mut().app(player).seen.on_top = false;
    rig.settle();
    assert_eq!(rig.state_of(player), WindowState::Tiled);
    assert_eq!(rig.window(player).unmanaged, None);
}

#[test]
fn a_dialog_floats_over_its_owner_and_goes_where_it_goes() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(one);
    let dialog = rig.open_app(dialog);
    assert_eq!(rig.state_of(dialog), WindowState::Floating);
    assert_eq!(rig.workspace_of(dialog), "1");
    assert_eq!(
        rig.position_calls_for(dialog),
        0,
        "it was fine where it was"
    );
    // Its owner going fullscreen does not cover it.
    rig.ask(Ask::Fullscreen {
        window: one,
        maximized: false,
    });
    let order = stacked(&rig);
    let height = |win| order.iter().position(|other| *other == win);
    assert!(height(dialog) < height(one));
    assert!(height(one) < height(two) && height(one) < height(three));
    rig.ask(Ask::LeaveFullscreen(one));
    rig.ask(Ask::MoveToWorkspace {
        window: one,
        workspace: "6".into(),
    });
    assert_eq!(rig.workspace_of(dialog), "6");
    assert!(!rig.fake().on_screen(dialog));
    assert!(rig.fake().on_screen(two) && rig.fake().on_screen(three));
}

#[test]
fn a_dialog_goes_and_comes_with_its_window() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(one);
    let dialog = rig.open_app(dialog);
    rig.desk_mut().moves(dialog, Rect::new(700, 400, 500, 300));
    rig.desk_mut().activate(one);
    rig.settle();
    rig.ask(Ask::FocusWindow(two));
    rig.desk_mut().minimize(one);
    assert!(!rig.fake().on_screen(dialog));
    rig.settle();
    assert_eq!(rig.view().focused_window, Some(two));
    assert!(rig.fake().on_screen(one) && rig.fake().on_screen(dialog));
    assert!(rig.fake().height(dialog) < rig.fake().height(two));
    assert_eq!(rig.fake().rect(dialog), Rect::new(700, 400, 500, 300));
    assert_eq!(rig.workspace_of(dialog), rig.workspace_of(one));
}

/// Windows does it one after the other, and any number of looks can fall in between: in the first
/// round of next-tucked-nineteen-1225-034515 it was more than one.
#[test]
fn whoever_had_the_keyboard_has_it_again_when_a_window_comes_back_with_its_dialog() {
    for (had_it, looks) in [(false, 0), (false, 1), (false, 7), (true, 0), (true, 7)] {
        let (mut rig, [one, two, ..]) = Rig::desk();
        let mut dialog = app("dialog");
        dialog.seen.owner = Some(one);
        let dialog = rig.open_app(dialog);
        rig.desk_mut().activate(two);
        rig.settle();
        let had = if had_it { dialog } else { one };
        rig.desk_mut().activate(had);
        rig.settle();
        rig.desk_mut().minimize(one);
        rig.step();
        for _ in 0..looks {
            rig.desk_mut().app(dialog).tucked = true;
            rig.pass(1);
        }
        rig.desk_mut().app(dialog).tucked = false;
        rig.settle();
        assert_eq!(rig.focused(), Some(had), "{had_it} {looks}");
    }
}

#[test]
fn a_dialog_its_program_hides_and_shows_is_opened_again() {
    let (mut rig, [one, ..]) = Rig::desk();
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(one);
    let dialog = rig.open_app(dialog);
    rig.desk_mut().activate(one);
    rig.settle();
    rig.desk_mut().app(dialog).tucked = true;
    rig.settle();
    assert_eq!(rig.view().focused_window, Some(one));
    rig.desk_mut().app(dialog).tucked = false;
    rig.settle();
    assert_eq!(rig.view().focused_window, Some(dialog));
}

#[test]
fn a_dialog_of_a_minimised_dialog_is_still_over_the_first_window() {
    let mut rig = Rig::new();
    let editor = rig.open("editor");
    let mut settings = app("settings");
    settings.seen.owner = Some(editor);
    let settings = rig.open_app(settings);
    // It opens afterwards: one that is open already goes off the screen with its owner.
    rig.desk_mut().app(settings).sinks = usize::MAX;
    rig.settle();
    assert_eq!(rig.state_of(settings), WindowState::Minimized);
    let mut colors = app("colors");
    colors.seen.owner = Some(settings);
    let colors = rig.open_app(colors);
    rig.ask(Ask::Float {
        window: editor,
        on: true,
    });
    rig.ask(Ask::FocusWindow(editor));
    assert!(rig.fake().height(colors) < rig.fake().height(editor));
    // Windows keeps it there, so asking for anything else would be a fight.
    assert_eq!(rig.window(editor).unmanaged, None);
    assert_eq!(rig.window(colors).unmanaged, None);
}

#[test]
fn a_floating_one_may_move_itself() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.ask(Ask::Float {
        window: one,
        on: true,
    });
    rig.now += 1000;
    rig.forget_calls();
    // An installer that grows as it goes.
    for wide in [500, 600, 700] {
        rig.desk_mut().moves(one, Rect::new(100, 100, wide, 400));
        rig.settle();
        assert_eq!(rig.window(one).rect, Rect::new(100, 100, wide, 400));
    }
    assert_eq!(rig.position_calls(), 0);
}

/// Nobody sees it move, so it is where it was left when its workspace is shown again. And it
/// is not taken for one that somebody has moved to the workspace on screen.
#[test]
fn a_floating_one_that_moves_while_it_is_hidden_is_put_back() {
    let (mut rig, [one, ..]) = Rig::desk();
    let (window, on) = (one, true);
    rig.ask(Ask::Float { window, on });
    let home = rig.rect(one);
    rig.ask(Ask::FocusWorkspace("3".into()));
    assert!(!rig.fake().on_screen(one));
    rig.now += 1000;
    rig.forget_calls();
    rig.desk_mut()
        .moves(one, Rect::new(640, 100, home.w, home.h));
    rig.settle();
    assert_eq!((rig.rect(one), rig.position_calls()), (home, 1));
    assert_eq!(rig.workspace_of(one), "1");
    rig.ask(Ask::FocusWorkspace("1".into()));
    assert_eq!(rig.rect(one), home);
}

/// Noren had its hands full for a third of a second, and what it then saw of the window was
/// still from before the request.
#[test]
fn a_floating_one_goes_where_it_was_sent_however_late_the_call() {
    let (mut rig, [one, ..]) = Rig::desk();
    let (window, on) = (one, true);
    rig.ask(Ask::Float { window, on });
    let (x, y) = (700, 300);
    rig.say(Ask::MoveTo { window, x, y }).unwrap();
    rig.now += 300;
    rig.settle();
    let at = rig.rect(one);
    assert_eq!((at.x, at.y), (x, y));
}

#[test]
fn a_floating_one_may_move_itself_the_moment_it_is_where_it_was_sent() {
    let (mut rig, [one, ..]) = Rig::desk();
    let (window, on) = (one, true);
    rig.ask(Ask::Float { window, on });
    let (x, y) = (700, 300);
    rig.say(Ask::MoveTo { window, x, y }).unwrap();
    rig.step();
    rig.step();
    let at = rig.rect(one);
    assert_eq!((at.x, at.y), (x, y));
    rig.forget_calls();
    let own = Rect::new(x, y, at.w + 100, at.h + 50);
    rig.desk_mut().moves(one, own);
    rig.settle();
    assert_eq!((rig.rect(one), rig.position_calls()), (own, 0));
}

/// It would be in nobody's sight, and when a monitor comes there it would lie on that one with
/// its workspace on another.
#[test]
fn a_floating_one_that_is_sent_past_every_monitor_ends_at_the_nearest() {
    let (mut rig, [one, ..]) = Rig::desk();
    let (window, on) = (one, true);
    rig.ask(Ask::Float { window, on });
    let Rect { w, h, .. } = rig.rect(one);
    for (x, y, ends) in [(5000, 300, (3840 - w, 300)), (300, 2000, (300, 1080 - h))] {
        rig.ask(Ask::MoveTo { window, x, y });
        let at = rig.rect(one);
        assert_eq!((at.x, at.y), ends);
        assert!(rig.fake().on_screen(one));
    }
}

/// It was sent somewhere else and back before it had gone at all. That it turns up there in
/// between is Noren's doing and not its own.
#[test]
fn a_floating_one_sent_away_and_back_stays() {
    let (mut rig, [one, ..]) = Rig::desk();
    let (window, on) = (one, true);
    rig.ask(Ask::Float { window, on });
    let home = rig.rect(one);
    let (x, y) = (700, 300);
    rig.say(Ask::MoveTo { window, x, y }).unwrap();
    rig.step();
    assert_eq!(rig.rect(one), home, "the call is on its way");
    let (x, y) = (home.x, home.y);
    rig.say(Ask::MoveTo { window, x, y }).unwrap();
    rig.settle();
    assert_eq!(rig.rect(one), home);
    // And it is free to go where it likes afterwards, as nothing is out any more.
    rig.say(Ask::MoveTo { window, x: 700, y }).unwrap();
    rig.say(Ask::MoveTo { window, x, y }).unwrap();
    rig.settle();
    let own = Rect::new(300, 300, home.w, home.h);
    rig.desk_mut().moves(one, own);
    rig.settle();
    assert_eq!(rig.rect(one), own);
}

/// A tile that is a little taller than its room, and one about to open in the lower half of
/// it. They overlap there, and the one used last belongs on top.
fn one_that_reaches_over_the_next() -> (Rig, WinId, App) {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    rig.open("one");
    let mut tall = app("tall");
    tall.least = (100, 530);
    let tall = rig.open_app(tall);
    // Away and back, which puts them among ours instead of over everything.
    rig.ask(Ask::FocusWorkspace("5".into()));
    rig.ask(Ask::FocusWorkspace("1".into()));
    rig.forget_calls();
    (rig, tall, app("next"))
}

#[test]
fn a_tile_is_not_blamed_for_a_neighbour_that_lands_over_it() {
    let (mut rig, tall, next) = one_that_reaches_over_the_next();
    let next = rig.open_app(next);
    // The two come back to the screen, and the keyboard goes to a third.
    rig.ask(Ask::FocusWindow(tall));
    rig.ask(Ask::FocusDirection(Direction::Left));
    rig.ask(Ask::FocusWorkspace("5".into()));
    rig.forget_calls();
    rig.say(Ask::FocusWorkspace("1".into())).unwrap();
    // As recorded: a call the neighbour got before arrives after both attempts.
    let attempts = |rig: &Rig| {
        let of = |place: &Place| place.win == tall && place.after.is_some();
        let calls = rig.fake().calls.iter();
        let calls =
            calls.filter(|call| matches!(call, Call::Place { moves, .. } if moves.iter().any(of)));
        calls.count()
    };
    let mut late = 0;
    for _ in 0..30 {
        rig.pass(10);
        if late < 2 && attempts(&rig) > late {
            late += 1;
            rig.desk_mut().place(&[Place {
                win: next,
                rect: None,
                after: Some(Surface::Dimmer(B)),
            }]);
        }
    }
    assert_eq!(late, 2);
    rig.settle();
    assert_eq!(rig.window(tall).unmanaged, None);
    assert!(rig.fake().height(tall) < rig.fake().height(next));
}

#[test]
fn a_tile_is_not_blamed_for_a_neighbour_that_hangs_over_it() {
    let (mut rig, tall, next) = one_that_reaches_over_the_next();
    let next = rig.desk_mut().open(next);
    rig.desk_mut().answers(next, false);
    rig.settle();
    rig.ask(Ask::FocusWindow(tall));
    assert_eq!(rig.window(tall).unmanaged, None);
    // Nothing gets over that one, so nothing is tried either.
    assert!(rig.position_calls_for(tall) <= 4);
    rig.desk_mut().answers(next, true);
    rig.settle();
    assert_eq!(rig.window(tall).unmanaged, None);
    assert!(rig.fake().height(tall) < rig.fake().height(next));
}

#[test]
fn nothing_is_asked_of_a_window_in_the_users_hand() {
    let (mut rig, [one, _, three, ..]) = Rig::desk();
    rig.desk_mut().grab(three, true);
    for x in [1000, 1100, 1200] {
        rig.desk_mut().moves(three, Rect::new(x, 300, 960, 520));
        rig.pass(PATIENCE);
    }
    assert_eq!(rig.position_calls_for(three), 0);
    // A tile that is let go where it was is there again, however often that is.
    rig.mouse(1000, 600);
    for _ in 0..2 * STRIKES_ {
        rig.forget_calls();
        rig.desk_mut().grab(three, true);
        rig.desk_mut().moves(three, Rect::new(900, 300, 960, 520));
        rig.pass(10);
        rig.desk_mut().grab(three, false);
        rig.settle();
        assert_eq!(rig.rect(three), Rect::new(960, 560, 960, 520));
        assert_eq!(rig.position_calls_for(three), 1);
    }
    assert_eq!(rig.window(three).unmanaged, None);

    // A floating one stays where it was dropped, on the workspace shown there.
    rig.ask(Ask::Float {
        window: one,
        on: true,
    });
    rig.forget_calls();
    rig.desk_mut().activate(one);
    rig.desk_mut().grab(one, true);
    rig.desk_mut().moves(one, Rect::new(2200, 300, 800, 600));
    rig.pass(10);
    rig.desk_mut().grab(one, false);
    rig.settle();
    assert_eq!(rig.position_calls(), 0);
    assert_eq!(rig.workspace_of(one), rig.displayed(B));
}

/// Somebody has it by its title bar, and Windows moves it: there, with the mouse at the end here.
fn drag(rig: &mut Rig, win: WinId, to: Rect, (x, y): (i32, i32)) {
    rig.desk_mut().activate(win);
    rig.desk_mut().grab(win, true);
    rig.desk_mut().moves(win, to);
    rig.pass(10);
    rig.mouse(x, y);
    rig.desk_mut().grab(win, false);
    rig.settle();
}

/// Until 27 December 2026 the others stayed where they were until it was let go, which they do not
/// with Super and the mouse.
#[test]
fn a_tile_that_windows_moves_leaves_its_room_at_once() {
    let (mut rig, [_, two, three, four, _]) = Rig::desk();
    let desk = rig.desk_mut();
    desk.activate(three);
    desk.grab(three, true);
    rig.pass(10);
    assert_eq!(rig.position_calls(), 0, "it may be to be sized");
    rig.desk_mut().moves(three, Rect::new(1010, 580, 960, 520));
    rig.pass(10);
    assert_eq!(rig.state_of(three), WindowState::Floating);
    assert_eq!(rig.position_calls_for(two), 1);
    rig.pass(10);
    assert_eq!(rig.rect(two), Rect::new(960, 40, 960, 1040));
    // Its program has made it larger for the scale of the other monitor.
    rig.desk_mut().moves(three, Rect::new(2300, 200, 1440, 780));
    rig.pass(10);
    assert_eq!(rig.workspace_of(three), "2");
    assert_eq!(rig.rect(four), Rect::new(1920, 40, 1920, 1040));
    assert_eq!(rig.position_calls_for(three), 0);
    rig.mouse(2000, 900);
    rig.desk_mut().grab(three, false);
    rig.settle();
    assert_eq!(rig.state_of(three), WindowState::Tiled);
    let now = [three, four].map(|win| rig.rect(win));
    assert_eq!(now, [1920, 2880].map(|x| Rect::new(x, 40, 960, 1040)));
}

/// A tab that is torn off, say. The others would give it room and take it back at once.
#[test]
fn a_window_that_opens_in_the_users_hand_takes_no_room_before_it_is_let_go() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    let mut torn = app("torn");
    torn.seen.rect = Rect::new(200, 100, 800, 600);
    torn.seen.moving = true;
    let torn = rig.open_app(torn);
    assert_eq!(rig.position_calls(), 0);
    rig.desk_mut().moves(torn, Rect::new(300, 150, 800, 600));
    rig.pass(10);
    assert_eq!(rig.position_calls(), 0);
    rig.mouse(500, 160);
    rig.desk_mut().grab(torn, false);
    rig.settle();
    assert_eq!(rig.state_of(torn), WindowState::Tiled);
    let left = [torn, one].map(|win| rig.rect(win));
    assert_eq!(left, [40, 560].map(|y| Rect::new(0, y, 960, 520)));
    assert_eq!(rig.rect(two), Rect::new(960, 40, 960, 520));
}

/// A key may be pressed with the button down.
#[test]
fn one_that_is_to_float_while_windows_moves_it_floats_when_it_is_let_go() {
    let (mut rig, [.., three, _, _]) = Rig::desk();
    let there = Rect::new(300, 200, 960, 520);
    rig.desk_mut().activate(three);
    rig.desk_mut().grab(three, true);
    rig.desk_mut().moves(three, there);
    rig.pass(10);
    rig.ask(Ask::Float {
        window: three,
        on: true,
    });
    rig.mouse(500, 210);
    rig.desk_mut().grab(three, false);
    rig.settle();
    assert_eq!(rig.state_of(three), WindowState::Floating);
    assert_eq!(rig.rect(three), there);
}

/// As with Super and the mouse: beside the tile that it is let go over, in the half where the mouse
/// is.
#[test]
fn a_tile_that_is_dragged_by_its_title_bar_goes_where_it_is_let_go() {
    let there = Rect::new(300, 200, 960, 520);
    let left = |y| Rect::new(0, y, 960, 520);
    let right = Rect::new(960, 40, 960, 1040);

    let (mut rig, [one, two, three, four, _]) = Rig::desk();
    drag(&mut rig, three, there, (500, 100));
    let now = [three, one, two].map(|win| rig.rect(win));
    assert_eq!(now, [left(40), left(560), right]);
    drag(&mut rig, three, there, (500, 1000));
    let now = [one, three, two].map(|win| rig.rect(win));
    assert_eq!(now, [left(40), left(560), right]);
    assert_eq!(rig.focused(), Some(three));

    // Two beside each other trade places, wherever in its half the mouse is.
    rig.ask(Ask::Close(two));
    let halves = [Rect::new(0, 40, 960, 1040), right];
    rig.ask(Ask::ToggleSplit(one));
    assert_eq!([one, three].map(|win| rig.rect(win)), halves);
    drag(&mut rig, three, there, (100, 1000));
    assert_eq!([three, one].map(|win| rig.rect(win)), halves);

    // On the other monitor, where the program has made it larger for that one's scale.
    drag(&mut rig, one, Rect::new(2300, 200, 1440, 1560), (3700, 900));
    let there = [four, one].map(|win| (rig.workspace_of(win), rig.rect(win)));
    let half = |x| ("2".to_owned(), Rect::new(x, 40, 960, 1040));
    assert_eq!(there, [half(1920), half(2880)]);
    assert_eq!(rig.view().focused_monitor, Some(B));
    // To a workspace with nothing on it.
    rig.ask(Ask::Close(three));
    drag(&mut rig, one, Rect::new(300, 200, 960, 1040), (700, 300));
    assert_eq!(rig.workspace_of(one), "1");
    assert_eq!(rig.rect(one), Rect::new(0, 40, 1920, 1040));
    assert_eq!(rig.window(one).unmanaged, None);
}

/// Sizing it by its border is no move, whatever the mouse is over by then, and sizes no tile.
#[test]
fn a_tile_that_is_sized_by_its_border_goes_back() {
    let (mut rig, [_, two, three, ..]) = Rig::desk();
    let before = rig.view();
    let sized = [
        Rect::new(800, 560, 1120, 520),
        Rect::new(960, 300, 960, 780),
        Rect::new(800, 300, 1120, 780),
        Rect::new(960, 560, 700, 300),
    ];
    for to in sized {
        drag(&mut rig, three, to, (to.x, to.y));
        assert_eq!(rig.view().windows, before.windows, "{to:?}");
        assert_eq!(rig.rect(three), Rect::new(960, 560, 960, 520));
    }
    assert_eq!(rig.rect(two), Rect::new(960, 40, 960, 520));
}

/// As with Super and the mouse, and as Windows has it with one that is maximised.
#[test]
fn a_full_window_that_is_dragged_by_its_title_bar_is_a_tile_again() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    let maximized = true;
    rig.ask(Ask::Fullscreen {
        window: one,
        maximized,
    });
    let tiles = [one, two].map(|win| rig.rect(win));
    assert_eq!(tiles[0], Rect::new(0, 40, 1920, 1040));
    drag(&mut rig, one, Rect::new(2100, 100, 1920, 1040), (3000, 300));
    assert_eq!(rig.state_of(one), WindowState::Tiled);
    assert_eq!(rig.workspace_of(one), "2");
    assert_eq!(rig.rect(one), Rect::new(2880, 40, 960, 1040));
    assert_ne!(rig.rect(two), tiles[1]);
}

#[test]
fn an_app_that_goes_fullscreen_by_itself_gets_the_monitor() {
    let (mut rig, [_, _, three, ..]) = Rig::desk();
    let tile = rig.rect(three);
    rig.desk_mut().activate(three);
    // It takes its title bar off first.
    rig.desk_mut().app(three).seen.framed = false;
    rig.desk_mut().moves(three, Rect::new(0, 0, 1920, 1080));
    rig.settle();
    assert_eq!(rig.state_of(three), WindowState::Fullscreen);
    rig.desk_mut().moves(three, tile);
    rig.settle();
    assert_eq!(rig.state_of(three), WindowState::Tiled);
    assert_eq!(rig.position_calls(), 0);
}

#[test]
fn a_maximised_app_that_goes_fullscreen_by_itself_is_maximised_again_afterwards() {
    let work = Rect::new(0, 40, 1920, 1040);
    // Windows may still call it maximised while it is fullscreen, or not.
    for stays in [true, false] {
        let (mut rig, [_, two, ..]) = Rig::desk();
        rig.press(two);
        rig.desk_mut().maximize(two, work);
        rig.settle();
        let seen = &mut rig.desk_mut().app(two).seen;
        (seen.framed, seen.maximized) = (false, stays);
        rig.desk_mut().moves(two, Rect::new(0, 0, 1920, 1080));
        rig.settle();
        assert_eq!(rig.state_of(two), WindowState::Fullscreen);
        let seen = &mut rig.desk_mut().app(two).seen;
        (seen.framed, seen.maximized) = (true, true);
        rig.desk_mut().moves(two, work);
        rig.settle();
        assert_eq!(rig.state_of(two), WindowState::Maximized);
        assert_eq!(rig.position_calls(), 0, "it has done it all");
    }
}

#[test]
fn a_window_as_big_as_the_monitor_is_a_tile_if_it_has_a_title_bar() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.desk_mut().quit(one);
    // Maximised with nothing to leave room for, or an ordinary one that is that big.
    for maximized in [true, false] {
        let mut big = app("big");
        big.seen.rect = Rect::new(0, 0, 1920, 1080);
        big.seen.maximized = maximized;
        let big = rig.open_app(big);
        assert_eq!(rig.state_of(big), WindowState::Tiled);
        assert!(!rig.desk_mut().app(big).seen.maximized);
        // Nor does it matter when it gets that big.
        rig.desk_mut().moves(big, Rect::new(0, 0, 1920, 1080));
        rig.settle();
        assert_eq!(rig.state_of(big), WindowState::Tiled);
    }
}

/// Its question is a tile, so it cannot be used under it, and the maximised window goes back.
/// The size it had is Windows' and not its own, however often that happens.
#[test]
fn a_window_that_is_maximised_beside_its_question_goes_back_each_time() {
    let mut rig = Rig::new();
    let one = rig.open("one");
    let mut question = app("question");
    (question.seen.owner, question.seen.modal) = (Some(one), true);
    let question = rig.open_app(question);
    rig.ask(Ask::Float {
        window: question,
        on: false,
    });
    let tile = Rect::new(0, 40, 960, 1040);
    assert_eq!(rig.rect(one), tile);
    for _ in 0..3 {
        rig.now += 5000;
        rig.desk_mut().activate(one);
        rig.press(one);
        rig.desk_mut().maximize(one, Rect::new(0, 40, 1920, 1040));
        rig.settle();
        assert_eq!(rig.focused(), Some(question));
        assert_eq!(rig.rect(one), tile);
        assert_eq!(rig.window(one).unmanaged, None);
    }
}

#[test]
fn the_maximise_button_maximises_and_gives_the_tile_back() {
    let (mut rig, [_, two, three, ..]) = Rig::desk();
    let tile = rig.rect(two);
    let work = Rect::new(0, 40, 1920, 1040);
    // However soon, and seen before the button is up again.
    rig.press(two);
    rig.desk_mut().maximize(two, work);
    rig.settle();
    assert_eq!(rig.state_of(two), WindowState::Maximized);
    assert_eq!(rig.position_calls(), 0, "Windows has done it all");
    rig.desk_mut().restore(two, Rect::new(300, 300, 800, 600));
    rig.settle();
    assert_eq!(rig.state_of(two), WindowState::Tiled);
    assert_eq!(rig.rect(two), tile);
    // The same by our own way out, and to another monitor.
    rig.desk_mut().maximize(two, work);
    rig.settle();
    rig.ask(Ask::LeaveFullscreen(two));
    assert_eq!(rig.state_of(two), WindowState::Tiled);
    assert_eq!(rig.rect(two), tile);
    rig.desk_mut().maximize(two, work);
    rig.settle();
    rig.ask(Ask::MoveToWorkspace {
        window: two,
        workspace: "2".into(),
    });
    assert_eq!(rig.state_of(two), WindowState::Maximized);
    assert_eq!(rig.rect(two), Rect::new(1920, 40, 1920, 1040));
    assert_eq!(rig.rect(three), Rect::new(960, 40, 960, 1040));
}

/// Restoring what it had at its last end, say, which takes a slow program seconds. What the user types
/// into it meanwhile makes it no act of theirs, and nobody tells us of keys.
#[test]
fn one_that_maximises_itself_is_a_tile_however_late() {
    let (mut rig, [one, ..]) = Rig::desk();
    let work = Rect::new(0, 40, 1920, 1040);
    // They came to it by a click.
    rig.press(one);
    let new = rig.desk_mut().open(app("new"));
    rig.step();
    rig.say(Ask::Admit(new)).unwrap();
    rig.settle();
    for after in [50, 3000] {
        rig.pass(after);
        rig.desk_mut().maximize(new, work);
        rig.settle();
        assert_eq!(rig.focused(), Some(new));
        assert_eq!(rig.state_of(new), WindowState::Tiled, "after {after} ms");
        assert!(!rig.desk_mut().app(new).seen.maximized, "after {after} ms");
    }
    // Nor one that comes back from being minimised that way.
    rig.now += CALM;
    rig.desk_mut().minimize(one);
    rig.step();
    rig.desk_mut().maximize(one, work);
    rig.settle();
    assert_eq!(rig.state_of(one), WindowState::Tiled);
}

/// It had no time for its place until it had maximised itself. Then it stands in its tile and Windows
/// still calls it maximised, and one that draws its frame itself, as a browser does, looks like it: it
/// can't be made larger, and its title bar offers to restore it (tmp-max-1226-172645).
#[test]
fn one_that_was_busy_as_it_maximised_itself_is_an_ordinary_window_in_its_tile() {
    let (mut rig, _) = Rig::desk();
    let new = rig.desk_mut().open(app("new"));
    rig.desk_mut().app(new).dawdles = true;
    rig.step();
    rig.say(Ask::Admit(new)).unwrap();
    rig.pass(50);
    rig.desk_mut().maximize(new, Rect::new(0, 40, 1920, 1040));
    rig.desk_mut().app(new).dawdles = false;
    rig.settle();
    assert_eq!(rig.state_of(new), WindowState::Tiled);
    assert_eq!(rig.rect(new).w, 480);
    assert!(!rig.desk_mut().app(new).seen.maximized);
    // One that floats is where its program puts it, and its title bar offers the way back.
    rig.ask(Ask::Float {
        window: new,
        on: true,
    });
    rig.desk_mut().maximize(new, Rect::new(0, 40, 1920, 1040));
    rig.settle();
    assert_eq!(rig.state_of(new), WindowState::Floating);
    assert!(rig.desk_mut().app(new).seen.maximized);
}

#[test]
fn a_window_is_maximised_by_the_user_when_they_pressed_on_its_title_bar_last() {
    let (mut rig, [_, two, three, ..]) = Rig::desk();
    let work = Rect::new(0, 40, 1920, 1040);
    let menu = Rect::new(900, 500, 100, 200);
    rig.desk_mut().panel_opens("menu", None, menu);
    let on_menu = (menu.x + 5, menu.y + 5);
    for (then, state) in [
        // 'Maximise' in the menu of its title bar.
        (Some(on_menu), WindowState::Maximized),
        (None, WindowState::Tiled),
        // The desk above the tiles.
        (Some((960, 10)), WindowState::Tiled),
        // Something in the window itself.
        (Some(rig.rect(two).center()), WindowState::Tiled),
    ] {
        rig.press(two);
        match then {
            Some((x, y)) => rig.press_at(x, y),
            None => rig.press(three),
        }
        rig.desk_mut().maximize(two, work);
        rig.settle();
        assert_eq!(rig.state_of(two), state, "{then:?}");
        rig.ask(Ask::LeaveFullscreen(two));
    }
}

#[test]
fn a_press_that_takes_a_window_up_is_none_on_it() {
    let (mut rig, [_, two, ..]) = Rig::desk();
    let Rect { x, y, w, .. } = rig.rect(two);
    let at = (x + w / 2, y + 2);
    // Which of the two we hear of first is Windows' affair.
    for press_first in [true, false] {
        if press_first {
            rig.press(two);
        }
        rig.say(Ask::PickUp { at, button: None }).unwrap();
        if !press_first {
            rig.press(two);
        }
        rig.settle();
        assert_eq!(rig.state_of(two), WindowState::Floating, "it is in hand");
        rig.ask(Ask::PutDown {
            button: None,
            at: Some(at),
        });
        rig.desk_mut().maximize(two, Rect::new(0, 40, 1920, 1040));
        rig.settle();
        assert_eq!(rig.state_of(two), WindowState::Tiled, "{press_first}");
    }
}

/// Until 27 December 2026 its middle jumped to the mouse, as on Hyprland. That makes a tile smaller
/// first, and ours keeps its size.
#[test]
fn what_is_taken_up_stays_under_the_mouse_where_it_was_clicked() {
    let (mut rig, [_, two, ..]) = Rig::desk();
    let mut small = app("calculator");
    small.most = (300, 200);
    rig.tiles_fill = false;
    let small = rig.open_app(small);
    assert_eq!(rig.rect(small).size(), (300, 200), "less than its tile");
    for win in [two, small] {
        let was = rig.rect(win);
        let at = (was.x + 100, was.y + 30);
        rig.ask(Ask::PickUp { at, button: None });
        assert_eq!(rig.state_of(win), WindowState::Floating);
        assert_eq!(rig.rect(win), was, "nothing has moved but a button");
        rig.mouse(at.0 + 70, at.1 + 40);
        rig.settle();
        let along = Rect::new(was.x + 70, was.y + 40, was.w, was.h);
        assert_eq!(rig.rect(win), along);
        rig.mouse(at.0, at.1);
        rig.ask(Ask::PutDown {
            button: None,
            at: Some(at),
        });
    }
    // One that is full is small first, and that spot of it may be nowhere near the mouse.
    let tile = rig.rect(two);
    rig.ask(Ask::Fullscreen {
        window: two,
        maximized: false,
    });
    let at = (1900, 1000);
    rig.ask(Ask::PickUp { at, button: None });
    let now = rig.rect(two);
    assert_eq!((now.size(), now.center()), (tile.size(), at));
}

/// Its middle is on the other one still, and the user has let go of it here.
#[test]
fn a_tile_taken_by_its_edge_goes_to_the_monitor_under_the_mouse() {
    let (mut rig, [.., four, _]) = Rig::desk();
    let was = rig.rect(four);
    let at = (was.x + 20, was.y + 300);
    rig.ask(Ask::PickUp { at, button: None });
    rig.mouse(1700, 500);
    rig.settle();
    assert!(rig.rect(four).center().0 > 1920);
    assert_eq!(&*rig.window(four).workspace, "1");
    rig.ask(Ask::PutDown {
        button: None,
        at: None,
    });
    let told = rig.window(four);
    assert_eq!((told.state, &*told.workspace), (WindowState::Tiled, "1"));
}

#[test]
fn a_game_that_opens_fullscreen_is_left_so() {
    let (mut rig, [one, ..]) = Rig::desk();
    let tile = rig.rect(one);
    let mut game = app("game");
    game.seen.rect = Rect::new(0, 0, 1920, 1080);
    (game.seen.fixed, game.seen.framed) = (true, false);
    let game = rig.open_app(game);
    assert_eq!(rig.state_of(game), WindowState::Fullscreen);
    assert_eq!(rig.position_calls_for(game), 0);
    // It covers the others, and they do not make room for it.
    rig.ask(Ask::FocusWindow(game));
    assert_eq!(rig.rect(one), tile);
}

#[test]
fn win_d_twice_costs_one_call_for_each_hidden_window() {
    let (mut rig, [.., five]) = Rig::desk();
    rig.desk_mut().show_desktop_twice();
    assert!(rig.fake().on_screen(five));
    rig.settle();
    assert_eq!(rig.position_calls(), 1);
    assert!(!rig.fake().on_screen(five));
    assert_eq!(rig.displayed(A), "1");
}

#[test]
fn chromium_is_told_once_when_a_reveal_is_complete() {
    let (mut rig, [one, ..]) = Rig::desk();
    rig.say(Ask::FocusWorkspace("3".into())).unwrap();
    rig.step();
    assert_eq!(rig.announcements(), 0, "nothing has risen yet");
    rig.settle();
    assert_eq!(rig.announcements(), 1);
    rig.ask(Ask::FocusWorkspace("1".into()));
    assert_eq!(rig.announcements(), 2);
    // Nothing comes up from under the sheet here.
    rig.ask(Ask::FocusWindow(one));
    rig.ask(Ask::FocusMonitor(B));
    assert_eq!(rig.announcements(), 2);
}

/// It went back to a place of its own until it was let go. Whoever asks something of it at
/// once takes it back, and then it is put right like any other.
#[test]
fn one_that_is_taken_back_the_moment_it_is_let_go_is_put_right() {
    let mut rig = Rig::new();
    let win = rig.open("stubborn");
    let tile = rig.rect(win);
    rig.desk_mut().app(win).stubborn = Some(Rect::new(300, 300, 700, 500));
    let mut steps = 0;
    while rig.window(win).unmanaged.is_none() {
        rig.pass(20);
        steps += 1;
        assert!(steps < 100, "it is let go");
    }
    rig.desk_mut().app(win).stubborn = None;
    rig.say(Ask::Raise {
        window: win,
        top: true,
    })
    .unwrap();
    assert_eq!(rig.window(win).unmanaged, None);
    rig.settle();
    assert_eq!(rig.rect(win), tile);
}
