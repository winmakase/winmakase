//! Omarchy's clipboard history, and what else it keeps of what a person did.
//!
//! The switch, its default and the deleting are our Omarchy commands': their watchers ask the
//! same code before they write a copy down. This only passes it on.

use crate::omarchy;
use crate::place::Place;

const NAME: &str = "clipboard-history";

/// In the data folder: every copy, its pictures, those that were opened, and other programs'
/// notifications with their text.
pub const KEPT: [&str; 4] = [
    r"home\.local\state\omarchy\clipboard-history.json",
    r"home\.local\state\omarchy\clipboard-images",
    r"home\.local\state\omarchy\clipboard-open",
    r"home\.local\state\omarchy\notifications",
];

/// For setup and the first start.
pub fn about(place: &Place) -> &'static str {
    match is_on(place) {
        Ok(false) => {
            "Omarchy's clipboard history is off, and winmakase clipboard on turns it on. Other programs' notifications are kept, in files in your Winmakase folder, which other users of this PC can't read."
        }
        // One that can't be asked may well be on.
        _ => {
            "Omarchy's clipboard history is on: your last 500 copies stay in files in your Winmakase folder, which other users of this PC can't read, except what a password manager marks as secret. Nothing is sent. winmakase clipboard off ends it, and deletes what it kept at once. Other programs' notifications are kept there too."
        }
    }
}

pub fn is_on(place: &Place) -> Result<bool, String> {
    omarchy::is_on(place, NAME)
}

/// At once, also in a session that is running. Off deletes what it kept.
pub fn turn(place: &Place, on: bool) -> Result<(), String> {
    omarchy::turn(place, NAME, on)
}

/// The copies and nothing else: the switch stays as it is, for whoever installs again. It also
/// knows what a copy leaves behind that was cut off halfway.
pub fn forget(place: &Place) -> Result<(), String> {
    omarchy::ask(place, NAME, &["delete"]).map(drop)
}
