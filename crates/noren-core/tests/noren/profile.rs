//! What reaches the profile sink, and what never does.

use crate::rig::{A, B, Rig, app, monitor};
use noren_core::fake::App;
use noren_core::{
    Ask, Asked, FOCUS_WINDOW, First, Focus, Foreground, GATHER, Heard, Insisted, Key, Millis,
    PATIENCE, Press, Reason, Rect, Settling, Sink, Span, Style, UNMOVED, Wallpaper, Who, WinId,
};
use std::sync::{Arc, Mutex};

pub type Lines = Arc<Mutex<Vec<(Millis, Option<Press>, Span)>>>;

/// A sink whose clock gains 5 microseconds each time it is read.
struct Listener {
    lines: Lines,
    clock: u64,
}

impl Sink for Listener {
    fn micros(&mut self) -> u64 {
        self.clock += 5;
        self.clock
    }
    fn line(&mut self, now: Millis, press: Option<Press>, span: &Span) {
        self.lines.lock().unwrap().push((now, press, span.clone()));
    }
}

pub fn listen(rig: &mut Rig) -> Lines {
    let lines = Lines::default();
    let listener = Listener {
        lines: lines.clone(),
        clock: 5_000,
    };
    rig.noren.profile_to(Box::new(listener));
    lines
}

/// The lines that matter by being there at all.
pub fn odd(lines: &Lines) -> Vec<String> {
    let lines = lines.lock().unwrap();
    let odd = lines.iter().filter_map(|(_, _, span)| match span {
        Span::Odd(odd) => Some(odd.to_string()),
        _ => None,
    });
    odd.collect()
}

fn who(win: WinId, class: &str) -> Who {
    Who {
        win,
        class: class.into(),
    }
}

/// On 25 December 2026 it took a second program beside the log to find out who had moved a
/// window, and when.
#[test]
fn the_log_has_every_window_that_we_move_and_why() {
    let mut rig = Rig::new();
    rig.ask(Ask::FocusMonitor(A));
    let one = rig.open("one");
    let lines = listen(&mut rig);
    let moved = || -> Vec<String> {
        let lines = std::mem::take(&mut *lines.lock().unwrap());
        let moved = lines.into_iter().filter_map(|(_, _, span)| {
            let said = span.to_string().replace('"', "");
            said.starts_with("moved ").then_some(said)
        });
        moved.collect()
    };
    let (whole, left) = ("1920x1040+0+40", "960x1040+0+40");
    let two = rig.open("two");
    assert_eq!(
        moved(),
        [
            format!("moved win=1 class=one from={whole} to={left} why=Admit"),
            "moved win=2 class=two from=800x600+200+200 to=960x1040+960+40 why=Admit".into(),
        ]
    );
    rig.desk_mut().quit(two);
    rig.settle();
    let back = format!("moved win=1 class=one from={left} to={whole} why=look");
    assert_eq!(moved(), [back]);
    // It goes somewhere else by itself.
    rig.desk_mut().moves(one, Rect::new(300, 300, 700, 500));
    rig.settle();
    let again = format!("moved win=1 class=one from=700x500+300+300 to={whole} why=again");
    assert_eq!(moved(), [again]);
    let workspace = "1".into();
    rig.ask(Ask::MoveWorkspaceToMonitor {
        workspace,
        monitor: B,
    });
    let over = "to=1920x1040+1920+40 why=MoveWorkspaceToMonitor";
    assert_eq!(
        moved(),
        [format!("moved win=1 class=one from={whole} {over}")]
    );
}

