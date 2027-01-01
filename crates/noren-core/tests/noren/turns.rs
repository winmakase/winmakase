//! What happens while Noren looks or places windows, which takes it a while. Another thread
//! asks for something then, or the user does something.

use crate::rig::{A, app, monitor, on_its_way};
use crate::walk::Dice;
use noren_core::fake::FakeDesk;
use noren_core::{
    Ask, Berth, Call, Desk, Focus, Foreground, Insisted, Millis, Mind, Next, Noren, Place, Sight,
    Stage, Style, Surface, Trim, UNMOVED, Under, WinId,
};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

type Then = Box<dyn FnOnce(&mut FakeDesk)>;

/// The desk in memory, with a place for something to happen.
#[derive(Default)]
struct Busy {
    desk: FakeDesk,
    /// When it has looked, and Noren has not heard yet what it saw.
    looked: Option<Then>,
    /// While windows are placed.
    placing: Option<Then>,
    /// How long that takes, and how long it has taken in this turn.
    takes: Millis,
    took: Millis,
    /// The last window that was asked for, if the test says so. No call is for another.
    newest: Option<Arc<AtomicU32>>,
}

impl Busy {
    fn check(&self, on: Focus) {
        if let Some(newest) = &self.newest {
            let newest = WinId(newest.load(SeqCst));
            assert_eq!(on, Focus::Win(newest), "something else was asked for since");
        }
    }
}

impl Desk for Busy {
    fn class_of(handle: u64) -> String {
        FakeDesk::class_of(handle)
    }

    fn seen(&mut self) -> Sight {
        self.took = 0;
        let sight = self.desk.seen();
        if let Some(then) = self.looked.take() {
            then(&mut self.desk);
        }
        sight
    }
    fn place(&mut self, moves: &[Place]) -> Vec<WinId> {
        self.took += self.takes;
        if let Some(then) = self.placing.take() {
            then(&mut self.desk);
        }
        self.desk.place(moves)
    }
    fn takes(&self, win: WinId) -> bool {
        self.desk.takes(win)
    }
    fn now(&self, turn: Millis) -> Millis {
        turn + self.took
    }
    fn focus(&mut self, on: Focus) -> bool {
        self.check(on);
        self.desk.focus(on)
    }
    fn dismiss(&mut self, window: u64) -> bool {
        self.desk.dismiss(window)
    }
    fn is_in_front(&mut self, on: Focus) -> bool {
        self.desk.is_in_front(on)
    }
    fn under(&mut self, at: Option<(i32, i32)>) -> Option<Under> {
        self.desk.under(at)
    }
    fn insist(&mut self, on: Focus) -> Option<Insisted> {
        self.desk.insist(on)
    }
    fn front_changed(&self) -> bool {
        self.desk.front_changed()
    }
    fn again(&mut self, on: Focus) -> Insisted {
        self.check(on);
        self.desk.again(on)
    }
    fn trim(&mut self, win: WinId, trim: Trim) -> Result<(), i32> {
        self.desk.trim(win, trim)
    }

    fn keep(&mut self, win: WinId, berth: &Berth) -> Result<(), i32> {
        self.desk.keep(win, berth)
    }

    fn kept(&mut self, win: WinId) -> Option<Result<Berth, u64>> {
        self.desk.kept(win)
    }
    fn close(&mut self, win: WinId) {
        self.desk.close(win);
    }
    fn point(&mut self, x: i32, y: i32) {
        self.desk.point(x, y);
    }
    fn surfaces(&mut self, stages: &[Stage]) {
        self.desk.surfaces(stages);
    }
    fn divide(&mut self, after: WinId, row: &[Surface]) {
        self.desk.divide(after, row);
    }
    fn announce(&mut self) {
        self.desk.announce();
    }
}

struct Room {
    noren: Noren<Busy>,
    now: Millis,
}

impl Deref for Room {
    type Target = FakeDesk;
    fn deref(&self) -> &FakeDesk {
        &self.noren.desk().desk
    }
}

impl DerefMut for Room {
    fn deref_mut(&mut self) -> &mut FakeDesk {
        &mut self.noren.desk_mut().desk
    }
}

