//! How long to wait for one of our programs that isn't up yet.
//!
//! No clock knows that. On a fast laptop the first start of a version took 47 s for the bar
//! and the next one 5, probably because Windows' virus scanner reads every program and library
//! that it hasn't seen. So this looks at what the program does, as Windows counts it. What it writes
//! tells less: in that start the shell's log had nothing for 34 s, and it came up.

use std::fmt;
use std::time::{Duration, Instant};

/// What a program has done since it began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Of processor time, in ms.
    pub cpu: u64,
    /// Pages of memory it touched that it did not have, those of a library that it loads too.
    pub pages: u64,
    /// Bytes.
    pub read: u64,
    /// Times it read, wrote or asked something of a file or device. Only told, so far: it may
    /// be what tells one that is held up from one at rest.
    pub operations: u64,
}

impl Work {
    fn since(self, then: Self) -> Self {
        Self {
            cpu: self.cpu.saturating_sub(then.cpu),
            pages: self.pages.saturating_sub(then.pages),
            read: self.read.saturating_sub(then.read),
            operations: self.operations.saturating_sub(then.operations),
        }
    }

    /// More in one window than a bar at rest does, which has its clock and its timers. That
    /// used less than 0.5 percent of one processor.
    fn is_more_than_rest(self) -> bool {
        self.cpu >= 200 || self.pages >= 2000 || self.read >= 1 << 20
    }
}

impl fmt::Display for Work {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            cpu,
            pages,
            read,
            operations,
        } = self;
        write!(
            f,
            "{cpu} ms of work, {pages} pages, {} KB read, {operations} file operations",
            read >> 10
        )
    }
}

/// How often it is looked at, and whoever waits is told.
const WINDOW: Duration = Duration::from_secs(10);
/// Nobody waits any longer for one that has done nothing for this long. A scanner's hold looks
/// like that too: on the same laptop Defender kept single fonts from the shell for up to 8 s,
/// and its first step, which takes 0.8 s, took 46. To give up on such a one costs a person the
/// first start, and to wait for one that hangs costs a minute more.
const SILENT: Duration = Duration::from_secs(120);
/// Nor for one that has been at work for this long, as it may go round in a circle.
pub const LONGEST: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing to say yet.
    Wait,
    /// How long it has been, and what it did in the last window.
    StillWaiting(Duration, Work),
    DoesNothing,
    TooLong,
}

pub struct Patience {
    window: Duration,
    silent: Duration,
    began: Instant,
    looked: Instant,
    had: Work,
    worked: Instant,
}

impl Patience {
    pub fn new(now: Instant, has: Work) -> Self {
        Self {
            window: WINDOW,
            silent: SILENT,
            began: now,
            looked: now,
            had: has,
            worked: now,
        }
    }

    pub fn judge(&mut self, now: Instant, has: Work) -> Verdict {
        if now - self.looked < self.window {
            return Verdict::Wait;
        }
        let lately = has.since(self.had);
        (self.looked, self.had) = (now, has);
        if lately.is_more_than_rest() {
            self.worked = now;
        }
        if now - self.worked >= self.silent {
            Verdict::DoesNothing
        } else if now - self.began >= LONGEST {
            Verdict::TooLong
        } else {
            Verdict::StillWaiting(now - self.began, lately)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::Process;

    /// After how many seconds it is given up, and why, when it does this much in each second.
    fn given_up(each: impl Fn(u64) -> Work) -> (u64, Verdict) {
        let began = Instant::now();
        let mut has = Work::default();
        let mut patience = Patience::new(began, has);
        for second in 1.. {
            let more = each(second);
            has.cpu += more.cpu;
            has.pages += more.pages;
            has.read += more.read;
            let now = began + Duration::from_secs(second);
            match patience.judge(now, has) {
                Verdict::Wait | Verdict::StillWaiting(..) => {}
                verdict => return (second, verdict),
            }
        }
        unreachable!()
    }

    #[test]
    fn a_slow_one_is_waited_for_and_one_that_does_nothing_is_not() {
        let cpu = |cpu| Work {
            cpu,
            ..Work::default()
        };
        // Hung.
        assert_eq!(given_up(|_| cpu(0)), (120, Verdict::DoesNothing));
        // At rest, and it still doesn't answer: 1 s of work in 4 minutes, as a bar had it.
        assert_eq!(given_up(|_| cpu(4)), (120, Verdict::DoesNothing));
        // Held up for 23 s, as one was on a laptop, then at work, then hung.
        let held_up = |second| cpu(if (24..=90).contains(&second) { 100 } else { 0 });
        assert_eq!(given_up(held_up), (210, Verdict::DoesNothing));
        // One that never gets anywhere.
        assert_eq!(given_up(|_| cpu(1000)), (300, Verdict::TooLong));
    }

    /// As Windows counts it, of a program that is at work for three times as long as one that
    /// does nothing is waited for, and then rests. This test starts itself for that.
    #[test]
    fn a_program_that_really_works_is_not_given_up_before_it_rests() {
        const STAGE: &str = "WINMAKASE_TEST_AT_WORK";
        const WORKS: Duration = Duration::from_secs(6);
        if std::env::var_os(STAGE).is_some() {
            let began = Instant::now();
            while began.elapsed() < WORKS {
                std::hint::spin_loop();
            }
            std::thread::sleep(Duration::from_secs(60));
            return;
        }
        let only = "patience::tests::a_program_that_really_works_is_not_given_up_before_it_rests";
        let mut child = winmakase_start::quiet(std::env::current_exe().unwrap())
            .args(["--exact", only])
            .env(STAGE, "1")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let held = Process::look(child.id(), "test").unwrap().hold().unwrap();
        let began = Instant::now();
        // On a busy PC it takes seconds to begin, longer than anything is waited for here.
        while !held.work().is_more_than_rest() && began.elapsed() < WORKS {
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut patience = Patience {
            window: Duration::from_secs(1),
            silent: Duration::from_secs(2),
            ..Patience::new(Instant::now(), held.work())
        };
        let end = loop {
            std::thread::sleep(Duration::from_millis(50));
            match patience.judge(Instant::now(), held.work()) {
                Verdict::Wait | Verdict::StillWaiting(..) => {}
                verdict => break (verdict, began.elapsed()),
            }
        };
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(end.0, Verdict::DoesNothing);
        assert!(end.1 > WORKS, "given up after {:?}", end.1);
    }
}
