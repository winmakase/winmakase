//! What Omarchy's chords do to the windows, from the key to where they are, through the
//! stand-in, Omarchy's workspaces for each monitor, and Noren. The Sandbox scenario hypr goes
//! the same way once, on one monitor. Here it is gone on each of three as well.

use crate::rig::{app, handle, monitor};
use crate::start::{Start, in_front};
use noren_core::fake::FakeDesk;
use noren_core::{MonitorSeen, Rect, WinId, WindowState, Wish};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use winmakase_hypr::met::Moment;

/// Omarchy's own binds, a key deliberately bound to nothing, and two rules.
const BINDS: &str = r#"
dofile(omarchy .. "/bindings/tiling.lua")
dofile(omarchy .. "/bindings/clipboard.lua")
hl.bind("SUPER + CTRL + SHIFT + F9", hl.dsp.no_op())
hl.window_rule({ match = { class = "^mail$" }, workspace = "3" })
hl.window_rule({ match = { class = "^notes$" }, workspace = "3 silent" })
"#;

const ONE: WinId = WinId(1);
const TWO: WinId = WinId(2);

struct Desk {
    start: Start,
    on: MonitorSeen,
    /// The first workspace of that monitor, less one.
    block: usize,
}

impl Desk {
    /// Both windows on this one of so many monitors, side by side, and the second in front.
    fn new(test: &str, monitors: i32, on: i32) -> Self {
        let set: Vec<MonitorSeen> = (1..=monitors).map(|n| monitor(n, 96)).collect();
        let x = set[on as usize - 1].rect.x;
        let name = format!("chords-{test}-{monitors}-{on}");
        let mut start = Start::new(&name, BINDS, set.clone(), &[(x, false), (x, false)]);
        start.settle();
        let shown = start.desk.borrow().view().monitors[on as usize - 1]
            .displayed
            .clone();
        Self {
            start,
            on: set[on as usize - 1].clone(),
            block: shown.parse::<usize>().unwrap() - 1,
        }
    }

    fn press(&mut self, keys: &str) {
        self.press_while(keys, |_| ());
    }

    fn desk<T>(&mut self, does: impl FnOnce(&mut FakeDesk) -> T) -> T {
        does(self.start.desk.borrow_mut().desk_mut())
    }

    fn is_open(&self, win: WinId) -> bool {
        self.start.desk.borrow().desk().is_open(win)
    }

    /// With this happening between the key and its turn.
    fn press_while(&mut self, keys: &str, does: impl FnOnce(&mut Self)) {
        let front = self.start.pressed();
        does(self);
        let chord = winmakase_hypr::keys::parse(keys);
        let id = {
            let core = self.start.server.core.borrow();
            let bind = core.binds.iter().find(|bind| bind.chord.same(&chord));
            bind.expect(keys).id
        };
        self.start.server.key(id, true, Some(front));
        self.start.settle();
    }

    fn front(&self) -> Option<WinId> {
        in_front(&self.start.desk.borrow())
    }

    fn rect(&self, win: WinId) -> Rect {
        self.start.desk.borrow().desk().rect(win)
    }

    fn is_seen(&self, win: WinId) -> bool {
        self.start.desk.borrow().desk().on_screen(win)
    }

    fn state(&self, win: WinId) -> WindowState {
        self.start.desk.borrow().view().windows[win.0 as usize - 1].state
    }

    /// The workspace on show there, by its number on the keyboard.
    fn shown(&self) -> usize {
        let view = self.start.desk.borrow().view();
        let there = view.monitors.iter().find(|m| m.rect == self.on.rect);
        there.unwrap().displayed.parse::<usize>().unwrap() - self.block
    }
}

/// One monitor, and the windows on each of three. Tests run side by side, so each has files
/// of its own.
fn desks(test: &str) -> impl Iterator<Item = Desk> {
    [(1, 1), (3, 1), (3, 2), (3, 3)]
        .into_iter()
        .map(|(monitors, on)| {
            println!("{monitors} monitors, the windows on number {on}");
            let desk = Desk::new(test, monitors, on);
            assert_eq!((desk.shown(), desk.block), (1, 10 * (on as usize - 1)));
            assert_eq!(desk.front(), Some(TWO));
            desk
        })
}

