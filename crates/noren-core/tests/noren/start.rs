//! Windows that were open before Noren was. Until the config's look has come and the rules
//! have run they are left where they are, and then they are placed once.

use crate::profile::{Lines, listen};
use crate::rig::{A, B, Rig, app, monitor};
use noren_core::fake::App;
use noren_core::{Ask, Call, MonitorId, MonitorSeen, Noren, Rect, Span, Style, Surface, WinId};
use std::collections::BTreeSet;

/// How long the stand-in took to load its config on the desk this was made for.
const LOADING: u64 = 570;

/// An app of its own size, on the monitor that begins here.
fn on(x: i32, number: i32) -> App {
    let mut app = app("app");
    app.seen.rect = Rect::new(x + 100 + 20 * number, 120 + 20 * number, 900, 700);
    app
}

/// Noren has just had its first look at these.
fn start(monitors: Vec<MonitorSeen>, apps: Vec<App>) -> (Rig, Vec<WinId>) {
    let mut rig = Rig::unstarted();
    let open = |app| rig.desk_mut().open(app);
    let windows = apps.into_iter().map(open).collect();
    rig.noren.monitors(rig.now, rig.now, monitors);
    rig.step();
    (rig, windows)
}

/// Lets time go by, with a look every 10 ms.
fn wait(rig: &mut Rig, time: u64) {
    for _ in 0..time / 10 {
        rig.pass(10);
    }
}

/// The desk has its own thread, so it may do something after every request.
fn say(rig: &mut Rig, ask: Ask) {
    rig.say(ask).expect("a request that makes sense");
    rig.step();
}

fn send(rig: &mut Rig, window: WinId, workspace: &str) {
    let workspace = workspace.into();
    say(rig, Ask::MoveToWorkspace { window, workspace });
}

fn rename(rig: &mut Rig, from: &str, to: &str) {
    let (from, to) = (from.into(), to.into());
    say(rig, Ask::RenameWorkspace { from, to });
}

fn look(disabled: &[&str]) -> Ask {
    Ask::Style(Style {
        disabled: disabled.iter().map(|name| (*name).to_owned()).collect(),
        ..Style::default()
    })
}

fn three_monitors() -> Vec<MonitorSeen> {
    vec![monitor("1", 0), monitor("2", 1920), monitor("3", 3840)]
}

#[test]
fn let_in_before_the_look_they_are_placed_once_when_it_comes() {
    let apps = (0..6).map(|number| on(0, number)).collect();
    let (mut rig, windows) = start(vec![monitor("1", 0)], apps);
    let (agents, own) = windows.split_at(4);
    for win in agents {
        send(&mut rig, *win, "special:agent");
    }
    for win in &windows {
        say(&mut rig, Ask::Admit(*win));
    }
    wait(&mut rig, LOADING);
    assert_eq!(rig.fake().calls, [], "nothing is known yet");
    let since = rig.now;
    say(&mut rig, look(&[]));
    rig.step(); // Our own windows come first.
    assert_eq!(rig.position_calls(), 6, "there is nothing to wait for");
    assert_eq!(rig.now, since);
    rig.settle();
    for win in &windows {
        assert_eq!(rig.position_calls_for(*win), 1, "{win:?}");
    }
    assert!(agents.iter().all(|win| !rig.fake().on_screen(*win)));
    assert_eq!(rig.rect(own[0]), Rect::new(0, 40, 960, 1040));
    assert_eq!(rig.rect(own[1]), Rect::new(960, 40, 960, 1040));
}

#[test]
fn said_beforehand_what_keeps_painting_goes_there_with_one_call_each() {
    let apps = (0..6).map(|number| on(0, number)).collect();
    let (mut rig, windows) = start(vec![monitor("1", 0)], apps);
    say(&mut rig, look(&[]));
    for win in &windows {
        send(&mut rig, *win, "special:agent");
    }
    let workspace = "special:agent".into();
    say(
        &mut rig,
        Ask::KeepPainting {
            workspace,
            on: true,
        },
    );
    for win in &windows {
        say(&mut rig, Ask::Admit(*win));
    }
    rig.settle();
    assert_eq!(rig.position_calls(), windows.len());
    let sheet = rig.fake().height_of(Surface::Sheet(A));
    for win in &windows {
        assert!(!rig.fake().on_screen(*win));
        assert!(Some(rig.fake().height(*win)) < sheet);
    }
}

