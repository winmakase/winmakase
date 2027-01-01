//! The stand-in over the miniature window manager of `tests/seam`, with real windows and
//! the real keyboard. For the Sandbox: it takes the keyboard and moves the focus.
//!
//!     seam CONFIG [MS] [hangs|dies]
//!
//! It manages WinForms windows only. MS is how long the desk is busy before it gets to a
//! focus change. At its third one it hangs or dies, if it is told to. WINMAKASE_HYPR_TRACE=1
//! has it trace.

// With fewer rights than whoever starts it, a console program ends at once in the Sandbox.
#![windows_subsystem = "windows"]

#[path = "../tests/seam/fake.rs"]
#[allow(dead_code)] // What only the tests look at.
mod fake;

use fake::{Fake, Screen, Shared, lock};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winmakase_hypr::hook::SPARE_MARK;
use winmakase_hypr::model::*;
use winmakase_hypr::server::{self, Options};
use winmakase_hypr::{log, native};

struct Real {
    busy: Duration,
    end: End,
    asked: u32,
    /// Windows has refused, and the spare key has arrived.
    again: bool,
}

/// What becomes of the desk.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Never,
    Hangs,
    Dies,
}

/// Its hotkey for when Windows refuses. No keyboard has it.
const SPARE: u16 = 0x98;

impl Real {
    /// On the desk's thread, which is the one the hotkey is for.
    fn new(busy: Duration, end: End) -> Self {
        for mods in 0..16 {
            // SAFETY: no pointers. With every modifier there is, as a chord's own are held.
            let ours = unsafe {
                RegisterHotKey(
                    std::ptr::null_mut(),
                    mods as i32 + 1,
                    mods,
                    u32::from(SPARE),
                )
            };
            assert!(ours != 0, "somebody has the spare key");
        }
        Self {
            busy,
            end,
            asked: 0,
            again: false,
        }
    }
}

impl Screen for Real {
    fn bring(&mut self, window: u64) -> bool {
        // Behind the spare key it comes at once, as Noren's does: the next key somebody types
        // is not far.
        if !std::mem::take(&mut self.again) {
            std::thread::sleep(self.busy);
        }
        self.asked += 1;
        if self.asked == 3 && self.end != End::Never {
            log::line("desk: this is the end");
            if self.end == End::Dies {
                panic!("the desk was told to die");
            }
            loop {
                std::thread::park();
            }
        }
        let asked = Instant::now();
        // SAFETY: a window that is gone is refused.
        let allowed = unsafe { SetForegroundWindow(window as usize as HWND) } != 0;
        let mut front = self.front();
        // Windows can also say yes and do nothing. Nobody in front is something.
        let patience = |front: Option<u64>| Duration::from_millis(front.map_or(500, |_| 20));
        while allowed && front != Some(window) && asked.elapsed() < patience(front) {
            std::thread::sleep(Duration::from_micros(100));
            front = self.front();
        }
        let came = front == Some(window);
        let took = asked.elapsed().as_micros();
        log::line(&format!(
            "desk: asked for {window:x}, came: {came}, {took} us"
        ));
        came
    }

    fn press_spare(&mut self, before: u32) {
        // As Noren does: when our key is back and has moved nobody, a letter came behind it.
        if before > 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.again = true;
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: SPARE,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: SPARE_MARK,
                },
            },
        };
        let keys = [key(0), key(KEYEVENTF_KEYUP)];
        let pressed = Instant::now();
        // SAFETY: two inputs, with their own size.
        unsafe { SendInput(2, keys.as_ptr(), size_of::<INPUT>() as i32) };
        let mut arrived = false;
        while !arrived && pressed.elapsed() < Duration::from_millis(250) {
            // SAFETY: a message of this thread's own, taken into a live MSG.
            arrived = unsafe {
                let mut message: MSG = std::mem::zeroed();
                MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 10, QS_HOTKEY);
                PeekMessageW(
                    &mut message,
                    std::ptr::null_mut(),
                    WM_HOTKEY,
                    WM_HOTKEY,
                    PM_REMOVE,
                )
            } != 0;
        }
        let took = pressed.elapsed().as_micros();
        log::line(&format!("desk: spare key arrived: {arrived}, {took} us"));
    }

    fn front(&self) -> Option<u64> {
        native::foreground()
    }
}

