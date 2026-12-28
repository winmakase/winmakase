//! What the stand-in asks Windows directly.

use crate::log;
use crate::model::{Display, Rect};
use crate::origin::{Listing, Process};
use std::collections::HashMap;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::time::Duration;
use windows_sys::Win32::Devices::Display::*;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, FILETIME, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT,
    STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::RemoteDesktop::*;
use windows_sys::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub fn narrow(text: &[u16]) -> String {
    let end = text
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// Physical pixels everywhere, on every monitor.
pub fn see_real_pixels() {
    // SAFETY: takes a constant and changes only this process.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Has Windows ask us after ordinary programs when it restarts or shuts down. It ends one
/// after the other until one says no, and then we are still wanted. What we start has to
/// say so itself.
pub fn end_after_apps() {
    use windows_sys::Win32::System::Threading::SetProcessShutdownParameters;
    /// Programs have 0x280, and the highest is asked first. The shell has 0x110, and needs
    /// us to the end.
    const LEVEL: u32 = 0x10C;
    // SAFETY: takes plain numbers and changes only this process.
    if unsafe { SetProcessShutdownParameters(LEVEL, 0) } == 0 {
        log::warn("a restart that is called off may end this");
    }
}

/// The lock screen, as Win+L has it.
pub fn lock() {
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    // SAFETY: no pointers.
    if unsafe { LockWorkStation() } == 0 {
        let error = std::io::Error::last_os_error();
        log::warn(&format!("Windows does not lock: {error}"));
    }
}

/// Calls this when Windows ends the session, by a sign-out or a shutdown that nobody called
/// off. Only a program with a window is told, so there is one that nobody sees.
pub fn at_the_sessions_end(tell: fn()) {
    static TELL: OnceLock<fn()> = OnceLock::new();
    unsafe extern "system" fn hear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // It also comes with 0, when somebody called it off.
        if message == WM_ENDSESSION && w != 0 {
            TELL.get().iter().for_each(|tell| tell());
        }
        // SAFETY: passes on exactly what came in.
        unsafe { DefWindowProcW(window, message, w, l) }
    }
    if TELL.set(tell).is_err() {
        return;
    }
    std::thread::spawn(|| {
        let name = wide("winmakase-hypr-session\0");
        let nobody = null_mut();
        // SAFETY: the name and the class live for the calls, and the loop is what calls `hear`.
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(hear),
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                name.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                nobody,
                nobody,
                nobody,
                null(),
            );
            if window.is_null() {
                return log::warn("the log won't say when Windows signs out");
            }
            let mut message = std::mem::zeroed();
            while GetMessageW(&mut message, nobody, 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    });
}

/// Puts this thread before ordinary ones. It is for one that somebody at the keyboard waits for,
/// so that a PC with every processor busy does not keep it from its next step. No more than one
/// step up: it runs what the config says, and nothing that Windows needs may wait for that.
pub fn hurry() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
    };
    // SAFETY: the handle is a constant that means this thread.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
}

pub fn window_pid(handle: u64) -> u32 {
    let mut pid = 0;
    // SAFETY: a stale handle makes this return 0 and leaves pid alone.
    unsafe { GetWindowThreadProcessId(handle as usize as HWND, &mut pid) };
    pid
}

pub fn cursor() -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: writes into a live POINT.
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

/// Every top-level window, from the top of the screen down.
pub fn stack() -> Vec<u64> {
    unsafe extern "system" fn each(window: HWND, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the Vec below, alive for the whole enumeration.
        let found = unsafe { &mut *(out as *mut Vec<u64>) };
        found.push(window as usize as u64);
        1
    }
    let mut windows: Vec<u64> = Vec::new();
    // SAFETY: the callback only touches the Vec passed to it.
    unsafe { EnumWindows(Some(each), (&raw mut windows) as LPARAM) };
    windows
}

/// The program in each tab of a terminal's window. Windows starts Windows Terminal, whoever
/// asked for a console, so its own process says nothing. But for every console it hosts it
/// owns a window nobody sees, which Windows lists under that console's program.
pub fn in_tabs(terminal: u64) -> Vec<u32> {
    // SAFETY: a stale handle gives null.
    let owner = |window: u64| unsafe { GetWindow(window as usize as HWND, GW_OWNER) };
    let owned = |window: &u64| owner(*window) as usize as u64 == terminal;
    let owned = stack().into_iter().filter(owned);
    owned
        .filter(|w| hosts_a_console(*w))
        .map(window_pid)
        .collect()
}

