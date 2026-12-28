//! Whether the window manager still does its work. One that hangs doesn't end, takes every
//! key that is a shortcut, and does nothing with it.

use std::fs::OpenOptions;
use std::io::{self, Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// A thread of its own asks it something small, as an answer can keep somebody waiting.
pub struct Pulse {
    answers: Arc<AtomicU32>,
    known: u32,
    silent: u32,
}

const EVERY: Duration = Duration::from_secs(10);

/// So many looks in a row without an answer, one a second. The longest that a config may
/// keep it from answering is 10 s.
const HANGS_FOR: u32 = 40;

fn ask(pipe: &str) -> io::Result<()> {
    let mut pipe = OpenOptions::new().read(true).write(true).open(pipe)?;
    pipe.write_all(b"j/activeworkspace")?;
    let mut said = [0; 64];
    match pipe.read(&mut said)? {
        0 => Err(io::ErrorKind::UnexpectedEof.into()),
        _ => Ok(()),
    }
}

impl Pulse {
    pub fn begin(pipe: String) -> Self {
        let answers = Arc::new(AtomicU32::new(0));
        let ours = Arc::downgrade(&answers);
        std::thread::spawn(move || {
            // Until nobody looks any more.
            while let Some(answers) = ours.upgrade() {
                let heard = ask(&pipe).is_ok();
                if heard {
                    answers.fetch_add(1, Ordering::Relaxed);
                }
                drop(answers);
                // One that was busy with somebody else is asked again soon.
                std::thread::sleep(if heard { EVERY } else { EVERY / 10 });
            }
        });
        Self {
            answers,
            known: 0,
            silent: 0,
        }
    }

    /// One look, and whether it hangs. Looks are counted and not time: a PC that slept in
    /// between has not waited.
    pub fn stopped(&mut self) -> bool {
        let now = self.answers.load(Ordering::Relaxed);
        self.silent = if now == self.known {
            self.silent + 1
        } else {
            0
        };
        self.known = now;
        self.silent >= HANGS_FOR
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes one request on a pipe of this name, and answers it or says nothing.
    fn serve(name: &str, answer: Option<&'static [u8]>) -> std::thread::JoinHandle<()> {
        use std::os::windows::io::FromRawHandle as _;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};
        let name = crate::wide(name);
        // SAFETY: the name is NUL-terminated, and the handle becomes the file's.
        let (pipe, mut file) = unsafe {
            let pipe = CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                0,
                1,
                64,
                64,
                0,
                std::ptr::null(),
            );
            assert_ne!(pipe, INVALID_HANDLE_VALUE);
            (pipe as usize, std::fs::File::from_raw_handle(pipe))
        };
        std::thread::spawn(move || {
            // SAFETY: the pipe is open for as long as the file is.
            unsafe { ConnectNamedPipe(pipe as _, std::ptr::null_mut()) };
            let mut request = [0; 64];
            let count = file.read(&mut request).unwrap();
            assert_eq!(&request[..count], b"j/activeworkspace");
            if let Some(answer) = answer {
                file.write_all(answer).unwrap();
                let _ = file.read(&mut request);
            }
        })
    }

    #[test]
    fn an_answer_is_heard_and_an_end_without_one_is_not() {
        let name = format!(r"\\.\pipe\winmakase-pulse-{}", std::process::id());
        assert!(ask(&name).is_err(), "nobody is there");
        for (answer, heard) in [(Some(&b"{}"[..]), true), (None, false)] {
            let server = serve(&name, answer);
            assert_eq!(ask(&name).is_ok(), heard);
            server.join().unwrap();
        }
    }

    #[test]
    fn only_forty_looks_without_an_answer_are_a_hang() {
        let mut pulse = Pulse {
            answers: Arc::default(),
            known: 0,
            silent: 0,
        };
        assert!((0..39).all(|_| !pulse.stopped()));
        pulse.answers.fetch_add(1, Ordering::Relaxed);
        assert!((0..40).all(|_| !pulse.stopped()));
        assert!(pulse.stopped());
    }
}
