//! The first turn, from having the list of monitors to taking the time for the first look.

use crate::monitors::outline;
use crate::sys::micros;
use std::cell::Cell;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

thread_local! {
    static CALLBACKS: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Both WinEvents and calls to the ear can come inside a Peek that returns no message.
pub(crate) fn callback() {
    if let Some(count) = CALLBACKS.get() {
        CALLBACKS.set(Some(count + 1));
    }
}

fn cpu_us() -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [born, ended, kernel, user] = &mut times;
    // SAFETY: this thread's own handle and four distinct outputs.
    let ok = unsafe { GetThreadTimes(GetCurrentThread(), born, ended, kernel, user) };
    let ticks = |t: &FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    (ok != 0).then(|| (ticks(kernel) + ticks(user)) / 10)
}

/// The four intervals partition the first turn. CPU time counts only this thread.
#[derive(Default)]
pub struct Cold {
    pub since: u64,
    pub setup_us: u64,
    pub outline_us: u64,
    pub pump_us: u64,
    pub tail_us: u64,
    pub cpu_us: Option<u64>,
    pub messages: u64,
    pub callbacks: u64,
    pub peek_us: u64,
    pub peek_message: Option<u32>,
    pub peek_callbacks: u64,
}

impl Cold {
    pub(crate) fn start() -> Self {
        Self {
            cpu_us: cpu_us(),
            since: micros(),
            ..Self::default()
        }
    }

    pub(crate) fn outline(&mut self) -> [i32; 5] {
        let before = micros();
        let screen = outline();
        self.outline_us = micros() - before;
        screen
    }

    pub(crate) fn pump(&mut self, take: impl FnOnce(&mut Self)) {
        let start = micros();
        self.setup_us = start - self.since - self.outline_us;
        CALLBACKS.set(Some(0));
        take(self);
        self.callbacks = CALLBACKS.take().unwrap_or_default();
        self.pump_us = micros() - start;
    }

    pub(crate) fn peek(&mut self, read: impl FnOnce() -> Option<u32>) -> bool {
        let before = CALLBACKS.get().unwrap_or_default();
        let start = micros();
        let message = read();
        let took = micros() - start;
        if took >= self.peek_us {
            self.peek_us = took;
            self.peek_message = message;
            self.peek_callbacks = CALLBACKS.get().unwrap_or_default() - before;
        }
        self.messages += u64::from(message.is_some());
        message.is_some()
    }

    pub(crate) fn finish(mut self, now: u64) -> Self {
        self.tail_us = now - self.since - self.setup_us - self.outline_us - self.pump_us;
        self.cpu_us = self.cpu_us.and_then(|before| cpu_us()?.checked_sub(before));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peek_can_deliver_callbacks_without_a_queued_message() {
        let mut cold = Cold::start();
        cold.pump(|cold| {
            assert!(!cold.peek(|| {
                callback();
                callback();
                None
            }));
        });
        assert_eq!(cold.messages, 0);
        assert_eq!(cold.peek_message, None);
        assert_eq!((cold.callbacks, cold.peek_callbacks), (2, 2));
        assert_eq!(CALLBACKS.get(), None);
    }
}
