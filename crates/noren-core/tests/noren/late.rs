//! Programs that answer at once and carry out what their windows are asked only later. On a
//! desk with every processor busy, 400 ms was enough for the owner's own windows to be taken
//! for fighters and to float from then on.

use crate::profile::{Lines, listen, odd};
use crate::rig::{Rig, app, monitor};
use noren_core::{Ask, Direction, Millis, Rect, WinId, WindowState};

const LATE: [Millis; 9] = [0, 50, 150, 250, 350, 450, 700, 1000, 2000];

#[test]
fn only_the_new_press_can_move_or_release_the_window_even_before_pickup() {
    for heard in [false, true] {
        let mut other = monitor("2", -1920);
        other.dpi = 144;
        let mut rig = Rig::on(vec![monitor("1", 0), other]);
        let window = rig.open("one");
        rig.ask(Ask::Float { window, on: true });
        let start = rig.rect(window);
        let at = (start.x + 100, start.y + 60);
        rig.ask(Ask::PickUp {
            at,
            button: Some(1),
        });
        rig.say(Ask::PickUp {
            at,
            button: Some(2),
        })
        .unwrap();
        if heard {
            rig.step();
        }
        rig.ask(Ask::PutDown {
            at: Some((300, 200)),
            button: Some(1),
        });
        assert_eq!(rig.noren.core().button(), Some(2));
        rig.noren.pointer_from(rig.now, None, Some((1, (200, 300))));
        assert_eq!(rig.rect(window), start);
        let there = (-1200, 450);
        rig.noren.pointer_from(rig.now, None, Some((2, there)));
        rig.settle();
        // The hook gives physical pixels. Only the grip scales on the other monitor.
        let live = rig.rect(window);
        assert_eq!((live.x, live.y), (-1350, 360));
        rig.mouse(at.0, at.1);
        rig.settle();
        assert_eq!(rig.rect(window), live);
        rig.ask(Ask::PutDown {
            at: Some(there),
            button: Some(2),
        });
        assert_eq!(rig.noren.core().in_hand(), None);
        assert_eq!(rig.rect(window), live);
    }
}

#[test]
fn a_resize_over_the_left_screen_keeps_the_opposite_corner_when_either_button_comes_up() {
    for first in [1, 2] {
        let mut other = monitor("2", -1920);
        other.dpi = 144;
        let mut rig = Rig::on(vec![monitor("1", 0), other]);
        let window = rig.open("one");
        rig.ask(Ask::Float { window, on: true });
        let start = rig.rect(window);
        let at = (start.x + 100, start.y + 60);
        rig.ask(Ask::PickUp {
            at,
            button: Some(1),
        });
        rig.ask(Ask::StartResize {
            at,
            button: Some(2),
        });
        let there = (-130, 120);
        rig.noren.pointer_from(rig.now, None, Some((2, there)));
        rig.settle();
        let live = rig.rect(window);
        assert_eq!((live.x, live.y), (-230, 60));
        assert_eq!(
            (live.right(), live.bottom()),
            (start.right(), start.bottom())
        );
        for button in [first, 3 - first] {
            let end = if button == 2 { there } else { at };
            rig.ask(Ask::PutDown {
                at: Some(end),
                button: Some(button),
            });
            assert_eq!(rig.rect(window), live);
        }
        assert_eq!(rig.noren.core().in_hand(), None);
    }
}

#[test]
fn a_resize_starting_in_the_gap_moves_only_as_far_as_the_mouse() {
    for follow in [false, true] {
        let mut rig = Rig::new();
        rig.tiles_fill = false;
        rig.style(
            noren_core::Gaps {
                between: 20,
                edges: [0; 4],
            },
            follow,
        );
        let [left, right] = ["one", "two"].map(|name| rig.open(name));
        let at = (954, 400);
        rig.ask(Ask::StartResize { at, button: None });
        rig.ask(Ask::PutDown {
            button: None,
            at: Some((984, 400)),
        });
        assert_eq!((rig.rect(left).w, rig.rect(right).x), (980, 1000));
    }
}

