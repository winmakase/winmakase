//! A Winmakase session: Omarchy's shell, the program that plays Hyprland's part, and
//! the keeper that starts them, watches them and puts Windows back.
//!
//! Two processes can do the work of starting and stopping, and whichever of them
//! survives finishes it. The keeper does it as a rule, and `winmakase start` and
//! `winmakase stop` watch. When the keeper dies, whoever watches goes on from what
//! is written down in `state\session.json`.

pub mod aside;
pub mod autostart;
pub mod banners;
pub mod check;
pub mod clipboard;
pub mod command;
pub mod desk;
pub mod explorer;
pub mod files;
pub mod git;
pub mod keeper;
pub mod links;
pub mod look;
pub mod message;
pub mod monitors;
pub mod omarchy;
pub mod patience;
pub mod place;
pub mod process;
pub mod pulse;
pub mod record;
pub mod registry;
pub mod report;
pub mod rights;
pub mod say;
pub mod session;
pub mod settings;
pub mod setup;
pub mod shortcut;
pub mod snap;
pub mod task;
pub mod taskbar;
pub mod update;
pub mod watch;
pub mod weather;

/// What people call it.
pub const NAME: &str = "Winmakase";

pub fn build() -> winmakase_profile::Build {
    winmakase_profile::build!()
}

/// As much of a commit as tells one kit from another.
pub fn short(commit: &str) -> String {
    let (id, dirty) = commit
        .split_once('-')
        .map_or((commit, ""), |(id, _)| (id, "-dirty"));
    format!("{}{dirty}", id.get(..7).unwrap_or(id))
}

/// What a version is called to a person. Two of one number are told apart by their commits.
pub fn label() -> String {
    let build = build();
    format!("{} ({})", build.version, short(build.commit))
}

pub(crate) fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt as _;
    text.as_ref().encode_wide().chain([0]).collect()
}
