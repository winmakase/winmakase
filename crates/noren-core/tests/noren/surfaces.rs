//! Our own windows come and go, and nobody else's changes sides.

use noren_core::{
    KINDS, MonitorId, Neighbour, Picture, Pictures, Rect, Surface, are_covered, plan_ground,
    plan_pictures, plan_surfaces,
};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Ours(Surface),
    Shown(u32),
    Hidden(u32),
}

fn apply(stack: &mut Vec<Item>, monitors: &[u32]) {
    let monitors: Vec<MonitorId> = monitors.iter().map(|id| MonitorId(*id)).collect();
    let ours = |item: &Item| match item {
        Item::Ours(surface) => Some(*surface),
        _ => None,
    };
    let have: Vec<Surface> = stack.iter().filter_map(ours).collect();
    for (surface, after) in plan_surfaces(&have, &monitors) {
        stack.retain(|item| *item != Item::Ours(surface));
        let after = after.map(Item::Ours);
        let at = stack.iter().position(|item| Some(*item) == after);
        assert_eq!(at.is_none(), after.is_none(), "after one that is not there");
        stack.insert(at.map_or(0, |at| at + 1), Item::Ours(surface));
    }
    stack.retain(|item| ours(item).is_none_or(|s| monitors.contains(&s.monitor())));
    let ordered: Vec<Surface> = stack.iter().filter_map(ours).collect();
    let kinds = KINDS.iter();
    let expected = kinds.flat_map(|kind| monitors.iter().map(|monitor| kind(*monitor)));
    assert_eq!(ordered, expected.collect::<Vec<_>>());
}

#[test]
fn monitors_come_and_go_and_no_window_changes_sides() {
    let mut stack = Vec::new();
    apply(&mut stack, &[1, 2]);
    let at = |stack: &[Item], surface| {
        let found = stack.iter().position(|item| *item == Item::Ours(surface));
        found.expect("there") + 1
    };
    let shown = at(&stack, Surface::Dimmer(MonitorId(2)));
    stack.insert(shown, Item::Shown(1));
    let hidden = at(&stack, Surface::Sheet(MonitorId(2)));
    stack.insert(hidden, Item::Hidden(2));
    for monitors in [&[2][..], &[1, 2], &[1, 2, 3], &[3], &[4, 5], &[1, 5]] {
        apply(&mut stack, monitors);
        let backdrop = |item: &Item| matches!(item, Item::Ours(Surface::Backdrop(_)));
        let sheet = |item: &Item| matches!(item, Item::Ours(Surface::Sheet(_)));
        let first = stack.iter().position(backdrop).expect("a backdrop");
        let last = stack.iter().rposition(sheet).expect("a sheet");
        let place = |of| stack.iter().position(|item| *item == of).expect("there");
        assert!(place(Item::Shown(1)) < first, "{monitors:?}: {stack:?}");
        assert!(place(Item::Hidden(2)) > last, "{monitors:?}: {stack:?}");
    }
}

const LEFT: Rect = Rect {
    x: -1920,
    y: 0,
    w: 1920,
    h: 1200,
};
const RIGHT: Rect = Rect {
    x: 0,
    y: 0,
    w: 2560,
    h: 1440,
};
/// Our backdrops on them, and the shell's wallpapers.
const ON: [isize; 2] = [10, 11];
const OF: [isize; 2] = [20, 21];

fn picture(on: isize, of: isize, x: i32, monitor: Rect) -> Picture {
    let at = Rect::new(x, 0, monitor.w, monitor.h);
    Picture { on, of, at }
}

#[test]
fn a_backdrop_shows_the_wallpaper_of_its_own_monitor() {
    let grounds = [(ON[0], LEFT), (ON[1], RIGHT)];
    let monitors = [LEFT, RIGHT];
    let panels = [(OF[1], RIGHT), (OF[0], LEFT)];
    let both = [
        picture(ON[0], OF[0], 0, LEFT),
        picture(ON[1], OF[1], 0, RIGHT),
    ];
    assert_eq!(plan_pictures(&grounds, &monitors, &panels), both);
    // A plugin has put something as large over the left one, and something small on it.
    let small = Rect::new(-1800, 100, 300, 200);
    let panels = [(30, LEFT), (31, small), (OF[1], RIGHT), (OF[0], LEFT)];
    assert_eq!(plan_pictures(&grounds, &monitors, &panels), both);
    // The left wallpaper has yet to follow its monitor, and there is none at all at first.
    let panels = [(OF[0], RIGHT), (31, small)];
    let right = [picture(ON[1], OF[0], 0, RIGHT)];
    assert_eq!(plan_pictures(&grounds, &monitors, &panels), right);
    assert_eq!(plan_pictures(&grounds, &monitors, &[]), []);
}

#[test]
fn the_backdrop_that_covers_for_all_shows_each_wallpaper_where_it_was() {
    let all = Rect::new(-1920, 0, 1920 + 2560, 1440);
    let panels = [(OF[0], LEFT), (OF[1], RIGHT)];
    let shown = plan_pictures(&[(ON[0], all)], &[LEFT, RIGHT], &panels);
    let expected = [
        picture(ON[0], OF[0], 0, LEFT),
        picture(ON[0], OF[1], 1920, RIGHT),
    ];
    assert_eq!(shown, expected);
}

