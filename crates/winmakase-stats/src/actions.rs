//! What OmaStats' panel can do with a program: close its windows, or end it.
//!
//! The plugin comes with `process-actions.py`, which asks Hyprland and Linux. This one
//! takes the same words and answers in the same form.
//!
//!     list <name>              the programs of that name, their windows, and which may end
//!     apply <name> <targets>   [[id, start, window], ...] closes, [[id, start], ...] ends
//!
//! Linux can ask a program without a window to end. Windows can't, it only stops it on the
//! spot, as the Task Manager does. So this ends less than the original: nothing that has a
//! window, seen or not, nothing from Windows' own folder, and nothing that the session is
//! made of. A program with windows is only ever asked to close them.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, IsProcessCritical, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetWindow,
    GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    SC_CLOSE, WM_SYSCOMMAND, WS_CAPTION, WS_EX_TOOLWINDOW,
};
use windows_sys::core::BOOL;

use crate::process::{self, Process};

const MOST: usize = 128;
const LONGEST_REQUEST: usize = 16 * 1024;

/// How the names of the session's own programs begin, wherever they are.
const OURS: &[&str] = &["winmakase", "noren", "quickshell", "hypr", "omarchy"];

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by us, and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn open(id: u32, rights: u32) -> Option<Handle> {
    // SAFETY: takes no pointers.
    let handle = unsafe { OpenProcess(rights, 0, id) };
    (!handle.is_null()).then_some(Handle(handle))
}

fn started(process: &Handle) -> Option<i64> {
    let [mut born, mut died, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: the out-pointers are valid.
    let known = unsafe { GetProcessTimes(process.0, &mut born, &mut died, &mut kernel, &mut user) };
    (known != 0).then(|| i64::from(born.dwHighDateTime) << 32 | i64::from(born.dwLowDateTime))
}

fn path(process: &Handle) -> Option<String> {
    let mut path = vec![0_u16; 32768];
    let mut length = path.len() as u32;
    // SAFETY: the buffer is as long as Windows is told.
    let known = unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut length) };
    (known != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
}

/// Who a program runs as, in Windows' own form.
fn user(process: HANDLE) -> Option<Vec<u64>> {
    let mut token = std::ptr::null_mut();
    // SAFETY: the out-pointer is valid.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = Handle(token);
    let mut answer = vec![0_u64; 64];
    let mut length = 0;
    // SAFETY: the buffer is as long as Windows is told, and aligned.
    let known = unsafe {
        let room = size_of_val(&answer[..]) as u32;
        GetTokenInformation(
            token.0,
            TokenUser,
            answer.as_mut_ptr().cast(),
            room,
            &mut length,
        )
    };
    (known != 0).then_some(answer)
}

fn same_user(one: &[u64], other: &[u64]) -> bool {
    // SAFETY: both were filled by Windows, begin with this struct and hold what it points to.
    unsafe {
        let sid = |answer: &[u64]| (*answer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        EqualSid(sid(one), sid(other)) != 0
    }
}

/// What may not be touched, whatever the panel asks.
struct Guard {
    user: Vec<u64>,
    session: u32,
    /// This program and those that started it.
    line: HashSet<u32>,
    /// Folders in small letters, with a `\` at the end.
    folders: Vec<String>,
    names: &'static [&'static str],
}

fn folder(path: &Path) -> String {
    let path = path.to_string_lossy().to_lowercase().replace('/', "\\");
    path.trim_end_matches('\\').to_owned() + "\\"
}

impl Guard {
    fn new(all: &[Process]) -> Option<Self> {
        let this = std::process::id();
        let by_id: HashMap<u32, &Process> = all.iter().map(|one| (one.id, one)).collect();
        let mut line = HashSet::from([this]);
        let mut at = by_id.get(&this)?;
        while let Some(parent) = by_id.get(&at.parent) {
            // Windows gives a number again when its program is gone.
            if parent.started > at.started || !line.insert(parent.id) {
                break;
            }
            at = parent;
        }
        let mut windows = [0_u16; 260];
        // SAFETY: the buffer is as long as Windows is told.
        let length = unsafe { GetSystemWindowsDirectoryW(windows.as_mut_ptr(), 260) } as usize;
        let windows = String::from_utf16_lossy(windows.get(..length).filter(|_| length > 0)?);
        let exe = std::env::current_exe().ok()?;
        let beside = exe.parent()?;
        // All of Winmakase, if this is in it: the folder that has Omarchy in it.
        let whole = beside
            .ancestors()
            .find(|folder| folder.join("omarchy/shell/shell.qml").is_file());
        Some(Self {
            // SAFETY: this needs no closing.
            user: user(unsafe { GetCurrentProcess() })?,
            session: by_id[&this].session,
            line,
            folders: vec![folder(Path::new(&windows)), folder(whole.unwrap_or(beside))],
            names: OURS,
        })
    }

