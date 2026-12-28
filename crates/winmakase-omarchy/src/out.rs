//! What a command prints, kept apart from where it goes.
//!
//! The menu's conditions are written as `[[ $(omarchy-bar position) == "top" ]]`.
//! They are answered in this process, so a command's output has to be readable
//! without starting it.

use std::cell::RefCell;

use crate::Outcome;

thread_local! {
    static CAPTURED: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn say(line: impl AsRef<str>) {
    print(line.as_ref().to_owned() + "\n");
}

pub fn print(text: impl AsRef<str>) {
    let text = text.as_ref();
    let kept = CAPTURED
        .with_borrow_mut(|captured| captured.as_mut().map(|captured| captured.push_str(text)));
    if kept.is_none() {
        use std::io::Write as _;
        // A reader that hung up early (`| head -1`) is no failure of ours.
        let mut out = std::io::stdout();
        let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    }
}

/// Tell whoever sees the terminal. It may have been closed since, and `eprintln` would end
/// this program then, in the middle of what it does.
pub fn tell(line: impl AsRef<str>) {
    use std::io::Write as _;
    let _ = writeln!(std::io::stderr(), "{}", line.as_ref());
}

/// Run a command and return what it would have printed, as `$(...)` does.
pub fn capture(run: impl FnOnce() -> Outcome) -> (Outcome, String) {
    let outer = CAPTURED.replace(Some(String::new()));
    let outcome = run();
    let text = CAPTURED.replace(outer).unwrap_or_default();
    (outcome, text.trim_end_matches('\n').to_owned())
}
