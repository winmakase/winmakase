//! Windows' own desktops. The user goes to another one by accident, and Windows hides
//! every window at once. Noren does not tile there, but nothing he had may be lost.

use crate::edges::{ACTIVE, look};
use crate::rig::{Rig, app};
use noren_core::{Ask, Berth, Call, Direction, Focus, Rect, Style, WinId, WindowState};

/// Five windows on three workspaces of two monitors, one that floats, one that is
/// minimised, one that will not have the size of its tile, one that will not stay in it, one
/// that belongs to another and one that is always on top.
fn everything() -> (Rig, Vec<WinId>) {
    let (mut rig, five) = Rig::desk();
    rig.ask(Ask::Style(Style {
        follow_mouse: true,
        ..look()
    }));
    rig.tiles_fill = false;
    let mut all = five.to_vec();
    let mut small = app("small");
    small.most = (400, 500);
    all.push(rig.open_app(small));
    let mut stays = app("stays");
    stays.stubborn = Some(STAYS);
    all.push(rig.open_app(stays));
    let mut pinned = app("pinned");
    pinned.seen.rect = PINNED;
    pinned.seen.on_top = true;
    all.push(rig.open_app(pinned));
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(five[1]);
    all.push(rig.open_app(dialog));
    let floats = rig.open("floats");
    rig.ask(Ask::Float {
        window: floats,
        on: true,
    });
    let (x, y) = (333, 222);
    let window = floats;
    rig.ask(Ask::MoveTo { window, x, y });
    all.push(floats);
    let minimised = rig.open("minimised");
    rig.desk_mut().minimize(minimised);
    rig.settle();
    all.push(minimised);
    // The one on top of all has the keyboard, as Windows puts whoever gets it back on top.
    rig.ask(Ask::FocusWindow(floats));
    rig.forget_calls();
    (rig, all)
}

const STAYS: Rect = Rect {
    x: 300,
    y: 300,
    w: 700,
    h: 500,
};
const PINNED: Rect = Rect {
    x: 1500,
    y: 800,
    w: 200,
    h: 100,
};

type Told = Vec<(WinId, String, WindowState, Rect, Rect)>;

/// Of every window what Noren says of it, and where it is.
fn told(rig: &Rig) -> Told {
    let windows = rig.view().windows.into_iter();
    let all = windows.map(|w| (w.win, w.workspace, w.state, w.rect, rig.rect(w.win)));
    all.collect()
}

fn named(rig: &Rig, class: &str) -> WinId {
    let mut windows = rig.view().windows.into_iter();
    windows
        .find(|w| *w.class == *class)
        .expect("it is open")
        .win
}

fn left(rig: &mut Rig, all: &[WinId]) -> Vec<Option<Result<Berth, u64>>> {
    let left = all.iter().map(|win| rig.desk_mut().app(*win).left.clone());
    left.collect()
}

/// Windows hides them within half a millisecond, one after another, so a look can fall in
/// between. The last case is one window that is sent to another desktop by itself.
#[test]
fn another_desktop_and_back_takes_no_call_and_leaves_every_word_as_it_was() {
    let (_, all) = everything();
    let halves: Vec<Vec<WinId>> = (0..=all.len()).map(|n| all[..n].to_vec()).collect();
    for first in halves.into_iter().chain([vec![all[1]]]) {
        let (mut rig, all) = everything();
        let (told_before, left_before) = (told(&rig), left(&mut rig, &all));
        assert!(left_before.iter().flatten().count() >= 8, "words are left");
        let focused = rig.focused();
        for frozen in [&first, &all, &first, &vec![]] {
            for win in &all {
                rig.desk_mut().app(*win).seen.frozen = frozen.contains(win);
            }
            if frozen.is_empty() {
                rig.desk_mut().come_back();
            } else if frozen.len() == all.len() {
                rig.desk_mut().leave();
            }
            rig.settle();
            assert_eq!(told(&rig), told_before, "{frozen:?} are hidden");
            assert_eq!(left(&mut rig, &all), left_before, "{frozen:?} are hidden");
        }
        assert_eq!(rig.fake().calls, [], "first {first:?}");
        assert_eq!(rig.focused(), focused);
    }
}

