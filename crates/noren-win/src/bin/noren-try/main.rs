//! For testing only: Noren's core, reconciler and desk together, on windows of its own
//! making.
//!
//!     noren-try [--script FILE] [--profile FILE] [--elevated NAME]
//!
//!     noren-try monitors
//!
//! The first takes one-line requests from the script or from its input and answers each
//! with a line that begins with `ok` or `no`. `play.rs` lists them. The desk sees only
//! windows of programs in one job, and only what is started here gets into it. It does
//! nothing outside Windows Sandbox and the rig's test machine.
//!
//! The second only reads what Windows says of the monitors. It opens no window.

mod app;
mod input;
mod play;
mod witness;

use noren_core::Rect;
use noren_win::{in_sandbox, on_test_machine};
use std::process::{Command, ExitCode};

/// Both a stray start and a script meant for the Sandbox stop here on a real desktop.
fn may_start(in_sandbox: bool, on_test_machine: bool, words: &[String]) -> bool {
    in_sandbox || on_test_machine || words == ["monitors"]
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if !may_start(in_sandbox(), on_test_machine(), &words) {
        eprintln!(
            "noren-try opens, moves and focuses windows. It runs in Windows Sandbox and on the \
             rig's test machine"
        );
        return ExitCode::from(2);
    }
    match words.split_first() {
        Some((mode, words)) if mode == "app" => app::run(words),
        Some((mode, words)) if mode == "launch" => launch(words),
        Some((mode, [])) if mode == "monitors" => monitors(),
        _ => return play::run(&words),
    }
    ExitCode::SUCCESS
}

/// What Noren tells monitors apart by. The serial number stays out of sight.
fn monitors() {
    let start = noren_win::micros();
    let all = noren_win::monitors();
    let took = noren_win::micros() - start;
    for m in &all {
        let serial = if m.serial.is_empty() { "no" } else { "a" };
        let Rect { x, y, w, h } = m.rect;
        println!(
            "{} make={:?} model={:?} with {serial} serial number, {w}x{h} at {x},{y}, {} dpi, on {}",
            m.device, m.make, m.model, m.dpi, m.path
        );
    }
    println!("{} monitors, read in {took} us", all.len());
}

/// Starts another program once we have been put in the job, so that it is in it too.
fn launch(words: &[String]) {
    let mut first = String::new();
    if std::io::stdin().read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]);
    match command.current_dir(r"C:\Windows").spawn() {
        // Whoever closes our input ends us, and the job ends the program.
        Ok(_) => while std::io::stdin().read_line(&mut first).unwrap_or(0) > 0 {},
        Err(e) => eprintln!("{}: {e}", words[0]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_does_not_start_on_a_real_desktop_by_mistake() {
        let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        // This machine is one, and asking is all this test does.
        assert!(!in_sandbox() && !on_test_machine());
        let here = |text| may_start(in_sandbox(), on_test_machine(), &words(text));
        assert!(!here("--script try.txt"));
        assert!(!here("app one at=0,0,100,100"));
        assert!(!here("--desk --script try.txt"));
        // This one opens nothing.
        assert!(here("monitors"));
        assert!(may_start(true, false, &[]));
        assert!(may_start(false, true, &words("--script try.txt")));
    }
}
