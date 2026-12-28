//! The profile log: what a winmakase program did, how long it took, and which
//! keypress it was for.
//!
//! `WINMAKASE_PROFILE=1` turns it on. Without it every call here is one check of a
//! flag, and there is no thread and no file. Each piece writes its own log,
//! `<state dir>/winmakase/logs/<piece>-<date>.log`, a line per event:
//!
//! ```text
//! 2026-12-22T17:40:01.123 81234567890 hypr chord name=SUPER+Left cause=k17 us=6120 calls=1
//! ```
//!
//! The second column is the shared clock in microseconds, at the moment the event
//! began, so the logs of several pieces sort into one timeline: `sort -n -k2,2`.
//! Anything of 5 ms or more has a line of its own. The rest is a line a minute for
//! each kind, with how many there were and their median, 95th percentile and worst.
//!
//! Never hand it a window title, a key that is not a chord, a command's arguments or
//! what a file says. A window is a class and an id.
//!
//! ```no_run
//! # fn move_windows() {}
//! winmakase_profile::start("noren", winmakase_profile::Build {
//!     version: "1", commit: "abc", profile: "release", // winmakase_profile::build!()
//! }, std::path::Path::new("C:/state")).unwrap();
//! {
//!     let mut span = winmakase_profile::Span::new("tile").name("two");
//!     move_windows();
//!     span.set("moves", 2);
//! } // Timed until here.
//! winmakase_profile::finish();
//! ```

mod clock;
mod files;
mod identity;
pub mod program;
mod read;
mod writer;

pub use clock::{Local, now};
pub use identity::{Build, bake};
pub use read::{Record, read};

use files::{Files, LIMITS};
use std::cell::Cell;
use std::fmt::{self, Display, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::Duration;
use writer::{Entry, Writer, clean};

/// Entries waiting to be written. With this many the writer has stopped, and what
/// comes after is counted and dropped: nothing ever waits for the log.
const WAITING: usize = 8192;

static ON: AtomicBool = AtomicBool::new(false);
static SEND: OnceLock<SyncSender<Note>> = OnceLock::new();
static LOST: AtomicU32 = AtomicU32::new(0);

enum Note {
    Entry(Entry),
    Finish(SyncSender<()>),
}

/// Whether anything is being written.
#[inline]
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Turns the log on if `WINMAKASE_PROFILE` is 1, and gives the folder it is in.
/// `state` is the folder programs keep their state in, XDG_STATE_HOME.
pub fn start(piece: &'static str, build: Build, state: &Path) -> Result<Option<PathBuf>, String> {
    if std::env::var_os("WINMAKASE_PROFILE").is_none_or(|on| on != "1") {
        return Ok(None);
    }
    let folder = state.join("winmakase").join("logs");
    start_in(&folder, piece, build)?;
    Ok(Some(folder))
}

/// Turns the log on whatever the environment says.
pub fn start_in(folder: &Path, piece: &'static str, build: Build) -> Result<(), String> {
    let start = format!(
        "start version={} commit={} build={} pid={}",
        clean(build.version),
        clean(build.commit),
        clean(build.profile),
        std::process::id()
    );
    let files = Files::new(folder.to_owned(), piece, LIMITS);
    let mut writer = Writer::new(piece, files, start);
    let begun = writer.begin((now(), Local::now()));
    begun.map_err(|error| format!("{}: {error}", folder.display()))?;
    let (send, receive) = sync_channel(WAITING);
    if SEND.set(send).is_err() {
        return Err("the profile log is on already".into());
    }
    std::thread::spawn(move || write(&receive, writer));
    ON.store(true, Ordering::Relaxed);
    Ok(())
}

/// Puts the writer one step before ordinary threads. A keyboard hook hands it lines, and they
/// share a lock for a moment: on a PC with every processor busy an ordinary thread could lose
/// its processor in that moment, and every key on the machine would wait for it.
fn hurry() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
    };
    // SAFETY: the handle is a constant that means this thread.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
}