/// A user saw a window as a tile that should float, and nothing in the log said why it was one.
#[test]
fn the_line_of_a_new_window_says_what_it_became_and_by_what() {
    const AGENT: &str = "special:agent";
    type Is = fn(&mut App, WinId);
    let ways: [(&str, Is, &str); 11] = [
        ("plain", |_, _| {}, "as=tile by=default down=false"),
        (
            "owned",
            |app, one| app.seen.owner = Some(one),
            "as=float by=owner down=false",
        ),
        (
            "asks",
            |app, _| app.seen.modal = true,
            "as=float by=dialog down=false",
        ),
        (
            "thin",
            |app, _| app.seen.fixed = true,
            "as=float by=frame down=false",
        ),
        ("ruled", |_, _| {}, "as=float by=rule down=false"),
        ("agent", |_, _| {}, "as=float by=workspace down=false"),
        (
            "admin",
            |app, _| app.seen.elevated = true,
            "as=not-ours by=administrator down=false",
        ),
        (
            "top",
            |app, _| app.seen.on_top = true,
            "as=not-ours by=always-on-top down=false",
        ),
        (
            "game",
            |app, _| (app.seen.rect, app.seen.framed) = (Rect::new(0, 0, 1920, 1080), false),
            "as=not-ours by=fills-the-screen down=false",
        ),
        (
            "later",
            |_, _| {},
            "as=tile by=default down=true front=\"three 3\"",
        ),
        // Start, or the notification centre, has the keyboard, and it stays there.
        (
            "beside",
            |_, _| {},
            "as=tile by=default down=false front=\"unmanaged:Menu\"",
        ),
    ];
    for (name, is, said) in ways {
        let (mut rig, [one, ..]) = Rig::desk();
        rig.ask(Ask::Style(Style {
            floating: vec![AGENT.into()],
            ..Style::default()
        }));
        let mut app = app(name);
        is(&mut app, one);
        let window = rig.desk_mut().open(app);
        rig.step();
        let workspace = AGENT.into();
        match name {
            "later" => {
                rig.desk_mut().minimize(window);
                rig.step();
            }
            "beside" => {
                rig.desk_mut().look_away();
                rig.step();
            }
            "ruled" => rig.say(Ask::Float { window, on: true }).unwrap(),
            "agent" => rig.say(Ask::MoveToWorkspace { window, workspace }).unwrap(),
            _ => {}
        }
        let lines = listen(&mut rig);
        rig.say(Ask::Admit(window)).unwrap();
        let lines = lines.lock().unwrap();
        let mut lines = lines.iter().map(|(_, _, span)| span.to_string());
        let line = lines.find(|line| line.starts_with("ask what=Admit"));
        let line = line.expect("it is let in");
        let whole = format!(" win={} class={name} {said}", window.0);
        assert!(line.ends_with(&whole), "{line}");
    }
}

#[test]
fn a_keypress_can_be_followed_to_the_last_window_in_place() {
    let (mut rig, [.., five]) = Rig::desk();
    let lines = listen(&mut rig);
    let press = Some(Press(42));
    let start = rig.now;
    let ask = Ask::FocusWorkspace("3".into());
    rig.noren.ask(start, press, ask).unwrap();
    rig.step();
    rig.now += 10;
    rig.step();
    let expected = [
        (
            start,
            Span::Ask {
                what: "FocusWorkspace",
                took_us: 5,
                moved: 0,
                // Three go down and one comes up.
                restacked: 4,
                active: Some(Rect::new(0, 0, 1920, 1080)),
                let_in: None,
            },
        ),
        (
            start,
            Span::Place {
                calls: 4,
                skipped: 0,
                took_us: 5,
            },
        ),
        (
            start + 10,
            Span::Focus {
                who: Some(who(five, "five")),
                after_ms: 10,
                agreed: true,
                asked: Asked {
                    trigger: "FocusWorkspace",
                    called_ms: Some(0),
                    call_us: Some(5),
                    ..Asked::default()
                },
            },
        ),
        (start + 10, Span::Reveal { windows: 1 }),
        (
            start + 10,
            Span::Settled {
                after_ms: 10,
                retried: 0,
                left: 0,
            },
        ),
    ];
    let expected = expected.map(|(at, span)| (at, press, span));
    assert_eq!(*lines.lock().unwrap(), expected);
}

