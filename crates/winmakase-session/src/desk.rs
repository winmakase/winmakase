//! The desktop as Windows shows it: monitors and what is reserved at their edges,
//! which windows can be seen, and a message to the person in front of it.

use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    AddFontResourceW, DEFAULT_CHARSET, EnumDisplayMonitors, EnumFontFamiliesExW, GetDC,
    GetMonitorInfoW, HDC, HMONITOR, LOGFONTW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
    MONITORINFOEXW, MonitorFromPoint, MonitorFromRect, ReleaseDC, RemoveFontResourceW, TEXTMETRICW,
};
use windows_sys::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOW, WTSQuerySessionInformationW, WTSSessionInfo,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GW_OWNER, GWL_EXSTYLE, GetLayeredWindowAttributes, GetPropW,
    GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId,
    HWND_BROADCAST, IsIconic, IsWindowVisible, LWA_ALPHA, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageTimeoutW,
    SetWindowPos, WM_FONTCHANGE, WM_NULL, WM_SETTINGCHANGE, WS_EX_TOOLWINDOW,
};
use windows_sys::core::{BOOL, w};

use crate::process::Process;
use crate::wide;

/// A monitor in real pixels, and how much is reserved at each of its edges.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Left, top, right and bottom.
    pub edges: [i32; 4],
    /// Its scaling: 96 is 100 percent. 0 in what an older version wrote down.
    #[serde(default)]
    pub(crate) dpi: u32,
}

impl Screen {
    /// Which one it is and where, whatever is reserved on it.
    pub fn at(&self) -> (&str, [i32; 4]) {
        (&self.name, [self.x, self.y, self.width, self.height])
    }

    fn short(&self) -> &str {
        self.name.trim_start_matches(r"\\.\")
    }
}

/// A window by its number and its process. Never its title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub handle: i64,
    pub process: u32,
    /// Windows believes it is on the screen and nobody can see it: it is cloaked.
    #[serde(default, skip)]
    pub hidden: bool,
}

/// In the pixels the monitors have, whatever their scaling. Call it first.
pub fn see_real_pixels() {
    // SAFETY: no pointers. It fails when it is set already, which is as good.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, and the call that has it waits for us.
        unsafe {
            let list = &mut *(list as *mut Vec<Screen>);
            let mut info: MONITORINFOEXW = zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(monitor, (&raw mut info).cast()) != 0 {
                let (all, work) = (info.monitorInfo.rcMonitor, info.monitorInfo.rcWork);
                let end = info.szDevice.iter().position(|unit| *unit == 0);
                let name = &info.szDevice[..end.unwrap_or(info.szDevice.len())];
                let (mut dpi, mut same) = (0, 0);
                GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
                list.push(Screen {
                    dpi,
                    name: String::from_utf16_lossy(name),
                    x: all.left,
                    y: all.top,
                    width: all.right - all.left,
                    height: all.bottom - all.top,
                    edges: [
                        work.left - all.left,
                        work.top - all.top,
                        all.right - work.right,
                        all.bottom - work.bottom,
                    ],
                });
            }
        }
        1
    }
    let mut list: Vec<Screen> = Vec::new();
    // SAFETY: the callback matches, and the vector outlives the call.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(each),
            &raw mut list as LPARAM,
        )
    };
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// In percent.
pub fn scaling(screen: &Screen) -> u32 {
    let middle = POINT {
        x: screen.x + screen.width / 2,
        y: screen.y + screen.height / 2,
    };
    let (mut across, mut down) = (96, 96);
    // SAFETY: valid out-pointers.
    unsafe {
        let monitor = MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut across, &mut down);
    }
    across * 100 / 96
}

/// Once they have been the same twice in a row, so long apart.
pub fn settled_screens(pause: Duration) -> Vec<Screen> {
    let end = Instant::now() + Duration::from_secs(10);
    let mut last = screens();
    loop {
        std::thread::sleep(pause);
        let now = screens();
        if now == last || Instant::now() > end {
            return now;
        }
        last = now;
    }
}

