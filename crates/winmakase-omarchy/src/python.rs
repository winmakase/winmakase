//! `python3` and `python`, for the scripts of plugins: the user's own, if there is one.
//!
//! Python for Windows is called `python` or `py`, and not always `python3`. Where there
//! is none, Windows has two programs of those names, which open the Store.

use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::IsTerminal as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::ptr::null;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

use crate::{Outcome, launch, session, terminal};

const REFUSED: &str = "python3: Winmakase can't find Omarchy's folder, so it can't tell which script this is and doesn't run it.";

/// The way to it that Python's own page gives: docs.python.org/3/using/windows.html
const INSTALL: &str = "winget install 9NQ7512CXL7T";

/// Whether a program is Windows' stand-in for a Python that isn't there. It is an empty
/// file with a note to Windows, which names the program that really runs.
fn opens_the_store(file: &Path) -> bool {
    const FSCTL_GET_REPARSE_POINT: u32 = 0x0009_00a8;
    let opened = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(file);
    let Ok(opened) = opened else { return false };
    let (mut note, mut length) = (vec![0_u16; 8192], 0);
    // SAFETY: the file is open and the buffer as long as Windows is told.
    let read = unsafe {
        DeviceIoControl(
            opened.as_raw_handle(),
            FSCTL_GET_REPARSE_POINT,
            null(),
            0,
            note.as_mut_ptr().cast(),
            size_of_val(&note[..]) as u32,
            &mut length,
            std::ptr::null_mut(),
        )
    };
    let note = String::from_utf16_lossy(&note[..length as usize / 2]);
    read != 0 && note.contains("AppInstallerPythonRedirector")
}

/// The program, and what comes first when it is called.
fn find(path: &OsStr) -> Option<(PathBuf, &'static [&'static str])> {
    let real = |name: &str| {
        std::env::split_paths(path)
            .map(|dir| dir.join(name))
            .find(|file| file.symlink_metadata().is_ok() && !opens_the_store(file))
    };
    let python = real("python.exe");
    // An old Python 2 has the same name, and not this beside it.
    let is_3 = |file: &PathBuf| file.with_file_name("python3.dll").is_file();
    real("python3.exe")
        .or_else(|| python.clone().filter(is_3))
        .map(|file| (file, &[][..]))
        .or_else(|| Some((real("py.exe")?, &["-3"][..])))
        .or_else(|| Some((python?, &[][..])))
}

/// The scripts of Omarchy's that are answered here: commands.toml says how.
fn answers() -> toml::Table {
    let mut commands: toml::Table = include_str!("../commands.toml")
        .parse()
        .expect("a test reads commands.toml");
    match commands.remove("scripts") {
        Some(toml::Value::Table(scripts)) => scripts,
        _ => toml::Table::new(),
    }
}

/// A path of the session as Python opens it, when there is such a file or could be.
fn windows(word: &str) -> String {
    winmakase_paths::to_windows(word)
        .filter(|path| Path::new(path).parent().is_some_and(Path::is_dir))
        .unwrap_or_else(|| word.to_owned())
}

/// Where Omarchy is: as the session says, and beside this program. A plugin can start a
/// script with nothing in its environment, or with a folder of its own in it.
fn omarchy_folders() -> Vec<PathBuf> {
    let this = std::env::current_exe().unwrap_or_default();
    let beside = this
        .ancestors()
        .map(|folder| folder.join("omarchy"))
        .find(|folder| folder.join("shell/shell.qml").is_file());
    let folders = [session::omarchy_dir(), beside].into_iter().flatten();
    folders.filter_map(|dir| dir.canonicalize().ok()).collect()
}

/// The script among the words, and where it is among them: the first that is no option of
/// Python's own and no word of one, as in `-X utf8`. There is none after `-c` and `-m`,
/// nor when it comes in at the standard input. The file counts and not how it is written:
/// a drive can stand for a folder.
fn script(args: &[String]) -> Option<(usize, PathBuf)> {
    let mut at = 0;
    while let Some(option) = args.get(at)?.strip_prefix('-') {
        at += 1;
        match option {
            "" => return None,
            "-" => break,
            "-check-hash-based-pycs" => at += 1,
            _ if option.starts_with('-') => {}
            // Several can be one word, as in `-Ic`.
            _ => {
                if let Some(letter) = option.find(['c', 'm', 'W', 'X']) {
                    if option[letter..].starts_with(['c', 'm']) {
                        return None;
                    }
                    at += usize::from(letter + 1 == option.len());
                }
            }
        }
    }
    let file = session::to_windows(args.get(at)?).canonicalize().ok()?;
    Some((at, file))
}

