//! Noren on Windows.
//!
//! - [`WinDesk`] is the [`noren_core::Desk`] that Windows is behind. It only ever
//!   sees the windows of those [`Whose`] they may be, so it can touch no others.
//! - [`Handle`] runs it, the core and the reconciler on a thread of their own,
//!   which has the event hooks and one window, to hear of monitors. Noren's other windows are on
//!   a second thread, as Windows holds up whoever owns them when monitors change.
//!
//! No call here waits on another program. There is no keyboard hook: keys are the
//! stand-in's. The one hotkey is a key no keyboard has, which Noren presses itself when
//! Windows refuses it the foreground.

mod app_id;
mod berth;
mod cold;
mod desk;
mod edge;
mod edid;
mod glass;
mod hand;
mod hooks;
mod monitors;
mod mouse;
mod ours;
pub mod permission;
mod programs;
mod sys;
mod thread;
mod window;

use std::path::Path;
use std::sync::OnceLock;

pub use berth::forget;
pub use cold::Cold;
pub use desk::{Counts, SPARE_MARK, WinDesk};
pub use edge::give_back;
pub use glass::{all_solid, fade, no_more};
pub use monitors::monitors;
pub use ours::Look;
pub use programs::{Job, Whose, outranks_us};
pub use sys::{Hwnd, micros, millis, put_pointer};
pub use thread::{FirstRoom, Handle, HomeRoom, Line, Options, Outcome, Shown};

static WALLPAPER_WARNING: OnceLock<fn(&str)> = OnceLock::new();

/// Send failures from wallpaper workers to the session log.
pub fn on_wallpaper_warning(warn: fn(&str)) {
    let _ = WALLPAPER_WARNING.set(warn);
}

/// The home of Windows Sandbox's only account. The rig's second machine has a folder of the
/// same name.
const HOME: &str = r"C:\Users\WDAGUtilityAccount";
/// Only the script that makes the rig's second machine writes this, and only in there.
const MARKER: &str = r"C:\box\winmakase-test-machine.txt";

/// Whether this is Windows Sandbox, a desktop that nobody uses.
pub fn in_sandbox() -> bool {
    let user = std::env::var("USERNAME").unwrap_or_default();
    user == "WDAGUtilityAccount" && Path::new(HOME).is_dir()
}

/// Whether this is the rig's second machine, which nobody uses and which is set back after
/// each turn. Neither the marker nor the folder is enough by itself.
pub fn on_test_machine() -> bool {
    is_test_machine(Path::new(MARKER), Path::new(HOME))
}

fn is_test_machine(marker: &Path, home: &Path) -> bool {
    marker.is_file() && home.is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rigs_machine_has_the_marker_and_the_folder() {
        let all = std::env::temp_dir().join(format!("noren-guard-{}", std::process::id()));
        let (marker, home) = (all.join("marker.txt"), all.join("home"));
        std::fs::create_dir_all(&all).unwrap();
        assert!(!is_test_machine(&marker, &home), "neither");
        std::fs::write(&marker, "a test machine").unwrap();
        assert!(!is_test_machine(&marker, &home), "the marker alone");
        std::fs::create_dir(&home).unwrap();
        assert!(is_test_machine(&marker, &home), "both");
        std::fs::remove_file(&marker).unwrap();
        assert!(!is_test_machine(&marker, &home), "the folder alone");
        assert!(!is_test_machine(&home, &home), "a folder is no marker");
        std::fs::remove_dir(&home).unwrap();
        std::fs::remove_dir(&all).unwrap();
    }
}