/// Whether it is the window that a console without one of its own has all the same.
pub fn hosts_a_console(window: u64) -> bool {
    has_class(window, "PseudoConsoleWindow")
}

fn has_class(window: u64, name: &str) -> bool {
    let mut class = [0u16; 32];
    // SAFETY: the buffer and its length match; a stale handle leaves it empty.
    unsafe {
        GetClassNameW(
            window as usize as HWND,
            class.as_mut_ptr(),
            class.len() as i32,
        )
    };
    class.starts_with(&wide(name))
}

/// How long nobody has used the keyboard or the mouse.
pub fn idle() -> Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: the struct says its own size. Both clocks wrap at the same time.
    let ms = unsafe {
        if GetLastInputInfo(&mut last) == 0 {
            return Duration::ZERO;
        }
        GetTickCount().wrapping_sub(last.dwTime)
    };
    Duration::from_millis(ms.into())
}

/// Whether Windows shows its lock screen in our session.
pub fn session_locked() -> bool {
    let mut info: *mut WTSINFOEXW = null_mut();
    let mut size = 0;
    // SAFETY: Windows allocates the answer, which is read only when there is one
    // of the size asked for, and freed once.
    unsafe {
        let answered = WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            (&raw mut info).cast(),
            &mut size,
        );
        if answered == 0 || info.is_null() {
            return false;
        }
        let locked = size as usize >= size_of::<WTSINFOEXW>()
            && (*info).Level == 1
            && (*info).Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(info.cast());
        locked
    }
}

/// Whether the window's program has more rights than we have, so that our hook gets none of its keys.
pub fn outranks_us(handle: u64) -> bool {
    // An administrator's program of another account will not say, and a game that guards itself may
    // not either. The first keeps its keys and the second does not. To ask the window for nothing
    // tells them apart.
    let refuses = || {
        let nothing = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        let nothing = nothing | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS;
        // SAFETY: a stale handle makes it fail, with another error.
        unsafe {
            SetWindowPos(handle as usize as HWND, null_mut(), 0, 0, 0, 0, nothing) == 0
                && GetLastError() == ERROR_ACCESS_DENIED
        }
    };
    noren_win::outranks_us(window_pid(handle)).unwrap_or_else(refuses)
}

/// The program's name, without its folder.
pub fn program(pid: u32) -> String {
    use windows_sys::Win32::System::Threading::*;
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer goes with its length; the handle is checked and closed once.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !process.is_null() {
            QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
            CloseHandle(process);
        }
    }
    let path = narrow(&path);
    let name = std::path::Path::new(&path).file_stem();
    name.map_or("a program".into(), |name| {
        name.to_string_lossy().into_owned()
    })
}

/// The window class alone, without opening a process or reading any text.
pub fn window_class(handle: u64) -> String {
    let mut class = [0u16; 256];
    // SAFETY: the buffer goes with its length.
    unsafe {
        GetClassNameW(
            handle as usize as HWND,
            class.as_mut_ptr(),
            class.len() as i32,
        )
    };
    narrow(&class)
}

/// What the log calls a window: its program and its class.
pub fn program_and_class(handle: u64) -> String {
    format!("{} ({})", program(window_pid(handle)), window_class(handle))
}

/// Ends a program that will not close, as Hyprland's kill does.
pub fn end_process(pid: u32) -> Result<(), String> {
    use windows_sys::Win32::System::Threading::*;
    // SAFETY: the handle is checked, used while open and closed once.
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
        let ended = !process.is_null() && TerminateProcess(process, 1) != 0;
        let error = std::io::Error::last_os_error();
        if !process.is_null() {
            CloseHandle(process);
        }
        if ended {
            Ok(())
        } else {
            Err(format!("ending process {pid}: {error}"))
        }
    }
}

