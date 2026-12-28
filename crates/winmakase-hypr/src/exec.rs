//! Starting programs the way Omarchy asks for them: a shell command line.
//!
//! Every process costs about 40 ms on Windows and bash starts several, so a
//! command that is only a program and its arguments starts that program and
//! nothing else, as the port does.

use crate::paths;
use crate::press::{self, Count};
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::WaitForSingleObject;
use winmakase_hypr_core::exec::{Environment, program_name};
use winmakase_profile::{Span, odd};
use winmakase_start::{quiet, say};

/// A command the config waits for holds up everything else.
const POPEN_LIMIT: Duration = Duration::from_secs(10);

/// Settings for Linux display servers. A Windows program that reads them breaks:
/// Qt will not start at all on QT_QPA_PLATFORM=wayland.
const LINUX_ONLY: [&str; 11] = [
    "QT_QPA_PLATFORM",
    "QT_QPA_PLATFORMTHEME",
    "GDK_BACKEND",
    "GDK_SCALE",
    "GSK_RENDERER",
    "MOZ_ENABLE_WAYLAND",
    "ELECTRON_OZONE_PLATFORM_HINT",
    "OZONE_PLATFORM",
    "XCURSOR_SIZE",
    "HYPRCURSOR_SIZE",
    "XCOMPOSEFILE",
];

/// The config puts Omarchy's own commands first, to win over the system's.
/// The native replacements that came before them on our PATH stay there.
fn path(environment: &Environment) -> String {
    let ours = std::env::var("PATH").unwrap_or_default();
    let Some(theirs) = environment.all().get("PATH") else {
        return ours;
    };
    let omarchy = environment.get("OMARCHY_PATH").unwrap_or_default();
    let own = format!("{}\\bin", paths::to_windows(&omarchy).replace('/', "\\"));
    let same = |a: &str, b: &str| {
        a.trim_end_matches('\\')
            .eq_ignore_ascii_case(b.trim_end_matches('\\'))
    };
    let ours: Vec<&str> = ours.split(';').filter(|entry| !entry.is_empty()).collect();
    let ahead = ours.iter().position(|entry| same(entry, &own)).unwrap_or(0);
    let mut entries: Vec<String> = ours[..ahead].iter().map(|e| (*e).to_owned()).collect();
    for entry in paths::list_to_windows(theirs).split(';') {
        if !entries.iter().any(|known| same(known, entry)) {
            entries.push(entry.to_owned());
        }
    }
    entries.join(";")
}

fn apply(environment: &Environment, command: &mut Command) -> String {
    for (name, value) in environment.all() {
        if name != "PATH" && !LINUX_ONLY.contains(&name.as_str()) {
            command.env(name, value);
        }
    }
    let path = path(environment);
    command.env("PATH", &path);
    path
}

fn bash() -> &'static Path {
    static BASH: OnceLock<PathBuf> = OnceLock::new();
    BASH.get_or_init(|| {
        std::env::var_os("QS_BASH")
            .map(PathBuf::from)
            .filter(|path| path.is_file())
            .or_else(|| {
                let git = Path::new(r"C:\Program Files\Git\usr\bin\bash.exe");
                git.is_file().then(|| git.to_owned())
            })
            .unwrap_or_else(|| "bash.exe".into())
    })
}

/// The words of a command that has nothing in it for a shell to do.
fn plain_words(command: &str) -> Option<Vec<String>> {
    static WORDS: OnceLock<regex::Regex> = OnceLock::new();
    static WHOLE: OnceLock<regex::Regex> = OnceLock::new();
    let whole = WHOLE.get_or_init(|| {
        regex::Regex::new(r"^\s*[\w@%+:,./-]+(\s+([\w@%+=:,./-]+|'[^']*'))*\s*$").expect("fixed")
    });
    let words = WORDS.get_or_init(|| regex::Regex::new(r"'([^']*)'|[^\s']+").expect("fixed"));
    whole.is_match(command).then(|| {
        words
            .captures_iter(command)
            .map(|found| {
                found
                    .get(1)
                    .or(found.get(0))
                    .map_or("", |m| m.as_str())
                    .to_owned()
            })
            .collect()
    })
}

enum Program {
    Native(PathBuf),
    Script(PathBuf),
}