#[test]
fn a_focus_line_says_what_it_took_to_get_there() {
    type Desk = noren_core::fake::FakeDesk;
    let key = |agreed| Insisted {
        waited_us: 1200,
        took_us: 300,
        agreed,
    };
    let ways: [(fn(&mut Desk), _, _, _, _); 5] = [
        (|_| {}, Some(1), Key::No, 0, None),
        (
            |desk| desk.refuses = true,
            Some(1),
            Key::Refused,
            1,
            Some(key(true)),
        ),
        (
            |desk| desk.empty_yes = true,
            Some(UNMOVED + 1),
            Key::Unmoved,
            1,
            Some(key(true)),
        ),
        // Windows never gives it to us. The second key comes 20 ms after the first.
        (
            |desk| desk.no_focus = true,
            None,
            Key::Refused,
            5,
            Some(key(false)),
        ),
        // Our key never arrives.
        (
            |desk| {
                desk.refuses = true;
                desk.key_lost = true;
            },
            None,
            Key::Refused,
            4,
            None,
        ),
    ];
    for (set, after_ms, key, keys, insisted) in ways {
        let (mut rig, [one, ..]) = Rig::desk();
        let lines = listen(&mut rig);
        set(rig.desk_mut());
        rig.say(Ask::FocusWindow(one)).unwrap();
        for _ in 0..=FOCUS_WINDOW {
            rig.step();
            rig.now += 1;
        }
        let expected = Span::Focus {
            who: Some(who(one, "one")),
            after_ms: after_ms.unwrap_or(FOCUS_WINDOW),
            agreed: after_ms.is_some(),
            asked: Asked {
                trigger: "FocusWindow",
                pointer_us: None,
                called_ms: Some(0),
                nobody_ms: 0,
                call_us: Some(5),
                key,
                keys,
                told: false,
                insisted,
            },
        };
        let lines = lines.lock().unwrap();
        let mut said = lines.iter().map(|(_, _, span)| span);
        let said = said.find(|span| matches!(span, Span::Focus { .. }));
        assert_eq!(said, Some(&expected));
    }
}

#[test]
fn a_pointer_crossing_is_still_named_when_the_foreground_arrives_later() {
    let (mut rig, [_, two, ..]) = Rig::desk();
    rig.mouse(100, 500);
    rig.style(Default::default(), true);
    let lines = listen(&mut rig);
    let (x, y) = rig.rect(two).center();
    rig.desk_mut().slow = true;
    rig.desk_mut().pointer = (x + 1, y);
    assert!(rig.noren.pointer_at(rig.now, Some(2_500)));
    rig.step();
    rig.step();
    rig.pass(40);
    rig.desk_mut().arrives();
    rig.step();
    let lines = lines.lock().unwrap();
    let line = lines.iter().find_map(|(_, _, span)| match span {
        Span::Focus { asked, .. } => Some(asked),
        _ => None,
    });
    let line = line.expect("a crossing");
    assert_eq!(line.trigger, "pointer");
    assert!(
        line.pointer_us
            .is_some_and(|us| (2_500..40_000).contains(&us))
    );
}

