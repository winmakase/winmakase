//! Gives a program several monitors where Windows has one, for the Sandbox: each is a part of the one screen.
//! C:\screens\screens.txt lists them, one a line: number, model, name, x, y, width, height, as in "2 DEL40A3 Middle 640 0 640 1066".
//! The one at 0,0 is the main one. The file is read again when it changes, so monitors can come and go; the scenario then
//! has to send WM_DISPLAYCHANGE. Without the file this does nothing.
//!
//! It lies beside the program under the name of a library that the program asks for when it starts, and passes that
//! library's own functions on to the real one, which lies there too: as vcruntime140.dll (screens.def, vcruntime_real.dll)
//! or, for a program with the C runtime inside, as wtsapi32.dll (screens-wts.def, wtsapi_real.dll). Put-Screens in rig.ps1
//! picks the one, and Check-Screens asks each program afterwards how many monitors it has. The functions below are written
//! over the first bytes of Windows' own, in this process only; twice does no harm. What Windows itself does stays as it is:
//! a maximized window covers the whole screen, and bars at the top all share its edge.
#![allow(non_snake_case)]
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::SystemTime;

type Handle = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect { l: i32, t: i32, r: i32, b: i32 }
impl Rect {
    fn both(self, o: Rect) -> Rect { Rect { l: self.l.max(o.l), t: self.t.max(o.t), r: self.r.min(o.r), b: self.b.min(o.b) } }
    fn area(self) -> i64 { i64::from((self.r - self.l).max(0)) * i64::from((self.b - self.t).max(0)) }
    fn gap(self, o: Rect) -> i64 {
        let x = i64::from((o.l - self.r).max(self.l - o.r).max(0));
        let y = i64::from((o.t - self.b).max(self.t - o.b).max(0));
        x * x + y * y
    }
}
#[derive(Clone)]
struct Monitor { number: u32, model: String, name: String, at: Rect }

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowRect(w: Handle, r: *mut Rect) -> i32;
    fn GetWindowPlacement(w: Handle, p: *mut [u32; 11]) -> i32;
    fn IsIconic(w: Handle) -> i32;
    fn SystemParametersInfoW(what: u32, n: u32, out: *mut Rect, how: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> Handle;
    fn GetProcAddress(m: Handle, name: *const u8) -> Handle;
    fn VirtualProtect(at: Handle, n: usize, how: u32, was: *mut u32) -> i32;
    fn SetLastError(e: u32);
}
#[link(name = "shcore")]
unsafe extern "system" { fn GetDpiForMonitor(m: Handle, what: i32, x: *mut u32, y: *mut u32) -> i32; }
#[used]
static KEEP_SHCORE: unsafe extern "system" fn(Handle, i32, *mut u32, *mut u32) -> i32 = GetDpiForMonitor;

