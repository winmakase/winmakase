//! Noren's own windows: for each monitor an anchor, a dimmer, a backdrop and a sheet. They are made in one order and keep it. They say no to whatever would
//! move them, Windows included, which raises a window when it activates it. They live on a thread of
//! their own, [`Hand`]. The desk's thread has one window, the ear, that nobody sees.
//!
//! Those of a monitor that has gone stay, hidden and in their place: it is back in a moment as often
//! as not, and then there is nothing to make and nothing to wait for.

mod rings;

use crate::hand::Hand;
use crate::sys::{self, Hwnd, raw};
use crate::{hooks, mouse};
use noren_core::{
    Heard, MonitorId, Neighbour, Odd, Picture, Pictures, Rect, Stage, Surface, Toll, Wallpaper,
    are_covered, plan_ground, plan_layers, plan_pictures,
};
use std::cell::{Cell, RefCell};
use std::ptr::null;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE, DwmRegisterThumbnail,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows_sys::Win32::Graphics::Gdi::{
    DC_BRUSH, FillRect, GetStockObject, HDC, InvalidateRect, SetDCBrushColor,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::NotifyWinEvent;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Red, green, blue. What is seen where there is no window, and no wallpaper of the
    /// shell's to show.
    pub backdrop: [u8; 3],
    /// How dark it gets under a special workspace, of 255.
    pub dim: u8,
}