/// Every process there is, in one call that opens none of them. The room is kept for the next.
pub fn processes(room: &mut Vec<u64>) -> Listing {
    let mut at = FILETIME::default();
    // SAFETY: it is there for the call.
    unsafe { GetSystemTimeAsFileTime(&mut at) };
    let all = listed(true, room).or_else(|| listed(false, room));
    Listing {
        at: ticks(&at),
        all: all.unwrap_or_default(),
    }
}

fn listed(quick: bool, room: &mut Vec<u64>) -> Option<Vec<Process>> {
    use windows_sys::Wdk::System::SystemInformation::*;
    /// Without the threads: 0.2 ms for 900 processes, where the other takes 18. Windows 11 has
    /// it since a 24H2 of 2025.
    const BASIC: SYSTEM_INFORMATION_CLASS = 252;
    #[repr(C)]
    struct Basic {
        next: u32,
        pid: usize,
        parent: usize,
        /// Counts up with every process that begins.
        order: u64,
        name: UNICODE_STRING,
    }
    /// The start of the record, and then come the threads.
    #[repr(C)]
    struct Full {
        next: u32,
        threads: u32,
        counts: [u64; 3],
        began: u64,
        times: [u64; 2],
        name: UNICODE_STRING,
        priority: i32,
        pid: usize,
        parent: usize,
    }
    type Read = unsafe fn(*const u8) -> (u32, [usize; 2], u64, UNICODE_STRING);
    // SAFETY, of both: whoever calls says that there is such a record.
    let basic: Read = |at| unsafe {
        let it = &*at.cast::<Basic>();
        (it.next, [it.pid, it.parent], it.order, it.name)
    };
    let full: Read = |at| unsafe {
        let it = &*at.cast::<Full>();
        (it.next, [it.pid, it.parent], it.began, it.name)
    };

    let (what, size, read) = match quick {
        true => (BASIC, size_of::<Basic>(), basic),
        false => (SystemProcessInformation, size_of::<Full>(), full),
    };
    let used = everything(what, room)?;
    let mut all = Vec::new();
    let mut at = 0;
    while at + size <= used {
        // SAFETY: a record begins here and ends within what Windows has written, and it lays
        // them out for numbers of 8 bytes. A name is in the same room.
        let (next, [pid, parent], order, name) = unsafe {
            let (next, pids, order, name) = read(room.as_ptr().byte_add(at).cast());
            let name = match name.Buffer.is_null() {
                true => &[][..],
                false => std::slice::from_raw_parts(name.Buffer, usize::from(name.Length) / 2),
            };
            (next, pids, order, name)
        };
        all.push(Process {
            pid: pid as u32,
            parent: parent as u32,
            order,
            name: String::from_utf16_lossy(name),
        });
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    Some(all)
}

/// Has Windows write one of its lists into the room, and says how many bytes that are.
fn everything(what: i32, room: &mut Vec<u64>) -> Option<usize> {
    use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
    const MOST: usize = 1 << 23;
    loop {
        let mut used = 0;
        let length = size_of_val(&room[..]) as u32;
        // SAFETY: the room goes with its length.
        let status =
            unsafe { NtQuerySystemInformation(what, room.as_mut_ptr().cast(), length, &mut used) };
        if status >= 0 {
            return Some(used as usize);
        }
        if status != STATUS_INFO_LENGTH_MISMATCH || room.len() >= MOST {
            return None;
        }
        // More have started by the time we ask again.
        room.resize((used as usize / 8).max(room.len()) + (1 << 13), 0);
    }
}

fn ticks(time: &FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

/// When a process began, in Windows' own ticks. None when it is not there.
pub fn began(pid: u32) -> Option<u64> {
    use windows_sys::Win32::System::Threading::*;
    // SAFETY: the handle is checked, and closed by its owner.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        began_of(&OwnedHandle::from_raw_handle(process))
    }
}

pub fn began_of(process: &impl AsRawHandle) -> Option<u64> {
    use windows_sys::Win32::System::Threading::GetProcessTimes;
    let mut times = [FILETIME::default(); 4];
    let [began, ended, kernel, user] = &mut times;
    let process = process.as_raw_handle();
    // SAFETY: the handle is open. The four are there for the call.
    let done = unsafe { GetProcessTimes(process, began, ended, kernel, user) } != 0;
    done.then(|| ticks(began))
}

/// Whether it is the window of a console, which Windows lists under the program that runs in it.
pub fn is_console(window: u64) -> bool {
    has_class(window, "ConsoleWindowClass")
}

/// Every display that is on, by device name.
pub fn displays() -> HashMap<String, Display> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the Vec below, alive for the whole enumeration.
        let found = unsafe { &mut *(out as *mut Vec<HMONITOR>) };
        found.push(monitor);
        1
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback only touches the Vec passed to it.
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(each),
            (&raw mut monitors) as LPARAM,
        )
    };

    let targets = targets();
    let mut displays = HashMap::new();
    for monitor in monitors {
        // SAFETY: MONITORINFOEXW starts with MONITORINFO and cbSize says which it is.
        let (device, place, dpi) = unsafe {
            let mut info: MONITORINFOEXW = std::mem::zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(monitor, (&raw mut info).cast()) == 0 {
                continue;
            }
            let (mut across, mut down) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut across, &mut down);
            (narrow(&info.szDevice), info.monitorInfo.rcMonitor, across)
        };
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let mut display = Display {
            device: device.clone(),
            refresh: 60.0,
            transform: quarter_turns(&device),
            rect: Rect::new(place.left, place.top, width, height),
            scale: f64::from(dpi) / 96.0,
            ..Display::default()
        };
        if let Some(target) = targets.get(&device) {
            display.built_in = target.built_in;
            display.model = target.name.clone();
            display.refresh = target.refresh.unwrap_or(display.refresh);
            if let Some(edid) = edid(&target.path) {
                display.make = edid.make;
                display.serial = edid.serial;
                display.size_mm = edid.size_mm;
                if display.model.is_empty() {
                    display.model = edid.model;
                }
            }
        }
        displays.insert(device, display);
    }
    displays
}

