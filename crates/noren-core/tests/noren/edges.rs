//! The line around each window and its corners.

use crate::rig::{A, B, Rig, app, monitor};
use noren_core::fake::FakeDesk;
use noren_core::{
    Ask, Focus, Foreground, Frame, Gaps, Gradient, ONCE_MORE, Outline, Rect, Style, WinId,
};

const FRAME: Frame = Frame {
    width: 2,
    active: Gradient {
        from: 0xee33ccff,
        to: 0xee00ff99,
        millidegrees: 45000,
    },
    inactive: Gradient {
        from: 0xaa595959,
        to: 0xaa595959,
        millidegrees: 0,
    },
};

#[test]
fn caption_colours_follow_the_theme_and_never_own_the_outline() {
    use noren_core::Caption;
    let (mut rig, [a, b, ..]) = desk();
    let dark = Caption {
        background: [26, 27, 38],
        text: [192, 202, 245],
    };
    let light = Caption {
        background: [239, 241, 245],
        text: [76, 79, 105],
    };
    let theme = |pair| {
        Ask::Style(Style {
            caption: Some(pair),
            ..look()
        })
    };
    rig.desk_mut().refuse_caption = Some(b);
    rig.ask(theme(dark));
    let c = rig.open("late");
    assert_eq!(rig.fake().captions[&c], dark);
    rig.ask(Ask::FocusWindow(b));
    assert_eq!(lit(&rig), [b]);
    assert!(!rig.fake().captions.contains_key(&b));
    assert_eq!(rig.fake().captions[&a], dark);
    rig.ask(theme(light));
    assert_eq!(rig.fake().captions[&a], light);
    rig.desk_mut().high_contrast = true;
    rig.settle();
    assert!(rig.fake().captions.is_empty());
    assert_eq!(lit(&rig), [b]);
    rig.desk_mut().high_contrast = false;
    rig.settle();
    assert_eq!(rig.fake().captions[&a], light);
    rig.ask(Ask::Style(look()));
    assert!(rig.fake().captions.is_empty());
    rig.ask(theme(dark));
    rig.noren.untrim();
    assert!(rig.fake().captions.is_empty());
}

#[test]
fn the_frame_uses_the_tiles_room_and_the_seen_front_at_each_scale() {
    for (dpi, width, outside, gap) in [(96, 2, 1, 10), (144, 3, 1, 15), (192, 4, 2, 20)] {
        let mut screen = monitor("1", 0);
        screen.dpi = dpi;
        let mut rig = Rig::on(vec![screen]);
        rig.tiles_fill = false;
        let style = Style {
            frame: Some(FRAME),
            gaps: Gaps {
                edges: [10; 4],
                between: 10,
            },
            square: false,
            ..look()
        };
        rig.ask(Ask::Style(style.clone()));
        let a = rig.open("a");
        let b = rig.open("b");
        let rings = &rig.fake().rings;
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[&a].width, width);
        if dpi != 192 {
            assert_eq!(rings[&b].radius, if dpi == 96 { 8 } else { 13 });
        }
        assert_eq!(rings[&a].bounds, rig.rect(a));
        // At 100% one of two pixels covers the native line. At 150% two of three do.
        assert_eq!(rings[&a].outside, outside);
        assert_eq!(rig.rect(a).x - outside, gap);
        assert_eq!(rig.rect(b).x - rig.rect(a).right() - 2 * outside, gap);
        assert_eq!(rings[&b].colour, FRAME.active);
        assert_eq!(rings[&a].colour, FRAME.inactive);
        rig.desk_mut().activate(a);
        rig.step();
        assert_eq!(rig.fake().rings[&a].colour, FRAME.active);
        assert_eq!(rig.fake().rings[&b].colour, FRAME.inactive);
        rig.desk_mut().look_away();
        rig.settle();
        assert_eq!(rig.fake().rings[&a].colour, FRAME.active);
        rig.desk_mut().look_back();
        rig.settle();
        rig.ask(Ask::Style(Style {
            frame: None,
            ..style
        }));
        assert!(rig.fake().rings.is_empty());
        assert_eq!(rig.rect(a).x, gap);
        assert_eq!(rig.fake().edges[&a], (ACTIVE, false));
        assert_eq!(rig.fake().edges[&b], (INACTIVE, false));
    }
}