thread_local! {
    /// We are moving our windows ourselves.
    static FITTING: Cell<bool> = const { Cell::new(false) };
    /// The ear, for those that live elsewhere.
    static EAR: Cell<Hwnd> = const { Cell::new(0) };
    /// The shell's wallpaper, live, on each backdrop. Windows draws it. We only say where. They are on
    /// the thread of our windows and nowhere else, as Windows has taken 650 ms for them while monitors
    /// went.
    static PICTURES: RefCell<Pictures<Thumbnail>> = RefCell::default();
    /// What Windows has said of monitors, their scale, the work area and devices.
    static HEARD: Cell<Heard> = const { Cell::new(Heard::Nothing) };
    /// Where one of our windows was clicked.
    static CLICKED: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// What the other windows tell the ear. One was clicked, at this place.
const CLICK: u32 = WM_APP;
/// The scale of a monitor has changed, which only the windows on it hear.
const SCALE: u32 = WM_APP + 1;
/// One is the active window now. Nobody else says so, as our events are only about others.
const ACTIVE: u32 = WM_APP + 2;
/// The wallpapers are on the backdrops. It only wakes the desk's thread, which looks in `hung`.
const HANG: u32 = WM_APP + 3;

/// What was heard since the last time this was asked.
pub(crate) fn heard() -> Heard {
    HEARD.replace(Heard::Nothing)
}

/// Where the empty desk was clicked since the last time this was asked.
pub(crate) fn clicked() -> Option<(i32, i32)> {
    CLICKED.take()
}

/// What is said of the wallpapers when they are on the backdrops.
struct Hung {
    told: Option<Wallpaper>,
    odd: Vec<Odd>,
}

pub(crate) struct Ours {
    look: Look,
    hand: Hand,
    windows: Vec<(Surface, Hwnd)>,
    /// Moves with the seen front window, outside the fixed order.
    front: Option<Hwnd>,
    strokes: Vec<noren_core::Ring>,
    blur: bool,
    /// Every monitor there has been, in the order of its windows in each row.
    known: Vec<MonitorId>,
    /// Those there are.
    here: Vec<MonitorId>,
    /// The backdrop that stands in for all of them while the monitors change.
    cover: Option<Surface>,
    /// The backdrops with the ground each covers, and the monitors there are.
    grounds: Vec<(Hwnd, Rect)>,
    monitors: Vec<Rect>,
    /// The windows that the shell has marked and that are shown.
    papers: Vec<Hwnd>,
    /// What has become of the shell's wallpapers, each time once the thread of our windows is done
    /// with them.
    hung: (Sender<Hung>, Receiver<Hung>),
    pub wallpaper: Option<Wallpaper>,
    pub toll: Toll,
    odd: Vec<Odd>,
    /// Windows let ours go under nobody the last time, and that has been said.
    groundless: bool,
    /// Never shown. It hears what Windows tells all windows when there is no monitor
    /// and so no surface.
    ear: Hwnd,
}

impl Ours {
    pub fn new(look: Look) -> Self {
        let aside = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let ear = create(w!("noren"), WS_POPUP, aside, 0, on_word);
        let hand = Hand::new();
        hand.run(move || EAR.set(ear));
        Self {
            look,
            hand,
            windows: Vec::new(),
            front: None,
            strokes: Vec::new(),
            blur: false,
            known: Vec::new(),
            here: Vec::new(),
            cover: None,
            grounds: Vec::new(),
            monitors: Vec::new(),
            papers: Vec::new(),
            hung: channel(),
            wallpaper: None,
            toll: Toll::default(),
            odd: Vec::new(),
            groundless: false,
            ear,
        }
    }

    pub fn ear(&self) -> Hwnd {
        self.ear
    }

    /// None for one of a monitor that is away.
    pub fn which(&self, hwnd: Hwnd) -> Option<Surface> {
        let mut windows = self.windows.iter();
        let (surface, _) = windows.find(|(_, ours)| *ours == hwnd)?;
        self.here.contains(&surface.monitor()).then_some(*surface)
    }

    pub fn has(&self, hwnd: Hwnd) -> bool {
        self.front == Some(hwnd) || self.windows.iter().any(|(_, ours)| *ours == hwnd)
    }

    /// It is the shell's, with the wallpaper, as of the last time that was looked for.
    pub fn is_paper(&self, hwnd: Hwnd) -> bool {
        self.papers.contains(&hwnd)
    }

    pub fn handle(&self, surface: Surface) -> Option<Hwnd> {
        handle(&self.windows, surface)
    }

    /// The last of the row that this one is in, also when that one's monitor is away.
    pub fn last_beside(&self, surface: Surface) -> Option<Hwnd> {
        let mut windows = self.windows.iter();
        let last = windows.rfind(|(ours, _)| same_kind(ours, &surface));
        last.map(|(_, hwnd)| *hwnd)
    }

    /// Spreads one backdrop over all these monitors, until `fit` gives each its own again.
    /// They may lie where no backdrop was, and what is hidden would show there. A
    /// backdrop has nothing under it but what is hidden, so it can be of any size. Not when some
    /// have gone and the others are where they were: it takes the wallpapers along, and while
    /// monitors go Windows has kept us waiting for that for 650 ms.
    pub fn cover(&mut self, monitors: impl Iterator<Item = Rect>) {
        let monitors: Vec<Rect> = monitors.collect();
        let all = monitors.iter().copied().reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            let (right, bottom) = (a.right().max(b.right()), a.bottom().max(b.bottom()));
            Rect::new(x, y, right - x, bottom - y)
        });
        let backdrop = |(surface, _): &&(Surface, Hwnd)| matches!(surface, Surface::Backdrop(_));
        let shown = self.windows.iter().filter(backdrop);
        let shown = shown.filter(|(_, hwnd)| sys::is_visible(*hwnd));
        let shown: Vec<Rect> = shown.filter_map(|(_, hwnd)| sys::outer(*hwnd)).collect();
        if are_covered(&monitors, &shown) {
            return;
        }
        if let Some(all) = all
            && let Some((surface, hwnd)) = self.windows.iter().find(backdrop).copied()
        {
            let start = sys::micros();
            let mut grounds = self.grounds.clone();
            grounds.retain(|(other, _)| *other != hwnd);
            grounds.push((hwnd, all));
            // Nobody waits for it. Until the monitors have settled Noren gives no window a place, it
            // only puts hidden ones further down, and what follows `fit` comes after this.
            self.hand.run(move || {
                position(hwnd, None, Some(&all), SWP_SHOWWINDOW).ok();
            });
            // After it, as something is bare, and Windows can take long for the wallpapers.
            self.lie(grounds, monitors);
            self.cover = Some(surface);
            self.toll.cover_us += sys::micros() - start;
        }
    }

    /// Makes those that are missing and puts all where they belong: right under the lowest
    /// window we manage, and always over the shell's wallpaper, which is at the bottom. Were
    /// ours under that, so would all be that we hide, and when we end it would stay out of
    /// sight. `is_tile` says whether we manage a window and it is on screen.
    pub fn fit(&mut self, stages: &[Stage], is_tile: impl Fn(Hwnd) -> bool) {
        self.toll.pictures_us = 0;
        self.strokes.clear();
        self.here = stages.iter().map(|stage| stage.monitor).collect();
        // None is made on a monitor that a program has to itself.
        let free = stages.iter().filter(|stage| !stage.let_out);
        let new = free.map(|stage| stage.monitor);
        let new: Vec<MonitorId> = new.filter(|new| !self.known.contains(new)).collect();
        self.known.extend(new);
        let stack = sys::stack();
        let is_paper = |hwnd: Hwnd| sys::is_wallpaper(hwnd) && sys::is_visible(hwnd);
        let neighbours = stack.iter().filter_map(|hwnd| {
            let what = match *hwnd {
                ours if self.has(ours) => return None,
                paper if is_paper(paper) => Neighbour::Wallpaper,
                tile if is_tile(tile) => Neighbour::Tile,
                // Ours would be always on top as well.
                other if sys::styles(other).1 & WS_EX_TOPMOST != 0 => return None,
                unseen if !sys::is_visible(unseen) => Neighbour::Unseen,
                _ => Neighbour::Other,
            };
            Some((*hwnd, what))
        });
        let grounds = plan_ground(neighbours);
        let ours = |hwnd: &Hwnd| self.windows.iter().find(|(_, ours)| ours == hwnd);
        let have = stack.iter().filter_map(ours);
        let mut have: Vec<Surface> = have.map(|(surface, _)| *surface).collect();
        let paper = stack.iter().position(|hwnd| is_paper(*hwnd));
        let last = stack.iter().rposition(|hwnd| self.has(*hwnd));
        if paper.zip(last).is_some_and(|(paper, last)| paper < last) {
            // Each is put in its place again.
            have.clear();
        }
        let calls = plan_layers(&have, &self.known, stages.iter().any(|s| s.frames));
        if !calls.is_empty() {
            self.order(calls, grounds);
        }
        let backdrop = |stage: &Stage| {
            let hwnd = self.handle(Surface::Backdrop(stage.monitor));
            hwnd.map(|hwnd| (hwnd, stage.rect))
        };
        let grounds = stages.iter().filter_map(backdrop).collect();
        // The one that covers for the others goes back to its own monitor when they are in
        // place, and those of monitors that have gone are hidden last.
        let away = |surface: Surface| !self.here.contains(&surface.monitor());
        let mut windows = self.windows.clone();
        windows.sort_by_key(|(surface, _)| (away(*surface), self.cover == Some(*surface)));
        let let_out = |on| {
            stages
                .iter()
                .any(|stage| stage.let_out && stage.monitor == on)
        };
        windows.retain(|(surface, _)| rings::fixed(*surface) || !let_out(surface.monitor()));
        let places = windows.into_iter().map(|(surface, hwnd)| {
            let stage = stages
                .iter()
                .find(|stage| stage.monitor == surface.monitor());
            let shown = match surface {
                Surface::Backdrop(_) | Surface::Sheet(_) => stage.is_some(),
                Surface::Dimmer(_) => stage.is_some_and(|stage| stage.dim),
                Surface::Anchor(_)
                | Surface::SpecialRings(_)
                | Surface::FloatingRings(_)
                | Surface::TileRings(_) => false,
            };
            (
                hwnd,
                stage.filter(|s| !s.let_out).map(|stage| stage.rect),
                shown,
            )
        });
        let (shown, hidden): (Vec<_>, Vec<_>) = places.partition(|(.., shown)| *shown);
        // What Noren places next can lie under one that is shown now, so that is waited for.
        self.hand.ask(move || {
            for (hwnd, rect, _) in shown {
                position(hwnd, None, rect.as_ref(), SWP_SHOWWINDOW).ok();
            }
        });
        self.hand.run(move || {
            for (hwnd, rect, _) in hidden {
                position(hwnd, None, rect.as_ref(), SWP_HIDEWINDOW).ok();
            }
        });
        // Last, as Windows can take long for the wallpapers, and who asks that thread waits for all
        // that it was given before.
        self.lie(grounds, stages.iter().map(|stage| stage.rect).collect());
        self.cover = None;
    }

    /// Our initial surfaces are below all the windows. Lift just the rows
    /// that belong between them, leaving the windows themselves alone.
    pub fn divide(&self, after: Hwnd, owner: (u32, u32), row: &[Surface]) {
        let handles: Option<Vec<_>> = row.iter().map(|s| self.handle(*s)).collect();
        let Some(handles) = handles else { return };
        self.hand.ask(move || {
            if sys::belongs_to(after) != owner || sys::styles(after).1 & WS_EX_TOPMOST != 0 {
                return;
            }
            let mut below = after;
            for hwnd in handles {
                if position(hwnd, Some(raw(below)), None, 0).is_err() {
                    break;
                }
                below = hwnd;
            }
        });
    }

    /// Makes and orders them, and waits for it: what Noren places next goes after them.
    fn order(&mut self, calls: Vec<(Surface, Option<Surface>)>, grounds: Vec<Hwnd>) {
        let (look, mut windows) = (self.look, self.windows.clone());
        let tries = grounds.len();
        let (windows, went) = self.hand.ask(move || {
            let mut went = None;
            for (surface, after) in calls {
                let hwnd = handle(&windows, surface).unwrap_or_else(|| {
                    let hwnd = make(surface, look);
                    windows.push((surface, hwnd));
                    hwnd
                });
                let after = after.and_then(|after| handle(&windows, after)).map(raw);
                if after.is_none()
                    && let Some(under) = go_under(hwnd, &grounds)
                {
                    let done = under.is_ok();
                    went = Some(under);
                    if done {
                        continue;
                    }
                }
                position(hwnd, Some(after.unwrap_or(HWND_TOP)), None, 0).ok();
            }
            (windows, went)
        });
        self.windows = windows;
        match went {
            Some(Err(error)) if !std::mem::replace(&mut self.groundless, true) => {
                self.odd.push(Odd::NoGround { tries, error });
            }
            Some(Ok(())) => self.groundless = false,
            _ => {}
        }
    }

    /// The backdrops lie there from now on.
    fn lie(&mut self, grounds: Vec<(Hwnd, Rect)>, monitors: Vec<Rect>) {
        if (&self.grounds, &self.monitors) != (&grounds, &monitors) {
            (self.grounds, self.monitors) = (grounds, monitors);
            let start = sys::micros();
            self.paper();
            self.toll.pictures_us += sys::micros() - start;
        }
    }

    /// Looks for the shell's wallpapers, and has each put on the backdrop that is over it. Nobody waits
    /// for that: `hung` says when it is done.
    pub fn paper(&mut self) {
        let mut marked = sys::stack();
        marked.retain(|hwnd| sys::is_wallpaper(*hwnd));
        let panels = marked.iter().filter(|hwnd| sys::is_visible(**hwnd));
        let panels = panels.filter_map(|hwnd| Some((*hwnd, sys::outer(*hwnd)?)));
        let panels: Vec<(Hwnd, Rect)> = panels.collect();
        self.papers = panels.iter().map(|(hwnd, _)| *hwnd).collect();
        hooks::papers(marked.iter().copied());
        let wanted = plan_pictures(&self.grounds, &self.monitors, &panels);
        let (grounds, tell) = (self.grounds.clone(), self.hung.0.clone());
        self.hand.run(move || {
            let mut odd = Vec::new();
            let make = |picture: &Picture| {
                let made = Thumbnail::new(picture);
                // One that has closed meanwhile is nothing odd.
                if let Err(error) = made
                    && sys::belongs_to(picture.of) != (0, 0)
                {
                    odd.push(Odd::NoWallpaper {
                        handle: picture.of,
                        class: sys::class(picture.of),
                        at: picture.at,
                        error,
                    });
                }
                made.ok()
            };
            let told = PICTURES.with_borrow_mut(|pictures| {
                pictures.show(&wanted, make);
                (!grounds.is_empty()).then(|| pictures.told(marked.len(), &grounds))
            });
            // It fails when we end, and nobody wants to know.
            let _ = tell.send(Hung { told, odd });
            tell_the_ear(HANG, (0, 0));
        });
    }

    /// Takes in what has become of the wallpapers. True when that makes a difference to somebody who
    /// reads about it.
    pub fn hung(&mut self) -> bool {
        let mut news = false;
        for Hung { told, odd } in self.hung.1.try_iter() {
            news |= told != self.wallpaper || !odd.is_empty();
            self.wallpaper = told;
            self.odd.extend(odd);
        }
        news
    }

    pub fn odd(&mut self) -> Vec<Odd> {
        std::mem::take(&mut self.odd)
    }

    /// Chromium works out again what is covered when it hears that a window that is no
    /// popup has changed its state.
    pub fn announce(&self) {
        let is = |ours: &Surface| matches!(ours, Surface::Sheet(on) if self.here.contains(on));
        if let Some((_, sheet)) = self.windows.iter().find(|(ours, _)| is(ours)) {
            // SAFETY: a window of ours.
            unsafe {
                NotifyWinEvent(
                    EVENT_OBJECT_STATECHANGE,
                    raw(*sheet),
                    OBJID_WINDOW,
                    CHILDID_SELF as i32,
                );
            }
        }
    }
}

