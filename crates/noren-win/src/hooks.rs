//! How the desk hears that something changed. An event is only a reason to look: what
//! it says is never believed.

use crate::mouse;
use crate::programs::Whose;
use crate::sys::{Hwnd, belongs_to, is_top_level, is_wallpaper, keyboard_mark, outer};
use noren_core::Rect;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// First and last of each run of events that can mean something to a tiler.
const EVENTS: [(u32, u32); 7] = [
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
    (EVENT_SYSTEM_MENUPOPUPSTART, EVENT_SYSTEM_MENUPOPUPEND),
    (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
    (EVENT_OBJECT_STATECHANGE, EVENT_OBJECT_NAMECHANGE),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];

/// The window that the user takes along with the mouse, or 0.
#[derive(Clone, Copy, Default)]
struct Hand {
    window: Hwnd,
    /// At its last move.
    size: (i32, i32),
    /// Where it was last sent, and for how many such calls it has not moved yet.
    sent: Rect,
    on_its_way: u32,
}

thread_local! {
    static NEWS: Cell<bool> = const { Cell::new(false) };
    /// The windows it was about since the last look.
    static CHANGED: RefCell<HashSet<Hwnd>> = RefCell::default();
    /// The windows the last look listed, and the surfaces of the shell that wanted the keyboard.
    static LISTED: RefCell<HashSet<Hwnd>> = RefCell::default();
    /// The window in front and its thread, if that one was not listed.
    static UNLISTED: Cell<(Hwnd, u32)> = const { Cell::new((0, 0)) };
    static WHOSE: RefCell<Option<Whose>> = const { RefCell::new(None) };
    static HAND: Cell<Hand> = Cell::default();
    /// The shell's wallpapers, as they were last found.
    static PAPERS: RefCell<Vec<Hwnd>> = const { RefCell::new(Vec::new()) };
    /// One of them has come, gone or moved since.
    static PAPER: Cell<bool> = const { Cell::new(false) };
}

/// True once after each time something may have changed.
pub(crate) fn news() -> bool {
    NEWS.take()
}

pub(crate) fn tell() {
    NEWS.set(true);
}

/// The windows something was said of since this was last asked.
pub(crate) fn changed() -> HashSet<Hwnd> {
    CHANGED.take()
}

pub(crate) fn listed(windows: impl Iterator<Item = Hwnd>) {
    LISTED.with_borrow_mut(|listed| {
        listed.clear();
        listed.extend(windows);
    });
}

/// Its moves are the user's from now on, and no news.
pub(crate) fn takes_along(window: Hwnd) {
    if in_hand() != window {
        HAND.set(Hand {
            window,
            ..Hand::default()
        });
    }
}

pub(crate) fn in_hand() -> Hwnd {
    HAND.get().window
}

/// It was given this place, borders and all.
pub(crate) fn sent_along(sent: Rect) {
    let hand = HAND.get();
    let on_its_way = hand.on_its_way + 1;
    HAND.set(Hand {
        sent,
        on_its_way,
        ..hand
    });
}

/// It has moved for every place that it was given, or is in the last. More of them would only wait in
/// its program, and be old when their turn comes. That the program answers says nothing: questions
/// overtake places, any number of them (tmp-feel-1226-154913).
pub(crate) fn has_arrived() -> bool {
    let hand = HAND.get();
    hand.on_its_way == 0 || outer(hand.window) == Some(hand.sent)
}

/// Whether this has only gone along with the mouse. With another size it has done something itself,
/// on a monitor with other dots, say.
fn went_along(window: Hwnd) -> bool {
    let mut hand = HAND.get();
    let there = (window == hand.window).then(|| outer(window)).flatten();
    let Some(size) = there.map(|rect| rect.size()) else {
        return false;
    };
    let was = std::mem::replace(&mut hand.size, size);
    hand.on_its_way = hand.on_its_way.saturating_sub(1);
    HAND.set(hand);
    size == was
}

/// This one is in front and not listed, or none is with 0. Whether it can be seen is news then,
/// and so is a menu of its thread.
pub(crate) fn unlisted(window: Hwnd) {
    UNLISTED.set((window, belongs_to(window).1));
}

/// True once after each time the shell's wallpapers may be others, or elsewhere.
pub(crate) fn new_paper() -> bool {
    PAPER.take()
}

/// One of the shell's wallpapers, as they were last found.
pub(crate) fn paper() -> Option<Hwnd> {
    PAPERS.with_borrow(|papers| papers.first().copied())
}

pub(crate) fn papers(windows: impl Iterator<Item = Hwnd>) {
    PAPERS.set(windows.collect());
}

/// A window that was not listed may have to be now. One we may not see is asked for
/// nothing but the number of its program.
fn may_be_new(window: Hwnd) -> bool {
    let (process, _) = belongs_to(window);
    let ours = |whose: &Option<Whose>| whose.as_ref().is_some_and(|whose| whose.has(process));
    WHOSE.with_borrow(ours) && is_top_level(window)
}

/// The hooks, which are heard only on the thread that made them, when it takes its
/// messages.
pub(crate) struct Hooks(Vec<HWINEVENTHOOK>);

impl Hooks {
    pub fn new(whose: Whose) -> Self {
        WHOSE.set(Some(whose));
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let hook = |(first, last)| {
            let module = std::ptr::null_mut();
            // SAFETY: the callback is below and lives as long as the program.
            let hook = unsafe { SetWinEventHook(first, last, module, Some(on_event), 0, 0, flags) };
            assert!(!hook.is_null(), "Windows would not say what happens");
            hook
        };
        Self(EVENTS.into_iter().map(hook).collect())
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        for hook in &self.0 {
            // SAFETY: made on this thread.
            unsafe { UnhookWinEvent(*hook) };
        }
    }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    thread: u32,
    _time: u32,
) {
    crate::cold::callback();
    if object == OBJID_CURSOR {
        if event == EVENT_OBJECT_LOCATIONCHANGE {
            mouse::moved();
        }
        return;
    }
    let window = hwnd as Hwnd;
    let whole = object == OBJID_WINDOW && child == CHILDID_SELF as i32;
    if whole && event == EVENT_OBJECT_LOCATIONCHANGE && went_along(window) {
        return;
    }
    let paper = match event {
        EVENT_OBJECT_SHOW => whole && is_wallpaper(window),
        EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_LOCATIONCHANGE => {
            whole && PAPERS.with_borrow(|papers| papers.contains(&window))
        }
        _ => false,
    };
    if paper {
        PAPER.set(true);
    }
    // A surface that wants the keyboard, or wants something else of it now, of which the shell
    // tells us as a change of its state. Whose window it is the look will find out.
    let wants = || keyboard_mark(window) != 0;
    let (front, its_thread) = UNLISTED.get();
    let shows = match event {
        EVENT_SYSTEM_MENUPOPUPSTART | EVENT_SYSTEM_MENUPOPUPEND => true,
        EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY => whole,
        EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED => whole,
        _ => false,
    };
    let beside = shows && front != 0 && (window == front || thread == its_thread);
    let news = match event {
        EVENT_SYSTEM_FOREGROUND => true,
        _ if beside => true,
        EVENT_SYSTEM_MENUPOPUPSTART | EVENT_SYSTEM_MENUPOPUPEND => false,
        // A new stacking order is announced on the desktop's own window.
        // SAFETY: takes nothing.
        EVENT_OBJECT_REORDER => hwnd == unsafe { GetDesktopWindow() },
        EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED => whole && (may_be_new(window) || wants()),
        _ => whole && (LISTED.with_borrow(|listed| listed.contains(&window)) || wants()),
    };
    if news {
        CHANGED.with_borrow_mut(|changed| changed.insert(window));
        tell();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::core::w;

    fn window() -> HWND {
        // SAFETY: a window for messages only, of a class that Windows has.
        unsafe {
            let (class, none) = (w!("Static"), null_mut());
            CreateWindowExW(
                0,
                class,
                null(),
                0,
                0,
                0,
                400,
                300,
                HWND_MESSAGE,
                none,
                none,
                null(),
            )
        }
    }

    fn put(window: HWND, x: i32, w: i32) {
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: our own window.
        unsafe { SetWindowPos(window, null_mut(), x, 0, w, 300, flags) };
    }

    /// The user would have it stand still in his hand while its program is well.
    #[test]
    fn a_window_goes_on_when_windows_has_told_of_no_move() {
        let window = window();
        takes_along(window as Hwnd);
        for x in 1..5 {
            sent_along(Rect::new(x, 0, 400, 300));
            assert!(!has_arrived(), "{x}");
            put(window, x, 400);
            assert!(has_arrived(), "{x}");
        }
        // SAFETY: made above.
        unsafe { DestroyWindow(window) };
    }

    /// Going by its program's answer had 200 places a second and the window a third of a second
    /// behind the mouse: they waited in its program (tmp-feel-1226-154137).
    #[test]
    fn one_place_is_on_its_way_at_a_time() {
        // SAFETY: takes nothing. Any window will do that is there.
        let desk = unsafe { GetDesktopWindow() } as Hwnd;
        takes_along(desk);
        assert!(has_arrived(), "it was given none");
        let elsewhere = Rect::new(-70, 30, 20, 10);
        sent_along(elsewhere);
        assert!(!has_arrived());
        went_along(desk);
        assert!(has_arrived(), "its program has put it where it likes");

        // It is seen there before Windows says that it has moved. The next goes out, and the word for
        // the last one is not taken for that.
        sent_along(outer(desk).unwrap());
        assert!(has_arrived(), "it is there");
        sent_along(elsewhere);
        went_along(desk);
        assert!(!has_arrived(), "one is still on its way");
        went_along(desk);
        assert!(has_arrived());
        takes_along(0);
    }

    /// A look at every window for each place of the one in hand is what made it slow. It is all that
    /// is left out: whatever else happens to that one is news at once, and to any other window too.
    #[test]
    fn only_going_along_with_the_mouse_is_no_news() {
        let [hand, other] = [(); 2].map(|()| window());
        let goes = |x, w| put(hand, x, w);
        let told = |hwnd: HWND, event: u32| {
            // SAFETY: what Windows calls it with, and it keeps none of it.
            unsafe { on_event(null_mut(), event, hwnd, OBJID_WINDOW, 0, 0, 0) };
            news()
        };
        listed([hand as Hwnd, other as Hwnd].into_iter());
        assert!(
            told(hand, EVENT_OBJECT_LOCATIONCHANGE),
            "it is in nobody's hand"
        );

        takes_along(hand as Hwnd);
        // How big it is has to be learned once.
        told(hand, EVENT_OBJECT_LOCATIONCHANGE);
        for x in 1..5 {
            goes(x, 400);
            takes_along(hand as Hwnd);
            assert!(!told(hand, EVENT_OBJECT_LOCATIONCHANGE), "{x}");
        }
        assert!(told(other, EVENT_OBJECT_LOCATIONCHANGE));
        for event in [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_HIDE,
            EVENT_OBJECT_CLOAKED,
            EVENT_OBJECT_NAMECHANGE,
        ] {
            assert!(told(hand, event), "{event:#x}");
        }
        // Maximised, say, or on a monitor with other dots.
        goes(5, 500);
        assert!(told(hand, EVENT_OBJECT_LOCATIONCHANGE));

        takes_along(0);
        assert!(
            told(hand, EVENT_OBJECT_LOCATIONCHANGE),
            "he has let go of it"
        );
        for hwnd in [hand, other] {
            // SAFETY: made above.
            unsafe { DestroyWindow(hwnd) };
        }
    }
}