/// On lane3 a request for one program stood for up to 107 ms, and nothing said whether
/// that was us or the program.
#[test]
fn a_focus_line_says_how_long_the_program_took() {
    let (mut rig, [one, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.desk_mut().slow = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    // Something kept us before the call was made.
    rig.now += 3;
    rig.step();
    rig.step();
    rig.pass(40);
    rig.desk_mut().arrives();
    rig.step();
    let lines = lines.lock().unwrap();
    let said = lines.iter().find_map(|(_, _, span)| match span {
        Span::Focus {
            after_ms, asked, ..
        } => Some((*after_ms, asked.called_ms, asked.nobody_ms, asked.key)),
        _ => None,
    });
    assert_eq!(said, Some((43, Some(3), 40, Key::No)));
}

#[test]
fn a_focus_line_says_how_long_a_request_stood_that_gave_way() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.desk_mut().no_focus = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.now += 7;
    // The user picks another.
    rig.desk_mut().activate(two);
    rig.step();
    let lines = lines.lock().unwrap();
    let ended = lines.iter().find_map(|(_, _, span)| match span {
        Span::Focus {
            after_ms, agreed, ..
        } => Some((*after_ms, *agreed)),
        _ => None,
    });
    assert_eq!(ended, Some((7, false)));
}

#[test]
fn second_attempts_and_sleeping_windows_are_counted() {
    let mut rig = Rig::new();
    let sleeper = rig.open("sleeper");
    let lines = listen(&mut rig);
    rig.desk_mut().answers(sleeper, false);
    let mut small = app("small");
    small.most = (400, 500);
    rig.tiles_fill = false;
    rig.open_app(small);
    let has = |wanted: fn(&Span) -> bool| lines.lock().unwrap().iter().any(|(_, _, s)| wanted(s));
    assert!(has(|s| matches!(s, Span::Place { skipped: 1, .. })));
    rig.desk_mut().answers(sleeper, true);
    rig.settle();
    // The admission is the request it all follows from.
    assert!(has(
        |s| matches!(s, Span::Settled { after_ms, retried: 1, left: 0 } if *after_ms >= 2 * PATIENCE)
    ));
}

/// The requests that are said to be done, and after how long.
fn done(lines: &Lines) -> Vec<(Option<Press>, Millis)> {
    let lines = lines.lock().unwrap();
    let done = lines.iter().filter_map(|(_, press, span)| match span {
        Span::Settled { after_ms, .. } => Some((*press, *after_ms)),
        _ => None,
    });
    done.collect()
}

#[test]
fn nothing_is_settled_while_a_window_that_has_to_move_does_not_answer() {
    let (mut rig, [one, ..]) = Rig::desk();
    let lines = listen(&mut rig);
    rig.desk_mut().answers(one, false);
    let (press, start) = (Some(Press(7)), rig.now);
    let ask = Ask::FocusWorkspace("5".into());
    rig.noren.ask(rig.now, press, ask).unwrap();
    rig.step();
    for _ in 0..3 {
        rig.pass(PATIENCE);
    }
    assert_eq!(done(&lines), []);
    rig.desk_mut().answers(one, true);
    rig.step();
    rig.step();
    let after = rig.now - start;
    assert!(after >= 3 * PATIENCE);
    assert_eq!(done(&lines), [(press, after)]);
}

#[test]
fn an_intruder_and_a_window_given_up_on_are_named() {
    let (mut rig, [.., five]) = Rig::desk();
    let lines = listen(&mut rig);
    let start = rig.now;
    rig.desk_mut().raise(five);
    rig.step();
    rig.now += 10;
    rig.step();
    let line = (
        start + 10,
        None,
        Span::Intruder {
            who: who(five, "five"),
            above_ms: 10,
        },
    );
    assert!(
        lines.lock().unwrap().contains(&line),
        "{:?}",
        lines.lock().unwrap()
    );

    let mut sealed = app("sealed");
    sealed.denied = true;
    let sealed = rig.open_app(sealed);
    let (asked, found) = rig.noren.core().whereabouts(sealed);
    assert_eq!((asked, found), (None, Some(rig.rect(sealed))));
    let gave_up = Span::GaveUp {
        who: who(sealed, "sealed"),
        why: Reason::Elevated,
        asked: Some(noren_core::Rect::new(1440, 560, 480, 520)),
        found,
    };
    let said = lines.lock().unwrap();
    let said: Vec<_> = said.iter().map(|(_, _, span)| span).collect();
    assert!(said.contains(&&gave_up), "{said:#?}");
}

#[test]
fn a_monitor_change_is_timed_from_its_first_sign() {
    let (mut rig, _) = Rig::desk();
    let lines = listen(&mut rig);
    let began = rig.now - 400;
    let mut settling = Settling::new(vec![monitor("1", 0), monitor("2", 1920)]);
    let (one, mut cut) = (vec![monitor("1", 0)], vec![monitor("1", 0)]);
    cut[0].work.h -= 40;
    // One goes and the other's taskbar with it. Windows says so twice more, and 290 ms after
    // the first word the taskbar is back.
    settling.look(began, cut.clone(), Heard::Screen);
    settling.look(began + 40, cut.clone(), Heard::Screen);
    settling.look(began + 60, cut, Heard::Screen);
    settling.look(began + 290, one, Heard::Nothing);
    let settled = settling.settled(began + 290 + GATHER).unwrap();
    rig.now = began + 290 + GATHER;
    rig.noren.settled(rig.now, settled);
    rig.settle();
    let lines = lines.lock().unwrap();
    let changes = lines.iter().filter_map(|(_, _, span)| match span {
        Span::Monitors {
            count,
            settled_ms,
            rebuilt_ms,
            look_us,
            act_us,
            news,
            ..
        } => Some(((*count, *settled_ms, *rebuilt_ms), *news, *look_us, *act_us)),
        _ => None,
    });
    let changes: Vec<_> = changes.collect();
    assert_eq!(changes.len(), 1);
    let (change, news, look_us, act_us) = changes[0];
    let took = 290 + GATHER;
    assert_eq!(change, (1, took, took));
    let said = (news.sets, news.places, news.words, news.quiet_ms);
    assert_eq!(said, (1, 1, 2, 230));
    assert!(look_us > 0 && act_us > 0, "{look_us} {act_us}");
}

/// On a real desk it took a second, and no number in the log said so.
#[test]
fn the_turn_that_finds_monitors_changing_is_timed_by_itself() {
    let play = |turns| {
        let (mut rig, _) = Rig::desk();
        let lines = listen(&mut rig);
        let since = rig.now;
        rig.noren.changing(since).list_us = 5000;
        for _ in 0..turns {
            rig.step();
        }
        for at in [0, 1920] {
            let set = vec![monitor("1", at)];
            rig.noren.monitors(rig.now, since, set);
            rig.settle();
        }
        let lines = lines.lock().unwrap();
        let firsts = lines.iter().filter_map(|(_, _, span)| match span {
            Span::Monitors { first, .. } => Some(*first),
            _ => None,
        });
        firsts.collect::<Vec<_>>()
    };
    let said = play(1);
    assert_eq!(play(4), said, "it is over when the next one begins");
    let First {
        turn_us,
        list_us,
        look_us,
    } = said[0];
    assert_eq!(list_us, 5000);
    assert!(look_us > 0 && turn_us > list_us + look_us, "{said:?}");
    assert_eq!(said[1..], [First::default()], "nobody was waited for");
}

/// Five seconds of it were eleven hundred lines. How it feels is one number: how long the mouse was
/// ahead at most, and not how long the window was still because the mouse was.
#[test]
fn a_window_that_is_taken_along_has_one_line_for_all_of_its_places() {
    let mut rig = Rig::new();
    let [one, two] = ["one", "two"].map(|name| rig.open(name));
    let at = rig.rect(two).center();
    let lines = listen(&mut rig);
    rig.ask(Ask::PickUp { at, button: None });
    for step in 1..=20 {
        rig.mouse(at.0 - 10 * step, at.1);
        // Each place is seen before the next.
        rig.pass(3);
        rig.pass(3);
    }
    // He pushes on where it goes no further.
    for _ in 0..100 {
        rig.mouse(at.0 - 200, at.1);
        rig.pass(3);
    }
    rig.mouse(at.0 - 210, at.1);
    rig.pass(3);
    let said = |lines: &Lines| {
        let lines = lines.lock().unwrap();
        lines
            .iter()
            .map(|(.., span)| span.clone())
            .collect::<Vec<_>>()
    };
    let moved = |span: &Span| matches!(span, Span::Moved { who, .. } if who.win == two);
    let so_far = said(&lines);
    assert!(!so_far.iter().any(moved), "{so_far:?}");
    let places = |span: &&Span| matches!(span, Span::Place { .. });
    assert_eq!(so_far.iter().filter(places).count(), 1, "the other tile's");

    lines.lock().unwrap().clear();
    rig.ask(Ask::PutDown {
        button: None,
        at: None,
    });
    let said = said(&lines);
    let carried: Vec<_> = said
        .iter()
        .filter_map(|span| match span {
            Span::Carried {
                who,
                places,
                late_us,
                mean_us,
                ..
            } => Some((who.clone(), *places, *late_us, *mean_us)),
            _ => None,
        })
        .collect();
    let [(who, places, late_us, mean_us)] = &carried[..] else {
        panic!("{said:?}");
    };
    // It was taken up at its middle, so that moved nothing.
    assert_eq!((who.win, *places), (two, 21));
    // The clock here goes on by 5 each time it is read.
    assert!((5..500).contains(late_us), "{late_us}");
    assert!((5..=*late_us).contains(mean_us), "{mean_us} of {late_us}");
    // Where it was put is a move like any other, and so is that of the one beside it.
    assert!(said.iter().any(moved), "{said:?}");
    assert_ne!(rig.rect(one), rig.rect(two));
}

/// A request at such a moment has waited 30 to 49 ms on a desk with three monitors, and in no lane.
#[test]
fn the_turn_that_takes_a_window_onto_another_monitor_has_a_line_of_its_own() {
    let mut rig = Rig::new();
    let win = rig.open("one");
    let at = rig.rect(win).center();
    let lines = listen(&mut rig);
    rig.ask(Ask::PickUp { at, button: None });
    for x in [at.0 + 100, 1900, 1940, 2200, 2400] {
        rig.mouse(x, at.1);
        rig.pass(3);
    }
    rig.ask(Ask::PutDown {
        button: None,
        at: None,
    });
    let lines = lines.lock().unwrap();
    let crossed: Vec<_> = lines
        .iter()
        .filter_map(|(.., span)| match span {
            Span::Crossed {
                took_us,
                look_us,
                place_us,
            } => Some((*took_us, *look_us, *place_us)),
            _ => None,
        })
        .collect();
    let [(took_us, look_us, place_us)] = crossed[..] else {
        panic!("{crossed:?}");
    };
    assert!(look_us > 0 && place_us > 0 && took_us >= look_us + place_us);
}

/// Without it nobody could tell why an empty workspace is a plain colour.
#[test]
fn it_says_which_monitors_have_a_wallpaper_when_that_changes_and_never_else() {
    let (left, right) = (Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 1920, 1080));
    let is = |marked, shown: &[Rect], plain: &[Rect]| Wallpaper {
        marked,
        shown: shown.to_vec(),
        plain: plain.to_vec(),
    };
    let (mut rig, _) = Rig::desk();
    rig.desk_mut().wallpaper = Some(is(0, &[], &[left, right]));
    let lines = listen(&mut rig);
    let said = |rig: &mut Rig| {
        let win = rig.open("something else");
        rig.desk_mut().quit(win);
        rig.settle();
        let lines = std::mem::take(&mut *lines.lock().unwrap());
        let papers = lines.into_iter().filter_map(|(_, _, span)| match span {
            Span::Wallpaper(_) => Some(span.to_string()),
            _ => None,
        });
        papers.collect::<Vec<_>>()
    };
    let (l, r) = ("1920x1080+0+0", "1920x1080+1920+0");
    let line = |marked, shown: &str, plain: &str| {
        vec![format!(
            "wallpaper marked={marked} shown={shown} plain={plain}"
        )]
    };
    assert_eq!(said(&mut rig), line(0, "none", &format!("{l},{r}")));
    assert!(said(&mut rig).is_empty());
    // The shell comes, one of its windows goes, and then all of it.
    let steps = [
        (
            is(2, &[left, right], &[]),
            line(2, &format!("{l},{r}"), "none"),
        ),
        (is(2, &[left], &[right]), line(2, l, r)),
        (
            is(0, &[], &[left, right]),
            line(0, "none", &format!("{l},{r}")),
        ),
    ];
    for (now, expected) in steps {
        rig.desk_mut().wallpaper = Some(now);
        assert_eq!(said(&mut rig), expected);
        assert!(said(&mut rig).is_empty());
    }
    // One of ours lies over all monitors while they change, and that is no news.
    let since = rig.now;
    rig.noren.changing(since);
    rig.desk_mut().wallpaper = Some(is(1, &[], &[left]));
    rig.step();
    rig.desk_mut().wallpaper = Some(is(0, &[], &[left, right]));
    let both = vec![monitor("1", 0), monitor("2", 1920)];
    rig.noren.monitors(rig.now, since, both);
    assert!(said(&mut rig).is_empty());
}