#[test]
fn an_absent_compositor_preserves_the_native_line_and_the_whole_room() {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    rig.desk_mut().no_compositor = true;
    let a = rig.open("one");
    let original = rig.rect(a);
    for square in [true, false] {
        rig.ask(Ask::Style(Style {
            square,
            frame: Some(FRAME),
            ..look()
        }));
        assert_eq!(rig.rect(a), original);
        assert_eq!(rig.fake().edges[&a], (ACTIVE, square));
        assert!(rig.fake().rings.is_empty());
    }
}

#[test]
fn activating_a_tile_keeps_it_under_the_float_and_the_pin_and_their_rings() {
    use noren_core::Surface;
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    rig.ask(Ask::Style(Style {
        frame: Some(FRAME),
        ..look()
    }));
    let tile = rig.open("tile");
    let floating = rig.open("floating");
    let pinned = rig.open("pin");
    for window in [floating, pinned] {
        rig.ask(Ask::Float { window, on: true });
    }
    rig.ask(Ask::Pin {
        window: pinned,
        on: true,
    });
    rig.desk_mut().activate(tile);
    rig.settle();
    let desk = rig.fake();
    let mut previous = None;
    for (win, layer) in [
        (pinned, Surface::SpecialRings(A)),
        (floating, Surface::FloatingRings(A)),
        (tile, Surface::TileRings(A)),
    ] {
        assert_eq!(desk.rings[&win].surface, layer);
        let stroke = desk.height_of(layer).unwrap();
        assert!(previous.is_none_or(|above| above < desk.height(win)));
        assert!(desk.height(win) < stroke);
        previous = Some(stroke);
    }
}

#[test]
fn restarting_with_a_float_above_two_tiles_never_places_the_visible_windows() {
    let screen = || vec![monitor("1", 0)];
    let style = Style {
        frame: Some(FRAME),
        gaps: Gaps {
            edges: [10; 4],
            between: 10,
        },
        ..look()
    };
    let calls = [false, true].map(|stopped| {
        let mut rig = Rig::on(screen());
        rig.tiles_fill = false;
        rig.ask(Ask::Style(style.clone()));
        let a = rig.open("a");
        let b = rig.open("b");
        let window = rig.open("float");
        rig.ask(Ask::Float { window, on: true });
        if stopped {
            rig.noren.untrim();
        }
        let mut new = rig.again(screen(), style.clone());
        let visible = [a, b, window];
        assert_eq!(visible.map(|w| new.rect(w)), visible.map(|w| rig.rect(w)));
        let calls = visible.map(|w| new.position_calls_for(w));
        let check = |desk: &FakeDesk| {
            let divider = desk
                .height_of(noren_core::Surface::FloatingRings(A))
                .unwrap();
            assert!(desk.height(window) < divider);
            assert!([a, b].iter().all(|&w| divider < desk.height(w)));
        };
        check(new.fake());
        // The float's ring moves to the fixed surface when a tile gets focus.
        new.ask(Ask::FocusWindow(a));
        check(new.fake());
        assert!(!new.fake().rings[&window].front);
        calls
    });
    assert_eq!(calls, [[0; 3]; 2], "after a kill and after a stop");
}

#[test]
fn a_dialog_tiled_by_hand_does_not_put_its_floating_owner_under_the_float_rings() {
    use noren_core::Surface;
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    rig.ask(Ask::Style(Style {
        frame: Some(FRAME),
        ..look()
    }));
    let tile = rig.open("tile");
    let owners = ["first", "second"].map(|name| {
        let owner = rig.open(name);
        rig.ask(Ask::Float {
            window: owner,
            on: true,
        });
        let mut child = app("dialog");
        child.seen.owner = Some(owner);
        let window = rig.open_app(child);
        rig.ask(Ask::Float { window, on: false });
        owner
    });
    let desk = rig.fake();
    let strokes = desk.height_of(Surface::FloatingRings(A)).unwrap();
    assert!(owners.iter().all(|&win| desk.height(win) < strokes));
    assert!(strokes < desk.height(tile));
}

#[test]
fn a_refused_window_never_gets_a_second_border_and_a_shake_hides_all_rings() {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    rig.ask(Ask::Style(Style {
        frame: Some(FRAME),
        ..look()
    }));
    let plain = rig.open("plain");
    let mut denied = app("denied");
    denied.denied = true;
    let other = rig.open_app(denied);
    assert!(!rig.fake().rings.contains_key(&other));
    assert!(rig.fake().rings.contains_key(&plain));
    let now = rig.now;
    rig.noren.changing(now);
    rig.step();
    assert!(rig.fake().rings.is_empty());
    rig.start(vec![monitor("1", 0)]);
    assert!(rig.fake().rings.contains_key(&plain));
}

