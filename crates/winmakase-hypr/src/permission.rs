//! Explorer flashes a taskbar button for a background permission request.
//! Offer that same choice on a card. Windows alone shows and answers the dialog.

use noren_win::permission::Question;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::{OnceLock, mpsc};
use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
use windows_sys::Win32::Foundation::UNICODE_STRING;
use windows_sys::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, SwitchToThisWindow};
use winmakase_hypr::{log, native};
use winmakase_start::quiet;

const SUMMARY: &str = "Windows asks for your permission";

fn consent(folder: &str, program: &str) -> bool {
    !folder.is_empty() && program.eq_ignore_ascii_case(&format!(r"{folder}\consent.exe"))
}

/// Windows may refuse to open a SYSTEM process. Ask for its image name by
/// number instead. Windows returns a device path, without a drive letter.
fn image(pid: u32) -> Option<String> {
    const PROCESS_ID_INFORMATION: i32 = 88;
    #[repr(C)]
    struct Image {
        pid: usize,
        name: UNICODE_STRING,
    }
    let mut text = [0u16; 1024];
    let mut image = Image {
        pid: pid as usize,
        name: UNICODE_STRING {
            Length: 0,
            MaximumLength: size_of_val(&text) as u16,
            Buffer: text.as_mut_ptr(),
        },
    };
    // SAFETY: both buffers live through the call, with their sizes in bytes.
    let status = unsafe {
        NtQuerySystemInformation(
            PROCESS_ID_INFORMATION,
            (&raw mut image).cast(),
            size_of::<Image>() as u32,
            null_mut(),
        )
    };
    let len = usize::from(image.name.Length);
    if status < 0 || len == 0 || !len.is_multiple_of(2) {
        return None;
    }
    String::from_utf16(text.get(..len / 2)?).ok()
}

fn system_folder() -> Option<String> {
    let mut folder = [0u16; 260];
    // SAFETY: the buffer goes with its length. A larger result means it didn't fit.
    let n = unsafe { GetSystemDirectoryW(folder.as_mut_ptr(), folder.len() as u32) } as usize;
    if n < 3 || n >= folder.len() {
        return None;
    }
    let path = String::from_utf16(&folder[..n]).ok()?;
    let (drive, rest) = path.split_once(':')?;
    let drive = native::wide(&format!("{drive}:"));
    let mut targets = [0u16; 1024];
    // SAFETY: the drive name is terminated. The first mapping is the current one.
    let used =
        unsafe { QueryDosDeviceW(drive.as_ptr(), targets.as_mut_ptr(), targets.len() as u32) };
    (used > 0).then(|| native::narrow(&targets) + rest)
}

fn windows_own(q: Question) -> bool {
    let Some(folder) = system_folder() else {
        return false;
    };
    image(q.process).is_some_and(|path| consent(&folder, &path))
}

fn identity(q: Question) -> String {
    format!("{}:{}:{}", q.window, q.process, q.thread)
}

fn question(id: &str) -> Option<Question> {
    let (window, rest) = id.split_once(':')?;
    let (process, thread) = rest.split_once(':')?;
    Some(Question {
        window: window.parse().ok()?,
        process: process.parse().ok()?,
        thread: thread.parse().ok()?,
    })
}

/// Only the card's action calls this. In particular a history entry must
/// still refer to the same minimized window, even after a shell restart.
pub fn activate(id: &str) -> bool {
    let Some(q) = question(id) else { return false };
    if !windows_own(q) || !q.waiting() {
        return false;
    }
    // SAFETY: both calls take a window handle. A stale one fails. Giving it
    // the foreground alone left it minimized on Windows 11.
    unsafe {
        SetForegroundWindow(q.window as _);
        if q.waiting() {
            SwitchToThisWindow(q.window as _, 1);
        }
    }
    true
}

fn body(title: &str) -> String {
    // Keep Windows' own wording on other locales. The title never becomes
    // an action, markup, a command line to parse, or part of our log.
    title
        .strip_suffix(" is requesting your permission")
        .unwrap_or(title)
        .chars()
        .filter(|&c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

fn card(exe: &Path, now: Option<Question>) -> bool {
    let Some(app) = exe.parent().and_then(Path::parent) else {
        return false;
    };
    let cmds = app.join("cmds");
    let mut command = if let Some(q) = now {
        if !windows_own(q) {
            log::warn("permission card skipped: cannot verify the Windows program");
            return false;
        }
        let Some(title) = q.title() else {
            return false;
        };
        let mut send = quiet(cmds.join("omarchy-notification-send.exe"));
        send.args(["--sticky", "--body-text", &body(&title), SUMMARY, "--exec"])
            .arg(winmakase_paths::to_posix(&exe.to_string_lossy()))
            .args(["--show-permission", &identity(q)]);
        send
    } else {
        let mut dismiss = quiet(cmds.join("omarchy-notification-dismiss.exe"));
        dismiss.arg(SUMMARY);
        dismiss
    };
    command.output().is_ok_and(|out| out.status.success())
}

/// One worker, only if a request comes. A slow shell must see a dismissal
/// after the send it belongs to, never before.
pub fn changed(now: Option<Question>) {
    static WORK: OnceLock<mpsc::Sender<Option<Question>>> = OnceLock::new();
    let work = WORK.get_or_init(|| {
        let (send, receive) = mpsc::channel::<Option<Question>>();
        std::thread::spawn(move || {
            let Ok(exe) = std::env::current_exe() else {
                return;
            };
            let mut shown = false;
            for next in receive {
                if shown {
                    card(&exe, None);
                }
                shown = next.is_some() && card(&exe, next);
            }
        });
        send
    });
    let _ = work.send(now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identically_named_program_elsewhere_is_not_windows() {
        let folder = r"\Device\HarddiskVolume2\Windows\System32";
        let image = r"\Device\HarddiskVolume2\WINDOWS\system32\consent.exe";
        assert!(consent(folder, image));
        for other in [
            "",
            "consent.exe",
            r"D:\Temp\consent.exe",
            r"D:\Windows\System32\other.exe",
            r"\Device\HarddiskVolume3\Windows\System32\consent.exe",
        ] {
            assert!(!consent(folder, other));
        }
    }

    #[test]
    fn the_process_query_returns_a_device_path_without_opening_the_process() {
        let path = image(std::process::id()).expect("our own image");
        assert!(path.starts_with(r"\Device\"));
        let exe = std::env::current_exe().unwrap();
        assert_eq!(Path::new(&path).file_name(), exe.file_name());
        assert!(system_folder().unwrap().starts_with(r"\Device\"));
    }

    #[test]
    fn only_the_identity_goes_in_the_action() {
        let q = Question {
            window: 10,
            process: 20,
            thread: 30,
        };
        assert!(question(&identity(q)) == Some(q));
        assert!(question("10:20:30 --exec").is_none());
        assert_eq!(
            body("tool\u{202e}.msi is requesting your permission"),
            "tool.msi"
        );
        assert_eq!(body("andere Sprache"), "andere Sprache");
    }
}