/// Omarchy presses Ctrl and V, and lets go of them 50 ms later. One of us that is killed in between
/// would leave them down, and so would an administrator's window that is in front by then.
#[test]
fn a_paste_is_pressed_and_let_go_of_in_one() {
    use winmakase_hypr::keys::CTRL;
    let mut desk = Desk::new("paste", 1, 1);
    desk.press("SUPER + V");
    while (desk.start.server.core.borrow().timers.iter()).any(|t| t.enabled) {
        desk.start.server.turn();
    }
    let typed = desk.start.machine.typed.take();
    assert_eq!(typed, [(CTRL, Some(0x56))]);
}

#[test]
fn a_focus_chord_leaves_start_but_editing_chords_stay_there() {
    let mut desk = Desk::new("in-start", 1, 1);
    desk.desk(|d| {
        d.look_away();
        d.shut = true;
    });
    desk.start.settle();
    let told = |desk: &mut Desk| desk.desk(|d| d.calls.contains(&noren_core::Call::Dismiss));
    for key in [
        "SUPER + C",
        "SUPER + X",
        "SUPER + V",
        "SUPER + A",
        "SUPER + CTRL + SHIFT + F9",
    ] {
        desk.press(key);
        assert!(!told(&mut desk), "{key}");
    }
    desk.press("SUPER + LEFT");
    assert!(told(&mut desk));
}

#[test]
fn focus_and_places_go_by_the_arrows_and_fullscreen_and_back() {
    for mut desk in desks("arrows") {
        let (left, right) = (desk.rect(ONE), desk.rect(TWO));
        assert!(
            left.x < right.x && left.size() == right.size(),
            "{left:?} {right:?}"
        );
        desk.press("SUPER + LEFT");
        assert_eq!(desk.front(), Some(ONE));
        desk.press("SUPER + RIGHT");
        assert_eq!(desk.front(), Some(TWO));

        desk.press("SUPER + SHIFT + LEFT");
        assert_eq!((desk.rect(ONE), desk.rect(TWO)), (right, left));
        assert_eq!(desk.front(), Some(TWO));
        desk.press("SUPER + SHIFT + RIGHT");
        assert_eq!((desk.rect(ONE), desk.rect(TWO)), (left, right));

        // The line between them goes to the left.
        desk.press("SUPER + code:20");
        assert_eq!(desk.rect(TWO).size(), (right.w + 100, right.h));
        assert_eq!(desk.rect(ONE).size(), (left.w - 100, left.h));

        // Over the bar's strip too, and not over another monitor.
        let was = desk.rect(TWO);
        desk.press("SUPER + F");
        assert_eq!(desk.rect(TWO), desk.on.rect);
        assert_eq!(desk.state(TWO), WindowState::Fullscreen);
        desk.press("SUPER + F");
        assert_eq!(desk.rect(TWO), was);
        assert_eq!(desk.start.desk.borrow().mind().wrong(), []);
    }
}

