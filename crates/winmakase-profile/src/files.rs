//! Where the lines go: one file per piece and day, more when a day has much to say,
//! and the oldest gone when there are too many.

use crate::clock::Day;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Sizes in bytes.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub file: u64,
    pub piece: u64,
    pub days: i64,
}

pub const LIMITS: Limits = Limits {
    file: 2 << 20,
    piece: 256 << 20,
    days: 14,
};

pub struct Files {
    folder: PathBuf,
    piece: String,
    limits: Limits,
    open: Option<Open>,
}

struct Open {
    file: File,
    day: Day,
    number: u32,
    size: u64,
}

/// One file of a piece. A day's first has no number: `hypr-2026-12-22.log`, then
/// `hypr-2026-12-22.2.log`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Part {
    day: Day,
    number: u32,
}

impl Part {
    fn path(self, folder: &Path, piece: &str) -> PathBuf {
        let Self { day, number } = self;
        folder.join(match number {
            1 => format!("{piece}-{day}.log"),
            _ => format!("{piece}-{day}.{number}.log"),
        })
    }

    fn parse(name: &str, piece: &str) -> Option<Self> {
        let rest = name.strip_prefix(piece)?.strip_prefix('-')?;
        let rest = rest.strip_suffix(".log")?;
        let (day, number) = match rest.split_once('.') {
            Some((day, number)) => (day, number.parse().ok().filter(|n| *n > 1)?),
            None => (rest, 1),
        };
        Some(Self {
            day: Day::parse(day)?,
            number,
        })
    }
}

impl Files {
    pub fn new(folder: PathBuf, piece: &str, limits: Limits) -> Self {
        Self {
            folder,
            piece: piece.to_owned(),
            limits,
            open: None,
        }
    }

    /// Opens the file the next `size` bytes belong in. True when that is not the
    /// one the last line went to.
    pub fn turn(&mut self, day: Day, size: u64) -> io::Result<bool> {
        let limit = self.limits.file;
        let fits = |used: u64| used == 0 || used + size <= limit;
        if let Some(open) = &self.open
            && open.day == day
            && fits(open.size)
        {
            return Ok(false);
        }
        let mut number = match self.open.take() {
            Some(open) if open.day == day => open.number + 1,
            _ => {
                let parts = self.parts()?;
                let today = parts.iter().filter(|(part, _)| part.day == day);
                today.map(|(part, _)| part.number).max().unwrap_or(1)
            }
        };
        self.prune(day)?;
        // Another process of the same piece may have filled the next one already.
        loop {
            let path = Part { day, number }.path(&self.folder, &self.piece);
            let file = File::options().append(true).create(true).open(path)?;
            let used = file.metadata()?.len();
            if fits(used) {
                self.open = Some(Open {
                    file,
                    day,
                    number,
                    size: used,
                });
                return Ok(true);
            }
            number += 1;
        }
    }

    /// Adds a line to the open file, in one write, so that lines of two processes
    /// do not mix.
    pub fn write(&mut self, line: &str) -> io::Result<()> {
        let Some(open) = &mut self.open else {
            return Ok(());
        };
        open.size += line.len() as u64;
        open.file.write_all(line.as_bytes())
    }

    fn parts(&self) -> io::Result<Vec<(Part, u64)>> {
        std::fs::create_dir_all(&self.folder)?;
        let mut parts = Vec::new();
        for entry in std::fs::read_dir(&self.folder)?.flatten() {
            let name = entry.file_name();
            let part = name.to_str().and_then(|n| Part::parse(n, &self.piece));
            if let Some(part) = part {
                parts.push((part, entry.metadata().map_or(0, |meta| meta.len())));
            }
        }
        parts.sort();
        Ok(parts)
    }

    /// Makes room for one more full file.
    fn prune(&self, today: Day) -> io::Result<()> {
        let parts = self.parts()?;
        let mut used: u64 = parts.iter().map(|(_, size)| size).sum();
        for (part, size) in parts {
            let old = part.day.0 <= today.0 - self.limits.days;
            if old || used + self.limits.file > self.limits.piece {
                // Someone may have it open to read. It goes the next time.
                if std::fs::remove_file(part.path(&self.folder, &self.piece)).is_ok() {
                    used -= size;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(folder: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(folder).unwrap().flatten();
        let mut names: Vec<_> = entries
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn files_roll_and_the_oldest_go() {
        let folder = std::env::temp_dir().join(format!("winmakase-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let old = ["hypr-2026-12-08.log", "hypr-2026-12-09.log"];
        let others = ["cmds-2026-01-01.log", "hypr-notes.log"];
        for name in old.iter().chain(&others) {
            std::fs::write(folder.join(name), "12345678\n").unwrap();
        }
        // Three lines of ten bytes to a file, and room for four files.
        let limits = Limits {
            file: 30,
            piece: 120,
            days: 14,
        };
        let day = Day::parse("2026-12-22").unwrap();
        let mut files = Files::new(folder.clone(), "hypr", limits);
        let mut turns = 0;
        let mut say = |files: &mut Files, day: Day| {
            turns += usize::from(files.turn(day, 10).unwrap());
            files.write("123456789\n").unwrap();
        };
        for _ in 0..4 {
            say(&mut files, day);
        }
        // The 8th is fourteen days gone, the 9th is not. Other names are not ours.
        let now = [
            "cmds-2026-01-01.log",
            "hypr-2026-12-09.log",
            "hypr-2026-12-22.2.log",
            "hypr-2026-12-22.log",
            "hypr-notes.log",
        ];
        assert_eq!(names(&folder), now);
        // A second process goes on where the first one is.
        say(&mut Files::new(folder.clone(), "hypr", limits), day);
        let second = std::fs::read_to_string(folder.join("hypr-2026-12-22.2.log")).unwrap();
        assert_eq!(second.lines().count(), 2);
        // The next day has files of its own, and the oldest make room for them.
        for _ in 0..10 {
            say(&mut files, Day(day.0 + 1));
        }
        let now = [
            "cmds-2026-01-01.log",
            "hypr-2026-12-23.2.log",
            "hypr-2026-12-23.3.log",
            "hypr-2026-12-23.4.log",
            "hypr-2026-12-23.log",
            "hypr-notes.log",
        ];
        assert_eq!(names(&folder), now);
        assert_eq!(turns, 7);
        drop(files);
        for name in names(&folder) {
            std::fs::remove_file(folder.join(name)).unwrap();
        }
        std::fs::remove_dir(&folder).unwrap();
    }
}
