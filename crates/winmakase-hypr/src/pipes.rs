//! Hyprland's two sockets, as named pipes: one takes a request and answers it, the
//! other sends every event to whoever listens.

use crate::log;
use crate::native::wide;
use crate::press::{self, Count, Press, Step};
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::ptr::null_mut;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use winmakase_profile::{Cause, Span, cause};

const BUFFER: u32 = 1 << 20;
/// A listener this far behind has stopped listening.
const BACKLOG: usize = 1024;

/// Instances of the request pipe free at any time. A client that finds none waits,
/// and Qt makes the whole shell wait with it, for up to five seconds.
const WAITING: usize = 8;

pub const REQUESTS: &str = ".socket.sock";
pub const EVENTS: &str = ".socket2.sock";

/// `<XDG_RUNTIME_DIR>/hypr/<signature>/<socket>` as a pipe. A program started from
/// bash sees that directory as T:/run where others see /t/run, so there are two.
pub fn names(runtime: &str, signature: &str, socket: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for dir in [
        runtime.to_owned(),
        crate::paths::to_posix(runtime),
        crate::paths::to_windows(runtime),
    ] {
        let name = format!(r"\\.\pipe\{dir}/hypr/{signature}/{socket}");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn failed() -> String {
    std::io::Error::last_os_error().to_string()
}

/// The name of a SID.
///
/// # Safety
/// It has to be one, or null.
unsafe fn named(sid: PSID) -> Result<String, String> {
    let mut text = null_mut();
    // SAFETY: the string is copied, then freed.
    unsafe {
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(failed());
        }
        let length = (0..).take_while(|at| *text.add(*at) != 0).count();
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(name)
    }
}

/// The user we run as.
fn this_account() -> Result<String, String> {
    // SAFETY: the token handle is closed; the buffer is aligned for TOKEN_USER and its size
    // passed, and it outlives the SID in it.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(failed());
        }
        let mut buffer = [0u64; 32];
        let mut size = 0;
        let read = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut size,
        );
        CloseHandle(token);
        if read == 0 {
            return Err(failed());
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        named(user.User.Sid)
    }
}

/// Whether this account made the pipe that is open here, and nobody who took its name first.
/// What a program with an administrator's rights makes belongs to all administrators.
fn is_ours(pipe: &File) -> Result<bool, String> {
    const ADMINISTRATORS: &str = "S-1-5-32-544";
    let (mut owner, mut found) = (null_mut(), null_mut());
    // SAFETY: the pipe is open, and the owner is read before what it is in is freed.
    let owner = unsafe {
        let error = GetSecurityInfo(
            pipe.as_raw_handle().cast(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut found,
        );
        if error != 0 {
            return Err(std::io::Error::from_raw_os_error(error as i32).to_string());
        }
        let owner = named(owner);
        LocalFree(found);
        owner?
    };
    Ok(owner == ADMINISTRATORS || owner == this_account()?)
}

/// Only this user may talk to the window manager: it runs commands.
fn only_us() -> Result<PSECURITY_DESCRIPTOR, String> {
    let rule = wide(&format!("D:P(A;;GA;;;{})", this_account()?));
    let mut descriptor = null_mut();
    // SAFETY: the rule is terminated. The descriptor is kept for the life of the process, as
    // every pipe uses it.
    unsafe {
        let made = ConvertStringSecurityDescriptorToSecurityDescriptorW(
            rule.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        );
        if made == 0 {
            Err(failed())
        } else {
            Ok(descriptor)
        }
    }
}

fn create(name: &str, security: PSECURITY_DESCRIPTOR, first: bool) -> Result<File, String> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: security,
        bInheritHandle: 0,
    };
    let name = wide(name);
    // SAFETY: the name is terminated and the descriptor lives forever; the File
    // takes sole ownership of a handle that was checked.
    unsafe {
        let handle = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX
                | if first {
                    FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    0
                },
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            &attributes,
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(File::from_raw_handle(handle.cast()))
    }
}

/// Serves a pipe on threads of its own, giving each connection to `serve`, with
/// `waiting` instances free at any time. Fails when another program already owns
/// the name.
fn listen(
    name: &str,
    waiting: usize,
    serve: impl Fn(File) + Send + Sync + 'static,
) -> Result<(), String> {
    let security = only_us()? as usize;
    let instances: Result<Vec<File>, String> = (0..waiting)
        .map(|n| create(name, security as PSECURITY_DESCRIPTOR, n == 0))
        .collect();
    let serve = Arc::new(serve);
    for pipe in instances.map_err(|error| format!("{name}: {error}"))? {
        let (name, serve) = (name.to_owned(), serve.clone());
        std::thread::spawn(move || accept(pipe, &name, security, &serve));
    }
    Ok(())
}

