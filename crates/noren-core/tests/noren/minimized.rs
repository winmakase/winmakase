//! Nothing that Noren places is ever minimised. Who puts a window away does it with Super+M, or with
//! the window's own button, and then Omarchy's dock has it.

use crate::rig::{A, Rig, app, monitor};
use noren_core::{Ask, Focus, Foreground, MonitorSeen, Reason, Rect, Style, WindowState};

const DOCK: &str = "special:minimized";

/// Whoever did it: its program, Win+D, or a key of Windows' own. It is as if it had not happened.
#[test]
fn one_that_is_minimised_comes_up_in_its_place() {
    for name in [
        "a tile",
        "floats",
        "pinned",
        "fills the screen",
        "maximised",
    ] {
        // It has the keyboard, or another one does.
        for has_it in [true, false] {
            for all in [false, true] {
                println!("{name}, has the keyboard {has_it}, all of them {all}");
                let (mut rig, [one, two, three, ..]) = Rig::desk();
                let window = one;
                match name {
                    "floats" | "pinned" => rig.ask(Ask::Float { window, on: true }),
                    "a tile" => {}
                    name => {
                        let maximized = name == "maximised";
                        rig.ask(Ask::Fullscreen { window, maximized });
                    }
                }
                if name == "pinned" {
                    rig.ask(Ask::Pin { window, on: true });
                }
                rig.ask(Ask::FocusWindow(if has_it { one } else { three }));
                let before = rig.view();
                let was = [one, two, three].map(|win| rig.rect(win));
                let down = if all { &[one, two, three][..] } else { &[one] };
                for win in down {
                    rig.desk_mut().minimize(*win);
                }
                rig.settle();
                assert_eq!(rig.view(), before);
                assert_eq!([one, two, three].map(|win| rig.rect(win)), was);
                assert!(
                    !down
                        .iter()
                        .any(|win| rig.desk_mut().app(*win).seen.minimized)
                );
            }
        }
    }
}

/// Windows takes the keyboard from it some ms later, when we have seen that it is minimised, and
/// gives it to another. Nobody has chosen that one (noren-hypr-dialogs-1227-080711).
#[test]
fn whom_windows_picks_in_its_place_was_chosen_by_nobody() {
    for looks in [1, 2] {
        let (mut rig, [one, two, ..]) = Rig::desk();
        rig.ask(Ask::FocusWindow(one));
        rig.desk_mut().rises_behind = true;
        let app = rig.desk_mut().app(one);
        (app.seen.minimized, app.dawdles) = (true, true);
        for _ in 0..looks {
            rig.step();
        }
        rig.desk_mut().activate(two);
        rig.desk_mut().app(one).dawdles = false;
        rig.settle();
        assert_eq!(rig.focused(), Some(one), "{looks} looks between");
        assert_eq!(rig.fake().foreground(), Foreground::Known(Focus::Win(one)));
        assert!(rig.fake().on_screen(one));
        // Whoever comes next was chosen.
        rig.desk_mut().activate(two);
        rig.settle();
        assert_eq!(rig.focused(), Some(two));
    }
}

#[test]
fn what_is_not_ours_to_place_stays_down() {
    let (mut rig, [one, ..]) = Rig::desk();
    let mut elevated = app("administrator");
    elevated.seen.elevated = true;
    let mut game = app("game");
    (game.seen.rect, game.seen.framed) = (Rect::new(0, 0, 1920, 1080), false);
    for theirs in [elevated, game] {
        let theirs = rig.open_app(theirs);
        assert!(rig.window(theirs).unmanaged.is_some());
        rig.desk_mut().activate(one);
        rig.settle();
        rig.desk_mut().minimize(theirs);
        rig.settle();
        assert!(rig.desk_mut().app(theirs).seen.minimized);
        assert_eq!(rig.state_of(theirs), WindowState::Minimized);
    }
}

