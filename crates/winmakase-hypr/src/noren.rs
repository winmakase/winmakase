//! Noren with Windows under it: starts its thread, the desk, and is what the adapter in
//! `backend::noren` has of it.

use crate::backend::noren::{Causes, Keeper, Listener, Noren, leaving};
use crate::{hook, log, native};
use noren_core::{Board, Held, Hold, Millis, Typing};
use noren_win::{Handle, Line, Options, Whose};
use std::sync::{Mutex, OnceLock};
use winmakase_profile::enabled;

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
/// Where that Noren writes down who has the keyboard.
static BOARD: OnceLock<Board> = OnceLock::new();

/// Who has the keyboard. It waits for nobody, so the keyboard hook may ask.
pub fn typing() -> Typing {
    BOARD.get().map(Board::read).unwrap_or_default()
}

/// Whether a program that has a monitor to itself is in front. The hook may ask, too.
pub fn is_playing() -> bool {
    BOARD.get().is_some_and(Board::is_playing)
}

/// Whether the mouse is on a window that the user may take up. The hook of the mouse may ask, too.
pub fn is_on_window() -> bool {
    BOARD.get().is_some_and(Board::is_on_window)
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

    fn notice(&self) -> bool {
        self.0.notice()
    }

    fn look(&self) -> bool {
        self.0.look()
    }

    fn fade(&self, window: u64, alpha: u8) {
        noren_win::fade(window as noren_win::Hwnd, alpha, |window, why| {
            log::once(&format!("WARN window {window:x} stays solid: {why}"));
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

/// Takes over every ordinary window of the session. Comes back when it has seen them
/// all, so the first `state` is whole.
pub fn start() -> Result<Noren<Desk>, String> {
    // One of us may have been killed.
    noren_win::all_solid();
    let causes = Causes::default();
    // Nobody until `listen`, and nothing is missed: the stand-in looks once more after that.
    let pulse = Listener::default();
    let options = Options {
        whose: Whose::Session,
        look: noren_win::Look {
            backdrop: BACKDROP,
            dim: DIM,
        },
        monitors: Box::new(|all| all),
        sink: enabled().then(|| causes.sink()),
    };
    let listener = pulse.clone();
    let handle = Handle::start(options, Box::new(move || listener.tell()));
    let handle = handle.map_err(|error| format!("Noren: {error}"))?;
    *desk() = Some(handle.line().clone());
    let mind = handle.mind().clone();
    // There is one of us in a process.
    let _ = BOARD.set(mind.board().clone());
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