fn accept(
    mut pipe: File,
    name: &str,
    security: usize,
    serve: &Arc<impl Fn(File) + Send + Sync + 'static>,
) {
    loop {
        // SAFETY: the pipe is open for the whole call.
        let connected = unsafe {
            ConnectNamedPipe(pipe.as_raw_handle().cast(), null_mut()) != 0
                || GetLastError() == ERROR_PIPE_CONNECTED
        };
        // The next instance exists before this one is served, so that no
        // client finds the name gone.
        let next = loop {
            match create(name, security as PSECURITY_DESCRIPTOR, false) {
                Ok(next) => break next,
                Err(error) => log::once(&format!("ERROR {name}: {error}")),
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let current = std::mem::replace(&mut pipe, next);
        if connected {
            let serve = serve.clone();
            std::thread::spawn(move || serve(current));
        }
    }
}

/// Reads one request, which is what the client wrote in one piece, however much that is.
/// Hyprland's protocol says nowhere that a request is over: the client waits for the answer
/// and leaves the socket open. So nobody can tell one that is written in two pieces from a
/// shorter one, Hyprland neither. `hyprctl`, Quickshell and ours write it in one.
fn read_request(pipe: &mut File) -> Option<String> {
    let mut text = Vec::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let count = pipe.read(&mut buffer).ok().filter(|count| *count > 0)?;
        text.extend_from_slice(&buffer[..count]);
        let mut left = 0;
        // SAFETY: only the count is asked for.
        let peeked = unsafe {
            PeekNamedPipe(
                pipe.as_raw_handle().cast(),
                null_mut(),
                0,
                null_mut(),
                &mut left,
                null_mut(),
            )
        };
        if peeked == 0 || left == 0 {
            return Some(String::from_utf8_lossy(&text).into_owned());
        }
    }
}

/// The program at the other end. 0 when Windows does not say.
fn client(pipe: &File) -> u32 {
    let mut process = 0;
    // SAFETY: the pipe is open for the call, which writes one number.
    unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle().cast(), &mut process) };
    process
}

/// Answers requests with what `answer` returns, which is told whose they are. It is called on
/// many threads.
pub fn serve_requests(
    names: &[String],
    answer: impl Fn(String, u32) -> String + Send + Sync + 'static,
) -> Result<(), String> {
    let answer = Arc::new(answer);
    for name in names {
        let answer = answer.clone();
        listen(name, WAITING, move |mut pipe| {
            let Some(request) = read_request(&mut pipe) else {
                return;
            };
            let reply = answer(request, client(&pipe));
            if pipe.write_all(reply.as_bytes()).is_ok() {
                // Waits for the client to have read it all; closing sooner
                // throws the rest away. The close is how it knows the end, and
                // has to be a plain one: after DisconnectNamedPipe the client
                // gets an error where it expects the end of the reply.
                // SAFETY: the pipe is open for the call.
                unsafe { FlushFileBuffers(pipe.as_raw_handle().cast()) };
            }
        })?;
    }
    Ok(())
}

/// A line on its way to one listener, and what it is about.
#[derive(Clone)]
struct News {
    line: Arc<str>,
    cause: Option<Cause>,
    press: Option<Arc<Press>>,
}

/// Everyone listening for events.
#[derive(Clone, Default)]
pub struct Listeners {
    all: Arc<Mutex<Vec<SyncSender<News>>>>,
}

impl Listeners {
    pub fn send(&self, line: &str) {
        log::trace(|| format!("event {line}"));
        press::count(Count::Events);
        // Names come from windows, and a line break in one would be an event of its own.
        let line = line.replace(['\r', '\n'], " ");
        let news = News {
            line: format!("{line}\n").into(),
            cause: cause(),
            press: press::current(),
        };
        let mut all = self.all.lock().unwrap_or_else(|error| error.into_inner());
        all.retain(|listener| match listener.try_send(news.clone()) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                log::warn("an event listener stopped reading; dropped");
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        });
    }

    /// Whoever comes is told `greeting` first, and nobody else is. From then on nothing is
    /// missed, so a listener that reads it may ask how things are.
    pub fn serve(&self, names: &[String], greeting: fn() -> String) -> Result<(), String> {
        for name in names {
            let all = self.all.clone();
            listen(name, 2, move |mut pipe| {
                let (send, receive) = sync_channel::<News>(BACKLOG);
                {
                    let mut all = all.lock().unwrap_or_else(|error| error.into_inner());
                    let _ = send.try_send(News {
                        line: format!("{}\n", greeting()).into(),
                        cause: None,
                        press: None,
                    });
                    all.push(send);
                }
                for News { line, cause, press } in receive {
                    let name = line.split_once(">>").map_or("other", |(name, _)| name);
                    let _span = Span::new("tell").name(name).cause(cause);
                    if pipe.write_all(line.as_bytes()).is_err() {
                        break;
                    }
                    press.iter().for_each(|press| press.step(Step::Told));
                }
            })?;
        }
        Ok(())
    }
}

