//! A program with one window, for Noren to manage, with bad habits on request. It
//! takes one-line commands and makes one-line reports, and ends when its input does.

use noren_win::{Hwnd, micros};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT, SetBkMode,
    TRANSPARENT, TextOutW,
};
use windows_sys::Win32::System::Console::FreeConsole;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentThreadId, SetProcessShutdownParameters};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, ReleaseCapture, SetCapture, SetFocus,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

/// A command has come in.
const COMMAND: u32 = WM_APP;
/// The window was put somewhere, and this program does not like it.
const RESIST: u32 = WM_APP + 1;
const KEEP: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;

static COMMANDS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
/// Ends a pretended hang early.
static WAKE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Default)]
struct Habits {
    least: Option<(i32, i32)>,
    most: Option<(i32, i32)>,
    /// Goes back to where it opened whenever it is moved.
    stubborn: bool,
    /// Comes to the top whenever it is put in another place in the order.
    pushy: bool,
    /// Asks a question instead of closing.
    asks: bool,
    /// Takes this long over each new place, in milliseconds, before it does anything else.
    slow: u64,
    /// Moves its window along with the mouse by itself, and not by Windows' way for it.
    carries: bool,
    /// Has a new window for the mouse to carry, as when a tab is torn off.
    tears: bool,
}

thread_local! {
    static HABITS: RefCell<Habits> = RefCell::default();
    static NAME: RefCell<String> = const { RefCell::new(String::new()) };
    static MAIN: Cell<Hwnd> = const { Cell::new(0) };
    static HOME: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    /// It is moving its own window.
    static MYSELF: Cell<bool> = const { Cell::new(false) };
    static TRACE: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    /// The window the mouse carries, and where in it the mouse is.
    static CARRIED: Cell<Option<(Hwnd, i32, i32)>> = const { Cell::new(None) };
}

macro_rules! tell {
    ($($part:tt)*) => {{
        // It fails when nobody listens any more, and then this program is ending.
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, $($part)*).and_then(|()| out.flush());
    }};
}

fn pair(text: &str) -> (i32, i32) {
    let (a, b) = text.split_once(',').expect("two numbers");
    let number = |text: &str| text.parse().expect("a number");
    (number(a), number(b))
}

fn rect(text: &str) -> RECT {
    let n: Vec<i32> = text
        .split(',')
        .map(|n| n.parse().expect("a number"))
        .collect();
    RECT {
        left: n[0],
        top: n[1],
        right: n[0] + n[2],
        bottom: n[1] + n[3],
    }
}