/// How often a word is left on a window is to be seen, and a window that takes none is said
/// once.
#[test]
fn it_says_what_was_left_on_windows() {
    let (mut rig, _) = Rig::desk();
    let lines = listen(&mut rig);
    let said = || {
        let lines = std::mem::take(&mut *lines.lock().unwrap());
        let about = lines.into_iter().filter_map(|(_, _, span)| match span {
            Span::Kept { windows, .. } => Some(format!("{windows}")),
            Span::NotKept { .. } => Some(span.to_string()),
            _ => None,
        });
        about.collect::<Vec<_>>()
    };
    rig.open("another");
    assert_eq!(said(), ["2"], "it and the one whose tile it shares");
    let mut full = app("full");
    full.takes_none = true;
    let full = rig.open_app(full);
    let refused = format!("not-kept win={} class=\"full\" error=0x0000000e", full.0);
    assert_eq!(said(), ["2".to_owned(), refused]);
    rig.ask(Ask::ToggleSplit(full));
    assert_eq!(said(), ["1"], "the other, and that one is not tried again");
}

#[test]
fn at_rest_there_is_nothing_to_say_and_the_sum_comes_at_the_end() {
    let (mut rig, _) = Rig::desk();
    let lines = listen(&mut rig);
    rig.pass(600_000);
    assert_eq!(*lines.lock().unwrap(), []);
    rig.noren.sum_up(rig.now);
    assert_eq!(
        *lines.lock().unwrap(),
        [(
            rig.now,
            None,
            Span::Sum {
                calls: 0,
                as_before: 0
            }
        )]
    );
}