/// Sends a request as a client and returns the whole reply. Tries each name.
pub fn request(names: &[String], text: &str) -> Result<Vec<u8>, String> {
    let mut last = "no such pipe".to_owned();
    for name in names {
        for _ in 0..50 {
            // Whoever serves it may ask who we are, and not act as us.
            let mut options = File::options();
            let options = options.read(true).write(true);
            match options
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(name)
            {
                Ok(mut pipe) => {
                    if !is_ours(&pipe)? {
                        return Err("another account serves this session's pipe".into());
                    }
                    pipe.write_all(text.as_bytes())
                        .map_err(|error| error.to_string())?;
                    let mut reply = Vec::new();
                    return match pipe.read_to_end(&mut reply) {
                        // How Windows says the other end closed.
                        Err(error)
                            if error.raw_os_error() != Some(ERROR_PIPE_NOT_CONNECTED as i32) =>
                        {
                            Err(error.to_string())
                        }
                        _ => Ok(reply),
                    };
                }
                Err(error) => {
                    last = error.to_string();
                    if error.raw_os_error() != Some(ERROR_PIPE_BUSY as i32) {
                        break;
                    }
                    let name = wide(name);
                    // SAFETY: the name is terminated.
                    unsafe { WaitNamedPipeW(name.as_ptr(), 100) };
                }
            }
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    #[test]
    fn hyprctl_talks_to_our_pipe_and_to_no_other_accounts() {
        let name = format!(r"\\.\pipe\winmakase-hypr-owner-{}", std::process::id());
        serve_requests(std::slice::from_ref(&name), |request, _| request).unwrap();
        assert_eq!(request(&[name], "hello"), Ok(b"hello".to_vec()));
        // Windows' installer made this one.
        let theirs = File::open(r"C:\Windows\explorer.exe").unwrap();
        assert_eq!(is_ours(&theirs), Ok(false));
    }

    /// By the first line a listener knows that it misses nothing from then on.
    #[test]
    fn a_new_listener_is_greeted_and_hears_the_rest() {
        let name = format!(r"\\.\pipe\winmakase-hypr-events-{}", std::process::id());
        let listeners = Listeners::default();
        let greeting = || "hello>>1".to_owned();
        listeners
            .serve(std::slice::from_ref(&name), greeting)
            .unwrap();
        let lines = || {
            let pipe = File::options().read(true).open(&name).unwrap();
            std::io::BufReader::new(pipe).lines().map(Result::unwrap)
        };
        let mut first = lines();
        assert_eq!(first.next().unwrap(), "hello>>1");
        listeners.send("one>>");
        let mut second = lines();
        assert_eq!(second.next().unwrap(), "hello>>1");
        listeners.send("two>>");
        assert_eq!(
            [first.next().unwrap(), first.next().unwrap()],
            ["one>>", "two>>"]
        );
        assert_eq!(second.next().unwrap(), "two>>");
    }

    /// Qt freezes its caller for up to five seconds when a pipe is busy, so the
    /// shell must never find it so, however many of its parts ask at once.
    #[test]
    fn a_burst_of_clients_finds_the_pipe_free() {
        let name = format!(r"\\.\pipe\winmakase-hypr-test-{}", std::process::id());
        serve_requests(std::slice::from_ref(&name), |request, _| request).unwrap();
        for _ in 0..200 {
            let clients: Vec<_> = (0..4)
                .map(|_| {
                    let name = name.clone();
                    std::thread::spawn(move || {
                        let mut options = std::fs::OpenOptions::new();
                        let mut pipe = options.read(true).write(true).open(name)?;
                        pipe.write_all(b"hello")?;
                        let mut answer = String::new();
                        pipe.read_to_string(&mut answer)?;
                        std::io::Result::Ok(answer)
                    })
                })
                .collect();
            for client in clients {
                assert_eq!(client.join().unwrap().unwrap(), "hello");
            }
        }
    }
}