#[test]
fn a_patch_needs_a_faded_tile_but_no_border_or_neighbour() {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    let style = Style {
        frame: Some(Frame { width: 0, ..FRAME }),
        blur: true,
        ..look()
    };
    rig.ask(Ask::Style(style.clone()));
    let a = rig.open("one");
    assert!(rig.fake().rings.is_empty());
    rig.desk_mut().faded.insert(a);
    rig.settle();
    let patch = &rig.fake().rings[&a];
    assert!(patch.blur && !patch.front);
    assert_eq!(patch.width, 0);
    assert_eq!(patch.bounds, Rect::new(0, 40, 1920, 1040));
    assert_eq!(rig.fake().edges[&a], (ACTIVE, true));
    let b = rig.open("two");
    assert_eq!(rig.fake().rings.len(), 1);
    assert_eq!(rig.fake().rings[&a].bounds, rig.rect(a));
    rig.desk_mut().faded.insert(b);
    rig.ask(Ask::Style(Style {
        frame: Some(FRAME),
        ..style.clone()
    }));
    assert!(rig.fake().rings[&b].blur && rig.fake().rings[&b].front);
    assert!(rig.fake().rings[&a].blur);
    let at = rig.rect(b).center();
    rig.ask(Ask::StartResize { at, button: None });
    assert!(rig.fake().rings.is_empty());
    rig.ask(Ask::PutDown {
        at: Some(at),
        button: None,
    });
    assert!(rig.fake().rings[&b].blur);
    rig.ask(Ask::Float {
        window: b,
        on: true,
    });
    assert!(!rig.fake().rings[&b].blur);
    rig.ask(Ask::Fullscreen {
        window: a,
        maximized: false,
    });
    assert!(!rig.fake().rings.contains_key(&a));
    rig.ask(Ask::LeaveFullscreen(a));
    rig.ask(Ask::Style(Style {
        frame: None,
        ..style
    }));
    assert!(rig.fake().rings.is_empty());
}

#[test]
fn fullscreen_keeps_a_black_edge_until_the_window_is_a_tile_again() {
    let (mut rig, [_, _, win, ..]) = desk();
    let tile = rig.rect(win);
    rig.ask(Ask::Fullscreen {
        window: win,
        maximized: false,
    });
    assert_eq!(rig.fake().edges[&win].0, Outline::Of([0; 3]));
    rig.ask(Ask::LeaveFullscreen(win));
    assert_eq!(rig.fake().edges[&win].0, ACTIVE);

    rig.tiles_fill = false;
    rig.ask(Ask::Style(Style {
        frame: Some(FRAME),
        ..look()
    }));
    assert!(rig.fake().rings.contains_key(&win));
    rig.desk_mut().app(win).seen.framed = false;
    rig.desk_mut().moves(win, Rect::new(0, 0, 1920, 1080));
    rig.settle();
    assert!(!rig.fake().rings.contains_key(&win));
    assert_eq!(rig.fake().edges[&win].0, Outline::Of([0; 3]));
    rig.desk_mut().app(win).seen.framed = true;
    rig.desk_mut().moves(win, tile);
    rig.settle();
    assert!(rig.fake().rings.contains_key(&win));
}

#[test]
fn the_line_stands_in_for_a_drag_a_split_and_a_maximized_window() {
    let mut rig = Rig::new();
    rig.tiles_fill = false;
    let a = rig.open("a");
    let b = rig.open("b");
    rig.ask(Ask::Style(Style {
        frame: Some(FRAME),
        ..look()
    }));
    let at = rig.rect(b).center();
    rig.ask(Ask::StartResize { at, button: None });
    assert!(rig.fake().rings.is_empty());
    assert_eq!(lit(&rig), [b]);
    rig.ask(Ask::PutDown {
        at: Some(at),
        button: None,
    });
    assert_eq!(rig.fake().rings.len(), 2);
    rig.ask(Ask::Float {
        window: b,
        on: true,
    });
    let size = rig.rect(b).size();
    rig.desk_mut().grab(b, true);
    rig.step();
    assert_eq!(rig.fake().rings.keys().copied().collect::<Vec<_>>(), [a]);
    assert_eq!(rig.fake().edges[&b], (ACTIVE, true));
    rig.desk_mut().grab(b, false);
    rig.settle();
    assert_eq!(rig.fake().rings[&b].radius, 0);
    assert_eq!(rig.fake().edges[&b], (Outline::Without, true));
    rig.ask(Ask::Fullscreen {
        window: b,
        maximized: true,
    });
    assert_eq!(rig.rect(b), Rect::new(0, 40, 1920, 1040));
    assert!(!rig.fake().rings.contains_key(&b));
    assert_eq!(rig.fake().edges[&b], (ACTIVE, true));
    rig.ask(Ask::LeaveFullscreen(b));
    rig.ask(Ask::Style(look()));
    assert_eq!(rig.rect(b).size(), size);
    assert!(rig.fake().rings.is_empty());
}

