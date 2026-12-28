//! What is really on the desk, read without Noren's own desk: another way through the
//! stacking order, and pixels.

use noren_core::Rect;
use noren_win::Hwnd;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetDC, GetPixel, MONITOR_DEFAULTTONULL, MonitorFromPoint, ReleaseDC,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Every top-level window from the top down.
pub fn order() -> Vec<Hwnd> {
    let mut all = Vec::new();
    // SAFETY: a handle that is no window gives none.
    unsafe {
        let mut at = GetTopWindow(std::ptr::null_mut());
        while !at.is_null() && all.len() < 5000 {
            all.push(at as Hwnd);
            at = GetWindow(at, GW_HWNDNEXT);
        }
    }
    all
}

/// The process a window belongs to and the name of its class.
pub fn whose(hwnd: Hwnd) -> (u32, String) {
    let mut text = [0u16; 256];
    let mut process = 0;
    // SAFETY: writes at most as much as there is room for, and one number.
    let length = unsafe {
        GetWindowThreadProcessId(hwnd as _, &mut process);
        GetClassNameW(hwnd as _, text.as_mut_ptr(), text.len() as i32)
    };
    let class = String::from_utf16_lossy(&text[..length.max(0) as usize]);
    (process, class)
}

/// Noren's own windows of one kind among these: `backdrop`, `sheet`, `anchor`...
pub fn ours(kind: &str, among: &[Hwnd]) -> Vec<Hwnd> {
    // SAFETY: takes nothing.
    let mine = (unsafe { GetCurrentProcessId() }, format!("noren-{kind}"));
    let is = |hwnd: &&Hwnd| whose(**hwnd) == mine;
    among.iter().filter(is).copied().collect()
}

pub fn front() -> Hwnd {
    // SAFETY: takes nothing.
    unsafe { GetForegroundWindow() as Hwnd }
}

pub fn is_up(hwnd: Hwnd) -> bool {
    // SAFETY: a handle that is no window gives false.
    unsafe { IsWindowVisible(hwnd as _) != 0 && IsIconic(hwnd as _) == 0 }
}

/// Whether any of nine points of a window is on a monitor and beside all of these. That one
/// of them is over the window is for the stacking order to say.
pub fn sticks_out(hwnd: Hwnd, covers: &[Hwnd]) -> bool {
    if !is_up(hwnd) {
        return false;
    }
    let whole = |hwnd: Hwnd| {
        let mut r = RECT::default();
        // SAFETY: writes one RECT. A handle that is no window leaves it empty.
        unsafe { GetWindowRect(hwnd as _, &mut r) };
        Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
    };
    // What is drawn is less than the whole, and nothing while there is no display.
    let window = Some(place(hwnd)).filter(|drawn| drawn.w > 0);
    let window = window.unwrap_or_else(|| whole(hwnd));
    let covers = covers.iter().filter(|cover| is_up(**cover));
    let covers: Vec<Rect> = covers.map(|cover| whole(*cover)).collect();
    let part = |from: i32, size: i32, at: i32| from + 2 + (size - 5) * at / 2;
    (0..9).any(|at| {
        let x = part(window.x, window.w, at % 3);
        let y = part(window.y, window.h, at / 3);
        // SAFETY: takes numbers.
        let on = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) };
        !on.is_null() && !covers.iter().any(|cover| cover.contains(x, y))
    })
}

pub fn is_on_top(hwnd: Hwnd) -> bool {
    // SAFETY: a handle that is no window gives zero.
    unsafe { GetWindowLongPtrW(hwnd as _, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

/// The part of the window that is drawn.
pub fn place(hwnd: Hwnd) -> Rect {
    let mut r = RECT::default();
    // SAFETY: writes one RECT.
    unsafe {
        DwmGetWindowAttribute(
            hwnd as _,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        )
    };
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// The colour on the screen at this point, once the compositor has drawn it.
pub fn pixel(x: i32, y: i32) -> u32 {
    // SAFETY: the screen's own device context, given back at once.
    unsafe {
        DwmFlush();
        DwmFlush();
        let context = GetDC(std::ptr::null_mut());
        let colour = GetPixel(context, x, y);
        ReleaseDC(std::ptr::null_mut(), context);
        colour
    }
}

/// Whether a backdrop is all there is in the middle of the right half of the screen.
pub fn is_bare() -> bool {
    // SAFETY: takes numbers. A point with no window gives none.
    let hwnd = unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let point = POINT {
            x: w * 3 / 4,
            y: h / 4,
        };
        GetAncestor(WindowFromPoint(point), GA_ROOT) as Hwnd
    };
    ours("backdrop", &[hwnd]).len() == 1
}