/// Whatever comes later. But what cannot be undone is not done when somebody else has the keyboard
/// by then.
#[test]
fn a_chord_is_about_the_window_it_was_pressed_in() {
    type Does = fn(&mut Desk);
    let nothing: Does = |_| ();
    let start: Does = |desk| desk.desk(|desk| desk.look_away());
    let popup: Does = |desk| desk.desk(|desk| desk.pops_up(TWO));
    let other: Does = |desk| desk.desk(|desk| desk.activate(ONE));
    let after = |name: &str, before: Does, meanwhile: Does| {
        let mut desk = Desk::new(name, 1, 1);
        before(&mut desk);
        desk.start.settle();
        desk.press_while("SUPER + W", meanwhile);
        (desk.is_open(ONE), desk.is_open(TWO))
    };
    assert_eq!(after("pressed-in-two", nothing, nothing), (true, false));
    assert_eq!(after("pressed-in-popup", popup, nothing), (true, false));
    assert_eq!(after("pressed-in-one", other, nothing), (false, true));
    // What is closed is gone, so not the one that had it before.
    assert_eq!(after("pressed-in-start", start, nothing), (true, true));
    assert_eq!(after("pressed-before-one", nothing, other), (true, true));
    assert_eq!(after("pressed-before-start", nothing, start), (true, true));
    assert_eq!(after("pressed-before-popup", nothing, popup), (true, false));

    let mut desk = Desk::new("pressed-in-start-full", 1, 1);
    start(&mut desk);
    desk.start.settle();
    desk.press("SUPER + F");
    assert_eq!(desk.state(TWO), WindowState::Tiled);
    // What can be undone is done to the window that had it.
    let mut desk = Desk::new("pressed-before-one-full", 1, 1);
    desk.press_while("SUPER + F", other);
    let states = (desk.state(ONE), desk.state(TWO));
    assert_eq!(states, (WindowState::Tiled, WindowState::Fullscreen));
}

#[test]
fn close_spares_the_window_that_returned_before_noren_saw_the_click() {
    let mut desk = Desk::new("clicked-and-back", 1, 1);
    assert_eq!(desk.front(), Some(TWO));
    desk.desk(|desk| desk.activate(ONE));
    desk.press_while("SUPER + W", |desk| desk.desk(|desk| desk.activate(TWO)));
    assert!(desk.is_open(TWO), "the key was pressed in ONE");
    assert!(desk.is_open(ONE), "the keyboard had gone back to TWO");
}

/// A key right behind a click. Windows has the clicked window in front, and Noren has not heard of
/// it yet: of the first click on a window nobody tells it (noren-hypr-clicked). There was a window
/// of ours before it, or somebody's little one.
#[test]
fn a_chord_right_behind_a_click_is_about_the_window_that_was_clicked() {
    let away: fn(&mut FakeDesk) = |desk| desk.look_away();
    for (name, before) in [("clicked", None), ("clicked-after-start", Some(away))] {
        let clicked = |keys: &str| {
            let mut desk = Desk::new(name, 1, 1);
            if let Some(before) = before {
                desk.desk(before);
                desk.start.settle();
            }
            desk.desk(|desk| desk.activate(ONE));
            desk.press(keys);
            desk
        };
        let desk = clicked("SUPER + W");
        let open = (desk.is_open(ONE), desk.is_open(TWO));
        assert_eq!(open, (false, true), "{name}");
        let desk = clicked("SUPER + F");
        let states = (desk.state(ONE), desk.state(TWO));
        let full = (WindowState::Fullscreen, WindowState::Tiled);
        assert_eq!(states, full, "{name}");
    }

    // Somebody's little window was in front when the key went down, and one of ours came after it.
    let mut desk = Desk::new("clicked-after-the-key", 1, 1);
    desk.desk(away);
    desk.press_while("SUPER + W", |desk| desk.desk(|desk| desk.activate(ONE)));
    assert!(desk.is_open(ONE) && desk.is_open(TWO));
}

/// Noren stands still, as when Windows keeps it waiting or every processor is busy. A key that waits
/// for its look goes on after a while, and does nothing to the window from before.
#[test]
fn a_chord_that_noren_has_no_time_for_leaves_the_window_from_before_alone() {
    let whole = Desk::new("no-time-whole", 1, 1).on.rect;
    let little: &dyn Fn(&mut FakeDesk) = &|desk| desk.look_away();
    let panel: &dyn Fn(&mut FakeDesk) = &|desk| {
        desk.panel_opens("panel", Some(Wish::OnDemand), whole);
        desk.panel_activates("panel");
    };
    for (name, before) in [("no-time-little", little), ("no-time-panel", panel)] {
        for keys in ["SUPER + W", "SUPER + F", "SUPER + T"] {
            let mut desk = Desk::new(name, 1, 1);
            desk.desk(before);
            desk.start.settle();
            desk.start.stands.set(true);
            desk.desk(|desk| desk.activate(ONE));
            desk.press(keys);
            let states = (desk.state(ONE), desk.state(TWO));
            let tiled = (WindowState::Tiled, WindowState::Tiled);
            assert_eq!(states, tiled, "{name}, {keys}");
            assert!(desk.is_open(ONE) && desk.is_open(TWO), "{name}, {keys}");
            // The next one is on time.
            desk.start.stands.set(false);
            desk.press("SUPER + W");
            let open = (desk.is_open(ONE), desk.is_open(TWO));
            assert_eq!(open, (false, true), "{name}, {keys}");
        }
    }
}