pub fn say_edges(screens: &[Screen]) -> String {
    let one = |screen: &Screen| {
        let [left, top, right, bottom] = screen.edges;
        format!("{} {left} {top} {right} {bottom}", screen.short())
    };
    screens.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// Explorer's own windows of a class. Our shell has one of the taskbar's class too, to be
/// sent the tray icons, and it may be the first.
fn of_explorer(class: &str) -> Vec<HWND> {
    let (class, mut found, mut window) = (wide(class), Vec::new(), null_mut());
    loop {
        let mut owner = 0;
        // SAFETY: the class is NUL-terminated, and a stale window leaves the owner 0.
        unsafe {
            window = FindWindowExW(null_mut(), window, class.as_ptr(), std::ptr::null());
            GetWindowThreadProcessId(window, &mut owner);
        }
        if window.is_null() {
            return found;
        }
        let owner = Process::look(owner, "");
        if owner.is_some_and(|owner| owner.path.ends_with("explorer.exe")) {
            found.push(window);
        }
    }
}

/// Windows' own taskbars, the main one and those on other monitors.
pub fn taskbars() -> Vec<HWND> {
    let mut all = of_explorer("Shell_TrayWnd");
    all.extend(of_explorer("Shell_SecondaryTrayWnd"));
    all
}

/// Remove only the strip actually occupied by Explorer. An auto-hidden taskbar
/// may still have a window, but the work area has no such strip to give back.
pub(crate) fn without_taskbars(screens: &mut [Screen]) {
    for window in taskbars() {
        let mut rect = RECT::default();
        // SAFETY: the rectangle is writable. Explorer may have lost this window.
        if unsafe { GetWindowRect(window, &mut rect) } == 0 {
            continue;
        }
        for on in &mut *screens {
            let Some((edge, size)) = bar_on(&rect, on) else {
                continue;
            };
            if on.edges[edge] >= size {
                on.edges[edge] -= size;
            }
            break;
        }
    }
}

pub fn has_secondary_taskbars() -> bool {
    !of_explorer("Shell_SecondaryTrayWnd").is_empty()
}

/// The boxes that Explorer has open for one of them. Run is not among them, nor is the one that
/// shuts Windows down: they belong to a window that nobody sees, and to none.
pub fn taskbar_boxes() -> Vec<HWND> {
    let (bars, mut boxes) = (taskbars(), of_explorer("#32770"));
    // SAFETY: a stale window has no owner.
    boxes.retain(|open| bars.contains(&unsafe { GetWindow(*open, GW_OWNER) }));
    boxes
}

/// Explorer, as the one that has Windows' taskbar.
pub fn explorer() -> Option<Process> {
    let bar = *of_explorer("Shell_TrayWnd").first()?;
    Process::look(owner(bar), "explorer")
}

/// Who shows a folder. One that a program opened is in a process of its own, which never has the
/// taskbar.
pub fn show_folders() -> Vec<u32> {
    of_explorer("CabinetWClass")
        .into_iter()
        .map(owner)
        .collect()
}

/// Whether Windows' own taskbar is there, answers, and lets a program with our rights
/// touch it. It may still refuse tray icons for a while after that.
pub fn explorer_answers() -> bool {
    let none = std::ptr::null();
    let still = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    let Some(&bar) = of_explorer("Shell_TrayWnd").first() else {
        return false;
    };
    // SAFETY: the names are NUL-terminated. Neither call changes anything.
    unsafe {
        let icons = FindWindowExW(bar, null_mut(), wide("TrayNotifyWnd").as_ptr(), none);
        !icons.is_null()
            && SendMessageTimeoutW(bar, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 1000, null_mut()) != 0
            && SetWindowPos(bar, null_mut(), 0, 0, 0, 0, still) != 0
    }
}

/// How long that took, or nothing when it did not come about in time. At sign-in
/// this may run before Explorer has put its taskbar there.
pub fn await_explorer(patience: Duration) -> Option<Duration> {
    let begin = Instant::now();
    while !explorer_answers() {
        if begin.elapsed() >= patience {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Some(begin.elapsed())
}

/// How long ago this user signed in to Windows.
pub fn signed_in() -> Option<Duration> {
    let (mut info, mut bytes) = (null_mut(), 0);
    // SAFETY: valid out-pointers. What comes back is as long as it says, and freed once.
    let info = unsafe {
        let known = WTSQuerySessionInformationW(
            null_mut(),
            WTS_CURRENT_SESSION,
            WTSSessionInfo,
            &mut info,
            &mut bytes,
        ) != 0
            && bytes as usize >= size_of::<WTSINFOW>();
        let copy = known.then(|| info.cast::<WTSINFOW>().read_unaligned());
        WTSFreeMemory(info.cast());
        copy?
    };
    // In Windows' own count, 100 ns each.
    let since = info.CurrentTime.checked_sub(info.LogonTime)?;
    Some(Duration::from_millis(u64::try_from(since).ok()? / 10_000))
}

/// This monitor as it was. Windows may have given all of them other names since, as after a
/// KVM switch, so one that lies where it lay is the same one. Nothing when it is new.
fn as_it_was<'a>(now: &Screen, then: &'a [Screen]) -> Option<&'a Screen> {
    let there = then.iter().find(|old| old.at().1 == now.at().1);
    there.or_else(|| then.iter().find(|old| old.name == now.name))
}

/// Whether some edge has more reserved than before.
pub fn more_reserved(now: &[Screen], before: &[Screen]) -> bool {
    strips(now, before).iter().any(|at| at.edges != [0; 4])
}

/// The monitors with nothing but what is reserved beyond `bare`. While a session runs that is the
/// room of our bars.
pub fn strips(now: &[Screen], bare: &[Screen]) -> Vec<Screen> {
    let beyond = |now: &Screen| {
        let mut strip = now.clone();
        let more = as_it_was(now, bare).map_or([false; 4], |bare| more(now, bare));
        for (edge, more) in strip.edges.iter_mut().zip(more) {
            *edge *= i32::from(more);
        }
        strip
    };
    now.iter().map(beyond).collect()
}

/// Whether an edge where a bar of ours was still has more than before. At any other one that is
/// no strip of ours: Windows' taskbar comes back when it likes, also where it wasn't when we
/// looked, as right after monitors have come back.
pub fn strip_left(now: &[Screen], before: &[Screen], ours: &[Screen]) -> bool {
    strips(now, before).iter().any(|left| {
        let was = as_it_was(left, ours).map_or([0; 4], |ours| ours.edges);
        left.edges.iter().zip(was).any(|(l, o)| *l > 0 && o > 0)
    })
}

/// The monitors on which no bar can be seen. Whether Windows keeps room for it is not asked: it
/// has given that 20 s later on three monitors, and beside a game a bar takes none.
pub fn without_bar(now: &[Screen], shown: &[RECT]) -> Vec<Screen> {
    let bar = |on: &&Screen| shown.iter().any(|place| bar_on(place, on).is_some());
    now.iter().filter(|on| !bar(on)).cloned().collect()
}

/// Those of the monitors that are in the window manager's own list. One that is switched off
/// in its config is not, and it gives some of them names of its own. Nothing when that is no
/// list.
pub fn in_list(monitors: &[Screen], list: &str) -> Option<Vec<Screen>> {
    let list: Vec<serde_json::Value> = serde_json::from_str(list).ok()?;
    // By its corner, which is Windows' own in both. The width and height there are the panel's,
    // whichever way it stands.
    let known = |on: &&Screen| list.iter().any(|one| one["x"] == on.x && one["y"] == on.y);
    Some(monitors.iter().filter(known).cloned().collect())
}

pub fn names(monitors: &[Screen]) -> String {
    let names: Vec<&str> = monitors.iter().map(Screen::short).collect();
    names.join(", ")
}

/// Which edges have more reserved than the same things took before. Windows' taskbar grows with the
/// scaling, which somebody may have changed since.
fn more(now: &Screen, bare: &Screen) -> [bool; 4] {
    let grown = |edge: i32| match (now.dpi as i32, bare.dpi as i32) {
        (now, then) if then > 0 && now > then => (edge * now + then - 1) / then,
        _ => edge,
    };
    std::array::from_fn(|edge| now.edges[edge] > grown(bare.edges[edge]))
}

/// Whether a program answers within so many milliseconds when one of the windows it shows is
/// asked, and nothing when it shows none. Windows' own word on what hangs leaves out a program
/// that was stopped while it waited for input.
pub fn answers(process: u32, wait: u32) -> Option<bool> {
    let mut shown = shown_windows().into_iter().map(|(window, _)| window);
    let window = shown.find(|window| owner(*window) == process)?;
    Some(replies(window, wait) || owner(window) != process)
}

/// Within so many milliseconds.
fn replies(window: HWND, wait: u32) -> bool {
    let flags = SMTO_ABORTIFHUNG | SMTO_BLOCK;
    // SAFETY: the message says nothing and changes nothing. A stale window makes it fail at once.
    unsafe { SendMessageTimeoutW(window, WM_NULL, 0, 0, flags, wait, null_mut()) != 0 }
}

/// Whether a word for Windows' taskbar gets to somebody who takes it. Windows gives it to the
/// first window of this name, which is our shell's while that runs, and waits without an end
/// for one that hangs. After five seconds it knows that one does.
pub fn taskbar_listens() -> bool {
    let name = wide("Shell_TrayWnd");
    // SAFETY: the name ends in a zero.
    let first = unsafe { FindWindowExW(null_mut(), null_mut(), name.as_ptr(), std::ptr::null()) };
    !first.is_null() && replies(first, 5000)
}

fn owner(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: a stale window leaves it 0.
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process
}

/// Where the windows are that this process shows. One that something else covers is there too.
pub fn shown_by(process: u32) -> Vec<RECT> {
    let mut shown = shown_windows();
    shown.retain(|(window, _)| owner(*window) == process && !look(*window).hidden);
    shown.into_iter().map(|(_, place)| place).collect()
}

/// Every window that is shown, whoever may see it, and where it is.
fn shown_windows() -> Vec<(HWND, RECT)> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, and every other call takes any window handle.
        unsafe {
            let mut place = zeroed::<RECT>();
            if IsWindowVisible(window) != 0 && GetWindowRect(window, &mut place) != 0 {
                (*(list as *mut Vec<(HWND, RECT)>)).push((window, place));
            }
        }
        1
    }
    let mut shown: Vec<(HWND, RECT)> = Vec::new();
    // SAFETY: the callback matches, and the vector outlives the call.
    unsafe { EnumWindows(Some(each), &raw mut shown as LPARAM) };
    shown
}

