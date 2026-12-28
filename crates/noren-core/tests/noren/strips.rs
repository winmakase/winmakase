//! The room of a bar on a monitor that goes and comes back.

use crate::rig::{A, Rig, monitor};
use noren_core::{GATHER, Heard, MonitorSeen, Rect, Settling, WinId};

/// As it is when the shell has not asked for its bar's strip yet.
fn bare(name: &str, x: i32) -> MonitorSeen {
    let mut monitor = monitor(name, x);
    monitor.work = monitor.rect;
    monitor
}

fn two() -> Vec<MonitorSeen> {
    vec![monitor("1", 0), monitor("2", 1920)]
}

/// Two monitors with a bar each, and both have gone.
fn away() -> Settling {
    let mut settling = Settling::new(two());
    assert_eq!(settling.shell(0, true), None);
    settling.look(1000, Vec::new(), Heard::Screen);
    assert_eq!(settling.settled(1000 + GATHER).unwrap().set, []);
    settling
}

fn back(settling: &mut Settling, set: Vec<MonitorSeen>) -> Vec<MonitorSeen> {
    settling.look(9000, set, Heard::Screen);
    settling.settled(9000 + GATHER).unwrap().set
}

/// Each time there is something to report.
fn sees(settling: &mut Settling, now: u64, set: Vec<MonitorSeen>) -> Option<Vec<MonitorSeen>> {
    settling.look(now, set, Heard::Screen);
    settling.settled(now).map(|settled| settled.set)
}

#[test]
fn a_monitor_that_is_back_has_the_strip_it_had() {
    let mut settling = away();
    assert_eq!(
        back(&mut settling, vec![bare("1", 0), bare("2", 1920)]),
        two()
    );
    // Its bars come one by one, and there is nothing to do.
    let one = vec![bare("1", 0), monitor("2", 1920)];
    assert_eq!(sees(&mut settling, 15_000, one), None);
    assert_eq!(sees(&mut settling, 20_000, two()), None);
    assert_eq!(settling.due(), None);
}

#[test]
fn it_has_it_in_another_place_and_not_in_another_size() {
    let mut settling = away();
    let mut small = bare("2", 0);
    (small.rect.h, small.work.h) = (720, 720);
    let set = back(&mut settling, vec![small.clone(), bare("1", 1280)]);
    assert_eq!(set, [small, monitor("1", 1280)]);
}

#[test]
fn a_strip_of_another_size_is_taken_when_windows_names_it() {
    let mut settling = away();
    back(&mut settling, vec![bare("1", 0), bare("2", 1920)]);
    let mut high = two();
    high[0].work = Rect::new(0, 60, 1920, 1020);
    let now = sees(&mut settling, 15_000, high.clone());
    assert_eq!(now, Some(high.clone()));
    // And from there on whatever Windows says, as when the user hides the bar.
    high[0].work = high[0].rect;
    assert_eq!(sees(&mut settling, 16_000, high.clone()), Some(high));
}

#[test]
fn a_bar_that_is_hidden_gives_its_room_at_once() {
    let mut settling = Settling::new(two());
    settling.shell(0, true);
    let hidden = vec![bare("1", 0), monitor("2", 1920)];
    assert_eq!(sees(&mut settling, 1000, hidden.clone()), Some(hidden));
}

#[test]
fn without_a_shell_no_strip_is_waited_for() {
    let bare = || vec![bare("1", 0), bare("2", 1920)];
    // It ends after the monitors are back,
    let mut settling = away();
    back(&mut settling, bare());
    assert_eq!(settling.shell(12_000, false).unwrap().set, bare());
    // while they are away,
    let mut settling = away();
    assert_eq!(settling.shell(5000, false), None);
    assert_eq!(back(&mut settling, bare()), bare());
    // or there has never been one.
    let mut settling = Settling::new(two());
    settling.look(1000, Vec::new(), Heard::Screen);
    settling.settled(1000 + GATHER).unwrap();
    assert_eq!(back(&mut settling, bare()), bare());
}

#[test]
fn a_second_time_away_before_the_bar_is_back_forgets_nothing() {
    let mut settling = away();
    let bare = || vec![bare("1", 0), bare("2", 1920)];
    back(&mut settling, bare());
    settling.look(12_000, Vec::new(), Heard::Screen);
    settling.settled(12_000 + GATHER).unwrap();
    settling.look(20_000, bare(), Heard::Screen);
    assert_eq!(settling.settled(20_000 + GATHER).unwrap().set, two());
}

/// After its compositor had crashed the shell needed twelve seconds for all of its bars.
#[test]
fn a_bar_that_comes_while_the_monitors_settle_does_not_put_that_off() {
    let mut settling = Settling::new(Vec::new());
    settling.look(1000, vec![bare("1", 0), bare("2", 1920)], Heard::Screen);
    let half = vec![bare("1", 0), monitor("2", 1920)];
    settling.look(1000 + GATHER - 500, half.clone(), Heard::Devices);
    assert_eq!(settling.due(), Some(1000 + GATHER));
    assert_eq!(settling.settled(1000 + GATHER).unwrap().set, half);
}

/// On the desk every window went up under the bar's place at each return, and down again.
#[test]
fn no_window_is_moved_when_the_bar_comes_late() {
    let (mut rig, windows) = Rig::desk();
    let there: Vec<(WinId, Rect)> = windows.map(|win| (win, rig.rect(win))).to_vec();
    let mut settling = Settling::new(two());
    settling.shell(rig.now, true);
    rig.forget_calls();
    let bare = vec![bare("1", 0), bare("2", 1920)];
    for (set, wait) in [(Vec::new(), GATHER), (bare, GATHER), (two(), 0)] {
        if settling.look(rig.now, set, Heard::Screen) {
            rig.noren.changing(rig.now);
        }
        rig.now += wait;
        if let Some(settled) = settling.settled(rig.now) {
            rig.noren.settled(rig.now, settled);
        }
        rig.settle();
    }
    assert_eq!(rig.view().monitors[0].id, A);
    for (win, rect) in there {
        assert_eq!(rig.rect(win), rect);
        assert!(rig.position_calls_for(win) <= 1);
    }
}