/// Positions are fine. Titles and typed keys never.
#[test]
fn a_title_reaches_the_stand_in_and_not_the_profile() {
    const TITLE: &str = "Payslip-December";
    let mut rig = Rig::new();
    let lines = listen(&mut rig);
    let mut pushy = app("mail").titled(TITLE);
    pushy.denied = true;
    rig.open_app(pushy);
    let win = rig.open_app(app("mail").titled(TITLE));
    assert_eq!(rig.window(win).title.as_str(), TITLE);
    rig.ask(Ask::FocusWorkspace("5".into()));
    rig.desk_mut().raise(win);
    rig.settle();
    rig.ask(Ask::FocusWindow(win));
    rig.ask(Ask::Close(win));
    rig.pass(60_000);

    // Every kind of line that names a window has been written about these two.
    let written: Vec<String> = {
        let lines = lines.lock().unwrap();
        let lines = lines.iter();
        lines
            .map(|(_, _, span)| format!("{span} {span:?}"))
            .collect()
    };
    for kind in ["focus win=", "intruder win=", "gave-up win="] {
        assert!(written.iter().any(|line| line.starts_with(kind)), "{kind}");
    }
    for text in &written {
        assert!(!text.contains(TITLE) && !text.contains("Payslip"), "{text}");
    }
    // Nor by way of a debug print of what goes in and comes out.
    let view = format!("{:?} {:?}", rig.view(), rig.noren.core());
    assert!(!view.contains(TITLE));
    assert_eq!(rig.view().focused_monitor, Some(A));
    assert_ne!(rig.fake().foreground(), Foreground::Known(Focus::Win(win)));
}