/// `words` are the name and then what it is to be like.
pub fn run(words: &[String]) {
    // The first line says that whoever started it has put it where it belongs.
    let mut first = String::new();
    if std::io::stdin().read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    // SAFETY: a constant.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    NAME.set(words[0].clone());
    let (mut style, mut ex, mut show) = (WS_OVERLAPPEDWINDOW, 0, SW_SHOWNOACTIVATE);
    let (mut at, mut colour) = (rect("200,200,800,600"), 0x0080_8080);
    let mut habits = Habits::default();
    let (mut calls, mut focuses) = (false, false);
    for word in &words[1..] {
        let (key, value) = word.split_once('=').unwrap_or((word, ""));
        match key {
            "at" => at = rect(value),
            "colour" => colour = isize::from_str_radix(value, 16).expect("a colour"),
            "least" => habits.least = Some(pair(value)),
            "most" => habits.most = Some(pair(value)),
            "stubborn" => habits.stubborn = true,
            "pushy" => habits.pushy = true,
            "asks" => habits.asks = true,
            "carries" => habits.carries = true,
            "tears" => habits.tears = true,
            "slow" => habits.slow = value.parse().expect("milliseconds"),
            "topmost" => ex |= WS_EX_TOPMOST,
            "fixed" => style &= !(WS_THICKFRAME | WS_MAXIMIZEBOX),
            "bare" => style = WS_POPUP,
            "maximized" => show = SW_SHOWMAXIMIZED,
            "minimized" => show = SW_SHOWMINNOACTIVE,
            "active" => show = SW_SHOWNORMAL,
            // As ordinary programs do, whether they may or not.
            "calls" => (show, calls) = (SW_SHOWNORMAL, true),
            "focuses" => focuses = true,
            // At the end of a session Windows asks the highest first: 280 is usual.
            "level" => {
                let level = u32::from_str_radix(value, 16).expect("a level");
                // Its console is a program of its own, which is asked as usual, and would
                // take this one along.
                // SAFETY: takes plain numbers and changes only this process, whose
                // input and output are pipes.
                unsafe { (SetProcessShutdownParameters(level, 0), FreeConsole()) };
            }
            _ => {}
        }
    }
    HABITS.set(habits);
    let main = create(style, ex, &at, null_mut(), colour, show);
    MAIN.set(main as Hwnd);
    HOME.set(at);
    if calls {
        // SAFETY: a window of this thread.
        unsafe { SetForegroundWindow(main) };
    }
    if focuses {
        // SAFETY: a window of this thread. It is then the active one here, and only here.
        unsafe { SetFocus(main) };
    }
    listen();
    tell!("HELLO {}", main as Hwnd);
    let mut message = MSG::default();
    // SAFETY: an ordinary message loop.
    unsafe {
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.hwnd.is_null() && message.message == COMMAND {
                loop {
                    let next = COMMANDS.lock().expect("commands").pop_front();
                    let Some(line) = next else { break };
                    command(main, &line);
                    tell!("DONE {}", micros());
                }
            } else {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

/// Reads commands on a thread of its own and wakes the window's thread for each.
fn listen() {
    // SAFETY: takes nothing.
    let main = unsafe { GetCurrentThreadId() };
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line == "wake" {
                WAKE.store(true, SeqCst);
                continue;
            }
            COMMANDS.lock().expect("commands").push_back(line);
            // SAFETY: a thread of ours.
            unsafe { PostThreadMessageW(main, COMMAND, 0, 0) };
        }
        std::process::exit(0);
    });
}

fn create(style: u32, ex: u32, at: &RECT, owner: HWND, colour: isize, show: i32) -> HWND {
    // SAFETY: the class name is a constant, and the callback is below.
    unsafe {
        let module = GetModuleHandleW(null());
        // A second time fails and does no harm.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("noren-try-app"),
            ..Default::default()
        });
        let title = NAME.with_borrow(|name| format!("noren-try {name}\0"));
        let title: Vec<u16> = title.encode_utf16().collect();
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        let hwnd = CreateWindowExW(
            ex,
            w!("noren-try-app"),
            title.as_ptr(),
            style,
            at.left,
            at.top,
            w,
            h,
            owner,
            null_mut(),
            module,
            null(),
        );
        assert!(!hwnd.is_null(), "a window");
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, colour);
        ShowWindow(hwnd, show);
        hwnd
    }
}

fn myself(act: impl FnOnce()) {
    MYSELF.set(true);
    act();
    MYSELF.set(false);
}

fn place(hwnd: HWND, after: HWND) {
    // SAFETY: a window of this thread.
    myself(|| unsafe {
        SetWindowPos(hwnd, after, 0, 0, 0, 0, KEEP);
    });
}

fn go_to(hwnd: HWND, at: &RECT) {
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    // SAFETY: a window of this thread.
    myself(|| unsafe {
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        SetWindowPos(hwnd, null_mut(), at.left, at.top, w, h, flags);
    });
}

/// Takes no message for this many milliseconds.
fn hang(time: &str) {
    WAKE.store(false, SeqCst);
    tell!("HANGING {}", micros());
    let until = micros() + 1000 * time.parse::<u64>().expect("milliseconds");
    while micros() < until && !WAKE.load(SeqCst) {
        std::thread::sleep(Duration::from_millis(1));
    }
    tell!("AWAKE {}", micros());
}