/// Looks a program up as bash would, on the PATH the child will have.
fn find(name: &str, path: &str) -> Option<Program> {
    let script = |file: &Path| {
        let mut start = [0u8; 2];
        std::fs::File::open(file).is_ok_and(|mut f| f.read_exact(&mut start).is_ok())
            && start == *b"#!"
    };
    let check = |file: PathBuf| {
        let mut exe = file.clone().into_os_string();
        if !name.ends_with(".exe") {
            exe.push(".exe");
        }
        let exe = PathBuf::from(exe);
        if exe.is_file() {
            Some(Program::Native(exe))
        } else {
            (file.is_file() && script(&file)).then_some(Program::Script(file))
        }
    };
    if name.contains('/') {
        return check(paths::to_windows(name).into());
    }
    path.split(';')
        .filter(|entry| !entry.is_empty())
        .find_map(|entry| check(Path::new(entry).join(name)))
}

/// The command, and how it runs: `native`, or by bash as a `script` or a `shell` line.
fn build(line: &str, environment: &Environment) -> (Command, &'static str) {
    let mut probe = quiet(bash());
    let path = apply(environment, &mut probe);
    let found = plain_words(line)
        .filter(|words| !words.is_empty())
        .and_then(|words| find(&words[0], &path).map(|program| (program, words)));
    let (mut command, by) = match found {
        Some((Program::Native(program), words)) => {
            let mut command = quiet(program);
            apply(environment, &mut command);
            say(&mut command, &words[1..]);
            (command, "native")
        }
        Some((Program::Script(script), words)) => {
            say(&mut probe, [paths::to_posix(&script.to_string_lossy())]);
            say(&mut probe, &words[1..]);
            (probe, "script")
        }
        None => {
            // Through the environment: bash and Windows disagree on how a quoted
            // command line reads.
            probe.env("WINMAKASE_COMMAND", line);
            probe.arg("-c");
            probe.arg("_c=$WINMAKASE_COMMAND; unset WINMAKASE_COMMAND; eval \"$_c\"");
            (probe, "shell")
        }
    };
    command.stdin(Stdio::null());
    (command, by)
}

/// In the environment of what is started with rules for its window. Hyprland's name for it:
/// Omarchy's scripts hand it on. We do not read it back, as that is in the program's memory.
pub const TOKEN: &str = "HL_EXEC_RULE_TOKEN";