#[test]
fn let_in_after_the_renames_each_is_placed_once_on_its_own_monitor() {
    let apps = (0..6).map(|number| on(number % 3 * 1920, number)).collect();
    let (mut rig, windows) = start(three_monitors(), apps);
    wait(&mut rig, LOADING);
    say(&mut rig, look(&[]));
    for (from, to) in [("3", "21"), ("2", "11")] {
        rename(&mut rig, from, to);
    }
    assert_eq!(rig.position_calls(), 0);
    let since = rig.now;
    for win in &windows {
        say(&mut rig, Ask::Admit(*win));
    }
    assert_eq!(rig.position_calls(), 6, "there is nothing to wait for");
    assert_eq!(rig.now, since);
    rig.settle();
    for (at, win) in windows.iter().enumerate() {
        let (ws, x) = [("1", 0), ("11", 1920), ("21", 3840)][at % 3];
        assert_eq!(rig.workspace_of(*win), ws);
        assert_eq!(rig.position_calls_for(*win), 1, "{win:?}");
        let half = if at < 3 { x } else { x + 960 };
        assert_eq!(rig.rect(*win), Rect::new(half, 40, 960, 1040));
    }
}

/// Omarchy's config has taken 3.5 s to load, nearly all of it for two programs it runs. No
/// time says when it ought to be done.
#[test]
fn they_wait_for_the_look_and_the_rules_however_long_those_take() {
    // Neither has come, the look alone, both let in without it, and one that is not let in.
    for (looks, admits) in [(false, 0), (true, 0), (false, 2), (true, 1)] {
        let (mut rig, windows) = start(vec![monitor("1", 0)], vec![on(0, 0), on(0, 1)]);
        if looks {
            say(&mut rig, look(&[]));
        }
        for win in &windows[..admits] {
            say(&mut rig, Ask::Admit(*win));
        }
        wait(&mut rig, 60_000);
        // The log names those that nobody has let in by then.
        assert_eq!(rig.noren.mind().wrong().len(), windows.len() - admits);
        // They go together, or each would get another place with the next.
        assert!(!windows.iter().any(|win| rig.window(*win).placed));
        assert_eq!(rig.position_calls(), 0);
        if !looks {
            say(&mut rig, look(&[]));
        }
        for win in &windows[admits..] {
            say(&mut rig, Ask::Admit(*win));
        }
        rig.settle();
        for win in &windows {
            assert_eq!(rig.position_calls_for(*win), 1, "{looks} {admits}");
        }
        assert_eq!(rig.noren.mind().wrong(), []);
    }
}

/// One that is never let in keeps the others waiting only for as long as it is there.
#[test]
fn one_that_closes_before_it_is_let_in_is_waited_for_no_longer() {
    let (mut rig, windows) = start(vec![monitor("1", 0)], vec![on(0, 0), on(0, 1)]);
    say(&mut rig, look(&[]));
    say(&mut rig, Ask::Admit(windows[0]));
    assert_eq!(rig.position_calls(), 0);
    rig.desk_mut().quit(windows[1]);
    rig.settle();
    assert_eq!(rig.position_calls_for(windows[0]), 1);
    assert_eq!(rig.rect(windows[0]), Rect::new(0, 40, 1920, 1040));
}

#[test]
fn on_an_empty_desk_nothing_of_ours_is_there_before_the_look() {
    let (mut rig, _) = start(vec![monitor("1", 0)], Vec::new());
    wait(&mut rig, 30_000);
    assert_eq!(rig.fake().calls, []);
    assert_eq!(rig.fake().surfaces_there().len(), 0);
    say(&mut rig, look(&[]));
    rig.settle();
    assert_eq!(rig.fake().surfaces_there().len(), 4);
}