/// Between two windows that Noren knows, Windows' word that the clicked one is in front is enough. No
/// look is waited for, and the key is about that one though Noren stands still.
#[test]
fn a_chord_between_two_windows_it_knows_needs_no_look() {
    for (keys, state) in [
        ("SUPER + F", WindowState::Fullscreen),
        ("SUPER + T", WindowState::Floating),
    ] {
        let mut desk = Desk::new("no-look", 1, 1);
        desk.start.stands.set(true);
        desk.desk(|desk| desk.activate(ONE));
        desk.press(keys);
        let states = (desk.state(ONE), desk.state(TWO));
        assert_eq!(states, (state, WindowState::Tiled), "{keys}");
    }
    let mut desk = Desk::new("no-look", 1, 1);
    desk.start.stands.set(true);
    desk.desk(|desk| desk.activate(ONE));
    desk.press("SUPER + W");
    assert_eq!((desk.is_open(ONE), desk.is_open(TWO)), (false, true));
}

/// A program comes in front of the menu for the third time, and Noren gives the menu up. The key
/// went down while the menu still had the keyboard.
#[test]
fn a_chord_from_before_the_menu_was_given_up_closes_none() {
    let mut desk = Desk::new("given-up", 1, 1);
    let whole = desk.on.rect;
    desk.desk(|desk| desk.panel_opens("menu", Some(Wish::Exclusive), whole));
    desk.start.settle();
    let takes = |desk: &mut Desk| {
        desk.desk(|desk| desk.activate(ONE));
        desk.start.settle();
    };
    takes(&mut desk);
    takes(&mut desk);
    assert_eq!(desk.front(), None);
    desk.press_while("SUPER + W", takes);
    assert_eq!(desk.front(), Some(ONE));
    assert!(desk.is_open(ONE) && desk.is_open(TWO));
    // Nor when it is there already, and only Noren has not heard of it.
    let mut unheard = Desk::new("given-up-unheard", 1, 1);
    unheard.desk(|desk| desk.panel_opens("menu", Some(Wish::Exclusive), whole));
    unheard.start.settle();
    takes(&mut unheard);
    takes(&mut unheard);
    unheard.desk(|desk| desk.activate(ONE));
    unheard.press("SUPER + W");
    assert_eq!(unheard.front(), Some(ONE));
    assert!(unheard.is_open(ONE) && unheard.is_open(TWO));
    // And one from after that does.
    desk.press("SUPER + W");
    assert_eq!((desk.is_open(ONE), desk.is_open(TWO)), (false, true));
}

/// As on Omarchy: a menu that is open takes the letters, and the active window is still the one
/// beneath, for what the menu runs. But what cannot be undone is done to what is in front, or
/// to nobody.
#[test]
fn what_an_open_menu_runs_is_about_the_window_beneath_it_and_closes_none() {
    let mut desk = Desk::new("beneath", 1, 1);
    let whole = desk.on.rect;
    desk.desk(|desk| desk.panel_opens("menu", Some(Wish::Exclusive), whole));
    desk.start.settle();
    assert_eq!(desk.front(), None);
    let mut runs = |what: &str| {
        let request = format!("dispatch hl.dsp.window.{what}()");
        assert_eq!(desk.start.server.answer(&request), "ok");
        desk.start.settle();
        (desk.state(ONE), desk.state(TWO))
    };
    let (tiled, floating) = (WindowState::Tiled, WindowState::Floating);
    assert_eq!(runs("float"), (tiled, floating));
    assert_eq!(runs("close"), (tiled, floating));
    // So it is for a chord.
    desk.press("SUPER + T");
    assert_eq!((desk.state(ONE), desk.state(TWO)), (tiled, tiled));
    desk.press("SUPER + W");
    assert!(desk.is_open(ONE) && desk.is_open(TWO));
    // One that is named is closed whatever is in front.
    let named = format!(
        "hl.dsp.window.close({{ window = 'address:0x{:x}' }})",
        handle(1)
    );
    let named = format!("dispatch {named}");
    assert_eq!(desk.start.server.answer(&named), "ok");
    desk.start.settle();
    assert_eq!((desk.is_open(ONE), desk.is_open(TWO)), (false, true));
}

