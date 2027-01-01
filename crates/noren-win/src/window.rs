//! Which windows count, and where their edges are.

use noren_core::Rect;
use windows_sys::Win32::Graphics::Dwm::{DWM_CLOAKED_INHERITED, DWM_CLOAKED_SHELL};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

/// The widest border Windows has been seen to draw nothing in is 10 pixels at 96
/// dots per inch, so 30 at 288.
const BORDER: i32 = 40;

/// What decides whether a visible window counts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Facts {
    pub style: u32,
    pub ex: u32,
    pub owned: bool,
    pub cloaked: bool,
    pub size: (i32, i32),
}

/// The shell hides it, or the window it belongs to. That is what it does with each window of
/// a desktop of Windows' own that the user has left. It also does so with a suspended Store
/// app, which has never been seen then.
pub(crate) fn stayed_behind(cloak: u32) -> bool {
    cloak & (DWM_CLOAKED_SHELL | DWM_CLOAKED_INHERITED) != 0
}

/// The mouse goes through it to what is under it: it lies over windows and is none.
pub(crate) fn lets_through(ex: u32) -> bool {
    let through = WS_EX_LAYERED | WS_EX_TRANSPARENT;
    ex & through == through
}

/// What the user would call a window: all that Alt+Tab lists, and dialogs. Menus,
/// tooltips, input-method windows and drag pictures are not.
pub(crate) fn counts(facts: &Facts) -> bool {
    let named = facts.style & WS_CAPTION == WS_CAPTION;
    let listed = facts.ex & WS_EX_APPWINDOW != 0;
    let aside = facts.ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0;
    let aside = aside || lets_through(facts.ex);
    let (w, h) = facts.size;
    !facts.cloaked && w > 0 && h > 0 && (listed || !aside) && (listed || named || !facts.owned)
}

/// Windows hides a window that hangs and shows a picture of it in its place, which is a
/// window with a title, a frame and a place in Alt+Tab. `denied` says that its program is
/// out of our reach.
pub(crate) fn is_picture(class: &str, denied: bool) -> bool {
    denied && class == "Ghost"
}

/// Where a window comes up that Windows keeps at `kept` while it is minimised. That is
/// counted from the corner of the work area, for all but tool windows.
pub(crate) fn on_screen(kept: &Rect, ex: u32, screen: &Rect, work: &Rect) -> Rect {
    if ex & WS_EX_TOOLWINDOW != 0 {
        return *kept;
    }
    let (x, y) = (kept.x + work.x - screen.x, kept.y + work.y - screen.y);
    Rect::new(x, y, kept.w, kept.h)
}

/// The other way round: what Windows has to keep for a window to be at `place`.
pub(crate) fn to_keep(place: &Rect, ex: u32, screen: &Rect, work: &Rect) -> Rect {
    on_screen(place, ex, work, screen)
}

/// The part of a window at each side that nobody can see. Windows 11 draws a window
/// smaller than it is and keeps the rest to resize it by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Border {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Border {
    /// None when the two rectangles are not of the same moment.
    pub fn between(outer: &Rect, drawn: &Rect) -> Option<Self> {
        let border = Self {
            left: drawn.x - outer.x,
            top: drawn.y - outer.y,
            right: outer.right() - drawn.right(),
            bottom: outer.bottom() - drawn.bottom(),
        };
        let sides = [border.left, border.top, border.right, border.bottom];
        let likely = sides.iter().all(|side| (0..=BORDER).contains(side));
        likely.then_some(border)
    }

    pub fn inside(&self, outer: &Rect) -> Rect {
        Rect::new(
            outer.x + self.left,
            outer.y + self.top,
            outer.w - self.left - self.right,
            outer.h - self.top - self.bottom,
        )
    }

    pub fn around(&self, drawn: &Rect) -> Rect {
        Rect::new(
            drawn.x - self.left,
            drawn.y - self.top,
            drawn.w + self.left + self.right,
            drawn.h + self.top + self.bottom,
        )
    }
}

