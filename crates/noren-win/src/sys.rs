//! What Windows tells about a window, with the unsafe in one place. Each of these
//! reads what the system keeps itself and sends no message, so none waits on the
//! program the window belongs to.

use crate::window::{on_screen, to_keep};
use noren_core::{Millis, Rect};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromRect,
    MonitorFromWindow,
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{BOOL, w};

/// A window handle as a number, which can go in a map and to another thread.
pub type Hwnd = isize;

pub(crate) fn raw(hwnd: Hwnd) -> HWND {
    hwnd as HWND
}

/// GetWindowBand is undocumented. No export or no answer means we have no
/// evidence that this window belongs to the shell.
pub(crate) fn window_band(hwnd: Hwnd) -> Option<u32> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type Band = unsafe extern "system" fn(HWND, *mut u32) -> BOOL;
    // SAFETY: user32 is linked for the life of this program. The function, if
    // exported, writes one DWORD. No pointer to the window is dereferenced here.
    unsafe {
        let module = GetModuleHandleW(w!("user32.dll"));
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, c"GetWindowBand".as_ptr().cast())?;
        let band: Band = std::mem::transmute(proc);
        let mut rank = 0;
        (band(raw(hwnd), &mut rank) != 0).then_some(rank)
    }
}

/// Microseconds on the clock that is the same in every process on this machine,
/// counted as `winmakase-profile` counts them.
pub fn micros() -> u64 {
    static FREQUENCY: OnceLock<i64> = OnceLock::new();
    let frequency = *FREQUENCY.get_or_init(|| {
        let mut frequency = 0;
        // SAFETY: writes one number.
        unsafe { QueryPerformanceFrequency(&mut frequency) };
        frequency.max(1)
    });
    let mut ticks = 0;
    // SAFETY: writes one number.
    unsafe { QueryPerformanceCounter(&mut ticks) };
    (ticks / frequency * 1_000_000 + ticks % frequency * 1_000_000 / frequency) as u64
}

pub fn millis() -> Millis {
    micros() / 1000
}

pub(crate) fn rect_of(r: &RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// Every top-level window, top first, from one snapshot.
pub(crate) fn stack() -> Vec<Hwnd> {
    unsafe extern "system" fn each(hwnd: HWND, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the Vec below, and only this thread has it.
        unsafe { (*(all as *mut Vec<Hwnd>)).push(hwnd as Hwnd) };
        1
    }
    let mut all: Vec<Hwnd> = Vec::with_capacity(512);
    // SAFETY: the callback runs inside this call only.
    unsafe { EnumWindows(Some(each), &raw mut all as LPARAM) };
    all
}

pub(crate) fn foreground() -> Hwnd {
    // SAFETY: takes nothing.
    unsafe { GetForegroundWindow() as Hwnd }
}

/// Where the pointer is.
pub(crate) fn pointer() -> Option<(i32, i32)> {
    let mut at = POINT::default();
    // SAFETY: writes one struct.
    let there = unsafe { GetCursorPos(&mut at) } != 0;
    there.then_some((at.x, at.y))
}

/// What lies there: the window that a click would go to, never one that is hidden or cloaked.
pub(crate) fn lies_at((x, y): (i32, i32)) -> Hwnd {
    // SAFETY: both take what they are given.
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) as Hwnd }
}

/// Puts the pointer there. Not while a program keeps it to a part of the screen, as a game does.
/// Windows ends that when another window comes in front.
pub fn put_pointer(x: i32, y: i32) {
    let [_, left, top, w, h] = crate::monitors::outline();
    let mut free = RECT::default();
    // SAFETY: writes one struct, and the other takes numbers.
    unsafe {
        let asked = GetClipCursor(&mut free) != 0;
        let all = free.left <= left && free.top <= top;
        let all = all && free.right >= left + w && free.bottom >= top + h;
        if !asked || all {
            SetCursorPos(x, y);
        }
    }
}

/// Whether somebody can see it: Windows has it as visible, nobody cloaks it, and some of it is on
/// a monitor.
fn is_in_sight(hwnd: Hwnd) -> bool {
    let on_a_monitor = || {
        // SAFETY: a handle that is no window is on none.
        let monitor = unsafe { MonitorFromWindow(raw(hwnd), MONITOR_DEFAULTTONULL) };
        !monitor.is_null() && outer(hwnd).is_some_and(|rect| rect.w > 0 && rect.h > 0)
    };
    is_visible(hwnd) && cloak(hwnd) == 0 && on_a_monitor()
}