fn title(handle: u64) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: the buffer and its length match; a stale handle gives length 0.
    let length = unsafe {
        GetWindowTextW(
            handle as usize as HWND,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
}

/// Tells the model which windows there are and which one has the focus. A real one has
/// events for that.
fn watch(model: &Shared) {
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let is_ours = |handle: &u64| {
            let mut name = [0u16; 64];
            // SAFETY: the buffer and its length match; a stale handle gives length 0.
            unsafe { GetClassNameW(*handle as usize as HWND, name.as_mut_ptr(), 64) };
            let shown = unsafe { IsWindowVisible(*handle as usize as HWND) } != 0;
            shown && native::narrow(&name).starts_with("WindowsForms")
        };
        let there: Vec<u64> = native::stack().into_iter().filter(is_ours).collect();
        let front = native::foreground();
        let mut model = lock(model);
        let known: Vec<u64> = model.state.windows.iter().map(|w| w.handle).collect();
        for handle in there.iter().filter(|handle| !known.contains(handle)) {
            model.open(RawWindow {
                handle: *handle,
                process: "demo".into(),
                title: title(*handle),
                pid: native::window_pid(*handle),
                ..RawWindow::default()
            });
        }
        if let (true, Some(front)) = (known.is_empty(), front.filter(|w| there.contains(w))) {
            // Those that were open before us keep the focus where Windows has it.
            model.state.focused_window = Some(front);
        }
        if known.iter().any(|handle| !there.contains(handle)) {
            model.state.windows.retain(|w| there.contains(&w.handle));
            let gone = |handle: &u64| !there.contains(handle);
            if model.state.focused_window.as_ref().is_some_and(gone) {
                model.state.focused_window = front.filter(|front| there.contains(front));
            }
            model.pulse();
        }
    }
}

fn main() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let config = PathBuf::from(arguments.next().ok_or("seam CONFIG [MS] [hangs|dies]")?);
    let busy = arguments.next().map_or(Ok(0), |ms| ms.parse());
    let busy = Duration::from_millis(busy.map_err(|_| "MS is a number")?);
    let end = match arguments.next().as_deref() {
        None => End::Never,
        Some("hangs") => End::Hangs,
        Some("dies") => End::Dies,
        Some(_) => return Err("seam CONFIG [MS] [hangs|dies]".into()),
    };
    let variable = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    let runtime = variable("XDG_RUNTIME_DIR")?;
    let signature = variable("HYPRLAND_INSTANCE_SIGNATURE")?;
    native::see_real_pixels();
    let trace = std::env::var("WINMAKASE_HYPR_TRACE").is_ok_and(|on| on == "1");
    log::open(
        Some(&config.with_extension("log")),
        false,
        trace,
        native::hurry,
    );
    let build = winmakase_profile::build!();
    log::line(&format!("the miniature of {}", build.commit));
    let logs = config.parent().unwrap_or(&config).join("logs");
    if std::env::var_os("WINMAKASE_PROFILE").is_some() {
        winmakase_profile::start_in(&logs, "seam", build)?;
    }

    let displays = native::displays();
    let device = displays.keys().next().ok_or("no display")?.clone();
    let rect = Rect::new(0, 0, 1280, 800);
    let monitor = RawMonitor {
        id: device.clone(),
        device,
        rect,
        work: rect,
        scale: 1.0,
        ..RawMonitor::default()
    };
    let backend = Fake::new(move || Real::new(busy, end), monitor);
    let model = backend.shared();
    std::thread::spawn(move || watch(&model));
    let options = Options {
        settings: None,
        palette: None,
        met: None,
        config,
        runtime,
        signature,
        keys: true,
        autostart: false,
        live: true,
        dry_run: false,
        keeper: None,
    };
    let ended = server::run(options, Box::new(backend), Box::new(native::displays));
    log::finish();
    ended
}
