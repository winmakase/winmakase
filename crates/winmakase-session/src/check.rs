//! What is looked at before a session starts. Nothing here changes anything.

use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_INFORMATION_CLASS, TOKEN_QUERY,
    TokenElevation, TokenElevationType, TokenElevationTypeDefault, TokenElevationTypeFull,
    TokenElevationTypeLimited,
};
use windows_sys::Win32::System::JobObjects::{
    JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, QueryInformationJobObject,
};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::aside;
use crate::command;
use crate::desk;
use crate::files;
use crate::git;
use crate::links;
use crate::place::Place;
use crate::process::{self, Parents, Process};
use crate::registry;
use crate::rights;
use crate::session::{ASKS_SHELL, is_somebodys};
use crate::settings::{Settings, Theirs};
use crate::taskbar;

pub enum Finding {
    Good(String),
    Note(String),
    /// A reason not to start.
    No(String),
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Good(text) => write!(f, "  ok    {text}"),
            Self::Note(text) => write!(f, "  note  {text}"),
            Self::No(text) => write!(f, "  NO    {text}"),
        }
    }
}

/// Programs that move everybody's windows. Two of them at once fight over each one.
/// They are looked for by name to stay out of their way, and never touched.
const TILERS: [(&str, &str); 5] = [
    (
        "winmakase-hypr",
        "Another copy of Winmakase's window manager",
    ),
    ("glazewm", "GlazeWM"),
    ("komorebi", "komorebi"),
    ("fancywm", "FancyWM"),
    ("winmakased", "Winmakase's first version"),
];

pub struct Rival {
    pub name: &'static str,
    pub process: Process,
}

/// Other window managers on this desktop. The session's own is not among them, nor that of
/// another version, which makes way. One of our programs that somebody started for themselves
/// is. Those of another account that is signed in as well move only its windows.
pub fn rivals(place: &Place) -> Vec<Rival> {
    let versions = [Some(place.app.clone()), command::another_runs(place)];
    let sessions = |process: &Process| {
        versions.iter().flatten().any(|app| {
            process::is_below(&process.path, app) && !is_somebodys(process, &Parents::now(), app)
        })
    };
    process::named(&TILERS.map(|(file, _)| file))
        .into_iter()
        .filter(|process| !sessions(process) && process.watch().is_some())
        .filter(|process| process::is_here(process.id))
        .filter_map(|process| {
            let (_, name) = TILERS.iter().find(|(file, _)| *file == process.role)?;
            Some(Rival { name, process })
        })
        .collect()
}

/// The rights this process has, beside those its user's programs normally have.
#[derive(Debug, PartialEq, Eq)]
enum Standing {
    Ordinary,
    /// Whoever it is has these rights in every program: Windows' split is turned off, or this
    /// is the account named Administrator.
    AlwaysRaised,
    Raised,
    /// Windows didn't say. That must not pass for ordinary.
    Unknown,
}

fn standing(split: Option<TOKEN_ELEVATION_TYPE>, raised: Option<u32>) -> Standing {
    #[allow(non_upper_case_globals)]
    match (split, raised) {
        (Some(TokenElevationTypeFull), _) => Standing::Raised,
        (Some(TokenElevationTypeLimited), _) => Standing::Ordinary,
        (Some(TokenElevationTypeDefault), Some(0)) => Standing::Ordinary,
        (Some(TokenElevationTypeDefault), Some(_)) => Standing::AlwaysRaised,
        _ => Standing::Unknown,
    }
}

fn our_standing() -> Standing {
    let ask = |what: TOKEN_INFORMATION_CLASS| {
        // SAFETY: both answers are one number of four bytes, and the token is closed once.
        unsafe {
            let mut token: HANDLE = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let (mut answer, mut used) = (0u32, 0);
            let to = (&raw mut answer).cast();
            let size = size_of::<u32>() as u32;
            let known = GetTokenInformation(token, what, to, size, &mut used) != 0;
            CloseHandle(token);
            known.then_some(answer)
        }
    };
    let split = ask(TokenElevationType).map(|split| split as TOKEN_ELEVATION_TYPE);
    standing(split, ask(TokenElevation))
}