/// Most of one edge's length and thin, with nothing between it and the edge but what is reserved
/// there, as for Windows' own taskbar.
pub(crate) fn bar_on(place: &RECT, on: &Screen) -> Option<(usize, i32)> {
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    let [left, top, right, bottom] = on.edges;
    // How far each of its sides is from the monitor's.
    let sides = [
        place.left - on.x,
        place.top - on.y,
        on.x + on.width - place.right,
        on.y + on.height - place.bottom,
    ];
    let inside = sides.iter().all(|side| *side >= -2) && width >= 4 && height >= 4;
    let along = width * 10 >= on.width * 8;
    let down = height * 10 >= (on.height - top - bottom) * 8;
    let (flat, slim) = (height * 8 <= on.height, width * 8 <= on.width);
    if inside && along && flat && (sides[1] <= top + 2 || sides[3] <= bottom + 2) {
        Some((if sides[1] < sides[3] { 1 } else { 3 }, height))
    } else if inside && down && slim && (sides[0] <= left + 2 || sides[2] <= right + 2) {
        Some((if sides[0] < sides[2] { 0 } else { 2 }, width))
    } else {
        None
    }
}

/// The windows a person would call open: they are shown, have a title and are no palette.
pub fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: as above; every other call takes any window handle.
        unsafe {
            let list = &mut *(list as *mut Vec<Window>);
            let palette = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
            if IsWindowVisible(window) == 0 || GetWindowTextLengthW(window) == 0 || palette {
                return 1;
            }
            list.push(look(window));
        }
        1
    }
    let mut list: Vec<Window> = Vec::new();
    // SAFETY: the callback matches, and the vector outlives the call.
    unsafe { EnumWindows(Some(each), &raw mut list as LPARAM) };
    list
}

