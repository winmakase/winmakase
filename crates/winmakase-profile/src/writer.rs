//! What is worth a line of its own, what is only counted, and how both are written.

use crate::Cause;
use crate::clock::Local;
use crate::files::Files;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Anything this long gets a line of its own, in microseconds.
pub const SLOW: i64 = 5_000;
/// How much time one summary covers, in microseconds.
const MINUTE: i64 = 60_000_000;
/// Times kept for a summary. More than this in a minute, and it goes by the first.
const KEPT: usize = 20_000;
/// The longest a name or value can be.
const LONGEST: usize = 80;

/// One thing that happened.
#[derive(Debug)]
pub struct Entry {
    pub event: &'static str,
    pub name: String,
    pub cause: Option<Cause>,
    /// When it began, and how long it took, in microseconds on the shared clock.
    pub at: i64,
    pub took: i64,
    /// More to say about it, each with a space in front: ` calls=2`.
    pub fields: String,
    /// On a line of its own however short it was.
    pub always: bool,
    /// How many there were is itself something not to write down.
    pub uncounted: bool,
}

/// Names come from the config and from other programs. What is not part of a plain
/// name does not get into the log, and nor does a line break.
pub fn clean(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_.:+,/~@-".contains(c);
    let kept = text.chars().take(LONGEST);
    kept.map(|c| if plain(c) { c } else { '_' }).collect()
}

#[derive(Default)]
struct Times {
    all: Vec<i64>,
    count: usize,
    slow: usize,
    uncounted: bool,
}

pub struct Writer {
    piece: &'static str,
    files: Files,
    /// The start line's fields. It heads every file, so that each can be read alone.
    start: String,
    since: Option<i64>,
    times: BTreeMap<(&'static str, String), Times>,
}

impl Writer {
    pub fn new(piece: &'static str, files: Files, start: String) -> Self {
        Self {
            piece,
            files,
            start,
            since: None,
            times: BTreeMap::new(),
        }
    }

    /// When the summary of what came in so far has to be written.
    pub fn due(&self) -> Option<i64> {
        self.since.map(|since| since + MINUTE)
    }

    /// `now` is one moment on both clocks.
    pub fn take(&mut self, entry: Entry, now: (i64, Local)) {
        let since = *self.since.get_or_insert(now.0);
        if now.0 >= since + MINUTE {
            self.summarise(now);
            self.since = Some(now.0);
        }
        let slow = entry.took >= SLOW;
        if slow || entry.always {
            let mut text = entry.event.to_owned();
            if !entry.name.is_empty() {
                let _ = write!(text, " name={}", entry.name);
            }
            if let Some(cause) = entry.cause {
                let _ = write!(text, " cause={cause}");
            }
            let _ = write!(text, " us={}{}", entry.took, entry.fields);
            self.line(entry.at, &text, now);
        }
        if !entry.always {
            let times = self.times.entry((entry.event, entry.name)).or_default();
            times.count += 1;
            times.slow += usize::from(slow);
            times.uncounted |= entry.uncounted;
            if times.all.len() < KEPT {
                times.all.push(entry.took);
            }
        }
    }

    /// Writes the counts since the last time, and starts over.
    pub fn summarise(&mut self, now: (i64, Local)) {
        let Some(since) = self.since.take() else {
            return;
        };
        for ((event, name), mut times) in std::mem::take(&mut self.times) {
            times.all.sort_unstable();
            let at = |share: usize| times.all[(times.all.len() - 1) * share / 100];
            let mut text = format!("minute event={event}");
            if !name.is_empty() {
                let _ = write!(text, " name={name}");
            }
            if !times.uncounted {
                let _ = write!(text, " n={} slow={}", times.count, times.slow);
            }
            let (median, most, worst) = (at(50), at(95), at(100));
            let _ = write!(text, " median={median} p95={most} worst={worst}");
            self.line(since, &text, now);
        }
    }

    pub fn line(&mut self, at: i64, text: &str, now: (i64, Local)) {
        let compose = |at: i64, text: &str| {
            let time = Local(now.1.0 - (now.0 - at) / 1000);
            format!("{time} {at} {} {text}\n", self.piece)
        };
        let line = compose(at, text);
        // A full disk or a locked file costs lines and nothing else.
        let Ok(turned) = self.files.turn(now.1.day(), line.len() as u64) else {
            return;
        };
        if turned {
            let _ = self.files.write(&compose(now.0, &self.start));
        }
        let _ = self.files.write(&line);
    }

    pub fn begin(&mut self, now: (i64, Local)) -> std::io::Result<()> {
        self.files.turn(now.1.day(), 0)?;
        let time = now.1;
        self.files
            .write(&format!("{time} {} {} {}\n", now.0, self.piece, self.start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;
    use crate::files::LIMITS;

    #[test]
    fn slow_things_get_a_line_and_the_rest_is_counted() {
        let folder = std::env::temp_dir().join(format!("winmakase-lines-{}", std::process::id()));
        let files = Files::new(folder.clone(), "hypr", LIMITS);
        let mut writer = Writer::new("hypr", files, "start build=dev".into());
        // 17:40:01.000 is 2,000,000 on the shared clock.
        let clock = |us: i64| (us, Local(1_797_961_201_000 + us / 1000 - 2000));
        writer.begin(clock(2_000_000)).unwrap();
        let entry = |at: i64, took: i64| Entry {
            event: "look",
            name: clean("idle"),
            cause: Some(Cause {
                kind: Kind::Key,
                number: 7,
            }),
            at,
            took,
            fields: String::new(),
            always: false,
            uncounted: false,
        };
        for n in 1..=100 {
            writer.take(entry(2_000_000 + n, n * 10), clock(2_100_000));
        }
        writer.take(entry(3_000_000, 5_000), clock(3_005_000));
        let hook = |took: i64| Entry {
            event: "hook",
            name: String::new(),
            cause: None,
            uncounted: true,
            ..entry(3_500_000, took)
        };
        writer.take(hook(3), clock(3_600_000));
        let chord = Entry {
            name: clean("SUPER+W \n \"secret\""),
            fields: " calls=1".into(),
            always: true,
            ..entry(4_000_000, 300)
        };
        writer.take(chord, clock(4_100_000));
        assert_eq!(writer.due(), Some(62_100_000));
        writer.take(entry(63_000_000, 1), clock(63_000_000));
        let path = folder.join("hypr-2026-12-22.log");
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            [
                "2026-12-22T17:40:01.000 2000000 hypr start build=dev",
                "2026-12-22T17:40:02.000 3000000 hypr look name=idle cause=k7 us=5000",
                "2026-12-22T17:40:03.000 4000000 hypr look name=SUPER+W____secret_ cause=k7 us=300 calls=1",
                "2026-12-22T17:40:01.100 2100000 hypr minute event=hook median=3 p95=3 worst=3",
                "2026-12-22T17:40:01.100 2100000 hypr minute event=look name=idle n=101 slow=1 median=510 p95=960 worst=5000",
            ]
        );
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}
