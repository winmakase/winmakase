//! Noren with Windows under it: starts its thread, the desk, and is what the adapter in
//! `backend::noren` has of it.

use crate::backend::noren::{Causes, Keeper, Listener, Noren, leaving};
use crate::{hook, log, native};
use noren_core::{Board, Held, Hold, Millis, MonitorSeen, Rect, Typing};
use noren_win::{Handle, Line, Options, Whose};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use winmakase_profile::enabled;
use winmakase_start::FirstRoom;

// The desk registers the spare key for itself, as a hotkey belongs to a thread. It has to
// be the one whose release the hook keeps from everybody.
const _: () = assert!(noren_win::SPARE_MARK == hook::SPARE_MARK);

/// Seen where there is no window, as the shell's wallpaper is under it. From Omarchy's
/// default theme: not its background, which a menu over an empty desktop has as well.
const BACKDROP: [u8; 3] = [36, 40, 59];
/// How dark it gets under a special workspace, of 255.
const DIM: u8 = 128;
/// Reaches the desk of the Noren that runs, for the way out.
static DESK: Mutex<Option<Line>> = Mutex::new(None);
/// Read by the opacity worker, including for writes queued before a look change.
static PATCHES: AtomicBool = AtomicBool::new(false);
/// Where that Noren writes down who has the keyboard.
static BOARD: OnceLock<Board> = OnceLock::new();
/// The hook must never wait on the lock for the way out.
static MOUSE: OnceLock<Line> = OnceLock::new();

pub fn moved(button: u64, at: Option<(i32, i32)>) {
    if let Some(line) = MOUSE.get() {
        line.moved(button, at);
    }
}

/// Who has the keyboard. It waits for nobody, so the keyboard hook may ask.
pub fn typing() -> Typing {
    BOARD.get().map(Board::read).unwrap_or_default()
}

/// Whether a program that has a monitor to itself is in front. The hook may ask, too.
pub fn is_playing() -> bool {
    BOARD.get().is_some_and(Board::is_playing)
}

/// Whether Noren may start here. On a desk that somebody uses it wants to be told. So a
/// scenario that strays there starts nothing.
pub fn may_start(told: bool) -> Result<(), String> {
    if told || noren_win::in_sandbox() || noren_win::on_test_machine() {
        return Ok(());
    }
    Err(
        "Noren moves every window there is. It starts in Windows Sandbox, on the rig's test \
         machine, or with --desk"
            .into(),
    )
}

impl Hold for hook::Hold {
    fn never_came(self: Box<Self>) {
        hook::Hold::never_came(*self);
    }
}

/// Noren's own thread, as the adapter has it.
pub struct Desk(Handle);

impl Keeper for Desk {
    fn now(&self) -> Millis {
        noren_win::millis()
    }

    fn step(&self) {
        self.0.line().step();
    }

    fn hold(&self) -> Option<Held> {
        hook::hold().map(|hold| Box::new(hold) as Held)
    }

    fn notice(&self) -> Vec<u64> {
        self.0.notice()
    }

    fn look(&self) -> bool {
        self.0.look()
    }

    fn patches(&self, on: bool) {
        PATCHES.store(on, Ordering::Relaxed);
    }

    fn fade(&self, window: u64, alpha: u8) {
        noren_win::fade(window as noren_win::Hwnd, alpha, |window, done| {
            if let Err(why) = done {
                log::once(&format!("WARN window {window:x} stays solid: {why}"));
            }
            // The hand can read the ownership mark now. No geometry need have changed.
            if PATCHES.load(Ordering::Relaxed)
                && let Some(line) = desk().as_ref()
            {
                line.step();
            }
        });
    }

    fn locked(&self) -> bool {
        native::session_locked()
    }

    fn is_there(&self) -> bool {
        self.0.is_there()
    }

    fn end(&mut self) {
        noren_win::no_more();
        self.0.line().end();
    }

    fn way_out(&self) -> fn() {
        way_out
    }
}

fn cold(first: noren_win::Cold) {
    let mut line = winmakase_profile::Span::new("noren-cold")
        .since(first.since as i64)
        .always();
    line.set("setup_us", first.setup_us);
    line.set("outline_us", first.outline_us);
    line.set("pump_us", first.pump_us);
    line.set("tail_us", first.tail_us);
    if let Some(cpu) = first.cpu_us {
        line.set("cpu_us", cpu);
    }
    line.set("messages", first.messages);
    line.set("callbacks", first.callbacks);
    line.set("peek_us", first.peek_us);
    match first.peek_message {
        Some(id) => line.set("peek_msg", id),
        None => line.set("peek_msg", "empty"),
    }
    line.set("peek_callbacks", first.peek_callbacks);
}

/// What the keeper says of each monitor as it starts us.
fn rooms() -> Option<Vec<FirstRoom>> {
    let value = std::env::var(winmakase_start::FIRST_ROOMS).ok()?;
    serde_json::from_str(&value).ok()
}