fn look(window: HWND) -> Window {
    let (mut process, mut cloaked) = (0u32, 0u32);
    // SAFETY: every call takes any window handle, and the out-pointers are valid.
    let away = unsafe {
        GetWindowThreadProcessId(window, &mut process);
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        let mut place = zeroed::<RECT>();
        IsIconic(window) == 0
            && GetWindowRect(window, &mut place) != 0
            && MonitorFromRect(&place, MONITOR_DEFAULTTONULL).is_null()
    };
    Window {
        handle: window as i64,
        process,
        hidden: cloaked != 0 || away,
    }
}

/// Those of `open` that are still there and can't be seen, whatever their title says now. One
/// that its own program has hidden is no loss.
pub fn lost(open: &[Window]) -> Vec<Window> {
    let mut lost: Vec<Window> = Vec::new();
    for then in open {
        let window = then.handle as HWND;
        let now = look(window);
        // SAFETY: it takes any window handle.
        let is_shown = unsafe { IsWindowVisible(window) } != 0;
        let is_new = !lost.iter().any(|other| other.handle == now.handle);
        if is_shown && now.hidden && now.process == then.process && is_new {
            lost.push(now);
        }
    }
    lost
}

/// Every window that the stand-in has made see-through and not solid again. It marks them.
pub fn made_see_through() -> Vec<Window> {
    let mut shown = shown_windows();
    // SAFETY: only reads a number, of any window handle.
    shown.retain(|(window, _)| unsafe { !GetPropW(*window, w!("noren-glass")).is_null() });
    shown.into_iter().map(|(window, _)| look(window)).collect()
}