fn command(main: HWND, line: &str) {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words[..] {
        ["hang", time] => hang(time),
        ["raise"] => place(main, HWND_TOP),
        // The way that works for a program that is not in front.
        ["flip"] => {
            tell!("FLIP {}", micros());
            place(main, HWND_TOPMOST);
            place(main, HWND_NOTOPMOST);
        }
        ["flip", time] => {
            place(main, HWND_TOPMOST);
            hang(time);
            place(main, HWND_NOTOPMOST);
        }
        ["topmost", "on"] => place(main, HWND_TOPMOST),
        ["topmost", "off"] => place(main, HWND_NOTOPMOST),
        ["move", to] => go_to(main, &rect(to)),
        ["show", how] => {
            let how = match how {
                "minimized" => SW_MINIMIZE,
                "maximized" => SW_MAXIMIZE,
                "hidden" => SW_HIDE,
                "again" => SW_SHOWNA,
                _ => SW_RESTORE,
            };
            // SAFETY: a window of this thread.
            unsafe { ShowWindow(main, how) };
        }
        ["dialog"] => dialog(main),
        // SAFETY: a window of this thread.
        ["quit"] => unsafe {
            tell!("QUIT {}", micros());
            DestroyWindow(main);
        },
        ["trace", "on"] => TRACE.set(Some(Vec::new())),
        ["trace", "off"] => {
            let seen = TRACE.take().unwrap_or_default();
            tell!("TRACE {} {}", seen.len(), seen.join(" "));
        }
        _ => tell!("WHAT {line}"),
    }
}

/// The mouse has this window from here on, or a new one.
fn take(main: HWND, new: bool) {
    let (mut mouse, mut at) = (POINT::default(), RECT::default());
    // SAFETY: a window of this thread.
    unsafe {
        GetCursorPos(&mut mouse);
        GetWindowRect(main, &mut at);
        SetCapture(main);
    }
    let taken = if new {
        at = RECT {
            left: mouse.x - 60,
            top: mouse.y - 20,
            right: mouse.x + 440,
            bottom: mouse.y + 280,
        };
        let style = WS_OVERLAPPEDWINDOW;
        create(style, 0, &at, null_mut(), 0x0040_80C0, SW_SHOWNORMAL)
    } else {
        main
    };
    CARRIED.set(Some((taken as Hwnd, mouse.x - at.left, mouse.y - at.top)));
    tell!("CARRIES {}", taken as Hwnd);
}

fn carry() {
    let Some((hwnd, x, y)) = CARRIED.get() else {
        return;
    };
    let mut mouse = POINT::default();
    // SAFETY: a window of this thread.
    myself(|| unsafe {
        GetCursorPos(&mut mouse);
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        SetWindowPos(
            hwnd as HWND,
            null_mut(),
            mouse.x - x,
            mouse.y - y,
            0,
            0,
            flags,
        );
    });
}

/// As a modal dialog opens: its owner takes no input, and it comes up in front.
fn dialog(main: HWND) {
    let mut at = RECT::default();
    // SAFETY: windows of this thread.
    unsafe {
        GetWindowRect(main, &mut at);
        EnableWindow(main, 0);
    }
    let (x, y) = ((at.left + at.right) / 2, (at.top + at.bottom) / 2);
    let at = RECT {
        left: x - 160,
        top: y - 100,
        right: x + 160,
        bottom: y + 100,
    };
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_DLGFRAME;
    let dialog = create(
        style,
        WS_EX_DLGMODALFRAME,
        &at,
        main,
        0x00FF_FFFF,
        SW_SHOWNORMAL,
    );
    tell!("DIALOG {}", dialog as Hwnd);
}