static REAL: Mutex<usize> = Mutex::new(0);
static KNOWN: Mutex<Option<(SystemTime, Vec<Monitor>)>> = Mutex::new(None);
fn list() -> String { std::env::var("WINMAKASE_SCREENS").unwrap_or_else(|_| r"C:\screens\screens.txt".into()) }
fn read(text: &str) -> Vec<Monitor> {
    text.lines().filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        let n = |i: usize| f.get(i)?.parse::<i32>().ok();
        let (x, y) = (n(3)?, n(4)?);
        Some(Monitor { number: f[0].parse().ok()?, model: f[1].into(), name: f[2].replace('_', " "), at: Rect { l: x, t: y, r: x + n(5)?, b: y + n(6)? } })
    }).collect()
}
fn monitors() -> Vec<Monitor> {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(when) = std::fs::metadata(list()).and_then(|m| m.modified()) {
        if known.as_ref().is_none_or(|k| k.0 != when) {
            let new = read(&std::fs::read_to_string(list()).unwrap_or_default());
            if !new.is_empty() { *known = Some((when, new)); } // half written: the next question finds it whole
        }
    }
    known.as_ref().map(|k| k.1.clone()).unwrap_or_default()
}
fn real() -> Vec<Monitor> { monitors().into_iter().filter(|m| !m.none()).collect() }
impl Monitor {
    fn handle(&self) -> Handle { (0x5C0000 + self.number as usize * 0x100 + self.model.bytes().map(usize::from).sum::<usize>() % 251) as Handle }
    fn main(&self) -> bool { self.at.l == 0 && self.at.t == 0 }
    fn none(&self) -> bool { self.model == "WinDisc" } // what Windows lists while there is no monitor: it is on no adapter
    fn device(&self) -> String { if self.none() { "WinDisc".into() } else { format!(r"\\.\DISPLAY{}", self.number) } }
    fn path(&self) -> String { format!(r"\\?\DISPLAY#{}#5&1&0&UID{}#{{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}}", self.model, 256 + self.number) }
    fn work(&self) -> Rect { let mut w = self.at; unsafe { SystemParametersInfoW(0x30, 0, &mut w, 0) }; self.at.both(w) }
}
fn by_handle(h: Handle) -> Option<Monitor> {
    let real = *REAL.lock().unwrap_or_else(|e| e.into_inner());
    monitors().into_iter().find(|m| m.handle() == h || (h as usize == real && m.main()))
}
fn by_device(name: *const u16) -> Option<Monitor> {
    if name.is_null() { return monitors().into_iter().find(Monitor::main); }
    let name: Vec<u16> = (0..64).map(|i| unsafe { *name.add(i) }).take_while(|c| *c != 0).collect();
    monitors().into_iter().find(|m| String::from_utf16_lossy(&name).trim_end_matches(r"\Monitor0") == m.device())
}
unsafe fn put<T>(to: *mut u8, at: usize, value: T) { unsafe { to.add(at).cast::<T>().write_unaligned(value) } }
unsafe fn text(to: *mut u8, at: usize, room: usize, value: &str) {
    for (i, c) in value.encode_utf16().take(room - 1).chain([0]).enumerate() { unsafe { put(to, at + i * 2, c) } }
}