/// Those that are still there and can be seen through. Only for windows that somebody of ours
/// has made so: some programs do it to their own.
pub fn see_through(noted: &[Window]) -> Vec<Window> {
    let faded = |then: &&Window| {
        let window = then.handle as HWND;
        let (mut key, mut alpha, mut flags) = (0, 0, 0);
        // SAFETY: valid out-pointers, and a stale window makes it fail.
        let read = unsafe { GetLayeredWindowAttributes(window, &mut key, &mut alpha, &mut flags) };
        read != 0 && flags & LWA_ALPHA != 0 && alpha != u8::MAX && owner(window) == then.process
    };
    noted.iter().filter(faded).cloned().collect()
}

pub struct Font {
    pub family: &'static str,
    /// What the names of its files begin with, in small letters.
    pub files: &'static str,
    /// What is wrong without it.
    pub without: &'static str,
}

/// The fonts that Omarchy brings, for its shell and for plugins.
pub const FONTS: [Font; 4] = [
    Font {
        family: "JetBrainsMono NF",
        files: "jetbrainsmono",
        without: "text and icons look wrong without it",
    },
    Font {
        family: "omarchy",
        files: "omarchy",
        without: "some signs are missing without it",
    },
    Font {
        family: "Font Awesome 7 Brands",
        files: "font awesome 7 brands",
        without: "the signs of some plugins are missing without it",
    },
    Font {
        family: "Font Awesome 7 Free",
        files: "font awesome 7 free",
        without: "the signs of some plugins are missing without it",
    },
];