impl Room {
    /// Windows 1, 2 and 3 on workspace 1 and 4 on workspace 2 of the other monitor. The third
    /// is in front.
    fn new() -> (Self, [WinId; 4]) {
        let noren = Noren::new(Busy::default());
        let mut room = Self { noren, now: 1000 };
        room.ask(Ask::Style(Style::default()));
        let monitors = vec![monitor("1", 0), monitor("2", 1920)];
        room.noren.monitors(1000, 1000, monitors);
        room.settle();
        let one = room.open("one");
        let two = room.open("two");
        let four = room.open("four");
        room.ask(Ask::MoveToWorkspace {
            window: four,
            workspace: "2".into(),
        });
        room.ask(Ask::FocusWindow(two));
        let three = room.open("three");
        room.now = 7000;
        room.calls.clear();
        (room, [one, two, three, four])
    }

    fn open(&mut self, name: &str) -> WinId {
        let win = FakeDesk::open(self, app(name));
        self.step();
        self.ask(Ask::Admit(win));
        win
    }

    fn ask(&mut self, ask: Ask) {
        self.noren.ask(self.now, None, ask).unwrap();
        self.settle();
    }

    fn mind(&self) -> Mind {
        self.noren.mind().clone()
    }

    fn step(&mut self) -> Next {
        self.noren.step(self.now)
    }

    fn settle(&mut self) {
        for _ in 0..50 {
            let next = self.step();
            match next.again {
                Some(again) => self.now = again.max(self.now),
                None if self.busy() => self.now += 10,
                None => return,
            }
        }
        panic!("it never settles: {:?}", self.calls);
    }

    /// The focus calls and what was closed, in order.
    fn moves(&self) -> Vec<Call> {
        let calls = self.calls.iter();
        let moves =
            calls.filter(|c| matches!(c, Call::Focus(_) | Call::Insist(_) | Call::Close(_)));
        moves.cloned().collect()
    }
}

fn focus(win: WinId) -> Call {
    Call::Focus(Focus::Win(win))
}

fn has(win: WinId) -> Foreground {
    Foreground::Known(Focus::Win(win))
}

/// Reproduced by a review of d60acad: the replacement had been accepted, and the window from
/// before got the keyboard.
#[test]
fn what_was_replaced_while_windows_were_placed_is_not_carried_out() {
    let (mut room, [one, .., four]) = Room::new();
    room.noren
        .ask(
            7000,
            None,
            Ask::MoveToWorkspace {
                window: four,
                workspace: "1".into(),
            },
        )
        .unwrap();
    room.noren.ask(7000, None, Ask::FocusWindow(four)).unwrap();
    let mind = room.mind();
    room.noren.desk_mut().placing = Some(Box::new(move |_| {
        mind.ask(7001, None, None, Ask::FocusWindow(one)).unwrap();
    }));
    let next = room.step();
    assert_eq!(room.moves(), [], "neither is due now");
    assert!(next.again.is_some_and(|again| again <= 7001), "{next:?}");
    room.settle();
    assert_eq!(room.moves(), [focus(one)]);
    assert_eq!(room.foreground(), has(one));
}

/// Or Windows would pick the next, and show it.
#[test]
fn what_is_to_close_waits_for_the_focus_that_was_asked_for_instead() {
    let (mut room, [one, _, three, _]) = Room::new();
    let float = Ask::Float {
        window: one,
        on: true,
    };
    room.noren.ask(7000, None, float).unwrap();
    room.noren.ask(7000, None, Ask::Close(three)).unwrap();
    let mind = room.mind();
    room.noren.desk_mut().placing = Some(Box::new(move |_| {
        mind.ask(7001, None, None, Ask::FocusWindow(one)).unwrap();
    }));
    room.step();
    assert_eq!(room.moves(), []);
    room.settle();
    assert_eq!(room.moves(), [focus(one), Call::Close(three)]);
}