/// Windows has put another window in front while the menu is open, by a click or by the wish of
/// its program, and Noren has not given the menu the keyboard back yet. The hook has seen that
/// window. Nothing brings back what was closed.
#[test]
fn nothing_is_closed_while_the_menu_is_to_have_the_keyboard_back() {
    for (name, does) in [
        ("contested-chord", "SUPER + W"),
        ("contested-close", "hl.dsp.window.close()"),
        ("contested-kill", "hl.dsp.window.kill()"),
    ] {
        let mut desk = Desk::new(name, 1, 1);
        let whole = desk.on.rect;
        desk.desk(|desk| desk.panel_opens("menu", Some(Wish::Exclusive), whole));
        desk.start.settle();
        desk.desk(|desk| desk.activate(ONE));
        if name == "contested-chord" {
            desk.press(does);
        } else {
            let request = format!("dispatch {does}");
            assert_eq!(desk.start.server.answer(&request), "ok");
        }
        desk.start.settle();
        assert!(desk.is_open(ONE) && desk.is_open(TWO), "{name}");
        assert!(desk.start.machine.ended.borrow().is_empty(), "{name}");
        let menu = desk.desk(|desk| desk.panel_in_front().map(str::to_owned));
        assert_eq!(menu.as_deref(), Some("menu"), "{name}");
        // Any other chord is about the active window, and not about that one either.
        desk.desk(|desk| desk.activate(ONE));
        desk.press("SUPER + T");
        let states = (desk.state(ONE), desk.state(TWO));
        assert_eq!(states, (WindowState::Tiled, WindowState::Floating));
    }
}

/// It would stand there and hear nothing. The port reads the line as it is here: the window as
/// Windows numbers it, and the wish as the shell does.
#[test]
fn the_shell_is_told_once_of_a_menu_that_windows_refuses() {
    let mut desk = Desk::new("refused", 1, 1);
    let whole = desk.on.rect;
    desk.desk(|desk| {
        (desk.no_focus, desk.no_key) = (true, true);
        desk.panel_opens("menu", Some(Wish::Exclusive), whole);
    });
    let told = |desk: &mut Desk| {
        let mut pulse = false;
        loop {
            let now = desk.start.now.get();
            let next = desk.start.desk.borrow_mut().step(now);
            pulse |= next.pulse;
            let Some(again) = next.again else { break };
            desk.start.now.set(again.max(now + 5));
        }
        let mut core = desk.start.server.core.borrow_mut();
        core.dirty = pulse;
        let lines = core.changes().into_iter().flat_map(|event| event.lines);
        lines
            .filter(|line| line.contains("refused"))
            .collect::<Vec<_>>()
    };
    let menu = desk.desk(|desk| desk.wished("menu").unwrap());
    let line = format!("winmakaserefused>>0x{:x},{}", menu.handle, menu.number);
    assert_eq!(told(&mut desk), [line]);
    assert_eq!(told(&mut desk), [""; 0]);
}

