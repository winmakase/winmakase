//! The taskbar button Windows makes for a background consent request. It isn't
//! a tile. Only the shell decides what to show for it, after checking its program.

use crate::sys::{self, Hwnd};
use std::sync::OnceLock;

pub(crate) const CLASS: &str = "$$$Secure UAP Dummy Window Class For Interim Dialog";

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Question {
    pub window: Hwnd,
    pub process: u32,
    pub thread: u32,
}

impl Question {
    /// A card can outlive its sender, and Windows reuses handles.
    pub fn waiting(self) -> bool {
        self.process != 0
            && self.thread != 0
            && sys::belongs_to(self.window) == (self.process, self.thread)
            && sys::is_visible(self.window)
            && sys::is_minimized(self.window)
            && sys::class(self.window) == CLASS
    }

    pub fn title(self) -> Option<String> {
        self.waiting().then(|| sys::title(self.window))
    }
}

static CARDS: OnceLock<fn(Option<Question>)> = OnceLock::new();

/// Just the installed desktop. Neither a shell call nor a program lookup
/// belongs on the thread listening to window events.
pub fn listen(send: fn(Option<Question>)) {
    let _ = CARDS.set(send);
}

pub(crate) fn changed(now: Option<Question>) {
    if let Some(send) = CARDS.get() {
        send(now);
    }
}