/// A program can minimise itself each time it finds itself up. It is let go like one that goes back
/// to a place of its own, and nobody sees an empty tile for it.
#[test]
fn one_that_goes_down_again_and_again_is_left_down() {
    let whole = Rect::new(960, 40, 960, 1040);
    let (mut rig, [_, two, three, ..]) = Rig::desk();
    rig.ask(Ask::FocusWindow(two));
    rig.desk_mut().app(two).sinks = usize::MAX;
    rig.settle();
    assert_eq!(rig.state_of(two), WindowState::Minimized);
    assert_eq!(rig.window(two).unmanaged, Some(Reason::Fights));
    assert_eq!(rig.rect(three), whole);
    assert_eq!(rig.focused(), Some(three));
    // It comes up by itself, or somebody wants it, and by then it has thought better of it.
    for asked in [false, true] {
        rig.desk_mut().app(two).sinks = 0;
        if asked {
            rig.ask(Ask::FocusWindow(two));
            assert_eq!(rig.focused(), Some(two));
        } else {
            rig.desk_mut().app(two).seen.minimized = false;
            rig.settle();
        }
        assert_eq!(rig.window(two).unmanaged, None, "asked {asked}");
        assert_eq!(rig.rect(two), Rect::new(960, 40, 960, 520));
        assert!(rig.fake().on_screen(two));
        rig.desk_mut().app(two).sinks = usize::MAX;
        rig.settle();
        assert_eq!(rig.state_of(two), WindowState::Minimized);
    }
}

/// Windows' "minimised" is Omarchy's dock, so what was minimised before any of us was there is in it,
/// and so is what opens like that. A desk full of such windows does not become as many tiles.
#[test]
fn one_that_is_minimised_when_we_first_meet_it_is_in_the_dock() {
    let mut rig = Rig::unstarted();
    let [up, low, theirs] = ["up", "low", "administrator's"].map(|name| {
        let mut app = app(name);
        app.seen.elevated = name == "administrator's";
        rig.desk_mut().open(app)
    });
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(up);
    let dialog = rig.desk_mut().open(dialog);
    for win in [low, theirs, dialog] {
        rig.desk_mut().minimize(win);
    }
    rig.load(vec![monitor("1", 0), monitor("2", 1920)]);
    let mut later = app("later");
    later.seen.minimized = true;
    let later = rig.desk_mut().open_behind(later);
    rig.settle();
    // One that somebody asks for before it is let in comes up.
    let mut wanted = app("wanted");
    wanted.seen.minimized = true;
    let wanted = rig.desk_mut().open_behind(wanted);
    rig.admits = false;
    rig.step();
    rig.say(Ask::FocusWindow(wanted)).unwrap();
    rig.admits = true;
    rig.settle();
    assert_eq!(rig.workspace_of(wanted), "1");
    assert!(rig.fake().on_screen(wanted));
    for win in [low, later] {
        assert_eq!(rig.workspace_of(win), DOCK);
        assert!(!rig.fake().on_screen(win));
    }
    assert_eq!(rig.state_of(theirs), WindowState::Minimized);
    assert_eq!(rig.workspace_of(up), "1");
    assert!(rig.fake().on_screen(up) && rig.fake().on_screen(dialog));
    assert_eq!(rig.special(A), None);
    // The next of us goes by where it was, and one that something has minimised meanwhile was a tile.
    rig.desk_mut().minimize(up);
    let new = rig.again(vec![monitor("1", 0), monitor("2", 1920)], Style::default());
    assert_eq!(new.workspace_of(low), DOCK);
    assert_eq!(new.workspace_of(up), "1");
    assert!(new.fake().on_screen(up));
}

/// Nobody sees it come up on a workspace that is hidden, and there it is up as soon as that is shown.
#[test]
fn on_a_hidden_workspace_it_comes_up_with_that() {
    let (mut rig, [.., five]) = Rig::desk();
    let before = rig.view();
    rig.desk_mut().minimize(five);
    rig.settle();
    assert_eq!(rig.view(), before);
    assert!(rig.desk_mut().app(five).seen.minimized);
    rig.ask(Ask::FocusWorkspace("3".into()));
    assert!(rig.fake().on_screen(five));
    assert_eq!(rig.focused(), Some(five));
}