/// Until the next sign-in. From then on Windows reads it from the registry.
pub fn add_font(file: &Path) {
    // SAFETY: the name is NUL-terminated.
    unsafe { AddFontResourceW(wide(file).as_ptr()) };
}

/// As often as it was added, or the file stays in use.
pub fn remove_font(file: &Path) {
    let name = wide(file);
    for _ in 0..20 {
        // SAFETY: the name is NUL-terminated.
        if unsafe { RemoveFontResourceW(name.as_ptr()) } == 0 {
            break;
        }
    }
}

fn announce(to: HWND, message: u32, what: Option<&str>, timeout_ms: u32) {
    let what = what.map(wide);
    let text = what.as_ref().map_or(0, |what| what.as_ptr() as LPARAM);
    let flags = SMTO_ABORTIFHUNG;
    // SAFETY: the text outlives the call, with a bounded wait per window.
    unsafe { SendMessageTimeoutW(to, message, 0, text, flags, timeout_ms, null_mut()) };
}

pub fn announce_fonts() {
    announce(HWND_BROADCAST, WM_FONTCHANGE, None, 1000);
}

pub fn announce_environment() {
    announce(HWND_BROADCAST, WM_SETTINGCHANGE, Some("Environment"), 1000);
}

pub fn announce_taskbars() {
    // A broadcast at sign-out can spend the timeout on every window of a hung program.
    // Only Explorer's main taskbar needs to rebuild the others.
    if let Some(&bar) = of_explorer("Shell_TrayWnd").first() {
        announce(bar, WM_SETTINGCHANGE, Some("TraySettings"), 2000);
    }
}