impl Drop for Ours {
    fn drop(&mut self) {
        // SAFETY: made on this thread, which is the one that drops it.
        unsafe { DestroyWindow(raw(self.ear)) };
        let windows = std::mem::take(&mut self.windows);
        let front = self.front.take();
        self.hand.run(move || {
            rings::end();
            if let Some(hwnd) = front {
                // SAFETY: our own window, made on this thread.
                unsafe { DestroyWindow(raw(hwnd)) };
            }
            for (_, hwnd) in windows {
                // SAFETY: made on that thread.
                unsafe { DestroyWindow(raw(hwnd)) };
            }
        });
    }
}

fn handle(windows: &[(Surface, Hwnd)], surface: Surface) -> Option<Hwnd> {
    let found = windows.iter().find(|(ours, _)| *ours == surface);
    found.map(|(_, hwnd)| *hwnd)
}

fn same_kind(a: &Surface, b: &Surface) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// Puts it right under the first of these that Windows lets it go under. That refuses it for a
/// window whose program has more rights than ours, and an error is what it said last. None when
/// there are none.
fn go_under(hwnd: Hwnd, grounds: &[Hwnd]) -> Option<Result<(), i32>> {
    let mut said = None;
    for ground in grounds {
        said = Some(position(hwnd, Some(raw(*ground)), None, 0));
        if said == Some(Ok(())) {
            break;
        }
    }
    said
}