/// Whether a script belongs to the session: Omarchy's, or what a plugin has brought or
/// made. A plugin can start its own with nothing in the environment, and then the place
/// says so.
fn is_the_sessions(script: &Path, omarchy: &[PathBuf]) -> bool {
    let folders = ["HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"];
    let folders = folders.iter().filter_map(|name| {
        let folder = std::env::var(name)
            .ok()
            .filter(|folder| !folder.is_empty())?;
        session::to_windows(&folder).canonicalize().ok()
    });
    let mut all = omarchy.iter().cloned().chain(folders);
    all.any(|folder| script.starts_with(folder))
        || script.to_string_lossy().contains(r"\.config\omarchy\")
}

/// What commands.toml has for a script of Omarchy's or of a plugin's that isn't to run
/// here. Without Omarchy's folder nobody can say, and then none runs.
fn in_its_place<'a>(
    scripts: &'a toml::Table,
    script: &Path,
    omarchy: &[PathBuf],
) -> Result<Option<&'a toml::Value>, &'static str> {
    let written = |path: &Path| path.to_string_lossy().replace('\\', "/");
    let whole = written(script);
    let of_a_plugin = |known: &str| {
        known.starts_with("plugins/")
            && whole
                .strip_suffix(known)
                .is_some_and(|rest| rest.ends_with('/'))
    };
    if let Some((_, answer)) = scripts.iter().find(|(known, _)| of_a_plugin(known)) {
        return Ok(Some(answer));
    }
    if omarchy.is_empty() {
        return Err(REFUSED);
    }
    let inside = omarchy.iter().find_map(|dir| script.strip_prefix(dir).ok());
    let Some(name) = inside.map(written) else {
        return Ok(None);
    };
    let found = scripts
        .iter()
        .find(|(known, _)| match known.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == **known,
        });
    Ok(found.map(|(_, answer)| answer))
}