#[test]
fn its_button_puts_it_away_as_super_and_m_does() {
    for has_it in [true, false] {
        let (mut rig, [one, two, three, ..]) = Rig::desk();
        let mut dialog = app("dialog");
        dialog.seen.owner = Some(one);
        let dialog = rig.open_app(dialog);
        rig.ask(Ask::FocusWindow(one));
        rig.ask(Ask::FocusWindow(if has_it { one } else { three }));
        rig.press(one);
        rig.desk_mut().minimize(one);
        rig.settle();
        assert_eq!(rig.workspace_of(one), DOCK);
        assert!(!rig.fake().on_screen(one) && !rig.fake().on_screen(dialog));
        assert_eq!(rig.displayed(A), "1");
        assert_eq!(rig.special(A), None);
        assert!([two, three].contains(&rig.focused().unwrap()));
        assert_eq!(rig.rect(two), Rect::new(0, 40, 1920, 520));
        // A click in the dock.
        let workspace = "1".to_owned();
        rig.ask(Ask::MoveToWorkspace {
            window: one,
            workspace,
        });
        rig.ask(Ask::FocusWindow(one));
        assert_eq!(rig.state_of(one), WindowState::Tiled);
        assert!(rig.fake().on_screen(one) && rig.fake().on_screen(dialog));
        assert_eq!(rig.workspace_of(dialog), "1");
        // And with nobody at its button it stays.
        rig.press(two);
        rig.desk_mut().minimize(one);
        rig.settle();
        assert_eq!(rig.workspace_of(one), "1");
        assert!(rig.fake().on_screen(one));
    }
}

/// Its window has the keyboard, or has it again from Windows before we look, and goes along.
#[test]
fn the_button_of_a_dialog_leaves_no_window_in_the_dock_with_the_keyboard() {
    let (mut rig, [one, two, three, ..]) = Rig::desk();
    let mut dialog = app("dialog");
    dialog.seen.owner = Some(one);
    let dialog = rig.open_app(dialog);
    rig.ask(Ask::FocusWindow(one));
    rig.press(dialog);
    rig.desk_mut().minimize(dialog);
    rig.settle();
    for win in [one, dialog] {
        assert_eq!(rig.workspace_of(win), DOCK);
        assert!(!rig.fake().on_screen(win));
    }
    assert!([two, three].contains(&rig.focused().unwrap()));
}

/// Its program brings it up, its icon in the tray or Windows' own Alt+Tab, and not the dock. It is
/// wanted where the user is all the same. In the dock's own workspace nothing would put that away again.
#[test]
fn whatever_brings_one_up_out_of_the_dock_it_comes_to_the_workspace_in_front() {
    for (by_button, in_front) in [(true, true), (true, false), (false, true)] {
        let (mut rig, [one, ..]) = Rig::desk();
        rig.ask(Ask::FocusWindow(one));
        if by_button {
            rig.press(one);
            rig.desk_mut().minimize(one);
            rig.settle();
        } else {
            let workspace = DOCK.to_owned();
            rig.ask(Ask::MoveToWorkspace {
                window: one,
                workspace,
            });
        }
        assert_eq!(rig.workspace_of(one), DOCK);
        rig.ask(Ask::FocusWorkspace("3".into()));
        let had = rig.focused();
        if in_front {
            rig.desk_mut().activate(one);
        } else {
            rig.desk_mut().app(one).seen.minimized = false;
        }
        rig.settle();
        let how = format!("by its button {by_button}, in front {in_front}");
        assert_eq!(rig.workspace_of(one), "3", "{how}");
        assert_eq!(rig.special(A), None, "{how}");
        assert_eq!(rig.state_of(one), WindowState::Tiled, "{how}");
        assert!(rig.fake().on_screen(one), "{how}");
        let has_it = if in_front { Some(one) } else { had };
        assert_eq!(rig.focused(), has_it, "{how}");
    }
}

/// One that is asked for by name is shown in there, as in Hyprland. It comes up by us, and stays.
#[test]
fn one_that_we_bring_up_in_the_dock_stays_in_it() {
    let (mut rig, [one, two, ..]) = Rig::desk();
    for win in [one, two] {
        rig.press(win);
        rig.desk_mut().minimize(win);
        rig.settle();
    }
    rig.ask(Ask::FocusWindow(one));
    for win in [one, two] {
        assert_eq!(rig.workspace_of(win), DOCK);
        assert!(rig.fake().on_screen(win));
    }
    assert_eq!(rig.special(A).as_deref(), Some(DOCK));
}