fn quarter_turns(device: &str) -> i64 {
    let name = wide(device);
    // SAFETY: the name is terminated and dmSize set, as the call requires.
    unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) == 0 {
            return 0;
        }
        i64::from(mode.Anonymous1.Anonymous2.dmDisplayOrientation)
    }
}

/// What a display is to Windows, whatever it shows.
struct Target {
    name: String,
    /// Of the device, for its EDID.
    path: String,
    built_in: bool,
    /// Windows' older calls say 59 for 59.95.
    refresh: Option<f64>,
}

/// By device name.
fn targets() -> HashMap<String, Target> {
    let mut found = HashMap::new();
    // SAFETY: both arrays have the lengths the first call gave, each request
    // header carries its own size, and every struct is plain data.
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != 0 {
            return found;
        }
        let mut path_list: Vec<DISPLAYCONFIG_PATH_INFO> = vec![std::mem::zeroed(); paths as usize];
        let mut mode_list: Vec<DISPLAYCONFIG_MODE_INFO> = vec![std::mem::zeroed(); modes as usize];
        let status = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path_list.as_mut_ptr(),
            &mut modes,
            mode_list.as_mut_ptr(),
            null_mut(),
        );
        if status != 0 {
            return found;
        }
        for path in path_list.iter().take(paths as usize) {
            let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = size_of_val(&source) as u32;
            source.header.adapterId = path.sourceInfo.adapterId;
            source.header.id = path.sourceInfo.id;
            let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = size_of_val(&target) as u32;
            target.header.adapterId = path.targetInfo.adapterId;
            target.header.id = path.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0
                || DisplayConfigGetDeviceInfo(&mut target.header) != 0
            {
                continue;
            }
            let rate = path.targetInfo.refreshRate;
            found
                .entry(narrow(&source.viewGdiDeviceName))
                .or_insert_with(|| Target {
                    name: narrow(&target.monitorFriendlyDeviceName),
                    path: narrow(&target.monitorDevicePath),
                    built_in: matches!(
                        path.targetInfo.outputTechnology,
                        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                            | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                            | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                            | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
                    ),
                    refresh: (rate.Numerator != 0 && rate.Denominator != 0)
                        .then(|| f64::from(rate.Numerator) / f64::from(rate.Denominator)),
                });
        }
    }
    found
}