#[test]
fn a_window_that_opens_later_waits_for_none_of_those() {
    let (mut rig, windows) = start(vec![monitor("1", 0)], vec![on(0, 0)]);
    rig.pass(200);
    let new = rig.desk_mut().open(app("new"));
    rig.step();
    assert!(!rig.window(new).placed);
    say(&mut rig, Ask::Admit(new));
    assert!(rig.window(new).placed);
    rig.step(); // Our own windows come first.
    assert_eq!(rig.position_calls_for(new), 1);
    assert_eq!(rig.position_calls_for(windows[0]), 0);
}

#[test]
fn a_monitor_the_look_switches_off_is_never_used() {
    let apps = vec![on(0, 0), on(1920, 1)];
    let (mut rig, windows) = start(vec![monitor("1", 0), monitor("2", 1920)], apps);
    wait(&mut rig, LOADING);
    rig.say(look(&["Acme 2"])).unwrap();
    // The stand-in looks before the desk has done anything.
    let view = rig.view();
    let monitors: Vec<MonitorId> = view.monitors.iter().map(|m| m.id).collect();
    let workspaces: Vec<&str> = view.workspaces.iter().map(|ws| &*ws.name).collect();
    assert_eq!((monitors, workspaces), (vec![A], vec!["1"]));
    for win in &windows {
        say(&mut rig, Ask::Admit(*win));
    }
    // The desk hears the same from the monitors a little later.
    rig.noren.monitors(rig.now, rig.now, vec![monitor("1", 0)]);
    rig.settle();
    for win in &windows {
        assert_eq!(rig.workspace_of(*win), "1");
        assert_eq!(rig.position_calls_for(*win), 1);
        assert!(rig.fake().on_screen(*win));
    }
    let there = |call: &Call| match call {
        Call::Surfaces(stages) => stages.iter().any(|stage| stage.monitor == B),
        _ => false,
    };
    assert!(!rig.fake().calls.iter().any(there));
    let surfaces = rig.fake().surfaces_there();
    assert!(surfaces.contains(&Surface::Backdrop(A)) && surfaces.len() == 4);
}

#[test]
fn with_the_only_monitor_switched_off_nothing_is_touched() {
    let (mut rig, windows) = start(vec![monitor("1", 0)], vec![on(0, 0)]);
    say(&mut rig, look(&["Acme"]));
    assert_eq!(rig.view().monitors, []);
    wait(&mut rig, 30_000);
    assert_eq!(rig.view().windows, []);
    assert_eq!(rig.fake().calls, []);
    rig.noren.monitors(rig.now, rig.now, vec![monitor("9", 0)]);
    rig.settle();
    say(&mut rig, Ask::Admit(windows[0]));
    rig.settle();
    assert_eq!(rig.position_calls_for(windows[0]), 1);
}

/// A switch is on its way to another computer when we start, and its own screen goes last.
#[test]
fn a_start_while_the_monitors_change_takes_windows_in_when_there_are_some() {
    let (mut rig, windows) = start(vec![monitor("9", 0)], (0..3).map(|n| on(0, n)).collect());
    let let_in = |rig: &mut Rig| {
        for win in &windows {
            say(rig, Ask::Admit(*win));
        }
    };
    rig.noren.changing(rig.now);
    say(&mut rig, look(&[]));
    let_in(&mut rig);
    rig.noren.monitors(rig.now, rig.now, vec![]);
    for (x, win) in [0, 1920, 3840].into_iter().zip(&windows) {
        rig.desk_mut().moves(*win, on(x, 0).seen.rect);
    }
    rig.noren.monitors(rig.now, rig.now, three_monitors());
    rig.settle();
    let_in(&mut rig);
    rig.settle();
    let there = windows.iter().map(|win| rig.workspace_of(*win));
    let there: BTreeSet<String> = there.collect();
    assert_eq!(there.len(), 3, "one on each monitor: {there:?}");
}

