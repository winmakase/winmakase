//! Windows' desktop and taskbar, which the session needs: only Explorer can show a window that
//! was hidden.
//!
//! Windows starts Explorer again when it crashes, but not after two crashes within seconds.
//! Then there is no taskbar until somebody starts it by hand (`port-explorer` in the rig).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

use crate::desk;
use crate::process::{self, Environment, Held, Process};

/// Longer than Windows takes to start it again, and than most people take themselves.
pub const PATIENCE: Duration = Duration::from_secs(5);

/// What there is to do about it.
#[derive(Debug, PartialEq, Eq)]
pub enum Due {
    Nothing,
    Start,
    /// It was started, and still isn't there.
    GiveUp,
}

/// An absence of Explorer's, from one look to the next.
#[derive(Default)]
pub struct Absence {
    since: Option<Instant>,
    started: Option<Instant>,
    gave_up: bool,
}

impl Absence {
    pub fn look(&mut self, is_here: bool, now: Instant) -> Due {
        if is_here {
            *self = Self::default();
            return Due::Nothing;
        }
        let since = *self.since.get_or_insert(now);
        if self.gave_up || now - self.started.unwrap_or(since) < PATIENCE {
            return Due::Nothing;
        }
        if self.started.is_some() {
            self.give_up();
            return Due::GiveUp;
        }
        self.started = Some(now);
        Due::Start
    }

    /// Until it is there again.
    pub fn give_up(&mut self) {
        self.gave_up = true;
    }
}

/// The one with the taskbar, or one that may be about to have it: a second one would only open a
/// folder. Also when nobody can tell.
pub fn is_here() -> bool {
    let Some(all) = process::here("explorer") else {
        return true;
    };
    let folders = desk::show_folders();
    all.iter().any(|id| !folders.contains(id)) || !desk::taskbars().is_empty()
}

/// The same for whoever asks every second. A list of all processes takes Windows 20 ms and
/// more on a busy PC, so there is none as long as the one with the taskbar runs.
#[derive(Default)]
pub struct Known(Option<Held>);

impl Known {
    pub fn is_here(&mut self) -> bool {
        if self.0.as_ref().is_none_or(Held::ended) {
            self.0 = desk::explorer().and_then(|explorer| explorer.watch());
        }
        self.0.is_some() || is_here()
    }
}

/// With the environment of a sign-in, because everything opened from the desktop gets it.
pub fn start() -> Result<Process, String> {
    let mut folder = [0u16; 260];
    // SAFETY: the buffer is as long as it says.
    let length = unsafe { GetSystemWindowsDirectoryW(folder.as_mut_ptr(), folder.len() as u32) };
    let folder = PathBuf::from(String::from_utf16_lossy(&folder[..length as usize]));
    let environment: Environment = process::users_environment()?;
    let program = folder.join("explorer.exe");
    process::start("explorer", &program, &[], &folder, &environment)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether it was there at each second, and what was done.
    fn after(seen: &[bool]) -> Vec<(usize, Due)> {
        let (mut absence, began) = (Absence::default(), Instant::now());
        let looks = seen.iter().enumerate().map(|(second, is_here)| {
            let now = began + Duration::from_secs(second as u64);
            (second, absence.look(*is_here, now))
        });
        looks.filter(|(_, due)| *due != Due::Nothing).collect()
    }

    #[test]
    fn it_is_started_once_and_only_when_nobody_else_does() {
        let (here, gone) = (true, false);
        // Windows brings it back, or a person does within 5 s.
        assert_eq!(after(&[here, gone, here, here, here, here, here, here]), []);
        assert_eq!(after(&[here, gone, gone, gone, gone, gone, here, here]), []);
        // Nobody does.
        let back = [here, gone, gone, gone, gone, gone, gone, here, here, here];
        assert_eq!(after(&back), [(6, Due::Start)]);
        // It doesn't stay, and that is said once.
        let mut never = [gone; 30];
        never[0] = here;
        assert_eq!(after(&never), [(6, Due::Start), (11, Due::GiveUp)]);
    }

    #[test]
    fn it_gets_what_a_sign_in_gives() {
        let environment = process::users_environment().unwrap();
        for name in ["PATH", "USERPROFILE", "LOCALAPPDATA", "SystemRoot"] {
            let known = |have: &String| have.eq_ignore_ascii_case(name);
            assert!(environment.keys().any(known), "{name}");
        }
        assert!(!environment.keys().any(|name| name.starts_with("CARGO")));
    }
}