    fn allows(&self, id: u32, session: u32, process: &Handle) -> bool {
        let mut critical: BOOL = 1;
        // SAFETY: the out-pointer is valid. If it fails it stays critical.
        let told = unsafe { IsProcessCritical(process.0, &mut critical) } != 0;
        let theirs = user(process.0);
        id > 4
            && session == self.session
            && !self.line.contains(&id)
            && told
            && critical == 0
            && theirs.is_some_and(|theirs| same_user(&self.user, &theirs))
            && path(process).is_some_and(|path| !self.keeps(&path))
    }

    /// Whether a program stays because of what it is.
    fn keeps(&self, path: &str) -> bool {
        let path = path.to_lowercase();
        let name = path.rsplit('\\').next().unwrap_or(&path);
        self.folders.iter().any(|folder| path.starts_with(folder))
            || self.names.iter().any(|ours| name.starts_with(ours))
    }
}

struct Window {
    handle: HWND,
    process: u32,
    title: String,
    /// One that people see as a window of the program.
    shown: bool,
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the vector of whoever asks, which waits meanwhile.
    unsafe { (*(list as *mut Vec<HWND>)).push(window) };
    1
}

fn owner(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: the out-pointer is valid, and a window that is gone gives 0.
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process
}

fn class(window: HWND) -> String {
    let mut name = [0_u16; 256];
    // SAFETY: the buffer is as long as Windows is told.
    unsafe { GetClassNameW(window, name.as_mut_ptr(), 256) };
    crate::text(&name)
}

/// An app from the Store has its window in a frame that belongs to another program.
fn inside(frame: HWND) -> Option<u32> {
    let mut children: Vec<HWND> = Vec::new();
    // SAFETY: the vector outlives the call.
    unsafe { EnumChildWindows(frame, Some(collect), (&raw mut children) as LPARAM) };
    let core = children
        .into_iter()
        .find(|child| class(*child) == "Windows.UI.Core.CoreWindow")?;
    Some(owner(core))
}

