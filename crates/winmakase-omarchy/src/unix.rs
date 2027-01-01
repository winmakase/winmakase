//! Commands for the session's bash that have to be scripts. They go into the
//! session's Git, which comes before Omarchy's own folder on the `PATH`.
//!
//! `flock`, with which Omarchy's scripts take turns, and which Git for Windows
//! does not bring. A program made for Windows can't be one: bash hands the files
//! it holds open only to programs of its own kind, and those don't see a lock that
//! was taken through Windows. Git's perl is of that kind.
//!
//! `omarchy-update`, which runs in a terminal and passes that on to a program that
//! may ask something. Ours have no terminal to pass on.
//!
//! Window Opacity uses Omarchy's script with the Linux-only refreshes left out.

use std::fs;

use crate::session;

const SCRIPTS: [(&str, &str); 3] = [
    ("flock", include_str!("../unix/flock")),
    ("omarchy-update", include_str!("../unix/omarchy-update")),
    (
        "omarchy-hyprland-window-transparency",
        include_str!("../unix/omarchy-hyprland-window-transparency"),
    ),
];

/// Give the session's Git what it lacks, unless it has a real one.
pub fn lay_out() -> Result<(), String> {
    let Some(bin) = session::git_usr().map(|usr| usr.join("bin")) else {
        return Ok(());
    };
    for (name, script) in SCRIPTS {
        let file = bin.join(name);
        let there = fs::read_to_string(&file).ok();
        let theirs = there
            .as_ref()
            .is_some_and(|text| !text.contains("From Winmakase"));
        if theirs || there.as_deref() == Some(script) || bin.join(format!("{name}.exe")).exists() {
            continue;
        }
        session::write_whole(&file, script.as_bytes())?;
    }
    Ok(())
}