/// The session starts as the monitors go: one is still there, then maybe none, and then there are
/// three others. Until the windows are let in the desk is not empty, it is only that nobody knows it yet.
/// So nobody has the empty desk have the keyboard, and the window that had it keeps it
/// (step4-start-away, and on three real monitors).
#[test]
fn a_start_while_the_monitors_go_leaves_the_keyboard_with_the_window_that_has_it() {
    for (none, busy) in [(true, false), (true, true), (false, false), (false, true)] {
        let (mut rig, windows) = start(vec![monitor("0", 0)], vec![on(0, 0), on(0, 1)]);
        rig.desk_mut().activate(windows[1]);
        rig.step();
        if none {
            rig.noren.monitors(rig.now, rig.now, Vec::new());
            wait(&mut rig, 3_000);
        }
        say(&mut rig, look(&[]));
        rig.noren.monitors(rig.now, rig.now, three_monitors());
        // It takes a while until somebody has the keyboard whom Windows was asked for.
        rig.desk_mut().no_focus = busy;
        wait(&mut rig, 300);
        assert_eq!(rig.focus_calls(), []);
        for win in &windows {
            say(&mut rig, Ask::Admit(*win));
        }
        rig.desk_mut().no_focus = false;
        rig.settle();
        assert_eq!(rig.focused(), Some(windows[1]), "{none} {busy}");
    }
}

/// Before they are let in the user goes to the workspace that is there, which looks empty. Once
/// they are on it it is not, whatever Windows has done about it by then.
#[test]
fn the_empty_desk_is_wished_for_only_until_there_are_windows_on_it() {
    for busy in [false, true] {
        let (mut rig, windows) = start(vec![monitor("1", 0)], vec![on(0, 0), on(0, 1)]);
        // Start is open as well.
        rig.desk_mut().look_away();
        say(&mut rig, look(&[]));
        rig.desk_mut().no_focus = busy;
        say(&mut rig, Ask::FocusWorkspace("1".into()));
        assert_eq!(rig.focus_calls().len(), 1);
        for win in &windows {
            say(&mut rig, Ask::Admit(*win));
        }
        rig.desk_mut().no_focus = false;
        rig.settle();
        assert!(rig.focused().is_some_and(|win| windows.contains(&win)));
    }
}

/// When Windows puts the windows back on their own monitors, which takes it a while after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    /// Noren has looked, and nobody has let them in.
    Early,
    /// They have been let in, and Noren has not looked again.
    LetIn,
    /// They have been given their places.
    Placed,
}

/// Three monitors come, all windows are on the main one, and then each goes home.
fn come_home(rig: &mut Rig, homes: &[(WinId, Rect)], when: Home) {
    for (number, (window, _)) in (0..).zip(homes) {
        rig.desk_mut().moves(*window, on(0, number).seen.rect);
    }
    rig.noren.monitors(rig.now, rig.now, three_monitors());
    say(rig, look(&[]));
    for at in [Home::Early, Home::LetIn, Home::Placed] {
        if at == when {
            for (window, home) in homes {
                rig.desk_mut().moves(*window, *home);
            }
        }
        match at {
            Home::Early => {
                rig.step();
                for (window, _) in homes {
                    rig.say(Ask::Admit(*window)).unwrap();
                }
            }
            Home::LetIn => drop(rig.step()),
            Home::Placed => rig.settle(),
        }
    }
}

fn homes_said(lines: &Lines) -> Vec<String> {
    let lines = lines.lock().unwrap();
    let homes = lines
        .iter()
        .filter(|(_, _, span)| matches!(span, Span::Homes(_)));
    homes.map(|(_, _, span)| span.to_string()).collect()
}

