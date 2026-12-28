//! What is said about a session: to its log, and to a terminal when there is one.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// Then it becomes the `.1`, and the `.1` before it the `.2`.
const MOST: u64 = 1024 * 1024;

/// The time on the wall, `2026-12-23 09:10:11.007`.
fn exactly() -> String {
    // SAFETY: the out-pointer is valid, and any bytes are a valid SYSTEMTIME.
    let t = unsafe {
        let mut time = std::mem::zeroed();
        GetLocalTime(&mut time);
        time
    };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

/// The same without its thousandths.
pub fn now() -> String {
    let mut time = exactly();
    time.truncate(19);
    time
}

pub fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Never a window's title, a key, or a program's arguments.
#[derive(Clone)]
pub struct Log {
    file: PathBuf,
    aloud: bool,
    /// Kept open from the first line on. A virus scanner reads a file anew each time it is
    /// closed after a change, and held up a start by half a second over its eight lines.
    /// The keeper and a `stop` can both have it open: each line goes to the end.
    open: Arc<Mutex<Option<File>>>,
}

impl Log {
    pub fn new(file: PathBuf, aloud: bool) -> Self {
        Self {
            file,
            aloud,
            open: Arc::default(),
        }
    }

    fn open(&self) -> io::Result<File> {
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        if self.file.metadata().is_ok_and(|facts| facts.len() >= MOST) {
            let old = |n: u8| self.file.with_added_extension(n.to_string());
            let _ = std::fs::rename(old(1), old(2));
            // Whoever else has it open writes on into the old one.
            let _ = std::fs::rename(&self.file, old(1));
        }
        File::options().create(true).append(true).open(&self.file)
    }

    pub fn say(&self, text: impl AsRef<str>) {
        let line = format!("{} {}", exactly(), text.as_ref());
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if open.is_none() {
            *open = self.open().ok();
        }
        // It was full, or the disk is. The next line opens it anew.
        if let Some(log) = open.as_mut()
            && !matches!(append(log, &line), Ok(length) if length < MOST)
        {
            *open = None;
        }
        drop(open);
        if self.aloud {
            println!("{}", &line[11..]);
        }
    }
}

/// In one piece, as two may write. How long it is now.
fn append(log: &mut File, line: &str) -> io::Result<u64> {
    log.write_all(format!("{line}\n").as_bytes())?;
    Ok(log.metadata()?.len())
}

/// Reads what somebody else says there from now on.
pub struct Tail {
    file: PathBuf,
    at: u64,
}

impl Tail {
    pub fn new(file: &Path) -> Self {
        Self {
            file: file.to_owned(),
            at: file.metadata().map_or(0, |facts| facts.len()),
        }
    }

    /// Whether anything came since the last time.
    pub fn moved(&mut self) -> bool {
        let length = self.file.metadata().map_or(0, |facts| facts.len());
        std::mem::replace(&mut self.at, length) != length
    }

    /// Prints the lines that came since the last time, and says whether there were any.
    pub fn print(&mut self) -> bool {
        let Ok(mut file) = File::open(&self.file) else {
            return false;
        };
        let length = file.metadata().map_or(0, |facts| facts.len());
        if length < self.at {
            self.at = 0; // it was rolled
        }
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::Start(self.at)).is_err() || file.read_to_end(&mut bytes).is_err() {
            return false;
        }
        let whole = bytes
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |at| at + 1);
        self.at += whole as u64;
        for line in String::from_utf8_lossy(&bytes[..whole]).lines() {
            println!("{}", line.get(11..).unwrap_or(line));
        }
        whole > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_that_write_and_one_that_reads_share_a_log() {
        let file = std::env::temp_dir().join(format!("winmakase-say-{}.log", std::process::id()));
        let (keeper, stop) = (Log::new(file.clone(), false), Log::new(file.clone(), false));
        keeper.say("one");
        let mut tail = Tail::new(&file);
        stop.say("two");
        keeper.say("three");
        assert!(tail.moved());
        let all = std::fs::read_to_string(&file).unwrap();
        let said: Vec<&str> = all.lines().map(|line| &line[24..]).collect();
        assert_eq!(said, ["one", "two", "three"]);
        std::fs::remove_file(&file).unwrap();
    }
}