type Each = unsafe extern "system" fn(Handle, Handle, *mut Rect, isize) -> i32;
unsafe extern "system" fn enum_monitors(dc: Handle, clip: *const Rect, each: Each, data: isize) -> i32 {
    for m in monitors() {
        let mut r = m.at;
        if !clip.is_null() { r = r.both(unsafe { *clip }); if r.area() == 0 { continue; } }
        if unsafe { each(m.handle(), dc, &mut r, data) } == 0 { return 0; }
    }
    1
}
unsafe extern "system" fn monitor_info(h: Handle, out: *mut u8) -> i32 {
    let Some(m) = by_handle(h) else { unsafe { SetLastError(1461) }; return 0 };
    unsafe {
        let size = out.cast::<u32>().read_unaligned();
        put(out, 4, m.at); put(out, 20, m.work()); put(out, 36, u32::from(m.main()));
        if size >= 104 { text(out, 40, 32, &m.device()); }
    }
    1
}
fn from_rect(r: Rect, flags: u32) -> Handle {
    let all = monitors();
    let best = all.iter().filter(|m| m.at.both(r).area() > 0).max_by_key(|m| m.at.both(r).area());
    let other = || match flags { 1 => all.iter().find(|m| m.main()), 2 => all.iter().min_by_key(|m| m.at.gap(r)), _ => None };
    best.or_else(other).map_or(null_mut(), Monitor::handle)
}
unsafe extern "system" fn monitor_from_rect(r: *const Rect, flags: u32) -> Handle { from_rect(unsafe { *r }, flags) }
unsafe extern "system" fn monitor_from_point(p: u64, flags: u32) -> Handle {
    let (x, y) = (p as u32 as i32, (p >> 32) as u32 as i32);
    from_rect(Rect { l: x, t: y, r: x + 1, b: y + 1 }, flags)
}
unsafe extern "system" fn monitor_from_window(w: Handle, flags: u32) -> Handle {
    let mut r = Rect::default();
    unsafe {
        if IsIconic(w) != 0 {
            let mut p = [0u32; 11]; p[0] = 44;
            if GetWindowPlacement(w, &mut p) != 0 { r = Rect { l: p[7] as i32, t: p[8] as i32, r: p[9] as i32, b: p[10] as i32 }; }
        } else if GetWindowRect(w, &mut r) == 0 { return from_rect(Rect { l: i32::MIN / 4, t: i32::MIN / 4, r: i32::MIN / 4, b: i32::MIN / 4 }, flags.min(1)); }
    }
    from_rect(r, flags)
}
unsafe extern "system" fn display_devices(of: *const u16, n: u32, out: *mut u8, flags: u32) -> i32 {
    let all = real();
    let m = if of.is_null() { all.get(n as usize).cloned() } else if n == 0 { by_device(of) } else { None };
    let Some(m) = m else { return 0 };
    unsafe {
        if of.is_null() {
            text(out, 4, 32, &m.device()); text(out, 68, 128, "Winmakase test screen"); put(out, 324, 1u32 | if m.main() { 4 } else { 0 });
            text(out, 328, 128, r"PCI\VEN_0000"); text(out, 584, 128, "");
        } else {
            text(out, 4, 32, &format!(r"{}\Monitor0", m.device())); text(out, 68, 128, &m.name); put(out, 324, 3u32);
            text(out, 328, 128, &if flags & 1 != 0 { m.path() } else { format!(r"MONITOR\{}\{{4d36e96e-e325-11ce-bfc1-08002be10318}}\{:04}", m.model, m.number) }); text(out, 584, 128, "");
        }
    }
    1
}
unsafe extern "system" fn display_settings(of: *const u16, mode: u32, out: *mut u8) -> i32 {
    let Some(m) = by_device(of) else { return 0 };
    if mode != 0 && mode < u32::MAX - 1 { return 0; }
    unsafe {
        text(out, 0, 32, "winmakase"); put(out, 72, 0x5C_00A0u32); put(out, 76, m.at.l); put(out, 80, m.at.t); put(out, 84, 0u32); put(out, 88, 0u32);
        put(out, 166, 96u16); put(out, 168, 32u32); put(out, 172, m.at.r - m.at.l); put(out, 176, m.at.b - m.at.t); put(out, 180, 0u32); put(out, 184, 32u32);
    }
    1
}
unsafe extern "system" fn display_settings_ex(of: *const u16, mode: u32, out: *mut u8, _: u32) -> i32 { unsafe { display_settings(of, mode, out) } }
unsafe extern "system" fn config_sizes(_: u32, paths: *mut u32, modes: *mut u32) -> i32 { let n = real().len() as u32; unsafe { *paths = n; *modes = n * 2 }; 0 }
unsafe extern "system" fn config(_: u32, paths: *mut u32, path: *mut u8, modes: *mut u32, mode: *mut u8, topology: *mut u32) -> i32 {
    let all = real(); let n = all.len();
    unsafe {
        if (*paths as usize) < n || (*modes as usize) < n * 2 { return 122; }
        std::ptr::write_bytes(path, 0, n * 72); std::ptr::write_bytes(mode, 0, n * 128); *paths = n as u32; *modes = n as u32 * 2;
        if !topology.is_null() { *topology = 4; }
        for (i, m) in all.iter().enumerate() {
            let (w, h, k) = (m.at.r - m.at.l, m.at.b - m.at.t, i as u32 * 2); let p = path.add(i * 72);
            put(p, 0, 1u32); put(p, 8, m.number); put(p, 12, k); put(p, 16, 1u32);
            put(p, 20, 1u32); put(p, 28, 100 + m.number); put(p, 32, k + 1); put(p, 36, 10u32); put(p, 40, 1u32); put(p, 44, 1u32); put(p, 48, 32u32); put(p, 52, 1u32); put(p, 56, 1u32); put(p, 60, 1u32); put(p, 64, 1u32); put(p, 68, 1u32);
            let s = mode.add(i * 128); put(s, 0, 1u32); put(s, 4, m.number); put(s, 8, 1u32); put(s, 16, w); put(s, 20, h); put(s, 24, 4u32); put(s, 28, m.at.l); put(s, 32, m.at.t);
            let t = s.add(64); put(t, 0, 2u32); put(t, 4, 100 + m.number); put(t, 8, 1u32); put(t, 32, 32u32); put(t, 36, 1u32); put(t, 40, w); put(t, 44, h); put(t, 48, w); put(t, 52, h); put(t, 60, 1u32);
        }
    }
    0
}
unsafe extern "system" fn config_name(ask: *mut u8) -> i32 {
    let (what, id) = unsafe { (ask.cast::<u32>().read_unaligned(), ask.add(16).cast::<u32>().read_unaligned()) };
    // Direct3D's own questions, about the real graphics card, have numbers below zero. Without an answer it doesn't start,
    // and no program can draw: no-direct3d.txt beside the list makes it so.
    if (what as i32) < 0 {
        if std::fs::metadata(list().replace("screens.txt", "no-direct3d.txt")).is_ok() { return 87; }
        let real: Option<unsafe extern "system" fn(*mut u8) -> i32> = unsafe { std::mem::transmute(GetProcAddress(GetModuleHandleA(c"win32u.dll".as_ptr().cast()), c"NtUserDisplayConfigGetDeviceInfo".as_ptr().cast())) };
        return if real.is_some_and(|f| unsafe { f(ask) } >= 0) { 0 } else { 87 };
    }
    let Some(m) = monitors().into_iter().find(|m| m.number == if what == 1 { id } else { id.wrapping_sub(100) }) else { return 87 };
    match what {
        1 => unsafe { text(ask, 20, 32, &m.device()) },
        2 => unsafe { put(ask, 20, 1u32); put(ask, 24, 10u32); put(ask, 28, 0u32); put(ask, 32, m.number); text(ask, 36, 64, &m.name); text(ask, 164, 128, &m.path()) },
        _ => return 50,
    }
    0
}
unsafe extern "system" fn monitor_dpi(h: Handle, _: i32, x: *mut u32, y: *mut u32) -> i32 {
    if by_handle(h).is_none() { return 0x8007_0057_u32 as i32; }
    unsafe { *x = 96; *y = 96 }; 0
}