fn title(window: HWND) -> String {
    let mut text = [0_u16; 161];
    // SAFETY: the buffer is as long as Windows is told.
    unsafe { GetWindowTextW(window, text.as_mut_ptr(), 161) };
    let hidden = |letter: char| {
        letter.is_control() || matches!(letter, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let text = crate::text(&text).replace(hidden, " ");
    text.trim().to_owned()
}

/// Every window that stands for a program: those that can be seen, and those that are only
/// hidden, such as that of a program beside the clock.
fn windows() -> Option<Vec<Window>> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the vector outlives the call.
    if unsafe { EnumWindows(Some(collect), (&raw mut all) as LPARAM) } == 0 {
        return None;
    }
    let found = all.into_iter().filter_map(|window| {
        // SAFETY: these take a window that may be gone, and then say 0.
        let (visible, style, more, owned) = unsafe {
            (
                IsWindowVisible(window) != 0,
                GetWindowLongW(window, GWL_STYLE) as u32,
                GetWindowLongW(window, GWL_EXSTYLE) as u32,
                !GetWindow(window, GW_OWNER).is_null(),
            )
        };
        let title = title(window);
        let framed = style & WS_CAPTION == WS_CAPTION && !title.is_empty();
        let process = if class(window) == "ApplicationFrameWindow" {
            inside(window).unwrap_or_else(|| owner(window))
        } else {
            owner(window)
        };
        (visible || framed).then_some(Window {
            handle: window,
            process,
            shown: visible && !owned && more & WS_EX_TOOLWINDOW == 0 && !title.is_empty(),
            title,
        })
    });
    Some(found.collect())
}

fn list(group: &str, guard: &dyn Fn(&[Process]) -> Option<Guard>) -> Value {
    let all = process::all_now();
    let guard = guard(&all);
    let windows = windows();
    let mut group: Vec<&Process> = all.iter().filter(|one| one.name == group).collect();
    group.sort_by_key(|one| (std::cmp::Reverse(one.memory), one.id));
    let mut truncated = group.len() > MOST;
    let mut room = MOST;
    let members = group.iter().take(MOST).map(|one| {
        let handle = open(one.id, PROCESS_QUERY_LIMITED_INFORMATION);
        let allowed = guard.as_ref().zip(handle).is_some_and(|(guard, handle)| {
            started(&handle) == Some(one.started) && guard.allows(one.id, one.session, &handle)
        });
        let own = windows.iter().flatten().filter(|window| window.process == one.id);
        let own: Vec<&Window> = own.filter(|_| allowed).collect();
        let shown = own.iter().filter(|window| window.shown);
        let shown: Vec<Value> = shown
            .map(|window| json!({ "id": format!("{:x}", window.handle as usize), "title": window.title }))
            .collect();
        truncated |= shown.len() > room;
        let shown = &shown[..shown.len().min(room)];
        room -= shown.len();
        json!({
            "pid": one.id,
            "start": one.started.to_string(),
            "mem": one.memory,
            "canTerminate": allowed && windows.is_some() && own.is_empty(),
            "windows": shown,
        })
    });
    let members: Vec<Value> = members.collect();
    json!({
        "status": "ok",
        "windowsAvailable": windows.is_some(),
        "truncated": truncated,
        "members": members,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    id: u32,
    started: i64,
    window: Option<usize>,
}

/// None for anything that the panel wouldn't write.
fn targets(text: &str) -> Option<Vec<Target>> {
    if text.len() > LONGEST_REQUEST {
        return None;
    }
    let mut found: Vec<Target> = Vec::new();
    for one in serde_json::from_str::<Vec<Vec<Value>>>(text).ok()? {
        let (id, started, window) = match &one[..] {
            [id, started] => (id, started, None),
            [id, started, window] => (id, started, Some(window.as_str()?)),
            _ => return None,
        };
        let digits =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        let target = Target {
            id: u32::try_from(id.as_u64()?).ok()?,
            started: started.as_str().filter(|text| digits(text))?.parse().ok()?,
            window: match window {
                Some(window) => {
                    let window = Some(window).filter(|text| digits(text))?;
                    Some(
                        usize::from_str_radix(window, 16)
                            .ok()
                            .filter(|window| *window != 0)?,
                    )
                }
                None => None,
            },
        };
        // One program is one thing: it ends, or some of its windows close.
        let differs = |other: &Target| {
            other.id == target.id
                && (other.started != target.started
                    || other.window.is_some() != target.window.is_some()
                    || other == &target)
        };
        if found.iter().any(differs) {
            return None;
        }
        found.push(target);
    }
    // Windows close first.
    found.sort_by_key(|target| target.window.is_none());
    (!found.is_empty() && found.len() <= 2 * MOST).then_some(found)
}

fn apply_one(group: &str, target: &Target, all: &[Process], guard: &Guard) -> Option<()> {
    let known = all
        .iter()
        .find(|one| one.id == target.id && one.name == group)?;
    // Who it is, and to end it where that was asked. Nothing more, as it isn't ours.
    let ends = if target.window.is_none() {
        PROCESS_TERMINATE
    } else {
        0
    };
    // From here on the number can't go to another program.
    let handle = open(target.id, PROCESS_QUERY_LIMITED_INFORMATION | ends)?;
    // One that has ended meanwhile isn't allowed: Windows has no path for it any more.
    if started(&handle)? != target.started || !guard.allows(target.id, known.session, &handle) {
        return None;
    }
    // Looked at anew for each: a window can have come since the panel asked.
    let windows = windows()?;
    let mut own = windows.iter().filter(|window| window.process == target.id);
    let done = match target.window {
        Some(window) => {
            let window = own.find(|own| own.shown && own.handle as usize == window)?;
            // What its own button sends. A bare WM_CLOSE some programs take for the Task
            // Manager's, and then they don't ask whether to save.
            // SAFETY: no pointers go along.
            unsafe { PostMessageW(window.handle, WM_SYSCOMMAND, SC_CLOSE as usize, 0) }
        }
        None if own.next().is_some() => return None,
        // SAFETY: the handle is open.
        None => unsafe { TerminateProcess(handle.0, 1) },
    };
    (done != 0).then_some(())
}

fn apply(group: &str, targets: &[Target], guard: &dyn Fn(&[Process]) -> Option<Guard>) -> Value {
    let all = process::all_now();
    let guard = guard(&all);
    let done = targets.iter().filter(|target| {
        let guard = guard.as_ref();
        guard
            .and_then(|guard| apply_one(group, target, &all, guard))
            .is_some()
    });
    let sent = done.count();
    json!({
        "status": if sent > 0 { "sent" } else { "skipped" },
        "sent": sent,
        "skipped": targets.len() - sent,
    })
}

fn answer(args: &[String], guard: &dyn Fn(&[Process]) -> Option<Guard>) -> Value {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let answer = match args[..] {
        ["list", group] if !group.is_empty() => Some(list(group, guard)),
        ["apply", group, wanted] => targets(wanted).map(|targets| apply(group, &targets, guard)),
        _ => None,
    };
    answer.unwrap_or_else(|| json!({ "status": "failed" }))
}

/// `omastats-process-actions list <name>` and `apply <name> <targets>`
pub fn run(args: &[String]) -> Result<i32, String> {
    println!("{}", answer(args, &Guard::new));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Stdio};

    use super::*;

    /// Not a test: the program that the test below ends.
    #[test]
    #[ignore = "only waits"]
    fn waits() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }

    fn another() -> Child {
        winmakase_start::quiet(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "actions::tests::waits"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn it_ends_the_program_that_was_shown_and_no_other() {
        let mut child = another();
        let this = std::env::current_exe().unwrap();
        let name = this.file_stem().unwrap().to_str().unwrap().to_owned();
        let ask = |words: &[&str], guard: &dyn Fn(&[Process]) -> Option<Guard>| {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            answer(&words, guard)
        };
        // As if this test were no part of Winmakase, as its child then isn't either.
        let elsewhere = |all: &[Process]| {
            let mut guard = Guard::new(all)?;
            guard.folders.truncate(1);
            guard.names = &[];
            Some(guard)
        };
        let member = |id: u32, guard: &dyn Fn(&[Process]) -> Option<Guard>| {
            let told = ask(&["list", &name], guard);
            let members = told["members"].as_array().unwrap().clone();
            members.into_iter().find(|one| one["pid"] == id).unwrap()
        };
        let own = member(child.id(), &elsewhere);
        assert_eq!(own["canTerminate"], true);
        assert_eq!(member(child.id(), &Guard::new)["canTerminate"], false);
        // Not whoever asks.
        let asks = member(std::process::id(), &elsewhere);
        assert_eq!(asks["canTerminate"], false);

        let start: i64 = own["start"].as_str().unwrap().parse().unwrap();
        let target = |id: u32, start: i64| json!([[id, start.to_string()]]).to_string();
        let skipped = json!({ "status": "skipped", "sent": 0, "skipped": 1 });
        let right = target(child.id(), start);
        for (group, target) in [
            // The number now belongs to another program.
            (name.as_str(), target(child.id(), start - 1)),
            ("another", right.clone()),
            (
                &name,
                target(
                    std::process::id(),
                    asks["start"].as_str().unwrap().parse().unwrap(),
                ),
            ),
        ] {
            assert_eq!(ask(&["apply", group, &target], &elsewhere), skipped);
        }
        assert_eq!(ask(&["apply", &name, &right], &Guard::new), skipped);
        assert!(child.try_wait().unwrap().is_none());

        let sent = json!({ "status": "sent", "sent": 1, "skipped": 0 });
        let before = process::all_now();
        assert_eq!(ask(&["apply", &name, &right], &elsewhere), sent);
        assert_eq!(child.wait().unwrap().code(), Some(1));
        // One that ended after the list was read. Its number is still taken, by `child`.
        let gone = targets(&right).unwrap()[0];
        let guard = elsewhere(&before).unwrap();
        assert_eq!(apply_one(&name, &gone, &before, &guard), None);
    }

    #[test]
    fn what_the_session_and_windows_are_made_of_stays() {
        let guard = Guard {
            user: Vec::new(),
            session: 1,
            line: HashSet::new(),
            folders: vec![
                folder(Path::new(r"C:\Windows")),
                folder(Path::new("D:/Apps/Winmakase")),
            ],
            names: OURS,
        };
        assert!(guard.keeps(r"C:\WINDOWS\System32\svchost.exe"));
        assert!(guard.keeps(r"D:\apps\winmakase\bin\python3.exe"));
        assert!(guard.keeps(r"E:\somewhere\Quickshell.exe"));
        assert!(!guard.keeps(r"C:\Windows Apps\editor.exe"));
        assert!(!guard.keeps(r"C:\Python\python3.exe"));
    }

    #[test]
    fn a_request_that_the_panel_would_not_write_does_nothing() {
        let window = |window| Target {
            id: 7,
            started: 99,
            window,
        };
        let both = r#"[[8,"5"],[7,"99","1f"],[7,"99","20"]]"#;
        let found = targets(both).unwrap();
        assert_eq!(found[..2], [window(Some(0x1f)), window(Some(0x20))]);
        assert_eq!(found[2].window, None);
        for wrong in [
            "",
            "[]",
            r#"[[7,99]]"#,
            r#"[["7","99"]]"#,
            r#"[[7,"99",""]]"#,
            r#"[[7,"99","0"]]"#,
            r#"[[7,"99"],[7,"99"]]"#,
            r#"[[7,"99"],[7,"98"]]"#,
            r#"[[7,"99"],[7,"99","1f"]]"#,
            r#"[[-7,"99"]]"#,
        ] {
            assert_eq!(targets(wrong), None, "{wrong}");
        }
    }
}