/// Whether somebody can see this window, or another one of its thread that is not `listed`: its
/// menu. Programs that draw their menus themselves tell Windows of none, but each is a window.
pub(crate) fn shows(hwnd: Hwnd, listed: &HashSet<Hwnd>) -> bool {
    unsafe extern "system" fn each(hwnd: HWND, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the Vec below, and only this thread has it.
        unsafe { (*(all as *mut Vec<Hwnd>)).push(hwnd as Hwnd) };
        1
    }
    let mut all: Vec<Hwnd> = vec![hwnd];
    let (_, thread) = belongs_to(hwnd);
    // SAFETY: the callback runs inside this call only.
    unsafe { EnumThreadWindows(thread, Some(each), &raw mut all as LPARAM) };
    let mut all = all.into_iter().filter(|hwnd| !listed.contains(hwnd));
    all.any(is_in_sight)
}

/// Explorer's desktop.
pub(crate) fn desktop() -> Hwnd {
    // SAFETY: takes nothing.
    unsafe { GetShellWindow() as Hwnd }
}

/// The process and thread a window belongs to. Zeros when it is gone.
pub(crate) fn belongs_to(hwnd: Hwnd) -> (u32, u32) {
    let mut process = 0;
    // SAFETY: a handle that is no window gives zero.
    let thread = unsafe { GetWindowThreadProcessId(raw(hwnd), &mut process) };
    if thread == 0 {
        (0, 0)
    } else {
        (process, thread)
    }
}

/// Style and extended style.
pub(crate) fn styles(hwnd: Hwnd) -> (u32, u32) {
    // SAFETY: as above.
    unsafe {
        (
            GetWindowLongPtrW(raw(hwnd), GWL_STYLE) as u32,
            GetWindowLongPtrW(raw(hwnd), GWL_EXSTYLE) as u32,
        )
    }
}