fn make(surface: Surface, look: Look) -> Hwnd {
    let [red, green, blue] = look.backdrop.map(isize::from);
    let colour = red | green << 8 | blue << 16;
    let aside = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let popup = |class, ex, colour| create(class, WS_POPUP, ex, colour, on_message);
    match surface {
        Surface::Anchor(_) => popup(w!("noren-anchor"), aside, 0),
        Surface::SpecialRings(_) | Surface::FloatingRings(_) | Surface::TileRings(_) => {
            rings::make()
        }
        // The shell reads this name: below a window of this class nothing covers its bar.
        Surface::Backdrop(_) => popup(w!("noren-backdrop"), aside, colour),
        Surface::Dimmer(_) => {
            let through = aside | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let hwnd = popup(w!("noren-dimmer"), through, 0);
            // SAFETY: a window of ours.
            unsafe { SetLayeredWindowAttributes(raw(hwnd), 0, look.dim, LWA_ALPHA) };
            hwnd
        }
        Surface::Sheet(_) => {
            // Chromium takes neither a popup nor a tool window for cover. What
            // is neither gets a caption from Windows, which comes off again.
            let class = w!("noren-sheet");
            let hwnd = create(class, WS_OVERLAPPED, WS_EX_NOACTIVATE, colour, on_message);
            // SAFETY: a window of ours.
            unsafe { SetWindowLongPtrW(raw(hwnd), GWL_STYLE, WS_CLIPSIBLINGS as isize) };
            position(hwnd, None, None, SWP_FRAMECHANGED).ok();
            hwnd
        }
    }
}

