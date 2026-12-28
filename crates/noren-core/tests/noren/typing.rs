//! Who has the keyboard, as everybody else reads it.

use crate::rig::{Rig, monitor};
use noren_core::{Ask, FOCUS_WINDOW, Rect, Typing, WinId, Wish};

const WHOLE: Rect = Rect::new(0, 0, 1920, 1080);

fn read(rig: &Rig) -> Typing {
    rig.noren.mind().board().read()
}

/// Whom it names, whether for itself alone, and whether the count is another one than before.
fn says(rig: &Rig, count: &mut u64) -> (u64, bool, bool) {
    let now = read(rig);
    let news = std::mem::replace(count, now.count) != now.count;
    (now.window, now.alone, news)
}

fn notices(rig: &Rig) {
    let front = rig.fake().fronts();
    rig.noren.mind().front(rig.now, &front, |_| true);
}

#[test]
fn it_names_who_has_the_keyboard_and_nobody_else() {
    let mut rig = Rig::on(vec![monitor("1", 0)]);
    let count = &mut 0;
    assert_eq!(says(&rig, count), (0, false, false));
    let [one, two] = ["one", "two"].map(|name| rig.open(name));
    assert_eq!(says(&rig, count), (two.0.into(), false, true));
    rig.settle();
    assert_eq!(says(&rig, count), (two.0.into(), false, false));

    // A popup of its own says nothing new.
    rig.desk_mut().pops_up(two);
    rig.settle();
    assert_eq!(says(&rig, count), (two.0.into(), false, false));
    rig.desk_mut().look_back();
    rig.settle();
    assert_eq!(says(&rig, count), (two.0.into(), false, false));

    rig.desk_mut().look_away();
    rig.settle();
    assert_eq!(says(&rig, count), (0, false, true));
    rig.desk_mut().look_back();
    rig.settle();
    assert_eq!(says(&rig, count), (two.0.into(), false, true));

    for (wish, alone) in [(Wish::Exclusive, true), (Wish::OnDemand, false)] {
        rig.desk_mut().panel_opens("menu", Some(wish), WHOLE);
        rig.settle();
        let menu = rig.fake().wished("menu").unwrap().handle;
        assert_eq!(says(&rig, count), (menu, alone, true));
        rig.desk_mut().panel_closes("menu");
        rig.settle();
        assert_eq!(says(&rig, count), (two.0.into(), false, true));
    }

    rig.ask(Ask::FocusWindow(one));
    assert_eq!(says(&rig, count), (one.0.into(), false, true));
    rig.ask(Ask::FocusWorkspace("7".into()));
    assert_eq!(says(&rig, count), (0, false, true));
    // When we break down nobody is to go by what was true before.
    rig.ask(Ask::FocusWorkspace("1".into()));
    assert_eq!(says(&rig, count), (one.0.into(), false, true));
    rig.noren.mind().end();
    assert_eq!(says(&rig, count), (0, false, true));
}

/// An emoji is picked from a list, and is meant for the window the user was in.
#[test]
fn it_knows_who_had_it_before_the_shells_surfaces() {
    let mut rig = Rig::on(vec![monitor("1", 0)]);
    let [one, two] = ["one", "two"].map(|name| rig.open(name));
    let says = |rig: &Rig| {
        let now = rig.noren.mind().holder();
        assert_eq!(now.typing, read(rig));
        (now.typing.window, now.surface, now.before)
    };
    let opens = |rig: &mut Rig, name, wish| {
        rig.desk_mut().panel_opens(name, Some(wish), WHOLE);
        rig.settle();
        rig.fake().wished(name).unwrap().handle
    };
    let closes = |rig: &mut Rig, name| {
        rig.desk_mut().panel_closes(name);
        rig.settle();
    };
    let [one_is, two_is] = [one, two].map(|win| u64::from(win.0));
    assert_eq!(says(&rig), (two_is, false, 0));
    let menu = opens(&mut rig, "menu", Wish::Exclusive);
    assert_eq!(says(&rig), (menu, true, two_is));
    // The menu opens the list, and a window that comes by itself changes nothing.
    let list = opens(&mut rig, "panel", Wish::Exclusive);
    closes(&mut rig, "menu");
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!(says(&rig), (list, true, two_is));
    closes(&mut rig, "panel");
    assert_eq!(says(&rig), (two_is, false, two_is));

    // Whoever comes after the list is not the one from before.
    rig.ask(Ask::FocusWindow(one));
    assert_eq!(says(&rig), (one_is, false, two_is));
    let menu = opens(&mut rig, "menu", Wish::Exclusive);
    assert_eq!(says(&rig), (menu, true, one_is));
    rig.desk_mut().quit(one);
    rig.settle();
    assert_eq!(says(&rig), (menu, true, 0));

    // Over an empty workspace there was nobody.
    closes(&mut rig, "menu");
    rig.ask(Ask::FocusWorkspace("7".into()));
    let menu = opens(&mut rig, "menu", Wish::Exclusive);
    assert_eq!(says(&rig), (menu, true, 0));
}

