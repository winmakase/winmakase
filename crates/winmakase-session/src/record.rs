//! What is written down about a session while it lasts, so that anybody can end it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::desk::{Screen, Window};
use crate::process::Process;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Starting,
    Running,
    Stopping,
    #[default]
    Stopped,
}

/// A missing value and an explicit choice must survive a round trip through JSON.
/// An older keeper didn't take this setting at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskbarDisplays {
    Absent,
    Dword(u32),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub phase: Phase,
    /// The version that runs, which may not be the one that ends it.
    pub app: PathBuf,
    pub began: String,
    pub ended: String,
    /// Why it ended, or didn't come up.
    pub why: String,
    /// Whether it ever came up.
    pub ran: bool,
    /// What could not be put back.
    pub trouble: Vec<String>,
    pub keeper: Option<Process>,
    pub hypr: Option<Process>,
    pub shell: Option<Process>,
    /// A surviving bar holds these events open if its keeper dies.
    pub stop_prefix: String,
    /// The desktop before anything of ours was on it.
    pub screens: Vec<Screen>,
    /// The room sent to the manager at this start, before the shell can reserve it.
    pub first: Vec<Screen>,
    /// Last measured contribution of our bar alone to each monitor's reserved edges.
    pub bars: Vec<Screen>,
    /// The same with the Windows taskbar out of the way, if it goes.
    pub bare: Vec<Screen>,
    pub windows: Vec<Window>,
    /// Explorer's own setting for the taskbar, while ours is in its place.
    pub taskbar: Option<u32>,
    pub taskbar_displays: Option<TaskbarDisplays>,
    /// The same setting as we found it and as we left it, for a bug report.
    pub taskbar_found: Option<u32>,
    pub taskbar_left: Option<u32>,
    /// When the shell was started again, in seconds since 1970.
    pub restarts: Vec<u64>,
    pub gave_up: bool,
    /// Another program has the key that ends a session when nothing else does.
    pub no_key: bool,
}

/// Another process of ours, or a virus scanner, has a file open for a moment now and then.
fn patiently<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        match attempt() {
            // Access denied, and a sharing violation.
            Err(error) if matches!(error.raw_os_error(), Some(5 | 32)) && tries < 40 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Nothing when the file isn't there.
pub fn read<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, String> {
    let text = match patiently(|| fs::read_to_string(file)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", file.display())),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("{} can't be read: {error}", file.display()))
}

/// In one step, so that a reader sees the old one or the new one.
pub fn save(what: &impl Serialize, file: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(what).map_err(|error| error.to_string())?;
    let staged = file.with_extension(format!("{}.new", std::process::id()));
    let failed = |error: io::Error| format!("{}: {error}", file.display());
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    // On the disk before it takes the old one's place, or a power cut can leave an empty one.
    let write = |mut new: File| new.write_all(text.as_bytes()).and_then(|()| new.sync_all());
    File::create(&staged).and_then(write).map_err(failed)?;
    patiently(|| fs::rename(&staged, file)).map_err(|error| {
        let _ = fs::remove_file(&staged);
        failed(error)
    })
}

impl Record {
    /// Nothing when no session was ever started here.
    pub fn read(file: &Path) -> Result<Option<Self>, String> {
        read(file)
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        save(self, file)
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Stopped
    }
}

/// One start or stop at a time. Windows lets go of the file when the process that
/// has it ends, however it ends.
pub fn lock(file: &Path, patience: Duration) -> Option<File> {
    let end = Instant::now() + patience;
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    loop {
        let open = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(file);
        match open {
            Ok(file) => return Some(file),
            Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
}