/// Spreading one backdrop over all takes the wallpapers along, for which Windows can keep us waiting.
#[test]
fn nothing_is_spread_when_monitors_go_and_the_others_stay() {
    let middle = Rect::new(0, 0, 3840, 1600);
    let [left, right] = [
        Rect::new(-1200, -79, 1200, 1920),
        Rect::new(3840, -458, 2560, 2880),
    ];
    let ours = [left, middle, right];
    for stay in [&[middle, right][..], &[middle], &[right], &[]] {
        assert!(are_covered(stay, &ours), "{stay:?}");
    }
    // The one screen that a KVM leaves is a new one, and the place of a bar is part of it.
    assert!(are_covered(&[Rect::new(0, 0, 1920, 1080)], &ours));
    // Another is the first one now and lies elsewhere, one comes where none was, and one lies over two.
    let moved = Rect::new(0, 0, 2560, 2880);
    for bare in [
        moved,
        Rect::new(6400, 0, 1920, 1080),
        Rect::new(-600, 0, 1200, 1080),
    ] {
        assert!(!are_covered(&[middle, bare], &ours), "{bare:?}");
    }
    assert!(!are_covered(&[middle], &[]));
}

#[test]
fn a_monitor_without_a_picture_is_known() {
    let grounds = [(ON[0], LEFT), (ON[1], RIGHT)];
    let mut pictures = Pictures::default();
    let mut told = |panels: &[(isize, Rect)]| {
        let wanted = plan_pictures(&grounds, &[LEFT, RIGHT], panels);
        // Windows does not let us have this one.
        pictures.show(&wanted, |picture| (picture.of != 30).then_some(()));
        let told = pictures.told(panels.len(), &grounds);
        (told.marked, told.shown, told.plain)
    };
    assert_eq!(told(&[]), (0, vec![], vec![LEFT, RIGHT]));
    let both = [(OF[0], LEFT), (OF[1], RIGHT)];
    assert_eq!(told(&both), (2, vec![LEFT, RIGHT], vec![]));
    assert_eq!(told(&[(30, LEFT), both[1]]), (2, vec![RIGHT], vec![LEFT]));
}

#[test]
fn a_picture_is_made_once_and_goes_only_when_its_successor_is_there() {
    /// Says when it is dropped, as Windows is told then.
    struct Kept(isize, Rc<RefCell<Vec<String>>>);
    impl Drop for Kept {
        fn drop(&mut self) {
            self.1.borrow_mut().push(format!("{} goes", self.0));
        }
    }
    let said: Rc<RefCell<Vec<String>>> = Rc::default();
    let mut pictures = Pictures::default();
    let mut show = |of: &[isize], works: bool| {
        let wanted: Vec<Picture> = of.iter().map(|of| picture(ON[0], *of, 0, LEFT)).collect();
        pictures.show(&wanted, |picture| {
            said.borrow_mut().push(format!("{} made", picture.of));
            works.then(|| Kept(picture.of, said.clone()))
        });
        std::mem::take(&mut *said.borrow_mut())
    };
    assert_eq!(show(&[20], true), ["20 made"]);
    assert_eq!(show(&[20], true), [] as [&str; 0]);
    // The shell has started again, with another window.
    assert_eq!(show(&[21], true), ["21 made", "20 goes"]);
    assert_eq!(show(&[], true), ["21 goes"]);
    // Windows says no, and is asked again the next time.
    assert_eq!(show(&[22], false), ["22 made"]);
    assert_eq!(show(&[22], true), ["22 made"]);
}

#[test]
fn ours_go_over_the_wallpaper_and_under_every_tile_there() {
    use Neighbour::{Other, Tile, Wallpaper};
    let under = |stack: &[(char, Neighbour)]| {
        let all = plan_ground(stack.iter().copied());
        all.into_iter().collect::<String>()
    };
    let (tile, tray, wallpaper) = (('t', Tile), ('o', Other), ('w', Wallpaper));
    assert_eq!(under(&[tile, wallpaper]), "t");
    assert_eq!(under(&[tray, wallpaper]), "o");
    // One that was hidden when the last of us ended lies under it.
    assert_eq!(under(&[tray, wallpaper, tile]), "o");
    assert_eq!(under(&[wallpaper, tray, tile]), "");
    assert_eq!(
        under(&[tray, tile, tray]),
        "to",
        "that may be the wallpaper"
    );
    assert_eq!(under(&[tray]), "");
}

/// Windows says no to a place right under an administrator's window.
#[test]
fn where_ours_may_not_lie_under_a_window_they_go_further_down_and_only_then_up() {
    use Neighbour::{Other, Tile, Wallpaper};
    let stack = [
        ('a', Other),
        ('b', Tile),
        ('c', Tile),
        ('d', Other),
        ('e', Other),
        ('w', Wallpaper),
        ('f', Other),
    ];
    assert_eq!(plan_ground(stack), ['c', 'd', 'e', 'b', 'a']);
    // A desk of 25 December 2026 with no tile on screen: over the wallpaper an administrator's
    // window that can be seen through and covers all monitors, and one that Windows hides.
    let stack = [
        ('x', Other),
        ('A', Tile),
        ('y', Other),
        ('B', Other),
        ('w', Wallpaper),
    ];
    let first = |stack: &[(char, Neighbour)]| {
        let all = plan_ground(stack.iter().copied());
        all.into_iter().find(char::is_ascii_lowercase)
    };
    assert_eq!(first(&stack), Some('y'), "what is seen stays over ours");
    let without = [stack[0], stack[1], stack[3], stack[4]];
    assert_eq!(first(&without), Some('x'), "at worst they cover it");
    assert_eq!(first(&without[1..]), None);
}

/// Before the shell is there ours went over an administrator's window that was open already, and it
/// was not to be seen on any workspace (tmp-folder-1227-132836).
#[test]
fn before_there_is_a_wallpaper_ours_go_down_past_what_nobody_sees() {
    use Neighbour::{Other, Tile, Unseen};
    let stack = [
        ('a', Tile),
        ('B', Tile),
        ('H', Unseen),
        ('h', Unseen),
        ('p', Other),
        ('i', Unseen),
    ];
    assert_eq!(plan_ground(stack), ['B', 'H', 'h', 'a']);
}