fn room_of<'a>(rooms: &'a [FirstRoom], m: &MonitorSeen) -> Option<&'a FirstRoom> {
    rooms
        .iter()
        .find(|(name, size, dpi, ..)| *name == m.device && *size == m.rect.size() && *dpi == m.dpi)
}

fn inside(r: &Rect, [left, top, right, bottom]: [i32; 4]) -> Option<Rect> {
    if left < 0
        || top < 0
        || right < 0
        || bottom < 0
        || left.checked_add(right)? >= r.w
        || top.checked_add(bottom)? >= r.h
    {
        return None;
    }
    Some(Rect::new(
        r.x + left,
        r.y + top,
        r.w - left - right,
        r.h - top - bottom,
    ))
}

fn first_room(rooms: Vec<FirstRoom>) -> noren_win::FirstRoom {
    Box::new(move |m| {
        let (_, _, _, bare, work, _) = room_of(&rooms, m)?;
        Some((inside(&m.rect, *bare)?, inside(&m.rect, *work)?))
    })
}

/// What a monitor leaves once Windows has its taskbar back: what is free now, less what was
/// taken before us. Of a monitor that was not there then only the main one is known to get a
/// taskbar, and it gets the one the main monitor had. Any other stays as it is.
pub fn home_room(rooms: Vec<FirstRoom>) -> noren_win::HomeRoom {
    Box::new(move |m| {
        let (all, free) = (&m.rect, &m.work);
        let main = (all.x, all.y) == (0, 0);
        let room = room_of(&rooms, m).or_else(|| rooms.first().filter(|_| main));
        let (_, _, dpi, _, _, before) = room?;
        let mut edges = [
            free.x - all.x,
            free.y - all.y,
            all.right() - free.right(),
            all.bottom() - free.bottom(),
        ];
        for (edge, was) in edges.iter_mut().zip(before) {
            let was = i64::from(*was) * i64::from(m.dpi);
            let was = was.checked_div(i64::from(*dpi))?;
            *edge = (*edge).max(was.try_into().ok()?);
        }
        inside(all, edges)
    })
}

fn event(name: &str) -> Option<OwnedHandle> {
    use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
    use windows_sys::Win32::System::Threading::OpenEventW;
    let name = native::wide(name);
    // SAFETY: a terminated name, and a successful open gives us a handle of our own.
    unsafe {
        let event = OpenEventW(SYNCHRONIZE, 0, name.as_ptr());
        (!event.is_null()).then(|| OwnedHandle::from_raw_handle(event))
    }
}

/// Takes over every ordinary window of the session. Comes back when it has seen them
/// all, so the first `state` is whole.
pub fn start(kept: bool) -> Result<Noren<Desk>, String> {
    noren_win::on_wallpaper_warning(log::warn);
    // One of us may have been killed.
    noren_win::all_solid();
    let causes = Causes::default();
    // Nobody until `listen`, and nothing is missed: the stand-in looks once more after that.
    let pulse = Listener::default();
    let stop = std::env::var(winmakase_start::STOP_EVENT)
        .ok()
        .filter(|_| kept);
    let rooms = rooms();
    // Never predict a room if there is nobody to tell us when to stop.
    let room = stop.as_ref().and_then(|name| {
        let ready = event(&winmakase_start::rooms_ready(name))?;
        Some((first_room(rooms.clone()?), ready))
    });
    let options = Options {
        whose: Whose::Session,
        look: noren_win::Look {
            backdrop: BACKDROP,
            dim: DIM,
        },
        monitors: Box::new(|all| all),
        room,
        home: rooms.map(home_room),
        stop: stop.as_deref().and_then(event),
        sink: enabled().then(|| causes.sink()),
        cold: enabled().then_some(cold),
    };
    let listener = pulse.clone();
    let handle = Handle::start(options, Box::new(move || listener.tell()));
    let handle = handle.map_err(|error| format!("Noren: {error}"))?;
    *desk() = Some(handle.line().clone());
    let mind = handle.mind().clone();
    // There is one of us in a process.
    let _ = BOARD.set(mind.board().clone());
    let _ = MOUSE.set(handle.line().clone());
    Ok(Noren::new(mind, Desk(handle), causes, pulse))
}

fn desk() -> std::sync::MutexGuard<'static, Option<Line>> {
    DESK.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// What the panic chord does. It comes back when the desk has ended, which gives every
/// window its edges back. Whoever calls this knows how long it may take: if the desk is
/// stuck its own windows go with the process, and everything Noren hides is under those.
fn way_out() {
    leaving();
    noren_win::no_more();
    let desk = desk().take();
    if let Some(desk) = desk {
        desk.end();
    }
}

/// Gives the windows of the session back as Windows has them after one of us that was killed: solid,
/// and with its own edges. What it did, in a line.
pub fn give_back() -> String {
    let (solid, edges) = (noren_win::all_solid(), noren_win::give_back());
    format!(
        "see-through windows made solid: {solid}, with Windows' own line and corners again: {edges}"
    )
}

/// Takes what the next one of us would put windows back by off all windows of the session.
/// What it did, in a line.
pub fn forget() -> String {
    let windows = noren_win::forget();
    format!("windows that no longer say where they belong: {windows}")
}