#[test]
fn a_slow_neighbour_gets_only_one_split_at_a_time() {
    let mut rig = Rig::new();
    let [left, right] = ["one", "two"].map(|name| rig.open(name));
    let mut late = Late::new(rig, 500, &[right]);
    let at = (900, 400);
    late.rig.say(Ask::StartResize { at, button: None }).unwrap();
    late.rig.mouse(at.0, at.1);
    late.run(0);
    for x in [930, 960, 900, 990] {
        late.rig.mouse(x, at.1);
        late.run(20);
    }
    assert_eq!(late.rig.rect(left).w, 1050);
    assert_eq!(late.rig.position_calls_for(right), 1);
    late.run(500);
    assert_eq!(late.rig.rect(right).x, 990);
    assert_eq!(late.rig.position_calls_for(right), 2);
    late.rig
        .say(Ask::PutDown {
            button: None,
            at: Some(at),
        })
        .unwrap();
    late.ends_well("back to the starting line");
    assert_eq!(late.rig.rect(right), Rect::new(960, 40, 960, 1040));
}

/// Windows each of whose calls arrives so much later, in the order they were made in.
struct Late {
    rig: Rig,
    by: Millis,
    lines: Lines,
    /// Those windows, and how many calls each had by the time that this last looked.
    wins: Vec<(WinId, usize)>,
    coming: Vec<(Millis, WinId)>,
}

impl Late {
    fn new(mut rig: Rig, by: Millis, wins: &[WinId]) -> Self {
        let lines = listen(&mut rig);
        rig.tiles_fill = false;
        rig.forget_calls();
        let mut late = Self {
            rig,
            by,
            lines,
            wins: Vec::new(),
            coming: Vec::new(),
        };
        for win in wins {
            late.slow_down(*win);
        }
        late
    }

    fn slow_down(&mut self, win: WinId) {
        self.rig.desk_mut().app(win).dawdles = true;
        self.wins.push((win, self.rig.position_calls_for(win)));
    }

    fn run(&mut self, time: Millis) {
        let until = self.rig.now + time;
        loop {
            self.rig.step();
            let at = self.rig.now + self.by;
            for (win, had) in &mut self.wins {
                let has = self.rig.position_calls_for(*win);
                let new = std::mem::replace(had, has)..has;
                self.coming.extend(new.map(|_| (at, *win)));
            }
            if self.rig.now >= until {
                return;
            }
            self.rig.now += 10;
            let here = |(at, _): &(Millis, WinId)| *at <= self.rig.now;
            let here: Vec<_> = self.coming.extract_if(.., |call| here(call)).collect();
            for (_, win) in here {
                self.rig.desk_mut().app(win).heeds += 1;
            }
        }
    }

    /// In the end every one of them is a tile and in its place, and none was held to go its
    /// own way.
    fn ends_well(&mut self, what: &str) {
        self.run(3 * self.by + 1000);
        let wanted = self.rig.noren.core().wanted().rects.clone();
        for (win, _) in &self.wins {
            let w = self.rig.window(*win);
            let what = format!("{what}, late by {}: {w:?}", self.by);
            assert_eq!((w.state, w.unmanaged), (WindowState::Tiled, None), "{what}");
            assert_eq!(Some(&self.rig.rect(*win)), wanted.get(win), "{what}");
        }
        let fought = odd(&self.lines);
        let fought = fought.iter().find(|line| line.contains("let-go"));
        assert_eq!(fought, None, "{what}, late by {}", self.by);
    }
}

fn bar(top: i32) -> Vec<noren_core::MonitorSeen> {
    let mut all = vec![monitor("1", 0), monitor("2", 1920)];
    all[0].work = Rect::new(0, top, 1920, 1080 - top);
    all
}

#[test]
fn a_late_one_stays_a_tile_when_another_opens() {
    for by in LATE {
        let mut rig = Rig::new();
        let one = rig.open("one");
        let mut late = Late::new(rig, by, &[one]);
        let two = late.rig.desk_mut().open(app("one"));
        late.slow_down(two);
        late.rig.step();
        late.rig.say(Ask::Admit(two)).unwrap();
        late.ends_well("another opens");
        assert_eq!(late.rig.rect(one), Rect::new(0, 40, 960, 1040));
        assert_eq!(late.rig.rect(two), Rect::new(960, 40, 960, 1040));
    }
}