/// `python3 [arguments]`
///
/// The session's scripts get what they would have on Linux. For anybody else's this is the
/// user's own Python as it is: an agent works with it, in the user's own folders.
pub fn run(args: &[String]) -> Outcome {
    let scripts = answers();
    let script = script(args);
    let omarchy = omarchy_folders();
    if let Some((at, script)) = &script
        && let Some(answer) = in_its_place(&scripts, script, &omarchy)?
    {
        if let Some(name) = answer.get("runs").and_then(toml::Value::as_str) {
            let ours = crate::command(name).or_else(|| crate::own_command(name));
            return ours.ok_or_else(|| format!("python3: no command called {name}"))?(
                &args[at + 1..],
            );
        }
        if let Some(says) = answer.get("says").and_then(toml::Value::as_str) {
            eprintln!("{says}");
        }
        let code = answer.get("ends").and_then(toml::Value::as_integer);
        return Ok(code.unwrap_or(1) as i32);
    }
    let Some((program, first)) = find(&launch::user_path()) else {
        eprintln!("python3: Python is not on this PC. In a terminal: {INSTALL}");
        return Ok(127);
    };
    let mut command = winmakase_start::quiet(program);
    command.args(first).creation_flags(terminal::flags());
    let the_sessions = match &script {
        Some((_, script)) => is_the_sessions(script, &omarchy),
        None => true,
    };
    if !the_sessions {
        // Bash says /c/x for C:\x, which no Python opens.
        let at = script.map(|(at, _)| at);
        let words = args.iter().enumerate();
        command.args(words.map(|(word, arg)| {
            if at == Some(word) && arg.starts_with('/') {
                windows(arg)
            } else {
                arg.clone()
            }
        }));
        return launch::with_us(&mut command).map_err(|error| format!("python3: {error}"));
    }
    command.args(args.iter().map(|arg| windows(arg)));
    for (name, value) in std::env::vars() {
        if let Some(value) = winmakase_paths::to_windows(&value) {
            command.env(name, value);
        }
    }
    // For a plugin's QML and for bash `~` is the session's, and here it is this.
    command.env("USERPROFILE", session::home());
    // As on Linux. Otherwise a letter Windows' old code page lacks ends the script.
    if std::env::var_os("PYTHONUTF8").is_none() {
        command.env("PYTHONUTF8", "1");
    }
    if !std::io::stdout().is_terminal() {
        command.stdout(Stdio::piped());
    }
    launch::with_us(&mut command).map_err(|error| format!("python3: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git;

    #[test]
    fn only_omarchys_own_scripts_are_answered_in_their_place() {
        let dir = git::made_up::folder("scripts");
        let idle = "shell/plugins/services/idle/screensaver.py";
        // One that Omarchy may add one day.
        let usage = "bin/omarchy-agent-usage-another";
        let fcitx = "default/input-methods/indicator.py";
        for file in [idle, fcitx, usage, "bin/omarchy-agent-look-theme"] {
            for root in ["omarchy", "plugin"] {
                let file = dir.join(root).join(file);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, "").unwrap();
            }
        }
        let omarchy = [dir.join("omarchy").canonicalize().unwrap()];
        let scripts = &answers();
        let named = |words: &[&str], root: &str, file: &str| {
            let mut args: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            args.push(session::posix(&dir.join(root).join(file)));
            args.push("--shell".into());
            let (at, script) = script(&args).unwrap();
            assert_eq!(at, words.len());
            script
        };
        let asked = |words: &[&str], root: &str, file: &str| {
            in_its_place(scripts, &named(words, root, file), &omarchy).unwrap()
        };
        // What Service.qml of the idle service looks for: `exitCode !== 78`.
        for spelt in ["omarchy", "plugin/../OMARCHY"] {
            let answer = asked(&["-I"], spelt, idle).unwrap();
            assert_eq!(answer["ends"].as_integer(), Some(78));
        }
        let answer = asked(&[], "omarchy", fcitx).unwrap();
        assert_eq!(answer["runs"].as_str(), Some("input-language"));
        for words in [&[][..], &["-X", "utf8"]] {
            let answer = asked(words, "omarchy", usage).unwrap();
            assert_ne!(answer["ends"].as_integer(), Some(0));
            assert!(answer["says"].as_str().is_some());
        }
        // One of these takes a sign-in, so not knowing where Omarchy is means no.
        assert!(in_its_place(scripts, &named(&[], "omarchy", usage), &[]).is_err());
        assert_eq!(asked(&[], "omarchy", "bin/omarchy-agent-look-theme"), None);
        assert_eq!(asked(&[], "plugin", idle), None);
        git::discard(&dir);
    }

    #[test]
    fn a_plugins_script_is_answered_without_an_environment() {
        let scripts = r#""plugins/some.stats/sampler.py" = { runs = "omarchy-x" }"#;
        let scripts: toml::Table = scripts.parse().unwrap();
        let asked = |path: &str| in_its_place(&scripts, Path::new(path), &[]).ok().flatten();
        let answer = asked(r"C:\home\.config\omarchy\plugins\some.stats\sampler.py");
        assert_eq!(answer.unwrap()["runs"].as_str(), Some("omarchy-x"));
        assert_eq!(asked(r"C:\my-plugins\some.stats\sampler.py"), None);
        // What is in the table is there under that name.
        for name in answers()
            .values()
            .filter_map(|answer| answer.get("runs")?.as_str())
        {
            let ours = crate::command(name).or_else(|| crate::own_command(name));
            assert!(ours.is_some(), "{name}");
        }
    }

    /// By Python's own page: docs.python.org/3/using/cmdline.html
    #[test]
    fn a_script_is_what_python_takes_for_one() {
        let dir = git::made_up::folder("words");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.py");
        std::fs::write(&file, "").unwrap();
        let file = file.to_string_lossy().into_owned();
        let at = |words: &str| {
            let words = words.split_whitespace().chain([&*file]);
            let words: Vec<String> = words.map(str::to_owned).collect();
            script(&words).map(|(at, _)| at)
        };
        assert_eq!(at(""), Some(0));
        assert_eq!(at("-u -I"), Some(2));
        assert_eq!(at("-X utf8 -Wignore -bW error"), Some(5));
        assert_eq!(at("--check-hash-based-pycs never --"), Some(3));
        for words in ["-c print()", "-Ic print()", "-m json.tool", "-"] {
            assert_eq!(at(words), None, "{words}");
        }
        git::discard(&dir);
    }

    #[test]
    fn a_plugins_script_is_the_sessions_and_a_users_is_not() {
        let omarchy = [PathBuf::from(r"C:\kit\omarchy")];
        let is = |path: &str| is_the_sessions(Path::new(path), &omarchy);
        assert!(is(r"C:\kit\omarchy\shell\x.py"));
        assert!(is(r"D:\data\home\.config\omarchy\plugins\some.stats\x.py"));
        assert!(!is(r"C:\work\omarchy\x.py"));
        assert!(!is(r"C:\kit\omarchy-mine\x.py"));
    }

    #[test]
    fn python_is_found_by_any_of_its_names() {
        let dir = git::made_up::folder("python");
        let put = |name: &str| {
            let file = dir.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        };
        let found = || {
            let path = ["two", "launcher", "three", "named"].map(|name| dir.join(name));
            let (file, first) = find(&std::env::join_paths(path).unwrap())?;
            let file = file
                .strip_prefix(&dir)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            Some((file.replace('\\', "/"), first))
        };
        assert_eq!(found(), None);
        put("two/python.exe");
        assert_eq!(found(), Some(("two/python.exe".into(), &[][..])));
        put("launcher/py.exe");
        assert_eq!(found(), Some(("launcher/py.exe".into(), &["-3"][..])));
        put("two/python3.dll");
        assert_eq!(found(), Some(("two/python.exe".into(), &[][..])));
        put("named/python3.exe");
        assert_eq!(found(), Some(("named/python3.exe".into(), &[][..])));
        git::discard(&dir);
    }
}