/// The border that a window is to be asked for with: what it had when it was last seen and was
/// not maximised. While it is, it has another one, and it is not maximised any more in the place
/// that we give it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Frame(Option<Border>);

impl Frame {
    /// Where the window can be seen.
    pub fn seen(&mut self, outer: &Rect, drawn: Option<Rect>, maximized: bool) -> Rect {
        let now = drawn.and_then(|drawn| Border::between(outer, &drawn));
        if !maximized {
            self.0 = now.or(self.0);
        }
        now.or(self.0).unwrap_or_default().inside(outer)
    }

    pub fn around(&self, place: &Rect) -> Rect {
        self.0.unwrap_or_default().around(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
    };

    #[test]
    fn windows_and_dialogs_count_and_what_pops_up_does_not() {
        let plain = Facts {
            style: WS_OVERLAPPEDWINDOW,
            ex: 0,
            owned: false,
            cloaked: false,
            size: (800, 600),
        };
        let popup = |ex, owned| Facts {
            style: WS_POPUP,
            ex,
            owned,
            ..plain
        };
        let dialog = Facts {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU,
            owned: true,
            ..plain
        };
        let app_without_frame = Facts {
            style: WS_POPUP | WS_THICKFRAME,
            ..plain
        };
        for (what, facts, expected) in [
            ("an ordinary window", plain, true),
            ("a dialog", dialog, true),
            ("an app that draws its own frame", app_without_frame, true),
            ("a game that fills the screen", popup(0, false), true),
            (
                "a menu",
                popup(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, true),
                false,
            ),
            ("a list that drops down", popup(0, true), false),
            (
                "a drag picture",
                popup(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT, false),
                false,
            ),
            (
                "a counter drawn over a game",
                popup(WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT, false),
                false,
            ),
            (
                "a keyboard on screen",
                popup(WS_EX_NOACTIVATE, false),
                false,
            ),
            (
                "a tool window that asks to be listed",
                popup(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW, true),
                true,
            ),
            (
                "a suspended Store app",
                Facts {
                    cloaked: true,
                    ..plain
                },
                false,
            ),
            (
                "a window without a size",
                Facts {
                    size: (0, 0),
                    ..plain
                },
                false,
            ),
        ] {
            assert_eq!(counts(&facts), expected, "{what}");
        }
    }

    /// As read on the owner's desk: Omarchy's shell, and an overlay of another program. In the
    /// Sandbox every one of the shell's is a tool window as well, which alone keeps it out.
    #[test]
    fn what_lies_around_the_windows_of_a_real_desk_does_not_count() {
        let there = |ex, size| Facts {
            style: WS_POPUP,
            ex,
            owned: false,
            cloaked: false,
            size,
        };
        let still = WS_EX_LAYERED | WS_EX_NOACTIVATE;
        let bar = there(still | WS_EX_TOPMOST, (3840, 26));
        let panel = there(still | WS_EX_TOPMOST | WS_EX_TRANSPARENT, (579, 1600));
        // As large as its monitor, under everything, and not above it like the others.
        let wallpaper = there(still, (3840, 1600));
        let overlay = there(still | WS_EX_TRANSPARENT, (7600, 2880));
        for facts in [bar, panel, wallpaper, overlay] {
            assert!(!counts(&facts), "{facts:?}");
        }
        // Those the mouse goes through are out for that as well. For the bar and the
        // wallpaper it is only that they never take the keyboard.
        let could = |facts: Facts| Facts {
            ex: facts.ex & !WS_EX_NOACTIVATE,
            ..facts
        };
        assert!(!counts(&could(panel)) && !counts(&could(overlay)));
        assert!(counts(&could(bar)) && counts(&could(wallpaper)));

        // The shell's menu does take it. That it is a tool window is all there is to tell it
        // from a program that draws its own frame.
        let menu = there(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            (3840, 1600),
        );
        assert!(!counts(&menu));
        assert!(counts(&Facts {
            ex: menu.ex & !WS_EX_TOOLWINDOW,
            ..menu
        }));
    }

    /// It lies over everything and is as large as the monitor, and is no window for that. One that
    /// asks for a place in the taskbar is listed all the same, so the mouse is asked about by itself.
    #[test]
    fn what_lies_over_a_whole_monitor_is_left_out() {
        let over = |ex, cloaked| Facts {
            style: WS_POPUP,
            ex: ex | WS_EX_TOPMOST,
            owned: false,
            cloaked,
            size: (3840, 1600),
        };
        assert!(counts(&over(0, false)), "a game does count");
        let through = WS_EX_LAYERED | WS_EX_TRANSPARENT;
        for ex in [WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, through] {
            assert!(!counts(&over(ex, false)), "{ex:#x}");
        }
        assert!(!counts(&over(0, true)), "cloaked");
        assert!(counts(&over(through | WS_EX_APPWINDOW, false)));
        assert!(lets_through(through | WS_EX_APPWINDOW));
        assert!(!lets_through(WS_EX_LAYERED) && !lets_through(WS_EX_TRANSPARENT));
    }

    #[test]
    fn the_picture_of_a_window_that_hangs_is_no_window() {
        // It belongs to the desktop's own window manager, which nobody may open.
        assert!(is_picture("Ghost", true));
        assert!(!is_picture("Ghost", false), "a game may be called that");
        assert!(!is_picture("Notepad", true), "one with more rights");
    }

    #[test]
    fn a_minimised_window_comes_back_where_it_was() {
        // With a bar of 26 pixels at the top.
        let was = Rect::new(120, 146, 800, 600);
        let kept = Rect::new(120, 120, 800, 600);
        let screen = Rect::new(0, 0, 1920, 1080);
        let work = Rect::new(0, 26, 1920, 1054);
        assert_eq!(on_screen(&kept, 0, &screen, &work), was);
        assert_eq!(to_keep(&was, 0, &screen, &work), kept);
        assert_eq!(on_screen(&was, WS_EX_TOOLWINDOW, &screen, &work), was);
        assert_eq!(to_keep(&was, WS_EX_TOOLWINDOW, &screen, &work), was);
        // A second monitor, with its bar at the left.
        let screen = Rect::new(1920, -200, 1280, 1024);
        let work = Rect::new(1970, -200, 1230, 1024);
        let kept = Rect::new(2000, 0, 800, 600);
        let was = Rect::new(2050, 0, 800, 600);
        assert_eq!(on_screen(&kept, 0, &screen, &work), was);
        assert_eq!(to_keep(&was, 0, &screen, &work), kept);
    }

    #[test]
    fn a_window_is_asked_for_with_its_unseen_border() {
        // As read on the test desk, Windows 11 build 26300.
        let outer = Rect::new(3840, -360, 1280, 2500);
        let drawn = Rect::new(3850, -360, 1260, 2490);
        let border = Border::between(&outer, &drawn).unwrap();
        assert_eq!(border.inside(&outer), drawn);
        assert_eq!(border.around(&drawn), outer);
        // One rectangle from before a move and one from after it say nothing.
        assert_eq!(Border::between(&outer, &Rect::new(0, 0, 1260, 2490)), None);
    }

    /// It stood 2 pixels too wide and 9 too high in its tile, and that was taken for a size of its
    /// own (tmp-max-1226-165953, Windows 11 build 26300).
    #[test]
    fn a_window_that_was_maximised_is_asked_for_with_the_border_it_has_afterwards() {
        let outer = Rect::new(958, 10, 959, 1019);
        let tile = Rect::new(965, 10, 945, 1012);
        let mut frame = Frame::default();
        assert_eq!(frame.seen(&outer, Some(tile), false), tile);
        // Our place came when its program had maximised it: it stands there, and is still maximised.
        let maximized = Rect::new(966, 18, 943, 1003);
        assert_eq!(frame.seen(&outer, Some(maximized), true), maximized);
        assert_eq!(frame.around(&tile), outer);
    }
}