macro_rules! yes_or_no {
    ($($(#[$doc:meta])* $name:ident = $call:ident),*) => { $(
        $(#[$doc])*
        pub(crate) fn $name(hwnd: Hwnd) -> bool {
            // SAFETY: a handle that is no window gives false.
            unsafe { $call(raw(hwnd)) != 0 }
        }
    )* };
}
yes_or_no!(
    is_visible = IsWindowVisible,
    is_minimized = IsIconic,
    is_maximized = IsZoomed,
    is_enabled = IsWindowEnabled,
    /// Its thread has taken no message for 5 seconds.
    is_hung = IsHungAppWindow
);

/// The window that owns this one, or 0.
pub(crate) fn owner(hwnd: Hwnd) -> Hwnd {
    // SAFETY: as above.
    unsafe { GetWindow(raw(hwnd), GW_OWNER) as Hwnd }
}

/// Whoever owns it, and whoever owns that one. A menu that is open is its window's.
pub(crate) fn owners(hwnd: Hwnd) -> impl Iterator<Item = Hwnd> {
    let next = |hwnd: &Hwnd| Some(owner(*hwnd)).filter(|owner| *owner != 0);
    // Windows makes no ring of them. Nobody waits here for it if it does.
    std::iter::successors(next(&hwnd), next).take(8)
}

/// Whoever owns a window that is always on top, hidden ones too: the tip of a button is one. Each
/// with the others that it owns, top first.
pub(crate) fn with_one_on_top() -> HashMap<Hwnd, Vec<Hwnd>> {
    let on_top = |hwnd: &Hwnd| styles(*hwnd).1 & WS_EX_TOPMOST != 0;
    let (on_top, others): (Vec<Hwnd>, Vec<Hwnd>) = stack().into_iter().partition(on_top);
    let owners_of = |hwnd| owners(hwnd).map(|owner| (owner, Vec::new()));
    let mut all: HashMap<Hwnd, Vec<Hwnd>> = on_top.into_iter().flat_map(owners_of).collect();
    for hwnd in others {
        for owner in owners(hwnd) {
            if let Some(owned) = all.get_mut(&owner) {
                owned.push(hwnd);
            }
        }
    }
    all
}

/// The shell has marked it as one that draws the wallpaper (contract C12). Its class would
/// not do: that changes with the version of Qt and with the window's flags.
pub(crate) fn is_wallpaper(hwnd: Hwnd) -> bool {
    // SAFETY: a constant name. A handle that is no window gives none.
    unsafe { !GetPropW(raw(hwnd), w!("winmakase-wallpaper")).is_null() }
}

/// What the shell has marked it with that wants the keyboard for it, or 0. See
/// [`noren_core::Panel`].
pub(crate) fn keyboard_mark(hwnd: Hwnd) -> u64 {
    // SAFETY: as above.
    unsafe { GetPropW(raw(hwnd), w!("winmakase-keyboard")) as u64 }
}

/// Nothing but the desktop is over it in the tree of windows.
pub(crate) fn is_top_level(hwnd: Hwnd) -> bool {
    // SAFETY: as above.
    unsafe { GetAncestor(raw(hwnd), GA_PARENT) == GetDesktopWindow() }
}

/// The whole window, with the borders nobody can see.
pub(crate) fn outer(hwnd: Hwnd) -> Option<Rect> {
    let mut r = RECT::default();
    // SAFETY: writes one RECT.
    (unsafe { GetWindowRect(raw(hwnd), &mut r) } != 0).then(|| rect_of(&r))
}

fn attribute<T: Default>(hwnd: Hwnd, which: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    let room: *mut c_void = (&raw mut value).cast();
    // SAFETY: writes at most the size it is given.
    let result =
        unsafe { DwmGetWindowAttribute(raw(hwnd), which as u32, room, size_of::<T>() as u32) };
    (result >= 0).then_some(value)
}

/// The part of the window that is drawn.
pub(crate) fn drawn(hwnd: Hwnd) -> Option<Rect> {
    attribute::<RECT>(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS).map(|r| rect_of(&r))
}

/// Who keeps it off the screen though it counts as visible, as `DWM_CLOAKED_` bits. 0 when
/// nobody does.
pub(crate) fn cloak(hwnd: Hwnd) -> u32 {
    attribute(hwnd, DWMWA_CLOAKED).unwrap_or(0)
}

fn placement(hwnd: Hwnd) -> Option<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: writes one struct, whose size it is told.
    let known = unsafe { GetWindowPlacement(raw(hwnd), &mut placement) } != 0;
    known.then_some(placement)
}

/// The monitor that most of this lies on, whole and what is free of it.
fn around(rect: &RECT) -> Option<(Rect, Rect)> {
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: reads one struct and writes one, whose size it is told. There is always a
    // primary monitor.
    let known = unsafe {
        let on = MonitorFromRect(rect, MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(on, &mut monitor)
    } != 0;
    known.then(|| (rect_of(&monitor.rcMonitor), rect_of(&monitor.rcWork)))
}

/// Where a minimised window goes when it comes back.
pub(crate) fn resting_place(hwnd: Hwnd) -> Option<Rect> {
    let kept = placement(hwnd)?.rcNormalPosition;
    let (screen, work) = around(&kept)?;
    Some(on_screen(&rect_of(&kept), styles(hwnd).1, &screen, &work))
}

/// What to give Windows for a window that is not to be held to an edge any more and is to
/// be here.
pub(crate) fn placed_at(hwnd: Hwnd, rect: &Rect) -> Option<WINDOWPLACEMENT> {
    let edges = |r: &Rect| RECT {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    };
    let (screen, work) = around(&edges(rect))?;
    Some(WINDOWPLACEMENT {
        flags: WPF_ASYNCWINDOWPLACEMENT,
        showCmd: SW_SHOWNOACTIVATE as u32,
        rcNormalPosition: edges(&to_keep(rect, styles(hwnd).1, &screen, &work)),
        ..placement(hwnd)?
    })
}

/// Windows holds it to an edge of the screen, as after Win+Left.
pub(crate) fn is_arranged(hwnd: Hwnd) -> bool {
    // SAFETY: a handle that is no window gives false.
    unsafe { IsWindowArranged(raw(hwnd)) != 0 }
}

/// The class its program gave it.
pub(crate) fn class(hwnd: Hwnd) -> String {
    let mut text = [0u16; 256];
    // SAFETY: writes at most as much as there is room for.
    let length = unsafe { GetClassNameW(raw(hwnd), text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

/// For another program's window this is the caption the system keeps, so it does not
/// ask the program.
pub(crate) fn title(hwnd: Hwnd) -> String {
    let mut text = [0u16; 512];
    // SAFETY: writes at most as much as there is room for.
    let length = unsafe { GetWindowTextW(raw(hwnd), text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

/// The user is moving or resizing this window.
pub(crate) fn is_dragged(hwnd: Hwnd, thread: u32) -> bool {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: writes one struct, whose size it is told.
    let known = unsafe { GetGUIThreadInfo(thread, &mut info) } != 0;
    known && info.flags & GUI_INMOVESIZE != 0 && info.hwndMoveSize == raw(hwnd)
}

/// Runs this on a window whose program takes no message meanwhile, and returns the handle when
/// the window has gone. Nobody sees it.
#[cfg(test)]
pub(crate) fn with_a_window_that_hangs(run: impl FnOnce(Hwnd)) -> Hwnd {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_OVERLAPPEDWINDOW};
    use windows_sys::core::w;

    let (tell, handle) = std::sync::mpsc::channel();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let program = std::thread::spawn(move || {
        // SAFETY: a hidden window, of a class that Windows has.
        let hwnd = unsafe {
            let (none, frame) = (null_mut(), WS_OVERLAPPEDWINDOW);
            let class = w!("Static");
            CreateWindowExW(
                0,
                class,
                null(),
                frame,
                0,
                0,
                9,
                9,
                none,
                none,
                none,
                null(),
            )
        };
        tell.send(hwnd as Hwnd).unwrap();
        let _ = wait.recv();
    });
    let hwnd = handle.recv().unwrap();
    run(hwnd);
    drop(go);
    program.join().unwrap();
    hwnd
}
