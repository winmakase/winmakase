//! The thread our windows live on, all but the ear.
//!
//! When a monitor, a setting or a device changes, Windows tells every top-level window of every
//! program, one after the other, and for each the thread that owns it waits its turn at the one lock
//! that all windows share. Two monitors that come back are 20 such messages. The desk's thread had
//! five windows with one monitor and thirteen with three, and stood still for half a second. Now it
//! has the ear, and whatever else is told waits here, where nobody waits for it.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::Ime::ImmDisableIME;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP,
};

type Job = Box<dyn FnOnce() + Send>;

pub(crate) struct Hand {
    /// None once it is to end.
    jobs: Option<Sender<Job>>,
    /// Windows' number of the thread.
    id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Hand {
    pub fn new() -> Self {
        let (jobs, inbox) = channel();
        let (tell, ready) = channel();
        let thread = std::thread::spawn(move || {
            // SAFETY: a constant, and 0 is this thread, which has no window yet. Then a look at the
            // messages, which makes the queue that others post to.
            let id = unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                // As on the desk's thread: nobody writes in our windows.
                ImmDisableIME(0);
                PeekMessageW(&mut MSG::default(), std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                GetCurrentThreadId()
            };
            let _ = tell.send(id);
            work(&inbox);
        });
        Self {
            jobs: Some(jobs),
            id: ready.recv().expect("it has just begun"),
            thread: Some(thread),
        }
    }

    /// Has this done there, in its turn. Nobody waits.
    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        let jobs = self.jobs.as_ref().expect("until it is dropped");
        jobs.send(Box::new(job))
            .expect("the thread of our windows is there");
        self.wake();
    }

    /// The same, and waits for what comes of it.
    pub fn ask<T: Send + 'static>(&self, job: impl FnOnce() -> T + Send + 'static) -> T {
        let (reply, answer) = channel();
        self.run(move || {
            let _ = reply.send(job());
        });
        answer.recv().expect("the thread of our windows is there")
    }

    fn wake(&self) {
        // SAFETY: no pointers. The thread has had a queue since before we knew its number.
        unsafe { PostThreadMessageW(self.id, WM_APP, 0, 0) };
    }
}

impl Drop for Hand {
    /// Waits until all is done, and what the thread has goes with it.
    fn drop(&mut self) {
        self.jobs = None;
        self.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn work(inbox: &Receiver<Job>) {
    let mut message = MSG::default();
    loop {
        match inbox.try_recv() {
            Ok(job) => job(),
            Err(TryRecvError::Disconnected) => return,
            // SAFETY: the messages are for windows of this thread.
            Err(TryRecvError::Empty) => unsafe {
                GetMessageW(&mut message, std::ptr::null_mut(), 0, 0);
                DispatchMessageW(&message);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_are_done_in_turn_on_a_thread_of_their_own_and_all_before_the_end() {
        let (tell, told) = channel();
        let hand = Hand::new();
        for number in 0..100 {
            let tell = tell.clone();
            hand.run(move || tell.send(number).unwrap());
        }
        let there = hand.ask(|| std::thread::current().id());
        assert_ne!(there, std::thread::current().id());
        assert_eq!(
            told.try_iter().collect::<Vec<_>>(),
            (0..100).collect::<Vec<_>>()
        );
        hand.run(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            tell.send(100).unwrap();
        });
        drop(hand);
        assert_eq!(told.try_recv(), Ok(100));
    }
}