/// With the numbers of the review: asked at 7002 in a turn that began at 7000. It said that
/// the focus took 18,446,744,073,709,551,614 ms, or broke down.
#[test]
fn a_look_from_before_a_request_is_no_answer_to_it() {
    let (mut room, [one, ..]) = Room::new();
    // It is in front already, and Noren does not know.
    room.activate(one);
    let held = Arc::new(());
    let (mind, holds) = (room.mind(), held.clone());
    room.noren.desk_mut().looked = Some(Box::new(move |_| {
        let held = on_its_way(&holds);
        mind.ask(7002, None, Some(held), Ask::FocusWindow(one))
            .unwrap();
    }));
    let next = room.step();
    // Windows was asked who is in front after the request, and there it is. The request
    // itself waits for a look of its own.
    assert_eq!(Arc::strong_count(&held), 1);
    assert!(next.again.is_some_and(|again| again <= 7002), "{next:?}");
    room.settle();
    assert_eq!(room.foreground(), has(one));
    assert_eq!(room.noren.mind().wrong(), []);
}

/// A look takes a while, and three of them go by in a switch. What was typed behind the
/// chord does not wait for one to end.
#[test]
fn a_hold_ends_before_a_look_and_right_after_it() {
    for comes_meanwhile in [false, true] {
        let (mut room, [one, ..]) = Room::new();
        room.slow = true;
        let held = Arc::new(());
        let hold = on_its_way(&held);
        room.mind()
            .ask(7000, None, Some(hold), Ask::FocusWindow(one))
            .unwrap();
        room.step();
        assert_eq!(Arc::strong_count(&held), 2, "nobody is in front yet");
        if !comes_meanwhile {
            room.arrives();
        }
        let holds = Arc::downgrade(&held);
        room.noren.desk_mut().looked = Some(Box::new(move |desk| {
            assert_eq!(holds.strong_count() == 2, comes_meanwhile);
            desk.arrives();
        }));
        room.step();
        assert_eq!(Arc::strong_count(&held), 1);
    }
}

/// The user goes to another window and presses a key there, all while Noren looks. What it
/// saw was the window before, which is nobody's choice against that.
#[test]
fn a_look_from_before_a_request_does_not_end_it() {
    let (mut room, [one, _, three, four]) = Room::new();
    assert_eq!(room.foreground(), has(three));
    let mind = room.mind();
    room.noren.desk_mut().looked = Some(Box::new(move |desk| {
        desk.activate(four);
        assert!(mind.front(7001, &[four.0.into()], |_| true));
        mind.ask(7002, None, None, Ask::FocusWindow(one)).unwrap();
    }));
    room.settle();
    assert_eq!(room.moves(), [focus(one)]);
    assert_eq!(room.foreground(), has(one));
}

/// Only a look can tell what a window is about that has come back from being minimised, or
/// that Windows put in front for one that is gone. It was in front when the key was pressed,
/// so nobody has picked it since.
#[test]
fn what_was_in_front_when_it_was_asked_for_does_not_end_a_request() {
    for gone in [false, true] {
        let (mut room, [one, two, three, _]) = Room::new();
        if gone {
            room.quit(three);
        } else {
            // It will not stay up, so it has been left down.
            room.app(two).sinks = usize::MAX;
            room.settle();
            room.app(two).sinks = 0;
            room.activate(two);
        }
        assert_eq!(room.foreground(), has(two));
        room.calls.clear();
        assert!(
            !room
                .noren
                .mind()
                .front(room.now, &[two.0.into()], |_| !gone)
        );
        room.noren
            .ask(room.now, None, Ask::FocusWindow(one))
            .unwrap();
        room.settle();
        assert_eq!(room.moves(), [focus(one)], "gone {gone}");
        assert_eq!(room.foreground(), has(one));
    }
}