/// Starts a command and leaves it running.
pub fn spawn(line: &str, environment: &Environment, token: Option<&str>) -> Result<Child, String> {
    let mut span = Span::new("program").name(program_name(line)).always();
    press::count(Count::Programs);
    let (mut command, by) = build(line, environment);
    span.set("by", by);
    command
        .envs(token.map(|token| (TOKEN, token)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{line}: {error}"))
}

/// What no command prints. We write it into a command's own pipe when the command has ended.
/// All it printed is before that. The pipe's end would not do: what the command left running
/// has the pipe as well, and can keep it for days.
const END: &[u8] = b"\0winmakase: the command is over\0";

fn read_to_mark(pipe: &mut impl Read) -> Vec<u8> {
    let mut data = Vec::new();
    let mut part = [0; 4096];
    while let Ok(count @ 1..) = pipe.read(&mut part) {
        let from = data.len().saturating_sub(END.len());
        data.extend_from_slice(&part[..count]);
        let mut places = data[from..].windows(END.len());
        if let Some(at) = places.position(|place| place == END) {
            data.truncate(from + at);
            break;
        }
    }
    data
}

/// Runs a command to its end and returns what it printed and its exit code.
pub fn output(line: &str, environment: &Environment) -> Result<(Vec<u8>, i32), String> {
    let mut span = Span::new("program").name(program_name(line)).always();
    press::count(Count::Programs);
    let (mut command, by) = build(line, environment);
    span.set("by", by);
    span.set("waited", "yes");
    let failed = |error: std::io::Error| format!("{line}: {error}");
    let (mut from, mut to) = std::io::pipe().map_err(failed)?;
    let mut child = command
        .stdout(to.try_clone().map_err(failed)?)
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    let reader = std::thread::spawn(move || read_to_mark(&mut from));
    // SAFETY: the child holds its handle open for the whole call.
    let ended = unsafe {
        let limit = POPEN_LIMIT.as_millis() as u32;
        WaitForSingleObject(child.as_raw_handle().cast(), limit) == WAIT_OBJECT_0
    };
    if !ended {
        let _ = child.kill();
        let _ = to.write_all(END);
        drop(odd("command-overdue").name(program_name(line)));
        return Err(format!(
            "{line}: still running after {POPEN_LIMIT:?}, stopped"
        ));
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    let code = status.code().unwrap_or(1);
    to.write_all(END).map_err(failed)?;
    Ok((reader.join().unwrap_or_default(), code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use winmakase_hypr_core::exec::known;

    /// What a command starts and leaves running keeps the pipe it was given.
    #[test]
    fn a_command_is_over_when_it_ends_whatever_it_leaves_running() {
        let line = "cmd.exe /d /c 'echo hi& start /b ping.exe -n 8 127.0.0.1'";
        let began = std::time::Instant::now();
        let (text, code) = output(line, &Environment::default()).unwrap();
        assert!(began.elapsed().as_secs() < 5, "it waited for ping");
        assert_eq!(code, 0);
        assert!(text.starts_with(b"hi\r\n"), "{text:?}");
        assert!(!text.ends_with(END), "{text:?}");
    }

    /// Windows has a braced number in the names of half the programs, and a script is run by bash.
    #[test]
    fn a_script_gets_its_words_as_they_are() {
        let script = std::env::temp_dir().join(format!("winmakase-words-{}", std::process::id()));
        std::fs::write(&script, "#!/bin/bash\nprintf '<%s>' \"$@\"\n").unwrap();
        let path = script.to_string_lossy().replace('\\', "/");
        let (text, code) = output(
            &format!(r"{path} pin '{{6D80-1}}\Git\bash.exe' '[a]*'"),
            &Environment::default(),
        )
        .unwrap();
        std::fs::remove_file(&script).unwrap();
        let text = String::from_utf8(text).unwrap();
        assert_eq!((&*text, code), (r"<pin><{6D80-1}\Git\bash.exe><[a]*>", 0));
    }

    /// A read gives what there is, wherever that ends, and what was left running may print on.
    #[test]
    fn what_a_command_printed_ends_at_the_mark() {
        struct Parts(Vec<Vec<u8>>);
        impl Read for Parts {
            fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
                assert!(!self.0.is_empty(), "read on after the mark");
                let part = self.0.remove(0);
                into[..part.len()].copy_from_slice(&part);
                Ok(part.len())
            }
        }
        let whole = [b"all of it", END, b"later"].concat();
        for at in 1..whole.len() {
            let (one, two) = whole.split_at(at);
            let mut parts = Parts(vec![one.to_vec(), two.to_vec()]);
            assert_eq!(read_to_mark(&mut parts), b"all of it", "cut at {at}");
        }
    }

    /// In the same order, too: it is the one they are loaded in.
    #[test]
    fn a_folders_files_are_listed_as_bash_does_it() {
        let folder = std::env::temp_dir().join(format!("winmakase-list-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("folder.lua")).unwrap();
        for name in "a.lua a-b.lua ab.lua B.lua 10.lua 9.lua _x.lua .no.lua no.txt é.lua".split(' ')
        {
            std::fs::write(folder.join(name), "").unwrap();
        }
        // As Omarchy's default/hypr/require_all.lua has it.
        let list = |folder: &Path| {
            let folder = paths::to_posix(&folder.to_string_lossy());
            format!(
                "for f in '{folder}'/*.lua; do [ -f \"$f\" ] && [ ! -L \"$f\" ] && \
                 printf '%s\\n' \"${{f##*/}}\"; done 2>/dev/null"
            )
        };
        let by_bash = |line: &str| output(line, &Environment::default()).unwrap().0;
        let line = list(&folder);
        let names = known(&line).expect("this is the text").0;
        assert_eq!(
            String::from_utf8(names.clone()),
            String::from_utf8(by_bash(&line))
        );
        assert_eq!(names.iter().filter(|byte| **byte == b'\n').count(), 8);
        let empty = list(&folder.join("folder.lua"));
        assert_eq!(known(&empty).unwrap().0, by_bash(&empty));
        std::fs::remove_dir_all(folder).unwrap();
        assert!(known("for f in 'x'/*.lua; do rm \"$f\"; done").is_none());
    }

    #[test]
    fn only_a_bare_command_skips_the_shell() {
        let words = plain_words("omarchy-launch-app -- 'my app' --x=1").unwrap();
        assert_eq!(words, ["omarchy-launch-app", "--", "my app", "--x=1"]);
        for shell in [
            "a && b",
            "sleep 2; x",
            "a > b",
            "FOO=1 x",
            "echo $HOME",
            "a | b",
            "ls *",
        ] {
            assert!(plain_words(shell).is_none(), "{shell}");
        }
    }
}