pub const ACTIVE: Outline = Outline::Of([0x33, 0xCC, 0xFF]);
pub const INACTIVE: Outline = Outline::Of([0x59, 0x59, 0x59]);

pub fn look() -> Style {
    Style {
        active: ACTIVE,
        inactive: INACTIVE,
        square: true,
        ..Style::default()
    }
}

/// [`Rig::desk`] with an outline: five tiles on two monitors, the third in front.
fn desk() -> (Rig, [WinId; 5]) {
    let (mut rig, wins) = Rig::desk();
    rig.ask(Ask::Style(look()));
    rig.desk_mut().trims = 0;
    (rig, wins)
}

/// Who has the active colour. All the others have the other one.
fn lit(rig: &Rig) -> Vec<WinId> {
    let edges = rig.fake().edges.iter();
    let edges = edges.filter(|(win, _)| rig.fake().is_open(**win));
    let (lit, others): (Vec<_>, Vec<_>) = edges.partition(|(_, (line, _))| *line == ACTIVE);
    assert!(
        others.iter().all(|(_, (line, _))| *line == INACTIVE),
        "{others:?}"
    );
    lit.into_iter().map(|(win, _)| *win).collect()
}

#[test]
fn the_window_in_front_has_the_active_colour_and_the_others_the_other() {
    let (mut rig, [one, two, three, four, _]) = desk();
    assert_eq!(rig.fake().edges.len(), 5, "hidden ones as well");
    assert!(rig.fake().edges.values().all(|(_, square)| *square));
    assert_eq!(lit(&rig), [three]);

    // Whoever brings it there, it is two calls, and the same two once more with the corners.
    rig.ask(Ask::FocusWindow(two));
    assert_eq!((lit(&rig), rig.fake().trims), (vec![two], 6));
    rig.desk_mut().activate(one);
    rig.settle();
    assert_eq!((lit(&rig), rig.fake().trims), (vec![one], 12));
    rig.ask(Ask::FocusMonitor(B));
    assert_eq!((lit(&rig), rig.fake().trims), (vec![four], 18));

    // Nor does it cost more to go to another workspace, and there is none on an empty one.
    rig.ask(Ask::FocusMonitor(A));
    rig.desk_mut().trims = 0;
    rig.ask(Ask::FocusWorkspace("3".into()));
    assert_eq!(rig.fake().trims, 6);
    rig.ask(Ask::FocusWorkspace("9".into()));
    assert_eq!((lit(&rig), rig.fake().trims), (vec![], 9));
}

/// Windows Terminal and VS Code do, for the window that comes and the one that goes, and only once
/// Windows has told everybody. Ours written at once was gone each time, and written once more later
/// it stayed. ChatGPT's window rounds its corners after we have squared them.
#[test]
fn a_program_that_writes_an_edge_of_its_own_does_not_keep_it() {
    let (mut rig, [one, _, three, ..]) = desk();
    // A menu comes and goes over the same window.
    type Goes = fn(&mut FakeDesk, WinId);
    let turns: [(Goes, Vec<WinId>); 3] = [
        (FakeDesk::activate, vec![one, three]),
        (|desk, _| desk.look_away(), vec![one]),
        (|desk, _| desk.look_back(), vec![one]),
    ];
    for (go, writes) in turns {
        go(rig.desk_mut(), one);
        rig.step();
        let at_once = rig.now;
        for win in writes {
            let edge = rig.desk_mut().edges.get_mut(&win).expect("it has one");
            *edge = (Outline::Own, false);
        }
        let next = rig.pass(ONCE_MORE - 1).again;
        assert_eq!(next, Some(at_once + ONCE_MORE));
        rig.pass(1);
        let both = [one, three].map(|win| rig.fake().edges[&win]);
        assert_eq!(both, [(ACTIVE, true), (INACTIVE, true)]);
        rig.settle();
    }
}