/// Puts a jump to `to` where a function of Windows begins.
unsafe fn instead(library: &str, name: &str, to: *const c_void) {
    unsafe {
        let module = GetModuleHandleA(format!("{library}\0").as_ptr()); let at = GetProcAddress(module, format!("{name}\0").as_ptr()).cast::<u8>();
        let mut was = 0; if at.is_null() || VirtualProtect(at.cast(), 12, 0x40, &mut was) == 0 { return; }
        put(at, 0, [0x48u8, 0xB8]); put(at, 2, to as usize); put(at, 10, [0xFFu8, 0xE0]); VirtualProtect(at.cast(), 12, was, &mut was);
    }
}
#[unsafe(no_mangle)]
unsafe extern "system" fn DllMain(_: Handle, why: u32, _: Handle) -> i32 {
    if why != 1 || std::fs::metadata(list()).is_err() { return 1; }
    unsafe {
        let ask: Option<unsafe extern "system" fn(u64, u32) -> Handle> = std::mem::transmute(GetProcAddress(GetModuleHandleA(c"user32.dll".as_ptr().cast()), c"MonitorFromPoint".as_ptr().cast()));
        if let Some(ask) = ask { *REAL.lock().unwrap_or_else(|e| e.into_inner()) = ask(0, 1) as usize; }
        let all: [(&str, *const c_void); 11] = [
            ("EnumDisplayMonitors", enum_monitors as *const c_void), ("GetMonitorInfoW", monitor_info as *const c_void), ("MonitorFromRect", monitor_from_rect as *const c_void),
            ("MonitorFromPoint", monitor_from_point as *const c_void), ("MonitorFromWindow", monitor_from_window as *const c_void), ("EnumDisplayDevicesW", display_devices as *const c_void),
            ("EnumDisplaySettingsW", display_settings as *const c_void), ("EnumDisplaySettingsExW", display_settings_ex as *const c_void), ("GetDisplayConfigBufferSizes", config_sizes as *const c_void),
            ("QueryDisplayConfig", config as *const c_void), ("DisplayConfigGetDeviceInfo", config_name as *const c_void),
        ];
        for (name, to) in all { instead("user32.dll", name, to); }
        instead("shcore.dll", "GetDpiForMonitor", monitor_dpi as *const c_void);
    }
    let _ = null::<u8>(); 1
}