/// A click into it says nothing of what its program does later: that left it in the dock 6 s
/// afterwards (lane1, 27 December). The buttons of Notepad are the lowest, down to 41 pixels, and
/// Windows' own tallest title bar has 48 (tmp-title-1227-115107).
#[test]
fn a_click_into_a_window_is_not_its_button() {
    for dpi in [96, 192] {
        let (mut rig, [one, ..]) = Rig::desk();
        let screen = MonitorSeen {
            dpi,
            ..monitor("1", 0)
        };
        rig.start(vec![screen, monitor("2", 1920)]);
        for (down, there) in [(2, DOCK), (41, DOCK), (60, "1"), (300, "1")] {
            let Rect { x, y, w, .. } = rig.rect(one);
            rig.press_at(x + w / 2, y + down * dpi as i32 / 96);
            rig.desk_mut().minimize(one);
            rig.settle();
            assert_eq!(rig.workspace_of(one), there, "{down} at {dpi}");
            let workspace = "1".to_owned();
            rig.ask(Ask::MoveToWorkspace {
                window: one,
                workspace,
            });
            rig.ask(Ask::FocusWindow(one));
        }
    }
}

/// Super+M does nothing with those either.
#[test]
fn the_button_of_one_that_is_pinned_or_on_the_scratchpad_does_nothing() {
    for pinned in [true, false] {
        let (mut rig, [one, ..]) = Rig::desk();
        if pinned {
            let window = one;
            rig.ask(Ask::Float { window, on: true });
            rig.ask(Ask::Pin { window, on: true });
        } else {
            let workspace = "special:scratchpad".to_owned();
            rig.ask(Ask::FollowTo {
                window: one,
                workspace,
            });
        }
        rig.ask(Ask::FocusWindow(one));
        let before = rig.view();
        rig.press(one);
        rig.desk_mut().minimize(one);
        rig.settle();
        assert_eq!(rig.view(), before, "pinned {pinned}");
        assert!(rig.fake().on_screen(one));
    }
}

/// Windows minimises what lies on a monitor that goes, and the last press may have been there.
#[test]
fn what_windows_minimises_as_a_monitor_goes_is_not_put_away() {
    let (mut rig, [_, _, _, four, _]) = Rig::desk();
    rig.ask(Ask::FocusWindow(four));
    let before = rig.view();
    rig.press(four);
    rig.noren.changing(rig.now);
    rig.desk_mut().screens(&[Rect::new(0, 0, 1920, 1080)], true);
    rig.pass(100);
    rig.start(vec![monitor("1", 0)]);
    assert!(rig.fake().on_screen(four));
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(rig.view().windows, before.windows);
}

/// Windows minimises what is in the dock as well when its monitor goes, and brings it up again as that
/// comes back. Nobody has asked for it.
#[test]
fn what_windows_brings_up_as_a_monitor_comes_back_stays_in_the_dock() {
    let (mut rig, [_, _, _, four, _]) = Rig::desk();
    rig.ask(Ask::FocusWindow(four));
    let workspace = DOCK.to_owned();
    rig.ask(Ask::MoveToWorkspace {
        window: four,
        workspace,
    });
    rig.noren.changing(rig.now);
    rig.desk_mut().screens(&[Rect::new(0, 0, 1920, 1080)], true);
    rig.pass(100);
    rig.start(vec![monitor("1", 0)]);
    assert!(rig.desk_mut().app(four).seen.minimized);
    rig.noren.changing(rig.now);
    rig.desk_mut().app(four).seen.minimized = false;
    rig.pass(50);
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    assert_eq!(rig.workspace_of(four), DOCK);
}

/// Windows may have it in front when the next of us starts, with nothing of ours over it. Nobody has
/// asked for it, so it stays. But nobody is to type into what he cannot see: when Windows gives the
/// keyboard to no other, it comes out.
#[test]
fn one_in_the_dock_that_is_in_front_at_a_start_stays_there_if_it_can() {
    for (refuses, there) in [(false, DOCK), (true, "1")] {
        let (mut rig, [one, two, ..]) = Rig::desk();
        rig.ask(Ask::FocusWindow(two));
        let workspace = DOCK.to_owned();
        rig.ask(Ask::MoveToWorkspace {
            window: one,
            workspace,
        });
        rig.desk_mut().activate(one);
        rig.desk_mut().no_focus = refuses;
        let rig = rig.again(vec![monitor("1", 0), monitor("2", 1920)], Style::default());
        assert_eq!(rig.workspace_of(one), there, "refuses: {refuses}");
        assert_eq!(rig.special(A), None);
        assert_eq!(rig.focused() == Some(one), refuses);
    }
}