/// What is asked for there reaches no window that has stayed behind, and least of all closes
/// it. Nor does the mouse, or Windows would take him back.
#[test]
fn nobody_closes_or_picks_a_window_they_cannot_see() {
    let (mut rig, all) = everything();
    rig.desk_mut().leave();
    rig.settle();
    assert_eq!(rig.focused(), None, "nothing has the keyboard there");
    let left_before = left(&mut rig, &all);
    for ask in [
        Ask::Close(all[0]),
        Ask::FocusWindow(all[1]),
        Ask::FocusDirection(Direction::Right),
        Ask::FocusWorkspace("3".into()),
        Ask::Raise {
            window: all[2],
            top: true,
        },
    ] {
        rig.ask(ask);
    }
    for (x, y) in [
        (10, 10),
        (1000, 500),
        (PINNED.x + 9, PINNED.y + 9),
        (2500, 500),
    ] {
        rig.mouse(x, y);
        rig.settle();
    }
    let picks = |call: &Call| matches!(call, Call::Focus(Focus::Win(_)) | Call::Close(_));
    assert!(
        !rig.fake().calls.iter().any(picks),
        "{:?}",
        rig.fake().calls
    );
    assert_eq!(rig.position_calls(), 0);
    assert_eq!(left(&mut rig, &all), left_before);
    // Back again, the workspace he asked for is there with its window.
    rig.desk_mut().come_back();
    rig.settle();
    assert_eq!(rig.view().windows.len(), all.len(), "none is closed");
    assert!(told(&rig).iter().all(|(win, ..)| all.contains(win)));
}

/// One is opened there and closed again. That is all that is asked of any window.
#[test]
fn what_is_opened_and_closed_there_changes_nothing_here() {
    let (mut rig, all) = everything();
    let (told_before, left_before) = (told(&rig), left(&mut rig, &all));
    let places: Vec<Rect> = all.iter().map(|win| rig.rect(*win)).collect();
    rig.desk_mut().leave();
    rig.settle();
    let new = rig.open("new");
    for (win, place) in all.iter().zip(&places) {
        assert_eq!(rig.position_calls_for(*win), 0);
        assert_eq!(rig.rect(*win), *place);
    }
    assert_eq!(left(&mut rig, &all), left_before);
    // The line around the one that was in front here stays as it is, too.
    let edges = &rig.fake().edges;
    let lit = edges.iter().filter(|(_, (line, _))| *line == ACTIVE);
    let lit: Vec<WinId> = lit.map(|(win, _)| *win).collect();
    assert_eq!(lit, [named(&rig, "floats"), new]);
    rig.desk_mut().quit(new);
    rig.settle();
    assert_eq!(rig.focused(), None, "nothing is left there");
    rig.desk_mut().come_back();
    rig.settle();
    // For Windows one of ours has the keyboard, and stays with it.
    assert_eq!(rig.focused(), Some(named(&rig, "floats")));
    assert_eq!(told(&rig), told_before);
    assert_eq!(left(&mut rig, &all), left_before);
    let asked: usize = all.iter().map(|win| rig.position_calls_for(*win)).sum();
    assert_eq!(asked, 0);
}

/// Where Windows has moved it meanwhile is not where the user put it.
#[test]
fn one_that_windows_moved_meanwhile_is_put_back() {
    let (mut rig, all) = everything();
    let before = told(&rig);
    let floats = named(&rig, "floats");
    rig.desk_mut().leave();
    rig.settle();
    for (win, x) in [(floats, 1000), (all[0], 40)] {
        let rect = rig.rect(win);
        rig.desk_mut().moves(win, Rect { x, ..rect });
    }
    rig.settle();
    assert_eq!(rig.position_calls(), 0, "not while he is away");
    rig.desk_mut().come_back();
    rig.settle();
    assert_eq!(told(&rig), before);
}
