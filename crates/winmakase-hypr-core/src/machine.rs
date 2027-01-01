//! The computer, as far as the stand-in needs more of it than its window manager.

use crate::exec::Environment;
use crate::layouts::{Layout, Layouts};
use crate::origin::Listing;
use std::process::Child;
use std::time::Duration;

/// A program that was started.
pub struct Started {
    pub process: u32,
    /// When it began, as [`Machine::began`] has it.
    pub began: Option<u64>,
    /// As long as we have this, Windows gives its number to no other.
    pub program: Option<Child>,
}

/// Everything the stand-in asks of Windows itself. This list is not to get longer: what is
/// about a window's place, or who is in front, is the window manager's to decide and to do.
/// Who owns what is in `docs/plans/v2/owners.md`.
pub trait Machine {
    // What there is.

    /// Every process, for whose window it is.
    fn processes(&self) -> Listing;
    /// When this process began. None when it is gone.
    fn began(&self, process: u32) -> Option<u64>;
    /// The processes in this terminal's tabs.
    fn tabs(&self, terminal: u64) -> Vec<u32>;
    /// The native window class, which need not describe the executable.
    fn window_class(&self, window: u64) -> String;
    /// For the log, of a window the window manager does not have.
    fn program_and_class(&self, window: u64) -> String;
    /// How long nobody has touched a key or the mouse.
    fn idle(&self) -> Duration;
    /// Where the pointer is.
    fn cursor(&self) -> (i32, i32);
    /// The keyboard layouts. None while nothing in front types with any.
    fn layouts(&self) -> Option<Layouts>;
    /// The key in this place on the keyboard.
    fn key_at(&self, scan: u16) -> Option<u16>;

    // What a bind, a script or the config asks for by name.

    /// Starts a command and leaves it running. The token marks what it starts.
    fn spawn(
        &self,
        command: &str,
        environment: &Environment,
        token: Option<&str>,
    ) -> Result<Started, String>;
    /// Runs a command, waits for it, and gives what it printed and its exit code.
    fn output(&self, command: &str, environment: &Environment) -> Result<(Vec<u8>, i32), String>;
    /// Hyprland's `window.kill`.
    fn end_process(&self, process: u32) -> Result<(), String>;
    /// Hyprland's `send_shortcut`, to whoever has the keyboard. They are up again afterwards.
    fn type_chord(&self, mods: u32, key: Option<u16>);
    /// Hyprland's `cursor.move`.
    fn move_cursor(&self, x: i32, y: i32);
    /// `hyprctl switchxkblayout`.
    fn switch_layout(&self, layout: &Layout) -> Result<(), String>;

    // The loop's own ends.

    /// A line for everyone who listens to the events.
    fn tell(&self, line: &str);
    /// The loop takes up a chord. What it asks for from here on is the chord's.
    fn begin(&self);
    /// The chord with this ticket did what it does.
    fn done(&self, ticket: u64);

    // Who may have the keyboard. Both are here because the code that uses them is, and they
    // go when the window manager alone decides that: one use more is a mistake.

    /// Counts as the last input, so that Windows lets us give the front away.
    fn claim_input(&self);
    /// Lets any program come to the front.
    fn let_others_take_focus(&self);
}