/// Windows draws one window on another as long as this is there.
#[derive(Debug)]
struct Thumbnail(isize);

impl Thumbnail {
    fn new(picture: &Picture) -> Result<Self, i32> {
        let mut id = 0;
        // SAFETY: writes one number. A handle that is no window gives an error.
        let made = unsafe { DwmRegisterThumbnail(raw(picture.on), raw(picture.of), &mut id) };
        if made < 0 {
            return Err(made);
        }
        let (kept, at) = (Self(id), picture.at);
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
            rcDestination: RECT {
                left: at.x,
                top: at.y,
                right: at.right(),
                bottom: at.bottom(),
            },
            fVisible: 1,
            ..Default::default()
        };
        // SAFETY: made above.
        let shown = unsafe { DwmUpdateThumbnailProperties(id, &properties) };
        if shown < 0 { Err(shown) } else { Ok(kept) }
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        // SAFETY: made by Windows. When one of the windows has gone it fails and does no harm.
        unsafe { DwmUnregisterThumbnail(self.0) };
    }
}

/// Moves a window of this thread. An error is what Windows says about it.
fn position(hwnd: Hwnd, after: Option<HWND>, rect: Option<&Rect>, more: u32) -> Result<(), i32> {
    let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | more;
    if after.is_none() {
        flags |= SWP_NOZORDER;
    }
    if rect.is_none() {
        flags |= SWP_NOMOVE | SWP_NOSIZE;
    }
    let Rect { x, y, w, h } = rect.copied().unwrap_or_default();
    let after = after.unwrap_or(HWND_TOP);
    FITTING.set(true);
    // SAFETY: a window of ours.
    let done = match unsafe { SetWindowPos(raw(hwnd), after, x, y, w, h, flags) } {
        0 => Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0)),
        _ => Ok(()),
    };
    FITTING.set(false);
    done
}