/// Whenever in a turn somebody asks, and whatever else moves, the last word counts.
#[test]
fn the_last_one_asked_for_has_the_keyboard() {
    for seed in 1..400 {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let (mut room, windows) = Room::new();
        let (held, newest) = (Arc::new(()), Arc::new(AtomicU32::new(0)));
        room.noren.desk_mut().newest = Some(newest.clone());
        for round in 0..6 {
            room.refuses = dice.roll(3) == 0;
            room.empty_yes = dice.roll(4) == 0;
            room.key_slow = dice.roll(3) == 0;
            room.noren.desk_mut().takes = dice.roll(60);
            let mut asks = (0..3).map(|_| {
                let on = windows[dice.roll(4) as usize];
                let workspace = ["1", "2", "3"][dice.roll(3) as usize].to_owned();
                (dice.roll(3) > 0).then_some((on, workspace))
            });
            let mut last = None;
            let mut next = |mind: Mind, now: Millis| {
                let (on, workspace) = asks.next()??;
                last = Some(on);
                let (held, newest) = (held.clone(), newest.clone());
                Some(move || {
                    // It takes the window along, so that there is something to place.
                    let away = Ask::MoveToWorkspace {
                        window: on,
                        workspace,
                    };
                    mind.ask(now, None, None, away).unwrap();
                    let held = on_its_way(&held);
                    let ask = Ask::FocusWindow(on);
                    mind.ask(now, None, Some(held), ask).unwrap();
                    newest.store(on.0, SeqCst);
                })
            };
            let now = room.now;
            let first = next(room.mind(), now);
            let looked = next(room.mind(), now + 1);
            let placing = next(room.mind(), now + 2);
            if let Some(first) = first {
                first();
            }
            let busy = room.noren.desk_mut();
            busy.looked = looked.map(|ask| Box::new(move |_: &mut FakeDesk| ask()) as Then);
            busy.placing = placing.map(|ask| Box::new(move |_: &mut FakeDesk| ask()) as Then);
            let placed = |room: &Room| room.noren.desk().placing.is_none();
            room.step();
            let all = placed(&room);
            room.noren.desk_mut().placing = None;
            for _ in 0..3 {
                // A key that takes its time comes some time.
                room.noren.key(room.now);
                room.step();
            }
            room.key_slow = false;
            room.settle();
            assert_eq!(Arc::strong_count(&held), 1, "seed {seed} round {round}");
            if all && let Some(last) = last {
                assert_eq!(room.foreground(), has(last), "seed {seed} round {round}");
            }
        }
    }
}

#[test]
fn how_long_windows_has_counts_from_the_call_and_not_from_the_look() {
    let (mut room, [.., four]) = Room::new();
    room.empty_yes = true;
    room.noren
        .ask(
            7000,
            None,
            Ask::MoveToWorkspace {
                window: four,
                workspace: "1".into(),
            },
        )
        .unwrap();
    room.noren.ask(7000, None, Ask::FocusWindow(four)).unwrap();
    room.noren.desk_mut().takes = 100;
    room.step();
    assert_eq!(room.moves(), [focus(four)]);
    room.noren.desk_mut().takes = 0;
    for at in [7099, 7100 + UNMOVED - 1] {
        room.noren.step(at);
        assert_eq!(room.moves(), [focus(four)], "{at}");
    }
    room.noren.step(7100 + UNMOVED);
    assert_eq!(room.moves(), [focus(four), Call::Insist(Focus::Win(four))]);
}

/// A key of ours opens the way for whatever is asked for when it arrives, and for nothing
/// that was before.
#[test]
fn a_late_key_is_for_the_request_there_is_and_not_for_the_one_before() {
    let (mut room, [one, two, three, _]) = Room::new();
    (room.refuses, room.key_slow) = (true, true);
    room.noren.ask(7000, None, Ask::FocusWindow(one)).unwrap();
    room.step();
    room.noren.ask(7300, None, Ask::FocusWindow(two)).unwrap();
    room.noren.key(7301);
    assert_eq!(
        room.foreground(),
        has(three),
        "nobody has called for the second yet"
    );
    room.noren.step(7302);
    room.noren.key(7303);
    assert_eq!(room.foreground(), has(two));
}

