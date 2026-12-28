//! What a person has to be told when nobody is at a terminal.
//!
//! It stays until it is closed, it never takes the keyboard from the program that
//! somebody is typing in, not even at a click on it, and there is never more than one:
//! a new one takes the place of the old one, whichever process shows that. While a program
//! fills the monitor that it comes on, as a game does, it comes behind that one.

use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GlobalFree, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_ABANDONED, WAIT_OBJECT_0,
    WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, CreateFontIndirectW, DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, DeleteObject,
    DrawTextW, GetDC, GetMonitorInfoW, HFONT, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, ReleaseDC, SelectObject,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SystemParametersInfoForDpi,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, ES_READONLY,
    FLASHW_TRAY, FLASHWINFO, FindWindowW, FlashWindowEx, GWL_EXSTYLE, GWL_STYLE,
    GetForegroundWindow, GetMessageW, GetWindowLongPtrW, GetWindowRect, HWND_TOP, IDC_ARROW,
    IDCANCEL, IDOK, IsDialogMessageW, LoadCursorW, MSG, NONCLIENTMETRICSW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SPI_GETNONCLIENTMETRICS, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageW, SetWindowPos, SetWindowTextW, TranslateMessage,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_SYSMENU, WS_TABSTOP,
    WS_THICKFRAME, WS_VISIBLE,
};

use crate::wide;

const CLASS: &str = "WinmakaseMessage";
const COPY: i32 = 100;
const COMMAND: i32 = 101;
/// A label that shows `&` as it is.
const SS_NOPREFIX: u32 = 0x80;
/// The clipboard's number for text.
const CF_UNICODETEXT: u32 = 13;

static SHOWN: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// Shows it and goes on. A command gets a line and a button of its own, which copies it.
pub fn show(text: &str, command: Option<&str>) {
    let (text, command) = (text.to_owned(), command.map(str::to_owned));
    let shown = std::thread::spawn(move || {
        // SAFETY: the name is NUL-terminated.
        let mutex = unsafe { CreateMutexW(null(), 0, wide(r"Local\WinmakaseMessage").as_ptr()) };
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            close();
            // SAFETY: the handle is open.
            let got = unsafe { WaitForSingleObject(mutex, 200) };
            if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
                stay(&text, command.as_deref());
                // SAFETY: this thread has it.
                unsafe { ReleaseMutex(mutex) };
                break;
            }
        }
        // SAFETY: closed once.
        unsafe { CloseHandle(mutex) };
    });
    *SHOWN.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(shown);
}

/// Until it is closed. It goes when this process ends.
pub fn wait() {
    let shown = SHOWN
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .take();
    if let Some(shown) = shown {
        let _ = shown.join();
    }
}

/// Closes the one that is there, whichever process shows it.
pub fn close() {
    let class = wide(CLASS);
    let end = Instant::now() + Duration::from_secs(2);
    // SAFETY: the name is NUL-terminated, and a window that has gone is no harm.
    unsafe {
        loop {
            let window = FindWindowW(class.as_ptr(), null());
            if window.is_null() || Instant::now() > end {
                return;
            }
            PostMessageW(window, WM_CLOSE, 0, 0);
            sleep(Duration::from_millis(20));
        }
    }
}