/// Seen on a real desk with three monitors: five of thirteen windows were put on the main one.
#[test]
fn windows_that_windows_puts_back_after_our_first_look_stay_where_it_puts_them() {
    // The bar comes later, and that is no change of the monitors.
    let mut without_bar = three_monitors();
    for monitor in &mut without_bar {
        monitor.work = monitor.rect;
    }
    let starts = [vec![], vec![monitor("9", 0)], without_bar];
    for (before, when) in starts
        .iter()
        .flat_map(|on| [(on, Home::Early), (on, Home::LetIn)])
    {
        let (mut rig, windows) = start(before.clone(), (0..4).map(|n| on(0, n)).collect());
        let lines = listen(&mut rig);
        let homes = [
            Rect::new(0, 40, 1920, 1040),
            Rect::new(1920, 40, 960, 1040),
            Rect::new(2880, 40, 960, 1040),
            Rect::new(3840, 40, 1920, 1040),
        ];
        let homes: Vec<(WinId, Rect)> = windows.into_iter().zip(homes).collect();
        come_home(&mut rig, &homes, when);
        let at = format!("{} {when:?}", before.len());
        let spaces = homes.iter().map(|(window, _)| rig.workspace_of(*window));
        let spaces: Vec<String> = spaces.collect();
        assert!(
            spaces[1] == spaces[2] && spaces[0] != spaces[1],
            "{at} {spaces:?}"
        );
        for (window, home) in &homes {
            assert_eq!(rig.rect(*window), *home, "{at} {window:?}");
        }
        let on = "1920x1080+0+0:1,1920x1080+1920+0:2,1920x1080+3840+0:1";
        let unsteady = before.len() < 3;
        let line = format!("homes marked=0 unmarked=4 on={on} late=3 unsteady={unsteady}");
        assert_eq!(homes_said(&lines), [line], "{at}");
    }
}

/// A rule has said where it goes, and Windows has no say in that.
#[test]
fn one_that_a_rule_has_sent_away_goes_there_wherever_windows_puts_it() {
    let (mut rig, windows) = start(vec![], vec![on(0, 0)]);
    rig.noren.monitors(rig.now, rig.now, three_monitors());
    say(&mut rig, look(&[]));
    let to = rig.displayed(MonitorId(3));
    send(&mut rig, windows[0], &to);
    rig.desk_mut().moves(windows[0], on(1920, 0).seen.rect);
    say(&mut rig, Ask::Admit(windows[0]));
    rig.settle();
    assert_eq!(rig.workspace_of(windows[0]), to);
}

/// One of us had them before, so where they belong is known, however late Windows puts them back. It
/// is what tells apart a window that its user moved while none of us was there.
#[test]
fn after_a_start_in_the_dark_a_mark_counts_for_more_than_where_the_window_is() {
    for when in [Home::Early, Home::LetIn, Home::Placed] {
        for before in [vec![], vec![monitor("9", 0)]] {
            let mut rig = Rig::on(three_monitors());
            let windows = ["one", "two", "three", "beside", "floats", "hidden"];
            let windows = windows.map(|name| rig.open(name));
            for (window, to) in windows.into_iter().zip(["1", "2", "3", "3", "3", "7"]) {
                let workspace = to.into();
                rig.ask(Ask::MoveToWorkspace { window, workspace });
            }
            let window = windows[4];
            rig.ask(Ask::Float { window, on: true });
            let is = |rig: &Rig| windows.map(|win| (rig.workspace_of(win), rig.rect(win)));
            let was = is(&rig);
            let homes: Vec<(WinId, Rect)> = windows.map(|win| (win, rig.rect(win))).into();
            let mut again = Rig::unstarted();
            again.noren = Noren::new(rig.fake().after_us());
            again.noren.monitors(again.now, again.now, before.clone());
            again.step();
            let lines = listen(&mut again);
            come_home(&mut again, &homes, when);
            let (mut now, mut was) = (is(&again), was);
            if when == Home::Placed {
                // Two put it there in the same moment, and only its monitor is known.
                (now[4].1, was[4].1) = Default::default();
            }
            assert_eq!(now, was, "{when:?} {}", before.len());
            // The four that belong on the second and the third. Where a monitor was there from the
            // first look on, they were seen at home first, so it is the other way round.
            let away = when == Home::Placed;
            let late = if away == before.is_empty() { 0 } else { 4 };
            let line = format!("homes marked=6 unmarked=0 on=none late={late} unsteady=true");
            assert_eq!(homes_said(&lines), [line], "{when:?} {}", before.len());
        }
    }
}
