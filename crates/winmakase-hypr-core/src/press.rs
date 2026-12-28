//! One press of a chord on its way from the hook to the shell, for the profile log.
//!
//! The hook gives it its number. Whatever handles it says how far it has come, and
//! the line is written when the last one lets go of it:
//!
//! ```text
//! chord name=SUPER+Left cause=k17 us=6120 matched=40 picked=95 asked=310 done=3020 ran=3060 told=6090 front=4870 calls=1 looks=1 events=2 programs=0 behind=0
//! ```
//!
//! Each step is in microseconds since the key went down: the hook found the chord,
//! the loop took it up, the window manager was asked for the first time and had
//! answered for the last, the bind had run, the shell had the last line about it, the
//! window it goes to was in front. A step that did not happen is not there.
//!
//! `behind` is how many keys somebody typed until then, or until the bind had run if it
//! goes to no window. They went to the window before. Which ones they were is not written.

use std::cell::RefCell;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use winmakase_profile::{Cause, Kind, Span, enabled, now, set_cause};

#[derive(Clone, Copy)]
pub enum Step {
    Matched,
    Picked,
    Asked,
    Done,
    Ran,
    Told,
    Front,
}

const STEPS: [(&str, Step); 7] = [
    ("matched", Step::Matched),
    ("picked", Step::Picked),
    ("asked", Step::Asked),
    ("done", Step::Done),
    ("ran", Step::Ran),
    ("told", Step::Told),
    ("front", Step::Front),
];

#[derive(Clone, Copy)]
pub enum Count {
    Calls,
    Looks,
    Events,
    Programs,
    Behind,
}

const COUNTS: [(&str, Count); 5] = [
    ("calls", Count::Calls),
    ("looks", Count::Looks),
    ("events", Count::Events),
    ("programs", Count::Programs),
    ("behind", Count::Behind),
];

pub struct Press {
    pub cause: Option<Cause>,
    down: i64,
    name: OnceLock<String>,
    steps: [AtomicI64; STEPS.len()],
    counts: [AtomicU32; COUNTS.len()],
}

impl Press {
    /// For a key that went down at this time on the shared clock. None when nothing
    /// is being written.
    pub fn new(down: i64) -> Option<Arc<Self>> {
        enabled().then(|| Arc::new(Self::made(down)))
    }

    /// Also when nothing is being profiled.
    pub fn made(down: i64) -> Self {
        Self {
            cause: Cause::next(Kind::Key),
            down,
            name: OnceLock::new(),
            steps: Default::default(),
            counts: Default::default(),
        }
    }

    /// The bind it turned out to be.
    pub fn name(&self, name: impl FnOnce() -> String) {
        self.name.get_or_init(name);
    }

    pub fn step(&self, step: Step) {
        // 0 is for a step that did not happen.
        let since = (now() - self.down).max(1);
        let at = &self.steps[step as usize];
        match step {
            Step::Asked => {
                let _ = at.compare_exchange(0, since, Ordering::Relaxed, Ordering::Relaxed);
            }
            _ => at.store(since, Ordering::Relaxed),
        }
    }

    pub fn count(&self, what: Count) {
        self.counts[what as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counted(&self, what: Count) -> u32 {
        self.counts[what as usize].load(Ordering::Relaxed)
    }
}

impl Drop for Press {
    fn drop(&mut self) {
        let mut line = Span::new("chord")
            .name(self.name.get().map_or("", String::as_str))
            .cause(self.cause)
            .since(self.down)
            .always();
        for (name, step) in STEPS {
            let at = self.steps[step as usize].load(Ordering::Relaxed);
            if at > 0 {
                line.set(name, at);
            }
        }
        for (name, count) in COUNTS {
            line.set(name, self.counted(count));
        }
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<Press>>> = const { RefCell::new(None) };
}

/// What this thread does next is for this press.
pub fn begin(press: Option<Arc<Press>>, cause: Option<Cause>) {
    set_cause(cause);
    CURRENT.set(press);
    step(Step::Picked);
}

/// What it does next is for something else.
pub fn end(cause: Option<Cause>) {
    CURRENT.set(None);
    set_cause(cause);
}

pub fn current() -> Option<Arc<Press>> {
    CURRENT.with_borrow(Option::clone)
}

pub fn step(step: Step) {
    CURRENT.with_borrow(|press| press.iter().for_each(|press| press.step(step)));
}

pub fn count(what: Count) {
    CURRENT.with_borrow(|press| press.iter().for_each(|press| press.count(what)));
}