/// The mouse is always further on when a call arrives. Where a look finds the window then is where it was
/// to be a moment ago: nobody has put it there, and it does not fight.
#[test]
fn a_late_one_is_left_where_the_mouse_ends() {
    for by in LATE {
        for floats in [true, false] {
            let mut rig = Rig::new();
            let [_, two] = ["one", "two"].map(|name| rig.open(name));
            if floats {
                rig.ask(Ask::Float {
                    window: two,
                    on: true,
                });
            }
            let mut late = Late::new(rig, by, &[two]);
            let at = late.rig.rect(two).center();
            late.rig.say(Ask::PickUp { at, button: None }).unwrap();
            for step in 1..=30 {
                late.rig.mouse(at.0 - 20 * step, at.1 - 5 * step);
                late.run(20);
            }
            late.run(3 * by + 1000);
            // A program that puts its window elsewhere meanwhile does not take it from him.
            let aside = Rect::new(2000, 100, 500, 400);
            late.rig.desk_mut().moves(two, aside);
            late.run(3 * by + 1000);
            let middle = late.rig.rect(two).center();
            assert_eq!(middle, (at.0 - 600, at.1 - 150), "{by} {floats}");
            late.rig
                .say(Ask::PutDown {
                    button: None,
                    at: None,
                })
                .unwrap();
            if floats {
                late.run(3 * by + 1000);
                assert_eq!(late.rig.rect(two).center(), middle, "{by}");
            } else {
                late.ends_well("put down");
            }
        }
    }
}

/// A look at every window for each of its places took 4 ms with a fast mouse, and there are hundreds
/// of them a second. There is one when more has to be done than to move it.
#[test]
fn a_window_in_hand_goes_along_without_a_look() {
    let mut rig = Rig::new();
    let window = rig.open("one");
    rig.ask(Ask::Float { window, on: true });
    let at = rig.rect(window).center();
    rig.ask(Ask::PickUp { at, button: None });
    rig.mouse(at.0, at.1);
    rig.settle();
    rig.forget_calls();
    for step in 1..=20 {
        assert!(!rig.mouse(at.0 - 10 * step, at.1), "somebody looks");
        assert_eq!(rig.position_calls_for(window), step as usize);
    }
    assert!(!rig.mouse(at.0 - 200, at.1), "somebody looks");
    assert_eq!(rig.position_calls_for(window), 20, "it is there");

    // On another monitor it is on another workspace too, which is the shell's to know.
    assert!(rig.mouse(at.0 + 1920, at.1));
    rig.settle();
    assert_eq!(rig.rect(window).center(), (at.0 + 1920, at.1));
    assert!(!rig.mouse(at.0 + 1900, at.1), "somebody looks");
    rig.settle();
    assert_eq!(rig.rect(window).center(), (at.0 + 1900, at.1));
}

/// Nobody waits for it, nor is it told of every place in between: it would go through them all when
/// it comes to. It ends where the user let go of it.
#[test]
fn a_window_in_hand_that_hangs_ends_where_it_was_let_go() {
    let mut rig = Rig::new();
    let window = rig.open("one");
    rig.ask(Ask::Float { window, on: true });
    let at = rig.rect(window).center();
    rig.ask(Ask::PickUp { at, button: None });
    rig.mouse(at.0 - 20, at.1);
    rig.settle();
    rig.desk_mut().answers(window, false);
    rig.forget_calls();
    for step in 2..=30 {
        rig.mouse(at.0 - 20 * step, at.1);
        rig.pass(8);
    }
    rig.say(Ask::PutDown {
        button: None,
        at: None,
    })
    .unwrap();
    rig.pass(8);
    assert_eq!(rig.position_calls_for(window), 0);
    rig.desk_mut().answers(window, true);
    rig.settle();
    assert_eq!(rig.rect(window).center(), (at.0 - 600, at.1));
}

/// What the owner saw: the old window still as wide as the screen, and both floating.
#[test]
fn a_late_one_stays_a_tile_when_a_tab_is_torn_off_it() {
    for by in LATE {
        for held in [300, 1500] {
            let mut rig = Rig::new();
            let one = rig.open("one");
            let mut late = Late::new(rig, by, &[one]);
            let mut tab = app("one");
            tab.seen.moving = true;
            let tab = late.rig.desk_mut().open(tab);
            late.slow_down(tab);
            late.rig.step();
            late.rig.say(Ask::Admit(tab)).unwrap();
            for step in 0..held / 50 {
                let at = Rect::new(200 + 10 * step, 200, 800, 600);
                late.rig.desk_mut().app(tab).seen.rect = at;
                late.run(50);
            }
            // Nothing is asked of it while the user has it in hand.
            assert_eq!(late.rig.position_calls_for(tab), 0);
            late.rig.desk_mut().app(tab).seen.moving = false;
            late.ends_well("a tab torn off");
        }
    }
}