/// A program's box closes. Noren looks, and before it is done Windows puts the tile beside it in
/// front and somebody asks who that is. So the look does not say who was in front before, but
/// what was known: the box, which it has just found gone. Nobody chose the tile for that
/// (noren-hypr-dialogs).
#[test]
fn a_box_that_is_gone_is_not_in_front_when_somebody_asks_during_the_look() {
    for asks in ["nothing", "who is in front", "something else"] {
        let (mut room, [one, two, ..]) = Room::new();
        let mut find = app("find");
        find.seen.owner = Some(two);
        let find = room.noren.desk_mut().desk.open(find);
        room.settle();
        room.ask(Ask::FocusWindow(one));
        room.ask(Ask::FocusWindow(find));
        assert_eq!(room.foreground(), has(find));
        room.calls.clear();
        (room.picks_late, room.no_focus) = (true, true);
        room.quit(find);
        let (mind, now) = (room.mind(), room.now);
        room.noren.desk_mut().looked = Some(Box::new(move |desk| {
            desk.activate(one);
            if asks == "who is in front" {
                let news = mind.front(now, &[one.0.into()], |_| false);
                assert!(!news, "only a look can tell");
            } else if asks == "something else" {
                let style = Ask::Style(Style::default());
                mind.ask(now, None, None, style).unwrap();
            }
        }));
        room.step();
        room.step();
        room.no_focus = false;
        room.settle();
        assert_eq!(room.foreground(), has(two), "asks {asks}");
        // Once. Whoever comes next was picked.
        room.activate(one);
        room.settle();
        assert_eq!(room.foreground(), has(one));
    }
}

/// Noren has just had the keyboard leave a window, for an empty workspace, and looks. Before it is
/// done somebody wants that window again. Who was in front at the look before is no answer to that:
/// it was the window itself, and Windows has not had it in front for a while (step4-start-away).
#[test]
fn who_was_in_front_before_is_no_answer_to_what_is_asked_during_a_look() {
    for shaken in [false, true] {
        let (mut room, [one, ..]) = Room::new();
        room.ask(Ask::FocusWindow(one));
        let (mind, now) = (room.mind(), room.now);
        let empty = Ask::FocusWorkspace("9".into());
        mind.ask(now, None, None, empty).unwrap();
        room.step();
        assert_eq!(room.foreground(), Foreground::Known(Focus::Empty(A)));
        if shaken {
            room.noren.changing(now);
        }
        room.noren.desk_mut().looked = Some(Box::new(move |_: &mut FakeDesk| {
            mind.ask(now, None, None, Ask::FocusWindow(one)).unwrap();
        }));
        room.step();
        if shaken {
            let monitors = vec![monitor("1", 0), monitor("2", 1920)];
            room.noren.monitors(now, now, monitors);
        }
        room.settle();
        assert_eq!(room.foreground(), has(one), "shaken {shaken}");
    }
}

/// The same with one that closes as soon as it has the keyboard: Windows picks another, and the one
/// that had it before was in front at the look before, and is not any more.
#[test]
fn who_was_in_front_before_does_not_have_it_when_another_has_closed_since() {
    let (mut room, [one, two, three, _]) = Room::new();
    room.ask(Ask::FocusWindow(three));
    room.ask(Ask::FocusWindow(one));
    let (mind, now) = (room.mind(), room.now);
    mind.ask(now, None, None, Ask::FocusWindow(two)).unwrap();
    room.step();
    assert_eq!(room.foreground(), has(two));
    room.quit(two);
    room.activate(three);
    room.noren.desk_mut().looked = Some(Box::new(move |_: &mut FakeDesk| {
        mind.ask(now, None, None, Ask::Style(Style::default()))
            .unwrap();
    }));
    room.settle();
    assert_eq!(room.foreground(), has(one));
}

/// When the monitors have settled, whoever Windows has put in front was nobody's choice. That holds
/// as well when somebody asks for something during the first look after it, as the stand-in does.
#[test]
fn what_windows_put_in_front_as_the_monitors_changed_is_no_choice_at_the_second_look_either() {
    for asks in [false, true] {
        let (mut room, [one, _, three, _]) = Room::new();
        room.ask(Ask::MoveToWorkspace {
            window: one,
            workspace: "9".into(),
        });
        room.ask(Ask::FocusWindow(three));
        let (mind, now) = (room.mind(), room.now);
        room.noren.changing(now);
        room.activate(one);
        let monitors = vec![monitor("1", 0), monitor("2", 1920)];
        room.noren.monitors(now, now, monitors);
        room.noren.desk_mut().looked = asks.then(|| {
            Box::new(move |_: &mut FakeDesk| {
                mind.ask(now, None, None, Ask::Style(Style::default()))
                    .unwrap();
            }) as Then
        });
        room.settle();
        assert_eq!(room.foreground(), has(three), "asks {asks}");
    }
}