unsafe extern "system" fn handle(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this with a window of ours.
    unsafe {
        match message {
            // The loop below has what this needs.
            WM_COMMAND => {
                PostMessageW(window, WM_APP, wparam & 0xFFFF, 0);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// Windows' own font for messages.
unsafe fn font(dpi: u32) -> HFONT {
    // SAFETY: the structure is as long as it says.
    unsafe {
        let mut metrics: NONCLIENTMETRICSW = zeroed();
        metrics.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        let to = (&raw mut metrics).cast();
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, metrics.cbSize, to, 0, dpi);
        CreateFontIndirectW(&metrics.lfMessageFont)
    }
}

/// How high the text is at this width.
unsafe fn height(text: &[u16], width: i32, font: HFONT) -> i32 {
    // SAFETY: the text is NUL-terminated, and the screen's context goes back as it was.
    unsafe {
        let mut room = RECT {
            right: width,
            ..zeroed()
        };
        let screen = GetDC(null_mut());
        let before = SelectObject(screen, font);
        let how = DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX;
        DrawTextW(screen, text.as_ptr(), -1, &mut room, how);
        SelectObject(screen, before);
        ReleaseDC(null_mut(), screen);
        room.bottom
    }
}

/// The program in front, when it fills this monitor, as a game does. One that is maximized has
/// a border, out of sight. Windows' desktop and our backdrop fill it too, and are tool windows.
unsafe fn game_on(monitor: &RECT) -> Option<HWND> {
    // SAFETY: the structure is live, and a window that has gone gives nothing.
    unsafe {
        let (front, mut at) = (GetForegroundWindow(), zeroed::<RECT>());
        let fills = GetWindowRect(front, &mut at) != 0
            && at.left <= monitor.left
            && at.top <= monitor.top
            && at.right >= monitor.right
            && at.bottom >= monitor.bottom;
        let border = GetWindowLongPtrW(front, GWL_STYLE) as u32 & WS_THICKFRAME != 0;
        let tool = GetWindowLongPtrW(front, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
        (fills && !border && !tool).then_some(front)
    }
}

fn stay(text: &str, command: Option<&str>) {
    // SAFETY: every string is NUL-terminated and outlives its call, every structure is
    // as long as it says, and the window belongs to this thread, which has the loop.
    unsafe {
        let mut place: MONITORINFO = zeroed();
        place.cbSize = size_of::<MONITORINFO>() as u32;
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(monitor, &mut place);
        let (mut dpi, mut down) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut down);
        let px = |size: i32| size * dpi as i32 / 96;

        let (program, class) = (GetModuleHandleW(null()), wide(CLASS));
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(handle),
            hInstance: program,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as _,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        });

        let (font, text) = (font(dpi), wide(text));
        let (gap, button) = (px(16), (px(96), px(28)));
        let width = px(460);
        let words = height(&text, width, font);
        let row = if command.is_some() { button.1 + gap } else { 0 };
        let inside = gap + words + gap + row + button.1 + gap;

        let (style, extra) = (WS_CAPTION | WS_SYSMENU, WS_EX_NOACTIVATE | WS_EX_APPWINDOW);
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: width + 2 * gap,
            bottom: inside,
        };
        AdjustWindowRectExForDpi(&mut frame, style, 0, extra, dpi);
        let (wide_, high) = (frame.right - frame.left, frame.bottom - frame.top);
        let area = place.rcWork;
        let window = CreateWindowExW(
            extra,
            class.as_ptr(),
            wide(crate::NAME).as_ptr(),
            style,
            area.left + (area.right - area.left - wide_) / 2,
            area.top + (area.bottom - area.top - high) / 2,
            wide_,
            high,
            null_mut(),
            null_mut(),
            program,
            null(),
        );
        if window.is_null() {
            DeleteObject(font);
            return;
        }
        let add = |kind: &str, text: &[u16], style: u32, id: i32, at: (i32, i32, i32, i32)| {
            let child = CreateWindowExW(
                0,
                wide(kind).as_ptr(),
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                at.0,
                at.1,
                at.2,
                at.3,
                window,
                id as usize as _,
                program,
                null(),
            );
            SendMessageW(child, WM_SETFONT, font as usize, 0);
            child
        };
        let right = gap + width - button.0;
        add("STATIC", &text, SS_NOPREFIX, 0, (gap, gap, width, words));
        let mut y = gap + words + gap;
        let mut copy = null_mut();
        if let Some(command) = command {
            let line = WS_BORDER | WS_TABSTOP | (ES_READONLY | ES_AUTOHSCROLL) as u32;
            // As high as a line and its frame, or the text would sit at the top.
            let line_high = px(23);
            let below = (button.1 - line_high) / 2;
            let room = (gap, y + below, width - button.0 - gap / 2, line_high);
            add("EDIT", &wide(command), line, COMMAND, room);
            let room = (right, y, button.0, button.1);
            copy = add("BUTTON", &wide("Copy"), WS_TABSTOP, COPY, room);
            y += row;
        }
        let room = (right, y, button.0, button.1);
        add("BUTTON", &wide("Close"), WS_TABSTOP, IDCANCEL, room);

        // Straight behind a game, and in this one call: League of Legends stayed. It left the
        // screen when this was shown by ShowWindow and then put to the top of the ordinary
        // windows, and nobody knows which of the two it minded (lane1, 25 December 2026).
        // Behind a game that is always on top this is so too.
        let after = game_on(&place.rcMonitor).unwrap_or(HWND_TOP);
        let still = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
        SetWindowPos(window, after, 0, 0, 0, 0, still | SWP_SHOWWINDOW);
        FlashWindowEx(&FLASHWINFO {
            cbSize: size_of::<FLASHWINFO>() as u32,
            hwnd: window,
            dwFlags: FLASHW_TRAY,
            uCount: 3,
            dwTimeout: 0,
        });

        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.message == WM_APP {
                match message.wParam as i32 {
                    COPY if command.is_some_and(|command| to_clipboard(window, command)) => {
                        SetWindowTextW(copy, wide("Copied").as_ptr());
                    }
                    IDOK | IDCANCEL => {
                        DestroyWindow(window);
                    }
                    _ => {}
                }
            } else if IsDialogMessageW(window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        DeleteObject(font);
    }
}

unsafe fn to_clipboard(window: HWND, text: &str) -> bool {
    let text = wide(text);
    // SAFETY: the memory is as long as the text, and is the clipboard's once it took it.
    unsafe {
        if OpenClipboard(window) == 0 {
            return false;
        }
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let to = GlobalLock(memory).cast::<u16>();
        let mut done = false;
        if !to.is_null() {
            to.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory);
            done = !SetClipboardData(CF_UNICODETEXT, memory).is_null();
        }
        if !done && !memory.is_null() {
            GlobalFree(memory);
        }
        CloseClipboard();
        done
    }
}