fn write(receive: &Receiver<Note>, mut writer: Writer) {
    hurry();
    loop {
        let note = match writer.due() {
            None => receive.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(due) => {
                let wait = Duration::from_micros((due - now()).max(0) as u64);
                receive.recv_timeout(wait)
            }
        };
        let moment = (now(), Local::now());
        let lost = LOST.swap(0, Ordering::Relaxed);
        if lost > 0 {
            writer.line(moment.0, &format!("lost n={lost}"), moment);
        }
        match note {
            Ok(Note::Entry(entry)) => writer.take(entry, moment),
            Ok(Note::Finish(done)) => {
                writer.summarise(moment);
                let _ = done.send(());
            }
            Err(RecvTimeoutError::Timeout) => writer.summarise(moment),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Writes what is still waiting. Call it before the process ends.
pub fn finish() {
    let Some(send) = SEND.get().filter(|_| enabled()) else {
        return;
    };
    let (done, wait) = sync_channel(1);
    if send.try_send(Note::Finish(done)).is_ok() {
        let _ = wait.recv_timeout(Duration::from_secs(1));
    }
}

/// Writes what is still waiting, and as the last line that this piece ends on purpose and why, a
/// fixed name in the code. After a start with no such line it died, or was ended by force.
pub fn end(why: &'static str) {
    finish();
    drop(Span::new("end").name(why).always());
    finish();
}

/// What set something off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A bound chord. Its number is given out in the keyboard hook.
    Key,
    /// Something the shell or a script asked for.
    Request,
    /// News from the window manager, and the rules and handlers it sets off.
    Window,
    /// A timer in the config.
    Timer,
    /// The config loading or loading again.
    Config,
}

/// One such cause, with a number of its own: `k17` is the 17th chord since the
/// program started, `r5` the fifth request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cause {
    kind: Kind,
    number: u32,
}

impl Cause {
    /// The next of its kind. None when nothing is being written.
    pub fn next(kind: Kind) -> Option<Self> {
        static LAST: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
        enabled().then(|| Self {
            kind,
            number: LAST[kind as usize].fetch_add(1, Ordering::Relaxed) + 1,
        })
    }

    pub fn kind(self) -> Kind {
        self.kind
    }
}

impl Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let kind = match self.kind {
            Kind::Key => 'k',
            Kind::Request => 'r',
            Kind::Window => 'w',
            Kind::Timer => 't',
            Kind::Config => 'c',
        };
        write!(f, "{kind}{}", self.number)
    }
}

thread_local! {
    static CAUSE: Cell<Option<Cause>> = const { Cell::new(None) };
}

/// What this thread is working for now. Work that goes to another thread takes this
/// along and hands it to [`set_cause`] there.
pub fn cause() -> Option<Cause> {
    CAUSE.get()
}

/// Everything this thread does from here on has this cause.
pub fn set_cause(cause: Option<Cause>) {
    CAUSE.set(cause);
}

/// The time on the shared clock, or 0 when nothing is being written.
pub fn moment() -> i64 {
    if enabled() { now() } else { 0 }
}

/// One thing being timed, from here until it is dropped. Nothing when the log is off.
#[must_use = "it is timed until it is dropped"]
pub struct Span(Option<Box<Entry>>);

impl Span {
    #[inline]
    pub fn new(event: &'static str) -> Self {
        Self(enabled().then(|| {
            Box::new(Entry {
                event,
                name: String::new(),
                cause: cause(),
                at: now(),
                took: 0,
                fields: String::new(),
                always: false,
                uncounted: false,
            })
        }))
    }

    fn with(mut self, change: impl FnOnce(&mut Entry)) -> Self {
        if let Some(entry) = &mut self.0 {
            change(entry);
        }
        self
    }

    /// Which one of its kind. The minute's counts are kept for each name, so it has
    /// to be one of a few.
    pub fn name(self, name: &str) -> Self {
        self.with(|entry| entry.name = clean(name))
    }

    pub fn cause(self, cause: Option<Cause>) -> Self {
        self.with(|entry| entry.cause = cause)
    }

    /// Began earlier, at this time on the shared clock.
    pub fn since(self, at: i64) -> Self {
        self.with(|entry| entry.at = at)
    }

    /// Gets a line of its own however short it is.
    pub fn always(self) -> Self {
        self.with(|entry| entry.always = true)
    }

    /// Never says how many there were.
    pub fn uncounted(self) -> Self {
        self.with(|entry| entry.uncounted = true)
    }

    /// One more thing to say, on a line of its own only.
    pub fn set(&mut self, key: &'static str, value: impl Display) {
        if let Some(entry) = &mut self.0 {
            let _ = write!(entry.fields, " {key}={}", clean(&value.to_string()));
        }
    }
}

/// Something that matters because it happened at all: a bound that ran out, a focus that
/// Windows refused. It gets a line of its own, and `what` is a name in the code, never text
/// from outside.
pub fn odd(what: &'static str) -> Span {
    let mut span = Span::new("odd").always();
    span.set("what", what);
    span
}

impl Drop for Span {
    fn drop(&mut self) {
        let Some(mut entry) = self.0.take() else {
            return;
        };
        entry.took = now() - entry.at;
        let sent = SEND
            .get()
            .is_some_and(|send| send.try_send(Note::Entry(*entry)).is_ok());
        if !sent {
            LOST.fetch_add(1, Ordering::Relaxed);
        }
    }
}
