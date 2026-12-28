//! Talking to the running shell and to the Hyprland server over their pipes.
//!
//! On Linux these are unix sockets in `XDG_RUNTIME_DIR`. The Quickshell port
//! gives each one a named pipe called after the socket's own path.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::process::Stdio;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;
use windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
use windows_sys::Win32::System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW};

use crate::{account, md5, session};

const FIELD: char = '\u{1f}';
const RECORD: char = '\u{1e}';

#[derive(Debug, PartialEq, Eq)]
pub enum CallError {
    /// No shell is serving this config on this display.
    NotRunning,
    /// The request went out and no whole answer came back. The call may have
    /// run, so nobody retries it.
    NotResponding,
    /// The shell has no such target or function, or it takes other arguments.
    Refused(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning => f.write_str("omarchy-shell is not running"),
            Self::NotResponding => f.write_str("omarchy-shell is not responding"),
            Self::Refused(why) => f.write_str(why),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Reply {
    Ran(String),
    Skipped,
}

fn pipe_path(socket: &str) -> String {
    format!(r"\\.\pipe\{socket}")
}

/// The shell names its socket after the config it runs and the display it is on.
fn shell_socket(runtime: &str, omarchy: &str, display: &str) -> String {
    let id = md5::hex(format!("{omarchy}/shell\n{display}").as_bytes());
    format!("{runtime}/omarchy-shell-{}.sock", &id[..16])
}

/// Whoever comes first gets a pipe's name, and the names are known. So another account on
/// this PC could wait there, and would be told what is pasted and asked for.
fn of_this_account(pipe: File, path: &str) -> io::Result<File> {
    if account::is_ours(&pipe)? {
        return Ok(pipe);
    }
    let error = format!("{path} belongs to another account of this PC");
    eprintln!("{error}");
    Err(io::Error::new(io::ErrorKind::PermissionDenied, error))
}

fn connect(path: &str, deadline: Instant) -> io::Result<File> {
    loop {
        let opened = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(path);
        match opened {
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(error);
                }
                let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
                // SAFETY: `wide` is a NUL-terminated string that outlives the call.
                unsafe { WaitNamedPipeW(wide.as_ptr(), left.as_millis().max(1) as u32) };
            }
            other => return other.and_then(|pipe| of_this_account(pipe, path)),
        }
    }
}

fn parse_reply(bytes: &[u8]) -> Option<Reply> {
    // An answer counts only once its record separator arrived: a reply cut off
    // partway must not pass for the whole of it.
    let end = bytes.iter().rposition(|byte| *byte == RECORD as u8)?;
    let text = String::from_utf8_lossy(&bytes[..end]).into_owned();
    if text == "SKIP" {
        return Some(Reply::Skipped);
    }
    let output = text.strip_prefix("OK")?.strip_prefix(FIELD)?;
    Some(Reply::Ran(output.trim_end_matches('\n').to_owned()))
}

fn exchange(mut pipe: File, request: &str) -> Option<Reply> {
    pipe.write_all(request.as_bytes()).ok()?;
    let mut received = Vec::new();
    let mut chunk = [0_u8; 16 * 1024];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) | Err(_) => return parse_reply(&received),
            Ok(count) => {
                received.extend_from_slice(&chunk[..count]);
                if received.last() == Some(&(RECORD as u8)) {
                    return parse_reply(&received);
                }
            }
        }
    }
}

/// How long to wait for the shell: `OMARCHY_SHELL_IPC_TIMEOUT`, else two seconds.
fn timeout() -> Duration {
    std::env::var("OMARCHY_SHELL_IPC_TIMEOUT")
        .ok()
        .and_then(|value| value.trim_end_matches('s').parse::<f64>().ok())
        .filter(|seconds| *seconds > 0.0 && seconds.is_finite())
        .map_or(Duration::from_secs(2), Duration::from_secs_f64)
}

/// Run `function` on `target` in the shell and return what it printed.
pub fn call(args: &[&str]) -> Result<String, CallError> {
    call_within(args, timeout())
}

pub fn call_within(args: &[&str], limit: Duration) -> Result<String, CallError> {
    let (Some(omarchy), Some(runtime)) = (session::omarchy_path(), session::runtime_dir()) else {
        return Err(CallError::NotRunning);
    };
    let display = session::display().ok_or(CallError::NotRunning)?;

    let mut words = args.to_vec();
    if let ["shell", "summon" | "toggle", _] = args {
        words.push("{}");
    }
    if words.iter().any(|word| word.contains([FIELD, RECORD])) {
        return through_qs(&omarchy, &words);
    }
    let mut request = words.join("\u{1f}");
    request.push(RECORD);

    let path = pipe_path(&shell_socket(&runtime, &omarchy, &display));
    let deadline = Instant::now() + limit;
    let Ok(pipe) = connect(&path, deadline) else {
        return Err(CallError::NotRunning);
    };
    // A pipe read cannot be given a time limit, so a thread waits on it and this
    // one waits on the thread. The process ends with the call either way.
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(exchange(pipe, &request)));
    match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Some(Reply::Ran(output))) => Ok(output),
        Ok(Some(Reply::Skipped)) => through_qs(&omarchy, &words),
        Ok(None) | Err(_) => Err(CallError::NotResponding),
    }
}

/// The process that runs the shell of this session.
pub fn shell_process() -> Option<u32> {
    let (runtime, omarchy) = (session::runtime_dir()?, session::omarchy_path()?);
    let path = pipe_path(&shell_socket(&runtime, &omarchy, &session::display()?));
    let pipe = connect(&path, Instant::now() + Duration::from_secs(1)).ok()?;
    let mut id = 0;
    // SAFETY: the pipe is open for as long as the call takes, and the number is ours.
    let known = unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut id) };
    (known != 0).then_some(id)
}

