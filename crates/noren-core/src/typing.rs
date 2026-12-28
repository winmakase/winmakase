//! Who gets what is typed, in one number that anybody can read at any moment.
//!
//! The mind is behind a lock, and whoever is called for every key on the machine may wait for
//! none. So the mind writes this down at the end of everything that it takes in, and nobody else
//! writes it. A chord is about what it said when the key went down. If the count is another one
//! when the chord runs, somebody else has the keyboard by then.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Typing {
    /// Windows' number for the window or the surface of the shell that has the keyboard, and is
    /// to have it. A popup counts as the window it belongs to. 0 when that is nobody we know, as
    /// with Start or an empty workspace, and while it is on its way to somebody else.
    pub window: u64,
    /// It is a surface that wants the keyboard for itself alone.
    pub alone: bool,
    /// A surface is to have it, Windows has said no, and that may still change.
    pub refused: bool,
    /// Goes up with each change of the others.
    pub count: u64,
}

/// For a program that means to type something into the window the user was in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holder {
    pub typing: Typing,
    /// It is a surface of the shell.
    pub surface: bool,
    /// Windows' number for the window that was the active one when a surface took the keyboard,
    /// kept from one surface to the next and after the last of them. 0 when there was none, or
    /// when it has closed.
    pub before: u64,
}

const ALONE: u64 = 1 << 32;
const REFUSED: u64 = 1 << 33;
/// The count is above the rest, and begins again after a billion.
const COUNT: u32 = 34;

impl Typing {
    fn bits(self) -> u64 {
        // Windows has no number for a window that needs more than 32 bits.
        u64::from(self.window as u32)
            | if self.alone { ALONE } else { 0 }
            | if self.refused { REFUSED } else { 0 }
    }

    fn of(bits: u64) -> Self {
        Self {
            window: u64::from(bits as u32),
            alone: bits & ALONE != 0,
            refused: bits & REFUSED != 0,
            count: bits >> COUNT,
        }
    }
}

/// Where it is written down. All its clones are the same one.
#[derive(Clone, Debug, Default)]
pub struct Board {
    typing: Arc<AtomicU64>,
    /// The mouse was last on a window that the user may take up. For whoever is called for every
    /// button, and only that: which window it is the mind finds out.
    on_window: Arc<AtomicBool>,
    /// A program that has a monitor to itself is in front.
    playing: Arc<AtomicBool>,
}

impl Board {
    pub fn read(&self) -> Typing {
        Typing::of(self.typing.load(SeqCst))
    }

    pub fn is_on_window(&self) -> bool {
        self.on_window.load(SeqCst)
    }

    pub(crate) fn put_on_window(&self, is: bool) {
        self.on_window.store(is, SeqCst);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(SeqCst)
    }

    pub(crate) fn put_playing(&self, is: bool) {
        self.playing.store(is, SeqCst);
    }

    /// Only for the mind, behind its lock. The count that comes with it says nothing.
    pub(crate) fn write(&self, typing: Typing) {
        let old = self.typing.load(SeqCst);
        let new = typing.bits();
        if old & ((1 << COUNT) - 1) != new {
            let count = (old >> COUNT).wrapping_add(1);
            self.typing.store(count << COUNT | new, SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_was_written_and_counts_only_what_changed() {
        let board = Board::default();
        let window = u64::from(u32::MAX);
        let mut said = Typing::default();
        for (window, alone, refused) in [
            (window, false, false),
            (window, true, false),
            (1, true, true),
            (0, false, true),
            (0, false, false),
        ] {
            let count = said.count + 1;
            said = Typing {
                window,
                alone,
                refused,
                count,
            };
            for _ in 0..2 {
                board.write(Typing { count: 7, ..said });
                assert_eq!(board.read(), said);
            }
        }
        // It begins again, and touches none of the others.
        board.typing.store(u64::MAX, SeqCst);
        board.write(Typing::default());
        assert_eq!(board.read(), Typing::default());
    }
}