pub fn has_font(family: &str) -> bool {
    unsafe extern "system" fn each(
        _: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        found: LPARAM,
    ) -> i32 {
        // SAFETY: `found` is the flag below.
        unsafe { *(found as *mut bool) = true };
        0
    }
    let mut found = false;
    // SAFETY: the name fits (31 units and a NUL), the callback matches and the flag
    // outlives the call.
    unsafe {
        let mut asked: LOGFONTW = zeroed();
        asked.lfCharSet = DEFAULT_CHARSET;
        for (to, from) in asked.lfFaceName[..31].iter_mut().zip(family.encode_utf16()) {
            *to = from;
        }
        let screen = GetDC(std::ptr::null_mut());
        EnumFontFamiliesExW(screen, &asked, Some(each), &raw mut found as LPARAM, 0);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first is at the left, and each has the next one at its right.
    fn screen(name: &str, nth: i32, edges: [i32; 4]) -> Screen {
        Screen {
            name: name.into(),
            x: nth * 640,
            y: 0,
            width: 640,
            height: 1066,
            edges,
            dpi: 96,
        }
    }

    fn scaled(percent: u32, edges: [i32; 4]) -> Screen {
        Screen {
            dpi: 96 * percent / 100,
            ..screen("1", 0, edges)
        }
    }

    fn at(x: i32, y: i32, width: i32, height: i32) -> RECT {
        RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }

    const TASKBAR: [i32; 4] = [0, 0, 0, 48];
    const BOTH: [i32; 4] = [0, 26, 0, 48];
    const BAR: [i32; 4] = [0, 26, 0, 0];

    /// The tall monitor's own taskbar was away when a session began, right after a KVM switch.
    #[test]
    fn a_taskbar_that_comes_back_is_no_strip_of_ours() {
        let before = [screen("1", 0, TASKBAR), screen("2", 1, [0; 4])];
        let bare = [screen("1", 0, [0; 4]), screen("2", 1, [0; 4])];
        let ours = strips(&[screen("1", 0, BAR), screen("2", 1, BAR)], &bare);
        assert!(ours.iter().all(|at| at.edges == BAR));
        let left = |second| strip_left(&[screen("1", 0, TASKBAR), second], &before, &ours);
        assert!(!left(screen("2", 1, TASKBAR)));
        assert!(left(screen("2", 1, BOTH)) && left(screen("2", 1, BAR)));
        // A taskbar that stays beside our bar is none of it.
        let beside = strips(&[screen("1", 0, BOTH)], &before);
        assert_eq!(beside[0].edges, BAR);
    }

    #[test]
    fn a_strip_counts_on_monitors_that_are_still_there() {
        let bare = [screen("1", 0, TASKBAR), screen("2", 1, [0; 4])];
        let ours = [screen("1", 0, BOTH), screen("2", 1, BAR)];
        assert!(more_reserved(&ours, &bare) && !more_reserved(&bare, &bare));
        // The second went away, and a third came with a taskbar of its own.
        let after = [screen("1", 0, TASKBAR), screen("3", 2, TASKBAR)];
        assert!(!more_reserved(&after, &bare));
        // Somebody hid the taskbar meanwhile, and a strip of ours still shows.
        assert!(!more_reserved(&[screen("1", 0, [0; 4])], &bare));
        assert!(more_reserved(&[screen("1", 0, BAR)], &bare));
        // The same two under other names, and one that has moved.
        assert!(more_reserved(
            &[screen("4", 0, BOTH), screen("5", 1, BAR)],
            &bare
        ));
        assert!(more_reserved(&[screen("2", 7, BAR)], &bare));
    }

    #[test]
    fn a_taskbar_that_grew_with_the_scaling_is_no_strip_of_ours() {
        let left = |now: Screen, bare: Screen| more_reserved(&[now], &[bare]);
        // What Windows 11 reserves for its taskbar at each.
        for (percent, tall) in [(125, 60), (150, 72), (175, 84), (225, 108)] {
            let now = scaled(percent, [0, 0, 0, tall]);
            assert!(!left(now.clone(), scaled(100, TASKBAR)), "{percent}");
            assert!(!left(scaled(100, TASKBAR), now), "{percent}");
        }
        assert!(left(scaled(150, [0, 39, 0, 72]), scaled(100, TASKBAR)));
        assert!(left(scaled(100, BOTH), scaled(150, [0, 0, 0, 72])));
        // Another program's strip that doesn't grow stays as it is on the way down.
        let fixed = [0, 40, 0, 0];
        assert!(!left(scaled(100, fixed), scaled(150, fixed)));
        // The same scaling, and one that nobody wrote down.
        assert!(left(scaled(100, [0, 0, 0, 72]), scaled(100, TASKBAR)));
        let old = r#"{"name": "1", "x": 0, "y": 0, "width": 640, "height": 1066, "edges": [0, 0, 0, 48]}"#;
        assert!(!left(
            scaled(100, TASKBAR),
            serde_json::from_str(old).unwrap()
        ));
    }

    #[test]
    fn every_monitor_needs_a_bar_and_windows_may_be_late_with_its_room() {
        let bare = [screen("1", 0, TASKBAR), screen("2", 1, [0; 4])];
        let up = [screen("1", 0, BOTH), screen("2", 1, BAR)];
        let bars = [at(0, 0, 640, 26), at(640, 0, 640, 26)];
        let missing = |now: &[Screen], shown: &[RECT]| names(&without_bar(now, shown));
        for now in [&up, &bare] {
            assert_eq!(missing(now, &bars), "");
            assert_eq!(missing(now, &bars[..1]), "2");
            assert_eq!(missing(now, &[]), "1, 2");
        }
        // Below, and Windows' taskbar stays: it lies above that, with room of its own or not yet.
        let below = [at(0, 992, 640, 26)];
        assert_eq!(missing(&bare[..1], &below), "");
        assert_eq!(missing(&[screen("1", 0, [0, 0, 0, 74])], &below), "");
        // One that came since.
        let new = [up[0].clone(), up[1].clone(), screen("3", 2, [0; 4])];
        assert_eq!(missing(&new, &bars), "3");
    }

    #[test]
    fn a_monitor_that_is_off_in_the_config_is_not_in_the_list() {
        let all = [
            screen(r"\\.\DISPLAY1", 0, BAR),
            screen(r"\\.\DISPLAY2", 1, BAR),
        ];
        let known = |list: &str| in_list(&all, list).map(|known| names(&known));
        let one = r#"[{"name": "TXD", "x": 640, "y": 0, "width": 640, "height": 1066}]"#;
        assert_eq!(known(one).as_deref(), Some("DISPLAY2"));
        assert_eq!(known("[]").as_deref(), Some(""));
        assert_eq!(known("no such command"), None);

        // One on its side. Hyprland says of its panel how it is built, and not how it stands.
        let turned = Screen {
            width: 1440,
            height: 3440,
            ..all[1].clone()
        };
        let list = r#"[{"x": 640, "y": 0, "width": 3440, "height": 1440, "transform": 1}]"#;
        let known = in_list(&[all[0].clone(), turned], list).map(|known| names(&known));
        assert_eq!(known.as_deref(), Some("DISPLAY2"));
    }

    #[test]
    fn a_window_that_can_be_seen_through_is_told_from_a_solid_one() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SetLayeredWindowAttributes, WS_EX_LAYERED,
        };
        // It is never shown.
        // SAFETY: the class is Windows' own and its name NUL-terminated. The window is ours.
        let window = unsafe {
            let (none, name) = (null_mut(), wide("STATIC"));
            let nobody = std::ptr::null();
            CreateWindowExW(
                WS_EX_LAYERED,
                name.as_ptr(),
                nobody,
                0,
                0,
                0,
                9,
                9,
                none,
                none,
                none,
                nobody.cast(),
            )
        };
        let mut noted = Window {
            handle: window as i64,
            process: std::process::id(),
            hidden: false,
        };
        // SAFETY: the window is ours.
        let set = |alpha| unsafe { SetLayeredWindowAttributes(window, 0, alpha, LWA_ALPHA) };
        set(100);
        assert_eq!(see_through(std::slice::from_ref(&noted)).len(), 1);
        noted.process += 1;
        assert!(see_through(std::slice::from_ref(&noted)).is_empty());
        noted.process -= 1;
        set(u8::MAX);
        assert!(see_through(std::slice::from_ref(&noted)).is_empty());
        // SAFETY: the window is ours.
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn a_bar_is_thin_and_lies_along_an_edge() {
        // The second of three monitors, with Windows' taskbar below.
        let mut on = screen("2", 1, BOTH);
        assert_eq!(bar_on(&at(640, 0, 640, 26), &on), Some((1, 26)));
        assert_eq!(bar_on(&at(640, 1040, 640, 26), &on), Some((3, 26)));
        // On the first one, an app over all of it, the dock's button, and a card.
        // The dock's strip and a panel at the side, which the shell has open and mostly empty.
        for other in [
            at(0, 0, 640, 26),
            at(640, 0, 640, 1066),
            at(940, 1000, 40, 18),
            at(900, 30, 380, 90),
            at(640, 859, 640, 207),
            at(1087, 0, 193, 1066),
            at(640, 500, 640, 26),
        ] {
            assert_eq!(bar_on(&other, &on), None);
            on.edges = [0; 4];
            assert_eq!(bar_on(&other, &on), None);
            on.edges = BOTH;
        }
        on.edges = [0, 0, 30, 0];
        assert_eq!(bar_on(&at(1250, 0, 30, 1066), &on), Some((2, 30)));
    }
}