/// Call the shell and drop the answer, whatever it was.
pub fn call_quietly(args: &[&str]) {
    let _ = call(args);
}

/// The shell ran nothing over its socket. `qs ipc` says exactly why, or makes
/// the call the socket could not carry.
fn through_qs(omarchy: &str, args: &[&str]) -> Result<String, CallError> {
    let output = winmakase_start::quiet("qs")
        .args(["ipc", "-n", "-p", &format!("{omarchy}/shell"), "call", "--"])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(output) = output else {
        return Err(CallError::Refused("Target or function not found.".into()));
    };
    let text = String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned();
    if !output.status.success() {
        return Err(CallError::NotRunning);
    }
    said_by_qs(text)
}

/// What `qs ipc call` printed. It ends with 0 whatever became of the call, so its words count.
fn said_by_qs(text: String) -> Result<String, CallError> {
    // A line of its log, and no answer: the connection broke after the request went out.
    if text.contains("quickshell.ipc") {
        return Err(CallError::NotResponding);
    }
    let refused = ["Target not found.", "Function not found."].contains(&text.as_str())
        || text.starts_with("Too few arguments provided")
        || text.starts_with("Too many arguments provided");
    if refused {
        Err(CallError::Refused(text))
    } else if text.starts_with("Not ready to accept queries yet") {
        Err(CallError::Refused("omarchy-shell is not ready".into()))
    } else {
        Ok(text)
    }
}

/// One of the Hyprland server's two sockets: it answers on one and tells what happens on the other.
fn hyprland_socket(name: &str, limit: Duration) -> io::Result<File> {
    let missing = || io::Error::new(io::ErrorKind::NotFound, "no Hyprland session");
    let runtime = session::runtime_dir().ok_or_else(missing)?;
    let instance = session::hyprland_instance().ok_or_else(missing)?;
    let path = pipe_path(&format!("{runtime}/hypr/{instance}/{name}"));
    connect(&path, Instant::now() + limit)
}

/// The Hyprland server's events, a line each, from now until it ends. A new listener is told
/// something at once, so whoever has had one line misses nothing that comes after it.
pub fn hyprland_events() -> io::Result<mpsc::Receiver<String>> {
    let pipe = hyprland_socket(".socket2.sock", Duration::from_secs(1))?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    Ok(receiver)
}

/// Ask the Hyprland server something. It answers and closes the connection.
pub fn hyprland(request: &str) -> io::Result<String> {
    let limit = Duration::from_secs(1);
    let mut pipe = hyprland_socket(".socket.sock", limit)?;
    let request = request.to_owned();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let answer = pipe.write_all(request.as_bytes()).map(|()| {
            let mut answer = Vec::new();
            // The server hanging up is how an answer ends, so it is no error.
            let _ = pipe.read_to_end(&mut answer);
            String::from_utf8_lossy(&answer).into_owned()
        });
        sender.send(answer)
    });
    receiver
        .recv_timeout(limit)
        .unwrap_or_else(|_| Err(io::Error::from(io::ErrorKind::TimedOut)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_is_the_one_the_shell_opened() {
        // Read off the pipe list while Omarchy's shell ran in the Sandbox.
        assert_eq!(
            shell_socket("/t/run", "/t/omarchy", "wayland-1"),
            "/t/run/omarchy-shell-dabb2449d83e6080.sock"
        );
    }

    #[test]
    fn only_a_pipe_of_this_account_is_talked_to() {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::CreateNamedPipeW;

        let path = pipe_path(&format!("winmakase-test-{}", std::process::id()));
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends in a zero, and there are no rights to pass on.
        let served = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                0,
                1,
                64,
                64,
                0,
                std::ptr::null(),
            )
        };
        assert_ne!(served, INVALID_HANDLE_VALUE);
        let ours = connect(&path, Instant::now() + Duration::from_secs(1));
        assert!(ours.is_ok(), "{ours:?}");
        // SAFETY: it is open.
        unsafe { CloseHandle(served) };

        // Windows' own workstation service, which everybody may ask.
        let theirs = connect(
            &pipe_path("wkssvc"),
            Instant::now() + Duration::from_secs(1),
        );
        let error = theirs.unwrap_err().to_string();
        assert!(
            error.ends_with("belongs to another account of this PC"),
            "{error}"
        );
    }

    #[test]
    fn an_error_that_qs_prints_is_no_answer() {
        // Read off "qs ipc call" while the shell started. It has colours in a pipe too.
        let lost = "\x1b[31m ERROR\x1b[97m quickshell.ipc\x1b[0m: Error occurred while waiting for response.";
        assert_eq!(said_by_qs(lost.into()), Err(CallError::NotResponding));
        let refused = "Target not found.";
        assert_eq!(
            said_by_qs(refused.into()),
            Err(CallError::Refused(refused.into()))
        );
        assert_eq!(said_by_qs("ok".into()), Ok("ok".into()));
        // A function that gives nothing back, such as themeTransition.
        assert_eq!(said_by_qs(String::new()), Ok(String::new()));
    }

    #[test]
    fn a_reply_counts_only_when_it_is_whole() {
        let ran = |text: &str| Some(Reply::Ran(text.to_owned()));
        assert_eq!(parse_reply(b"OK\x1fok\n\x1e"), ran("ok"));
        assert_eq!(parse_reply(b"OK\x1f\x1e"), ran(""));
        assert_eq!(parse_reply(b"SKIP\x1e"), Some(Reply::Skipped));
        assert_eq!(parse_reply(b"OK\x1fhalf an ans"), None);
        assert_eq!(parse_reply(b""), None);
    }
}