#[test]
fn it_changes_when_the_window_is_seen_in_front_and_not_when_it_is_asked_for() {
    let (mut rig, [_, two, three, ..]) = desk();
    rig.desk_mut().slow = true;
    rig.ask(Ask::FocusWindow(two));
    assert_eq!(lit(&rig), [three], "nobody is there yet");
    rig.desk_mut().arrives();
    rig.settle();
    assert_eq!(lit(&rig), [two]);
}

#[test]
fn a_menu_changes_nothing() {
    let (mut rig, [.., three, _, _]) = desk();
    for shell in [
        FakeDesk::look_away,
        FakeDesk::show_desktop,
        FakeDesk::nobody,
    ] {
        shell(rig.desk_mut());
        rig.settle();
        // Once more, as that one is no longer in front.
        assert_eq!((lit(&rig), rig.fake().trims), (vec![three], 2));
    }
}

#[test]
fn a_new_window_gets_its_colour_and_the_next_one_when_it_closes() {
    let (mut rig, [.., three, _, _]) = desk();
    let six = rig.open("six");
    assert_eq!(lit(&rig), [six]);
    rig.ask(Ask::Close(six));
    assert_eq!(
        rig.noren.core().foreground(),
        Foreground::Known(Focus::Win(three))
    );
    assert_eq!(lit(&rig), [three]);
}

#[test]
fn a_new_look_reaches_every_window_and_the_same_one_none() {
    let (mut rig, [.., three, _, _]) = desk();
    rig.ask(Ask::Style(look()));
    assert_eq!(rig.fake().trims, 0);
    let (red, none) = (Outline::Of([255, 0, 0]), Outline::Without);
    rig.ask(Ask::Style(Style {
        active: red,
        inactive: none,
        square: false,
        ..look()
    }));
    for (win, (line, square)) in &rig.fake().edges {
        assert_eq!((*line == red, *square), (*win == three, false));
        assert!(*line == red || *line == none);
    }
}

#[test]
fn one_that_floats_has_the_corners_of_a_tile() {
    let (mut rig, [.., three, _, _]) = desk();
    let window = three;
    for on in [true, false] {
        rig.ask(Ask::Float { window, on });
        assert_eq!(rig.fake().edges[&three], (ACTIVE, true));
    }
}

#[test]
fn every_window_has_its_own_edge_back_when_noren_ends() {
    let (mut rig, [one, ..]) = desk();
    rig.desk_mut().app(one).seen.on_top = true;
    rig.settle();
    let own = (Outline::Own, false);
    assert_eq!(rig.fake().edges[&one], own, "no longer ours");
    rig.noren.untrim();
    assert!(rig.fake().edges.values().all(|edge| *edge == own));
}

/// One of us was killed and has left its colours, and what is there now has no outline.
#[test]
fn what_one_that_was_killed_has_left_goes_at_the_next_start() {
    let mut rig = Rig::unstarted();
    rig.admits = true;
    let old = ["one", "two"].map(|name| rig.desk_mut().open(app(name)));
    for win in old {
        rig.desk_mut().edges.insert(win, (ACTIVE, true));
    }
    rig.say(Ask::Style(Style::default())).unwrap();
    rig.start(vec![monitor("1", 0)]);
    let new = rig.open("new");
    let own = (Outline::Own, false);
    assert_eq!(old.map(|win| rig.fake().edges[&win]), [own; 2]);
    assert!(
        !rig.fake().edges.contains_key(&new),
        "nobody has been at it"
    );
}

#[test]
fn one_that_windows_denies_us_is_asked_once() {
    let (mut rig, [.., three, _, _]) = desk();
    let mut admin = app("admin");
    admin.seen.elevated = true;
    let admin = rig.open_app(admin);
    let asked = rig.fake().trims;
    for win in [three, admin, three, admin] {
        rig.desk_mut().activate(win);
        rig.settle();
    }
    assert_eq!(rig.fake().trims, asked + 12, "the other one only");
    assert!(!rig.fake().edges.contains_key(&admin));
    assert_eq!(lit(&rig), []);
}

/// Nothing is said while the monitors change, and what has changed meanwhile afterwards.
#[test]
fn it_waits_for_the_monitors() {
    let (mut rig, [one, ..]) = desk();
    let now = rig.now;
    rig.noren.changing(now);
    rig.desk_mut().activate(one);
    rig.step();
    assert_eq!(rig.fake().trims, 0);
    rig.start(vec![monitor("1", 0), monitor("2", 1920)]);
    let Foreground::Known(Focus::Win(front)) = rig.noren.core().foreground() else {
        panic!("somebody is in front");
    };
    assert_eq!(lit(&rig), [front]);
}