#[derive(Debug, PartialEq)]
struct Edid {
    make: String,
    model: String,
    serial: String,
    size_mm: [u16; 2],
}

/// The display's identity, from the copy of its EDID in the registry.
fn edid(device_path: &str) -> Option<Edid> {
    // \\?\DISPLAY#GSM7714#5&1234&0&UID4353#{guid}
    let mut parts = device_path.trim_start_matches(r"\\?\").split('#');
    let (kind, model, instance) = (parts.next()?, parts.next()?, parts.next()?);
    let key = wide(&format!(
        r"SYSTEM\CurrentControlSet\Enum\{kind}\{model}\{instance}\Device Parameters"
    ));
    let value = wide("EDID");
    let mut data = [0u8; 1024];
    let mut size = data.len() as u32;
    // SAFETY: strings are terminated and size is the buffer's.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == 0).then(|| parse_edid(&data[..size as usize]))?
}

fn parse_edid(data: &[u8]) -> Option<Edid> {
    if data.len() < 128 {
        return None;
    }
    let id = u16::from_be_bytes([data[8], data[9]]);
    let letter = |shift: u16| (b'@' + ((id >> shift) & 31) as u8) as char;
    let make: String = [letter(10), letter(5), letter(0)].iter().collect();
    let descriptor = |tag: u8| {
        data[54..126]
            .chunks(18)
            .find(|d| d[..3] == [0, 0, 0] && d[3] == tag)
            .map(|d| {
                String::from_utf8_lossy(&d[5..18])
                    .split('\n')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            })
    };
    let number = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    let product = u16::from_le_bytes([data[10], data[11]]);
    Some(Edid {
        make,
        model: descriptor(0xFC).unwrap_or_else(|| format!("0x{product:04X}")),
        serial: descriptor(0xFF).unwrap_or_else(|| {
            if number == 0 {
                String::new()
            } else {
                format!("0x{number:08X}")
            }
        }),
        // It has whole centimetres, and Linux goes by the same.
        size_mm: [data[21], data[22]].map(|cm| 10 * u16::from(cm)),
    })
}

/// Lets whichever window the shell opens next take the keyboard. Windows only
/// allows that to the program that had the last input, which a swallowed key
/// never reached.
pub fn let_others_take_focus() {
    // SAFETY: no pointers.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// The window that has the keyboard. None while that is changing.
pub fn foreground() -> Option<u64> {
    // SAFETY: no pointers.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_null()).then_some(window as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one takes the other's place on a Windows that does not have it, so what they say of a
    /// process has to be the same.
    #[test]
    fn both_lists_of_processes_have_this_one_with_its_parent_and_its_name() {
        let own = std::env::current_exe().unwrap();
        let own = own.file_name().unwrap().to_string_lossy();
        let mut room = Vec::new();
        let lists = [true, false].map(|quick| listed(quick, &mut room));
        let [quick, slow] = lists.map(|all| {
            let all = all?;
            let one = |pid| all.iter().find(|p| p.pid == pid).cloned();
            let us = one(std::process::id()).unwrap();
            assert_eq!(us.name, own);
            let parent = one(us.parent).unwrap();
            assert!(parent.order < us.order);
            Some((us.parent, parent.name))
        });
        assert!(slow.is_some());
        assert!(quick.is_none() || quick == slow);
        let at = processes(&mut room).at;
        let began = began(std::process::id()).unwrap();
        assert!(began < at && at - began < 600 * 10_000_000, "one clock");
    }

    #[test]
    fn an_edid_names_its_display() {
        let mut data = [0u8; 128];
        data[8..10].copy_from_slice(&[0x1E, 0x6D]); // GSM
        data[54..72].copy_from_slice(b"\0\0\0\xFC\0Panel 00002+\n");
        data[72..90].copy_from_slice(b"\0\0\0\xFF\x00100TEST00000\n");
        data[21..23].copy_from_slice(&[80, 34]);
        let edid = parse_edid(&data).unwrap();
        assert_eq!(edid.make, "GSM");
        assert_eq!(edid.model, "Panel 00002+");
        assert_eq!(edid.serial, "100TEST00000");
        assert_eq!(edid.size_mm, [800, 340]);
    }
}