/// Whether this terminal ends everything started from it when it closes, and lets
/// nothing out.
fn terminal_keeps_us() -> bool {
    // SAFETY: the structure is as long as it says.
    unsafe {
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        let known = QueryInformationJobObject(
            null_mut(),
            JobObjectExtendedLimitInformation,
            (&raw mut limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            null_mut(),
        ) != 0;
        let flags = limits.BasicLimitInformation.LimitFlags;
        let out = JOB_OBJECT_LIMIT_BREAKAWAY_OK | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        known && flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0 && flags & out == 0
    }
}

/// The sudo that Omarchy's scripts would run, looked for as bash does.
fn sudo(place: &Place, settings: &Settings) -> Option<PathBuf> {
    let session = place.session(settings);
    session["PATH"]
        .split(';')
        .flat_map(|folder| ["sudo", "sudo.exe"].map(|name| Path::new(folder).join(name)))
        .find(|program| program.is_file())
}

/// Windows' build number, which no compatibility setting changes.
pub fn windows_build() -> u32 {
    // SAFETY: the structure says how long it is.
    unsafe {
        let mut version: OSVERSIONINFOW = zeroed();
        version.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        RtlGetVersion(&mut version);
        version.dwBuildNumber
    }
}

/// The first build of Windows 11.
const WINDOWS_11: u32 = 22000;

pub fn windows_is_supported() -> Result<u32, String> {
    let build = windows_build();
    if build >= WINDOWS_11 {
        return Ok(build);
    }
    Err(format!(
        "this is Windows build {build}, and Winmakase needs Windows 11 (build {WINDOWS_11} or later)"
    ))
}

/// Whether the programs are the ones that were packed. A note and no more: somebody
/// may use a Qt or a Quickshell of their own, which its licence is there for.
pub fn files(place: &Place) -> Option<Finding> {
    let changed = files::changed(&place.app)?;
    let some: Vec<&str> = changed.iter().take(5).map(String::as_str).collect();
    Some(if changed.is_empty() {
        Finding::Good("every file is as it was packed".into())
    } else {
        Finding::Note(format!(
            "{} files are not as they were packed: {}{}",
            changed.len(),
            some.join(", "),
            if changed.len() > some.len() {
                " and others"
            } else {
                ""
            }
        ))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Full,
    /// Check the program folder itself and the whole data tree. Older
    /// registrations may predate the full check in `autostart on`.
    SignIn,
    /// Full check without account names.
    Report,
}

/// Who else can change what runs as this user, or read what a session keeps.
pub fn rights(place: &Place, scope: Scope) -> Vec<Finding> {
    let named = scope != Scope::Report;
    let who = |others: &[String]| match others.len() {
        _ if named => others.join(", "),
        1 => "1 other account".into(),
        more => format!("{more} other accounts"),
    };
    let mut found = Vec::new();
    for folder in [&place.app, &place.data] {
        if !folder.exists() {
            continue;
        }
        let writers = if scope == Scope::SignIn && folder == &place.app {
            rights::others_at(folder, rights::CHANGE)
        } else {
            rights::others(folder, rights::CHANGE)
        };
        match writers {
            Ok(others) if others.is_empty() => {}
            Ok(others) => found.push(Finding::No(format!(
                "{} may change what is in {}, and that runs as you. winmakase setup takes it away from them",
                who(&others),
                folder.display()
            ))),
            Err(error) => found.push(Finding::Note(format!(
                "who may change {} can't be read: {error}",
                folder.display()
            ))),
        }
    }
    let readers = rights::others(&place.data, rights::READ).unwrap_or_default();
    if !readers.is_empty() {
        found.push(Finding::Note(format!(
            "{} may read what is in {}, such as what you copied. winmakase setup takes it away from them",
            who(&readers),
            place.data.display()
        )));
    }
    let mut leading: Vec<Finding> = Vec::new();
    let mut unnamed = 0;
    if scope != Scope::SignIn {
        for out in links::out_of(place, &place.app) {
            found.push(Finding::No(aside::leads_out(&out)));
        }
    }
    for out in links::out_of(place, &place.data) {
        if !out.who.is_empty() && !named {
            unnamed += 1;
        } else if !out.who.is_empty() {
            leading.push(Finding::Note(format!(
                "{} is a link to {}. Another account on this PC could change what this leads to",
                out.link.display(),
                out.to.display()
            )));
        }
    }
    if unnamed > 0 {
        leading.push(Finding::Note(format!(
            "{unnamed} links in the data folder lead to what another account could change"
        )));
    }
    if found.is_empty() && scope != Scope::SignIn {
        found.push(Finding::Good(
            "nobody but you and this PC's administrators can change the programs or read your settings".into(),
        ));
    }
    found.extend(leading);
    found
}

/// Our folder has rights of its own, but not the ones above it. Below a profile nobody else can
/// rename those.
pub fn above(place: &Place) -> Option<Finding> {
    let profile = std::env::var_os("USERPROFILE").and_then(|p| std::fs::canonicalize(p).ok())?;
    let is_outside = |folder: &&PathBuf| {
        std::fs::canonicalize(folder).is_ok_and(|real| !real.starts_with(&profile))
    };
    let folder = [&place.app, &place.data].into_iter().find(is_outside)?;
    Some(Finding::Note(format!(
        "{} is not in your own folder, {}. Another user of this PC who may rename a folder above it could put other programs in its place",
        folder.display(),
        std::env::var("USERPROFILE").unwrap_or_default()
    )))
}

/// Whether a terminal finds `winmakase`, when setup was asked to see to that.
pub fn terminals(place: &Place) -> Option<Finding> {
    let folder = place.data.join("bin");
    if !folder.join("winmakase.exe").exists() {
        return None;
    }
    let folder = folder.display().to_string();
    let why = match registry::is_in_path(&folder) {
        Ok(true) => {
            return Some(Finding::Good(
                "winmakase works in every new terminal".into(),
            ));
        }
        Ok(false) => "its folder isn't in your PATH".to_owned(),
        Err(why) => format!("your PATH can't be read ({why})"),
    };
    Some(Finding::Note(format!(
        "a terminal finds winmakase only by its full path, because {why}. This folder has to be in it: {folder}"
    )))
}

pub fn look(place: &Place, settings: &Settings) -> Vec<Finding> {
    use Finding::{Good, No, Note};
    let mut found = vec![Good(format!("Winmakase is in {}", place.app.display()))];

    found.push(match windows_is_supported() {
        Ok(build) => Good(format!("this is Windows 11, build {build}")),
        Err(why) => No(why),
    });
    match our_standing() {
        Standing::Ordinary => {}
        Standing::AlwaysRaised => found.push(Note("this account runs every program as administrator, so the apps opened from the menu run like that too".into())),
        Standing::Raised => found.push(No("this terminal runs as administrator, and so would every app opened from the menu. Use an ordinary one".into())),
        Standing::Unknown => found.push(No("Windows doesn't say whether this terminal runs as administrator. If it does, so would every app opened from the menu. Try a new one".into())),
    }
    if terminal_keeps_us() {
        found.push(No(
            "this terminal ends everything started from it when it closes. Use Windows Terminal"
                .into(),
        ));
    }

    // Without what setup lays out nobody could ask the bar anything, and a start would wait for
    // an answer that can't come.
    if !place.app.join(ASKS_SHELL).exists() || !git::is_there(&place.app) {
        found.push(No(format!(
            "this copy is not set up. Type this first: \"{}\" setup",
            place.app.join("winmakase.exe").display()
        )));
    }

    for setting in &settings.unknown {
        found.push(Note(if setting.starts_with("tiler = ") {
            format!("session.toml says {setting}. That choice is gone: Noren, which is our own, tiles the windows now")
        } else if setting.starts_with("super = ") {
            format!("session.toml says {setting}. That choice is gone: the Windows key is Super, and nothing else is. You can delete that line")
        } else {
            format!("session.toml says {setting}, which this version doesn't know, so it is left out")
        }));
    }

    let rivals = rivals(place);
    if rivals.is_empty() {
        found.push(Good("no other window manager is running".into()));
    }
    for rival in rivals {
        found.push(No(format!(
            "{} is running (process {}), and two window managers would fight over every window. Close it first",
            rival.name, rival.process.id
        )));
    }
    // Explorer is who gives a bar its room at the edge.
    if !desk::explorer_answers() {
        found.push(No("Windows' own taskbar isn't there, or runs with more rights than this program, and our bar gets its room from it. Try again in a moment, or restart Windows Explorer".into()));
    }
    if process::all().iter().any(|p| p.role.starts_with("kanata")) {
        found.push(Note(
            "kanata is running, and may change keys before Winmakase sees them".into(),
        ));
    }
    for font in desk::FONTS {
        if !desk::has_font(font.family) {
            found.push(Note(format!(
                "the font {} is not installed: {}",
                font.family, font.without
            )));
        }
    }
    found.push(match sudo(place, settings) {
        // Ours refuses. Windows' own would ask for an administrator in the middle of a menu.
        Some(program) if process::is_below(&program, &place.app) => {
            Good("a script that asks for sudo gets Winmakase's own, which refuses".into())
        }
        Some(program) => Note(format!(
            "a script that asks for sudo gets {}, which can ask for administrator rights",
            program.display()
        )),
        None => Good("a script that asks for sudo finds none".into()),
    });
    if settings.taskbar == Theirs::Hide {
        found.push(Good(
            "the Windows taskbar will be hidden, and come back with stop".into(),
        ));
    }
    if let Some(why) = taskbar::covers_the_dock(settings.taskbar) {
        found.push(Note(why.into()));
    }
    found.push(Good(format!(
        "reserved at the left, top, right and bottom edges now: {}",
        desk::say_edges(&desk::screens())
    )));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_windows_does_not_say_is_not_taken_for_ordinary() {
        // Windows' own numbers for "not split", "with all rights" and "without them".
        let (whole, full, limited) = (Some(1), Some(2), Some(3));
        assert_eq!(standing(limited, Some(0)), Standing::Ordinary);
        assert_eq!(standing(whole, Some(0)), Standing::Ordinary);
        assert_eq!(standing(full, Some(1)), Standing::Raised);
        assert_eq!(standing(full, None), Standing::Raised);
        assert_eq!(standing(whole, Some(1)), Standing::AlwaysRaised);
        for (split, raised) in [
            (None, None),
            (None, Some(0)),
            (whole, None),
            (Some(9), Some(0)),
        ] {
            assert_eq!(standing(split, raised), Standing::Unknown);
        }
        assert_ne!(our_standing(), Standing::Unknown);
    }
}