/// On Omarchy as well the round begins with the window that was used last.
#[test]
fn alt_tab_takes_a_window_when_none_is_the_active_one() {
    let mut desk = Desk::new("round", 1, 1);
    let whole = desk.on.rect;
    let new = desk.desk(|desk| desk.open(app("new", 3)));
    desk.start.settle();
    desk.desk(|desk| {
        desk.pointer = (-1, -1);
        desk.panel_opens("menu", Some(Wish::Exclusive), whole);
    });
    desk.start.settle();
    desk.desk(|desk| desk.quit(new));
    desk.start.settle();
    desk.desk(|desk| desk.panel_closes("menu"));
    desk.start.settle();
    assert_eq!(desk.front(), None);
    desk.press("ALT + TAB");
    assert_eq!(desk.front(), Some(TWO));
}

/// Windows tells nobody of a window that its own thread takes for the active one already, as
/// after it opened in the background.
#[test]
fn what_a_program_asks_for_is_about_the_window_that_came_to_the_front_unheard() {
    let mut desk = Desk::new("unheard", 1, 1);
    desk.desk(|desk| desk.activate(ONE));
    assert_eq!(
        desk.start.server.answer("dispatch hl.dsp.window.float()"),
        "ok"
    );
    desk.start.settle();
    let states = (desk.state(ONE), desk.state(TWO));
    assert_eq!(states, (WindowState::Floating, WindowState::Tiled));
}

/// Windows takes no keys from us for such a window, so only the user gives it the keyboard.
#[test]
fn an_administrators_window_does_not_get_the_keyboard_because_another_was_closed() {
    let mut desk = Desk::new("closes-by-admin", 1, 1);
    let mut admin = app("regedit", 3);
    admin.seen.elevated = true;
    let admin = desk.desk(|desk| desk.open(admin));
    desk.start.settle();
    // Somebody was in it, and then clicked on the second tile.
    assert_eq!(desk.front(), Some(admin));
    desk.desk(|desk| desk.activate(TWO));
    desk.start.settle();
    assert_eq!(desk.front(), Some(TWO));

    desk.press("SUPER + W");
    let first = desk.front();
    desk.desk(|desk| desk.activate(ONE));
    desk.start.settle();
    desk.press("SUPER + W");
    assert_eq!((first, desk.front()), (Some(ONE), None));
}

/// Hyprland goes along, unless the rule says silent.
#[test]
fn a_rule_takes_a_new_window_to_its_workspace_and_the_user_with_it() {
    for (class, shown, keyboard) in [("mail", 3, WinId(3)), ("notes", 1, TWO)] {
        let mut desk = Desk::new(class, 1, 1);
        desk.desk(|desk| desk.open(app(class, 3)));
        desk.start.settle();
        assert_eq!((desk.shown(), desk.front()), (shown, Some(keyboard)));
        assert_eq!(desk.start.desk.borrow().view().windows[2].workspace, "3");
    }
    // Who types into Start goes on doing so, and is where he was when Start goes.
    let mut desk = Desk::new("mail-behind-start", 1, 1);
    desk.desk(|desk| desk.look_away());
    desk.start.settle();
    desk.desk(|desk| desk.open_behind(app("mail", 3)));
    desk.start.settle();
    let front = desk.start.desk.borrow().desk().foreground();
    assert!(
        matches!(front, noren_core::Foreground::Other(_)),
        "{front:?}"
    );
    let state = desk.start.desk.borrow().view().windows[2].workspace.clone();
    assert_eq!((desk.shown(), state.as_str()), (1, "3"));
    desk.desk(|desk| desk.look_back());
    desk.start.settle();
    assert_eq!((desk.shown(), desk.front()), (1, Some(TWO)));
}

