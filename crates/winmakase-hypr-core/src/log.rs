//! The log: one file, a line per thing that happened, written as it happens.
//!
//! It is always on, so it says which program was started and what kind of thing was
//! asked. Window titles, command lines and whatever else comes from outside are only
//! in it with `trace`: text that could hold any goes through [`private`] or
//! [`failure`].

use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};

struct Sink {
    lines: Sender<Note>,
    echo: bool,
    trace: bool,
    started: Instant,
}

enum Note {
    Line {
        file: String,
        /// For the terminal.
        echo: Option<String>,
    },
    Finish(SyncSender<()>),
}

/// Written once, at the start, so nobody waits here. A disk can take its time, and every key on
/// the machine waits for some of our threads: the file has a thread of its own.
static SINK: RwLock<Option<Sink>> = RwLock::new(None);
static ONCE: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Starts the log. Lines also go to stderr with `echo`. With `trace` it holds
/// everything, and says so first. The thread that writes calls `hurry` before all else.
pub fn open(path: Option<&Path>, echo: bool, trace: bool, hurry: fn()) {
    let file = path.and_then(|path| File::create(path).ok());
    let (lines, inbox) = channel();
    std::thread::spawn(move || {
        hurry();
        write(&inbox, file);
    });
    *SINK.write().unwrap_or_else(|e| e.into_inner()) = Some(Sink {
        lines,
        echo,
        trace,
        started: Instant::now(),
    });
    *ONCE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if trace {
        line(
            "WINMAKASE_HYPR_TRACE is on: window titles, command lines and everything \
             programs ask for are being recorded in this file",
        );
    }
}

fn write(inbox: &Receiver<Note>, mut file: Option<File>) {
    for note in inbox {
        match note {
            Note::Line { file: text, echo } => {
                if let Some(file) = &mut file {
                    let _ = file.write_all(text.as_bytes());
                }
                if let Some(text) = echo {
                    eprint!("{text}");
                }
            }
            Note::Finish(done) => {
                let _ = done.send(());
            }
        }
    }
}

/// Writes what is still waiting. To be called before the process ends.
pub fn finish() {
    let (done, wait) = sync_channel(1);
    with(|sink| {
        let _ = sink.lines.send(Note::Finish(done));
    });
    let _ = wait.recv_timeout(Duration::from_secs(1));
}

fn with<T>(what: impl FnOnce(&Sink) -> T) -> Option<T> {
    let sink = SINK.read().unwrap_or_else(|e| e.into_inner());
    sink.as_ref().map(what)
}

pub fn line(text: &str) {
    private(text, text);
}

/// Writes `all` with `trace`, and otherwise `text`, which has nothing from outside in
/// it. The terminal gets all of it: that is somebody who asked for a --check.
pub fn private(text: &str, all: &str) {
    with(|sink| {
        let time = sink.started.elapsed().as_secs_f64();
        let _ = sink.lines.send(Note::Line {
            file: format!("{time:>10.3} {}\n", if sink.trace { all } else { text }),
            echo: sink.echo.then(|| format!("{time:>10.3} {all}\n")),
        });
    });
}

/// An error can quote what it was given. Without `trace` only where in the config it
/// happened is written.
pub fn failure(what: &str, error: &str) {
    let place = place(error).map_or(String::new(), |place| format!(" at {place}"));
    private(
        &format!("{what}: failed{place}"),
        &format!("{what}: {error}"),
    );
}

/// The file and line a Lua error starts with. Further on it could be anybody's text.
fn place(error: &str) -> Option<&str> {
    static START: LazyLock<regex::Regex> = LazyLock::new(|| {
        // Lua replaces the start of a long path with "...". Still require
        // the slash before the filename, so a cut-off name never gets logged.
        let start = r#"^(?:\w+ error: )*(?:(?:/|\.\.\.)[^\n:"\[\]]*)?/([\w.-]+\.lua:\d+): "#;
        regex::Regex::new(start).expect("a pattern of ours")
    });
    Some(START.captures(error)?.get(1)?.as_str())
}

pub fn tracing() -> bool {
    with(|sink| sink.trace).unwrap_or(false)
}

/// What passes over the sockets, for `trace` only.
pub fn trace(text: impl FnOnce() -> String) {
    if tracing() {
        line(&text());
    }
}

pub fn warn(text: &str) {
    line(&format!("WARN {text}"));
}

pub fn error(text: &str) {
    line(&format!("ERROR {text}"));
}

/// Writes a line the first time it is given, and never again.
pub fn once(text: &str) {
    let mut said = ONCE.lock().unwrap_or_else(|e| e.into_inner());
    if said.get_or_insert_default().insert(text.to_owned()) {
        line(text);
    }
}