/// It is wanted elsewhere before the first call has arrived, which then puts it where nobody
/// wants it any more. We did that and not the window. Nor is it any different for one that
/// rounds its size, as a terminal does.
#[test]
fn a_late_one_stays_a_tile_when_it_is_sent_on_meanwhile() {
    for by in LATE {
        for gap in [30, 120, 150, 250, 350, 500] {
            for (rounds, on) in [
                (false, &["2", "3"][..]),
                (true, &["2", "3"]),
                (false, &["2", "1", "2", "1", "2", "1", "2", "1", "3"]),
            ] {
                let set = |name: &str, at| monitor(name, at * 1920);
                let mut rig = Rig::on(vec![set("1", 0), set("2", 1), set("3", 2)]);
                rig.tiles_fill = false;
                let mut one = app("one");
                if rounds {
                    one.most = (1910, 1030);
                }
                let one = rig.open_app(one);
                let mut late = Late::new(rig, by, &[one]);
                for to in on {
                    let (window, workspace) = (one, (*to).into());
                    let on = Ask::MoveToWorkspace { window, workspace };
                    late.rig.say(on).unwrap();
                    late.run(gap);
                }
                late.ends_well(&format!("sent on to {on:?} every {gap}, rounds: {rounds}"));
                assert_eq!((late.rig.rect(one).x, late.rig.rect(one).y), (3840, 40));
            }
        }
    }
}

/// The monitors go away and come back before the windows have followed the first time.
#[test]
fn late_ones_stay_tiles_when_a_monitor_goes_and_comes_back() {
    for by in LATE {
        for gap in [30, 120, 250, 500] {
            let mut rig = Rig::new();
            let one = rig.open("one");
            rig.ask(Ask::FocusMonitor(crate::rig::B));
            let two = rig.open("two");
            let mut late = Late::new(rig, by, &[one, two]);
            for there in [1, 2, 1, 2] {
                let all = vec![monitor("1", 0), monitor("2", 1920)];
                let now = late.rig.now;
                let left = all.into_iter().take(there).collect();
                late.rig.noren.monitors(now, now, left);
                late.run(gap);
            }
            late.ends_well(&format!("a monitor comes and goes every {gap}"));
            assert_eq!(late.rig.rect(one), Rect::new(0, 40, 1920, 1040));
            assert_eq!(late.rig.rect(two), Rect::new(1920, 40, 1920, 1040));
            // It is put elsewhere, and then elsewhere again.
            for x in [3840, 5760] {
                let now = late.rig.now;
                let all = vec![monitor("1", 0), monitor("2", x)];
                late.rig.noren.monitors(now, now, all);
                late.run(gap);
            }
            late.ends_well(&format!("a monitor moves every {gap}"));
            assert_eq!(late.rig.rect(two), Rect::new(5760, 40, 1920, 1040));
        }
    }
}

/// The same when it is the monitors that change, again and again as at a start, and when two
/// trade places.
#[test]
fn late_ones_stay_tiles_when_the_room_changes_again_and_again() {
    for by in LATE {
        for (gap, most) in [
            (30, i32::MAX),
            (120, i32::MAX),
            (120, 1000),
            (250, i32::MAX),
            (250, 1000),
            (500, i32::MAX),
        ] {
            let desk = || {
                let mut rig = Rig::new();
                rig.tiles_fill = false;
                let wins = ["one", "two"].map(|name| {
                    let mut app = app(name);
                    app.most.1 = most;
                    rig.open_app(app)
                });
                (Late::new(rig, by, &wins), wins[1])
            };
            let (mut late, _) = desk();
            for top in [66, 40, 92, 66] {
                let now = late.rig.now;
                late.rig.noren.monitors(now, now, bar(top));
                late.run(gap);
            }
            late.ends_well(&format!("the bar changes every {gap}, at most {most} high"));

            let (mut late, two) = desk();
            for direction in [Direction::Left, Direction::Right, Direction::Left] {
                let window = two;
                let swap = Ask::MoveDirection { window, direction };
                late.rig.say(swap).unwrap();
                late.run(gap);
            }
            late.ends_well(&format!("they trade places every {gap}"));
        }
    }
}

/// And when workspaces are switched back and forth faster than they can follow.
#[test]
fn late_ones_come_and_go_with_their_workspace() {
    for by in LATE {
        for gap in [30, 120, 250, 500] {
            let mut rig = Rig::new();
            let wins = [rig.open("one"), rig.open("two")];
            let mut late = Late::new(rig, by, &wins);
            for to in ["3", "1", "3", "1", "3", "1", "3", "1", "3", "1"] {
                late.rig.say(Ask::FocusWorkspace(to.into())).unwrap();
                late.run(gap);
            }
            late.ends_well(&format!("a switch every {gap}"));
            assert!(wins.iter().all(|win| late.rig.fake().uncovered(*win)));
        }
    }
}
