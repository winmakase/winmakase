//! Starting programs without a window nobody asked for.
//!
//! A console program that is started by one without a console gets one of its own, and
//! Windows shows that in a window of the user's terminal. The terminal keeps the window
//! when the program fails or is ended. So the flag is not left to whoever starts one.

use std::ffi::OsStr;
use std::os::windows::process::CommandExt as _;
use std::process::Command;

/// `CREATE_NO_WINDOW`: a console that nobody sees.
pub const HIDDEN: u32 = 0x0800_0000;

/// The keeper passes these only to the window manager it starts.
pub const FIRST_ROOMS: &str = "WINMAKASE_FIRST_ROOMS";
pub const STOP_EVENT: &str = "WINMAKASE_STOP_EVENT";

/// The keeper sets this event when Noren can use the actual work areas at startup.
pub fn rooms_ready(stop_event: &str) -> String {
    format!("{stop_event}-RoomsReady")
}

/// Device, pixel size, DPI and the reserved edges (left, top, right, bottom)
/// before and after our bar takes its place, and those from before us, with Windows' taskbar.
/// The main monitor comes first.
pub type FirstRoom = (String, (i32, i32), u32, [i32; 4], [i32; 4], [i32; 4]);

/// `CREATE_NEW_CONSOLE`: a window of the user's terminal.
const SHOWN: u32 = 0x0000_0010;

/// A program that nobody is to see.
pub fn quiet(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(HIDDEN);
    command
}

/// One word of a program's line, quoted the way `CommandLineToArgvW` and the C runtime undo it.
///
/// Git's programs, bash too, look for more in a word without quotes: `'` is a quote to them,
/// and braces and brackets are a pattern. Of `{6D80}\Git` they make `6D80Git`. Half the
/// programs in a start menu have a name like that.
pub fn quote(word: &str) -> String {
    let special = |c: char| c.is_whitespace() || r#""'*?[]{}()~@"#.contains(c);
    if !word.is_empty() && !word.contains(special) {
        return word.to_owned();
    }
    let mut out = String::from('"');
    let mut slashes = 0;
    for c in word.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        let kept = if c == '"' { slashes * 2 + 1 } else { slashes };
        out.extend(std::iter::repeat_n('\\', kept));
        slashes = 0;
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

/// Give a program these words, and bash the same ones. `Command::args` quotes only a word
/// with a space in it.
pub fn say<W: AsRef<str>>(
    command: &mut Command,
    words: impl IntoIterator<Item = W>,
) -> &mut Command {
    for word in words {
        command.raw_arg(quote(word.as_ref()));
    }
    command
}

/// For a program that somebody asked to see in a terminal. Cargo's tests are not somebody.
pub fn own_console() -> u32 {
    console(under_cargo())
}

fn console(under_cargo: bool) -> u32 {
    if under_cargo { HIDDEN } else { SHOWN }
}

/// Whether Cargo runs this, or a test does that Cargo runs. `cfg(test)` holds only for the
/// crate that is tested, not for this one and not for the programs a test starts. What is
/// given to people never looks.
pub fn under_cargo() -> bool {
    cfg!(debug_assertions) && std::env::var_os("CARGO_MANIFEST_DIR").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_survive_the_windows_command_line() {
        // Expected forms from Microsoft's "Parsing C command-line arguments".
        assert_eq!(quote("plain"), "plain");
        assert_eq!(quote(""), "\"\"");
        assert_eq!(quote("two words"), "\"two words\"");
        assert_eq!(quote(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(quote(r#"{"menu":"root"}"#), r#""{\"menu\":\"root\"}""#);
    }

    #[test]
    fn a_test_opens_no_terminal_and_a_person_gets_one() {
        assert!(under_cargo());
        assert_eq!(own_console(), HIDDEN);
        // From Microsoft's list of process creation flags.
        assert_eq!((console(false), HIDDEN), (0x10, 0x0800_0000));
    }
}