/// Tells the taskbar that a window is no fullscreen one. It is in Microsoft's remarks on
/// `ITaskbarList2::MarkFullscreenWindow`.
const NOT_FULLSCREEN: PCWSTR = w!("NonRudeHWND");

type Callback = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// Makes one that belongs to this thread.
fn create(class: PCWSTR, style: u32, ex: u32, colour: isize, callback: Callback) -> Hwnd {
    // SAFETY: the class name is a constant, and the callback is one of those below.
    unsafe {
        let module = GetModuleHandleW(null());
        // A second time fails and does no harm.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(callback),
            hInstance: module,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        });
        let none = std::ptr::null_mut();
        let hwnd = CreateWindowExW(
            ex,
            class,
            class,
            style,
            0,
            0,
            1,
            1,
            none,
            none,
            module,
            null(),
        );
        assert!(!hwnd.is_null(), "Windows would not make a window");
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, colour);
        // Or the taskbar goes under when the backdrop has the focus, as it does for a
        // film: ours are as big as the monitor.
        let yes = std::ptr::dangling_mut(); // 1
        SetPropW(hwnd, NOT_FULLSCREEN, yes);
        hwnd as Hwnd
    }
}

/// The ear's.
unsafe extern "system" fn on_word(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::cold::callback();
    match msg {
        // Windows wants it back, so it goes on to `DefWindowProcW`.
        WM_INPUT => mouse::on_input(lp),
        WM_DISPLAYCHANGE | WM_DPICHANGED | SCALE => HEARD.set(Heard::Screen),
        WM_SETTINGCHANGE | WM_THEMECHANGED if wp != SPI_SETWORKAREA as usize => {
            crate::edge::settings_changed();
            hooks::tell();
        }
        WM_SETTINGCHANGE | WM_DEVICECHANGE if HEARD.get() == Heard::Nothing => {
            HEARD.set(Heard::Devices);
        }
        CLICK => CLICKED.set(Some((wp as i32, lp as i32))),
        ACTIVE => hooks::tell(),
        WM_CLOSE => return 0,
        _ => {}
    }
    // SAFETY: passes on what Windows gave.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn tell_the_ear(what: u32, (x, y): (i32, i32)) {
    // SAFETY: no pointers. When the ear has gone it fails, and nobody wants to know.
    unsafe { PostMessageW(raw(EAR.get()), what, x as usize, y as isize) };
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING if !FITTING.get() => {
            // SAFETY: that is what this message carries.
            let position = unsafe { &mut *(lp as *mut WINDOWPOS) };
            position.flags |= SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE;
            position.flags &= !(SWP_HIDEWINDOW | SWP_SHOWWINDOW);
            return 0;
        }
        WM_ERASEBKGND => {
            // SAFETY: the message carries the device context to draw on.
            unsafe {
                let mut area = RECT::default();
                GetClientRect(hwnd, &mut area);
                let context = wp as HDC;
                SetDCBrushColor(context, GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32);
                FillRect(context, &area, GetStockObject(DC_BRUSH));
            }
            return 1;
        }
        WM_SIZE => {
            // SAFETY: a window of ours.
            unsafe { InvalidateRect(hwnd, null(), 1) };
        }
        // Not when it is we who take it to a monitor with another scale.
        WM_DPICHANGED if !FITTING.get() => tell_the_ear(SCALE, (0, 0)),
        WM_ACTIVATE if wp as u32 & 0xFFFF != WA_INACTIVE => tell_the_ear(ACTIVE, (0, 0)),
        // The backdrop has the keyboard while its monitor is empty. Alt+F4 must not
        // take it away, and Alt alone must not start a menu it has not got.
        WM_CLOSE | WM_SYSCOMMAND => return 0,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // Whether anything comes of a click is for the core to say.
        WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN => {
            let mut at = POINT::default();
            // SAFETY: the place is there for the call.
            if unsafe { GetCursorPos(&mut at) } != 0 {
                tell_the_ear(CLICK, (at.x, at.y));
            }
        }
        WM_NCDESTROY => {
            // SAFETY: a window of ours.
            unsafe { RemovePropW(hwnd, NOT_FULLSCREEN) };
        }
        _ => {}
    }
    // SAFETY: passes on what Windows gave.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}
