//! The `winmakase` and the `omarchy` in the user's PATH, which are the same program under
//! two names. They stay where they are when the version changes, and hand everything on to
//! the one that is set up.
//!
//! It has a console and waits. Omarchy's own commands are programs without one, and
//! PowerShell would not wait for those: its prompt would come in the middle of a question.

use std::process::exit;

use winmakase_session::{process, setup};

fn main() {
    let done = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|here| {
            // <data>\bin\winmakase.exe or omarchy.exe
            let data = here
                .ancestors()
                .nth(2)
                .ok_or("it lies in the wrong place")?;
            let program = setup::current(data)?.join("winmakase.exe");
            let called = here.file_stem().unwrap_or_default();
            let omarchy = called.eq_ignore_ascii_case("omarchy").then_some("omarchy");
            process::in_this_terminal(&program)
                .args(omarchy)
                .args(std::env::args_os().skip(1))
                .status()
                .map_err(|error| format!("{}: {error}", program.display()))
        });
    match done {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(why) => {
            eprintln!("winmakase: {why}");
            exit(1);
        }
    }
}