/// It is with the agents' until then, as nobody knows whose it is.
#[test]
fn a_terminal_that_is_late_opens_where_the_user_is_by_now() {
    let mut desk = Desk::new("late", 1, 1);
    let time = Rc::new(Cell::new(0));
    let clock = time.clone();
    desk.start.server.core.borrow_mut().clock = Box::new(move || Moment {
        at: Duration::from_secs(clock.get()),
        ..Moment::default()
    });
    let mut terminal = app("WindowsTerminal", 3);
    terminal.seen.process = 50;
    desk.desk(|desk| desk.open_behind(terminal));
    desk.start.settle();
    time.set(3);
    desk.start.settle();
    let place = |desk: &Desk| desk.start.desk.borrow().view().windows[2].workspace.clone();
    assert_eq!(
        (place(&desk).as_str(), desk.front()),
        ("special:agent", Some(TWO))
    );

    desk.press("SUPER + code:11");
    assert_eq!((desk.shown(), desk.front()), (2, None));
    desk.start.machine.tabs.borrow_mut().push(51);
    desk.start.settle();
    assert_eq!((place(&desk).as_str(), desk.shown()), ("2", 2));
    assert_eq!(desk.front(), Some(WinId(3)));
}

#[test]
fn a_workspace_comes_and_goes_with_its_windows_and_takes_one_along() {
    for mut desk in desks("workspaces") {
        let half = desk.rect(TWO);
        // From one empty workspace to another, ten in a row.
        for slot in (2..=10).chain([2]) {
            desk.press(&format!("SUPER + code:{}", 9 + slot));
            assert_eq!(desk.shown(), slot);
            assert_eq!(desk.front(), None);
            assert!(!desk.is_seen(ONE) && !desk.is_seen(TWO));
        }
        desk.press("SUPER + CTRL + TAB");
        assert_eq!(desk.shown(), 10);
        desk.press("SUPER + code:10");
        assert_eq!((desk.shown(), desk.front()), (1, Some(TWO)));
        assert!(desk.is_seen(ONE) && desk.is_seen(TWO));
        assert_eq!(desk.rect(TWO), half);

        // The window sent away is followed, and has the other workspace to itself.
        desk.press("SUPER + SHIFT + code:11");
        assert_eq!((desk.shown(), desk.front()), (2, Some(TWO)));
        assert!(!desk.is_seen(ONE) && desk.is_seen(TWO));
        let whole = desk.rect(TWO);
        assert!(whole.w > 2 * half.w && whole.h == half.h, "{whole:?}");
        desk.press("SUPER + code:10");
        assert_eq!((desk.shown(), desk.front()), (1, Some(ONE)));
        assert_eq!(desk.rect(ONE), whole);

        // And back. The one that closes gives its room and the keyboard to the other.
        desk.press("SUPER + code:11");
        desk.press("SUPER + SHIFT + code:10");
        assert_eq!((desk.shown(), desk.front()), (1, Some(TWO)));
        assert_eq!(desk.rect(TWO), half);
        desk.press("SUPER + W");
        assert!(!desk.start.desk.borrow().desk().is_open(TWO));
        assert_eq!((desk.rect(ONE), desk.front()), (whole, Some(ONE)));
        assert_eq!(desk.start.desk.borrow().mind().wrong(), []);
    }
}

#[test]
fn a_window_floats_and_the_scratchpad_lies_over_the_workspace() {
    for mut desk in desks("floats") {
        let (left, right) = (desk.rect(ONE), desk.rect(TWO));
        desk.press("SUPER + T");
        assert_eq!(desk.state(TWO), WindowState::Floating);
        assert!(desk.rect(ONE).w > left.w);
        let floats = desk.rect(TWO);
        desk.press("SUPER + SHIFT + code:20");
        assert_eq!(desk.rect(TWO).size(), (floats.w, floats.h - 100));
        desk.press("SUPER + T");
        assert_eq!((desk.rect(ONE), desk.rect(TWO)), (left, right));

        desk.press("SUPER + ALT + S");
        assert!(!desk.is_seen(TWO));
        assert_eq!((desk.shown(), desk.front()), (1, Some(ONE)));
        desk.press("SUPER + S");
        assert!(desk.is_seen(TWO) && desk.is_seen(ONE));
        assert_eq!((desk.shown(), desk.front()), (1, Some(TWO)));
        desk.press("SUPER + S");
        assert!(!desk.is_seen(TWO));
        assert_eq!((desk.shown(), desk.front()), (1, Some(ONE)));
        assert_eq!(desk.start.desk.borrow().mind().wrong(), []);
    }
}