fn trace(msg: u32, lp: LPARAM) {
    TRACE.with_borrow_mut(|trace| {
        let Some(trace) = trace else { return };
        let name = match msg {
            WM_WINDOWPOSCHANGING => {
                // SAFETY: that is what this message carries.
                let to = unsafe { &*(lp as *const WINDOWPOS) };
                format!(
                    "placed(after={},flags=0x{:X})",
                    to.hwndInsertAfter as Hwnd, to.flags
                )
            }
            WM_ACTIVATE => "activated".into(),
            WM_SHOWWINDOW => "shown".into(),
            WM_CLOSE => "closed".into(),
            WM_STYLECHANGING => "restyled".into(),
            // Not one of these moves, restacks, focuses or closes it.
            WM_NULL | WM_GETICON | WM_PAINT | WM_ERASEBKGND | WM_NCPAINT | WM_NCHITTEST
            | WM_SETCURSOR | WM_MOUSEMOVE | WM_NCMOUSEMOVE => return,
            _ => format!("0x{msg:X}"),
        };
        trace.push(name);
    });
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    trace(msg, lp);
    let main = hwnd as Hwnd == MAIN.get();
    let habits = HABITS.with_borrow(Habits::clone);
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            tell!("KEY {wp} {}", micros());
            return 0;
        }
        WM_SETFOCUS => tell!("FOCUS {}", micros()),
        WM_GETMINMAXINFO if MAIN.get() == 0 || main => {
            // SAFETY: that is what this message carries.
            let limits = unsafe { &mut *(lp as *mut MINMAXINFO) };
            if let Some((x, y)) = habits.least {
                (limits.ptMinTrackSize.x, limits.ptMinTrackSize.y) = (x, y);
            }
            if let Some((x, y)) = habits.most {
                (limits.ptMaxTrackSize.x, limits.ptMaxTrackSize.y) = (x, y);
            }
            return 0;
        }
        WM_WINDOWPOSCHANGING if main && habits.slow > 0 && !MYSELF.get() => {
            std::thread::sleep(Duration::from_millis(habits.slow));
        }
        WM_WINDOWPOSCHANGED if main && !MYSELF.get() => {
            // SAFETY: that is what this message carries.
            let to = unsafe { &*(lp as *const WINDOWPOS) };
            let moved = to.flags & (SWP_NOMOVE | SWP_NOSIZE) != SWP_NOMOVE | SWP_NOSIZE;
            let restacked = to.flags & SWP_NOZORDER == 0;
            if moved {
                // Noren does not ask it beforehand.
                std::thread::sleep(Duration::from_millis(habits.slow));
            }
            if habits.stubborn && moved || habits.pushy && restacked {
                // SAFETY: a window of this thread.
                unsafe { PostMessageW(hwnd, RESIST, 0, 0) };
            }
        }
        RESIST => {
            if habits.stubborn {
                go_to(hwnd, &HOME.get());
            }
            if habits.pushy {
                place(hwnd, HWND_TOPMOST);
                place(hwnd, HWND_NOTOPMOST);
            }
            return 0;
        }
        WM_LBUTTONDOWN if main && (habits.carries || habits.tears) => {
            take(hwnd, habits.tears);
            return 0;
        }
        WM_MOUSEMOVE if main => carry(),
        WM_LBUTTONUP if CARRIED.take().is_some() => {
            // SAFETY: this thread has it.
            unsafe { ReleaseCapture() };
            tell!("LET GO {}", micros());
        }
        WM_CLOSE if main && habits.asks => {
            dialog(hwnd);
            return 0;
        }
        WM_CLOSE if !main => {
            // SAFETY: windows of this thread. The owner first, or Windows would give the
            // keyboard to another program.
            unsafe { EnableWindow(GetWindow(hwnd, GW_OWNER), 1) };
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        // SAFETY: takes a number.
        WM_DESTROY if main => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    // SAFETY: passes on what Windows gave.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn paint(hwnd: HWND) {
    // SAFETY: a window of this thread, between begin and end.
    unsafe {
        let mut paint = PAINTSTRUCT::default();
        let context = BeginPaint(hwnd, &mut paint);
        let mut area = RECT::default();
        GetClientRect(hwnd, &mut area);
        let brush = CreateSolidBrush(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32);
        FillRect(context, &area, brush);
        DeleteObject(brush);
        SetBkMode(context, TRANSPARENT as i32);
        let name: Vec<u16> = NAME.with_borrow(|name| name.encode_utf16().collect());
        TextOutW(context, 12, 12, name.as_ptr(), name.len() as i32);
        EndPaint(hwnd, &paint);
    }
}