/// Whoever waits for a window to have the keyboard again hears of nothing else.
#[test]
fn each_change_of_it_is_told_even_when_the_desktop_is_the_same() {
    let mut rig = Rig::on(vec![monitor("1", 0)]);
    let one = rig.open("one");
    rig.open("two");
    rig.desk_mut().gap = true;
    rig.say(Ask::FocusWindow(one)).unwrap();
    rig.step();
    rig.view();
    let mut told = rig.noren.mind().holder().typing;
    assert_eq!(told.window, 0);
    while told.window != u64::from(one.0) {
        assert!(rig.pass(1).pulse || read(&rig).count == told.count);
        told = rig.noren.mind().holder().typing;
        assert!(rig.now < 1_000_000, "it never came");
    }
    assert!(!rig.pass(1).pulse);
    rig.desk_mut().look_away();
    assert!(rig.pass(1).pulse && !rig.pass(1).pulse);
}

/// No look has shown it yet. Whoever is about to close something asks Windows first.
#[test]
fn somebody_else_in_front_is_news_before_there_was_a_look() {
    type Happens = fn(&mut Rig, WinId, WinId);
    let start: Happens = |rig, _, _| rig.desk_mut().look_away();
    let other: Happens = |rig, one, _| rig.desk_mut().activate(one);
    let popup: Happens = |rig, _, two| rig.desk_mut().pops_up(two);
    let theirs: Happens = |rig, one, _| rig.desk_mut().pops_up(one);
    for (happens, news) in [(start, true), (other, true), (popup, false), (theirs, true)] {
        let mut rig = Rig::on(vec![monitor("1", 0)]);
        let [one, two] = ["one", "two"].map(|name| rig.open(name));
        let before = read(&rig);
        notices(&rig);
        assert_eq!(read(&rig), before);
        happens(&mut rig, one, two);
        assert_eq!(read(&rig), before);
        notices(&rig);
        assert_eq!(read(&rig).count != before.count, news);
        assert_ne!(read(&rig).window, if news { two.0.into() } else { 0 });
    }
}

/// From Windows' no until it is over, whether the surface has the keyboard then or not.
#[test]
fn it_says_that_windows_refuses_a_surface_for_as_long_as_that_can_change() {
    for comes in [true, false] {
        let mut rig = Rig::on(vec![monitor("1", 0)]);
        rig.open("one");
        let desk = rig.desk_mut();
        (desk.no_focus, desk.no_key) = (true, true);
        desk.panel_opens("menu", Some(Wish::Exclusive), WHOLE);
        assert!(!read(&rig).refused);
        rig.step();
        assert!(read(&rig).refused);
        rig.pass(FOCUS_WINDOW / 2);
        assert!(read(&rig).refused);
        let desk = rig.desk_mut();
        (desk.no_focus, desk.no_key) = (!comes, !comes);
        rig.settle();
        let menu = rig.fake().wished("menu").unwrap().handle;
        let now = read(&rig);
        assert_eq!((now.window == menu, now.refused), (comes, false));
    }
    // A window is waited for by the next chord, and what is typed goes where it went.
    let mut rig = Rig::on(vec![monitor("1", 0)]);
    let [one, _] = ["one", "two"].map(|name| rig.open(name));
    (rig.desk_mut().no_focus, rig.desk_mut().no_key) = (true, true);
    rig.noren
        .mind()
        .ask(rig.now, None, None, Ask::FocusWindow(one))
        .unwrap();
    rig.step();
    assert!(!read(&rig).refused);
}
