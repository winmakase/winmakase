//! `omarchy-launch-*`: the commands that open an app or bring one forward.

use std::path::PathBuf;

use serde_json::Value;

use crate::apps::{self, App, Apps};
use crate::{Outcome, i18n, ipc, launch, notify, out, session};

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn joined(first: &[String], more: &[String]) -> Vec<String> {
    first.iter().chain(more).cloned().collect()
}

fn started(result: std::io::Result<()>, what: &str) -> Outcome {
    match result {
        Ok(()) => Ok(0),
        Err(error) => {
            // A key that does nothing looks broken, so say it on screen too.
            let _ = notify::deliver(
                "",
                &format!("Could not open {what}"),
                &error.to_string(),
                "critical",
            );
            Err(format!("could not open {what}: {error}"))
        }
    }
}

fn open_app(app: &App, extra: &[String], what: &str) -> Outcome {
    started(
        launch::app(&app.program, &joined(&app.args, extra), None),
        what,
    )
}

/// `omarchy-launch-app [-p PROPERTY=VALUE]... [--] <command> [args...]`
pub fn app(args: &[String]) -> Outcome {
    let mut rest = args;
    while rest.first().is_some_and(|arg| arg == "-p") {
        rest = rest.get(2..).unwrap_or(&[]);
    }
    if rest.first().is_some_and(|arg| arg == "--") {
        rest = &rest[1..];
    }
    let Some((command, args)) = rest.split_first().filter(|(first, _)| !first.is_empty()) else {
        eprintln!("omarchy-launch-app: missing command");
        return Ok(2);
    };
    if command == "gtk-launch" {
        return gtk_launch(args);
    }
    start(command, args)
}

/// `gtk-launch [--] <id> [address...]`
pub fn gtk_launch(args: &[String]) -> Outcome {
    let Some(id) = args.iter().find(|arg| !arg.starts_with('-')) else {
        return Err("gtk-launch: missing application name".into());
    };
    desktop_id(id.strip_suffix(".desktop").unwrap_or(id))
}

/// `uwsm-app [options] [--] <command or id.desktop> [args...]`: on Linux it gives an app a
/// place of its own in systemd. Here it just starts it.
pub fn uwsm_app(args: &[String]) -> Outcome {
    let mut rest = args;
    let mut in_a_terminal = false;
    while let Some(option) = rest.first().filter(|arg| arg.starts_with('-')) {
        let takes_one = ["-a", "-s", "-t", "-u", "-d", "-S", "-p"].contains(&&**option);
        in_a_terminal |= option == "-T";
        rest = rest.get(if takes_one { 2 } else { 1 }..).unwrap_or(&[]);
        if option == "--" {
            break;
        }
    }
    if in_a_terminal {
        return terminal(rest);
    }
    let Some((command, args)) = rest.split_first() else {
        return Err("Usage: uwsm-app [--] <command or id.desktop> [args...]".into());
    };
    // One of its actions can follow, which Windows' own apps don't have.
    if let Some((id, _)) = command.split_once(".desktop") {
        return desktop_id(id);
    }
    if command.starts_with('/') || crate::command(command).is_some() {
        return run(rest);
    }
    start(command, args)
}

/// Open something the dock or the launcher lists. The ids are Windows' own, bar
/// the few Omarchy pins by the job they do.
fn desktop_id(id: &str) -> Outcome {
    let apps = Apps::load();
    match id {
        "omarchy-terminal" => open_app(&apps.terminal(), &[], id),
        "omarchy-browser" => browser(&[]),
        _ => match apps.stand_in(id) {
            Some(app) => open_app(&app, &[], id),
            None => started(launch::app_id(id), id),
        },
    }
}

/// Start a command by name: the user's app for it, one of Omarchy's own scripts,
/// or a program Windows can find.
pub fn start(command: &str, args: &[String]) -> Outcome {
    if let Some(app) = Apps::load().stand_in(command) {
        return open_app(&app, args, command);
    }
    if command.starts_with("omarchy-") {
        let words = joined(&[command.to_owned()], args);
        return started(launch::session_command(&words).map(drop), command);
    }
    started(launch::app(command, args, None), command)
}

/// The arguments that make a terminal run `command`, when this is one whose arguments
/// are known and which has a process for each window. Windows Terminal has one for all of
/// them, and every tab opened later would get the session's environment. It is Windows'
/// own choice for a console, so commands get there without being sent.
fn terminal_args(app: &App, title: &str, command: &[String]) -> Option<Vec<String>> {
    let mut args = app.args.clone();
    match app.stem().as_str() {
        "alacritty" => {
            if !title.is_empty() {
                args.extend(strings(&["--title", title]));
            }
            args.push("-e".into());
            // It puts them on a line as they are, with a space between.
            args.extend(command.iter().map(|word| winmakase_start::quote(word)));
        }
        "wezterm" | "wezterm-gui" => {
            args.extend(strings(&["start", "--always-new-process", "--"]));
            args.extend_from_slice(command);
        }
        _ => return None,
    }
    Some(args)
}

/// Run a command in a terminal window: a program of the user's own in the user's
/// environment, and any other in the session's.
pub fn in_terminal(title: &str, command: &[String], dir: Option<PathBuf>) -> Outcome {
    let what = command.first().map_or("a terminal", String::as_str);
    if let Some(own) = launch::users_own(command).filter(|own| own.set.is_empty()) {
        let program = own.program.to_string_lossy().into_owned();
        let words = joined(std::slice::from_ref(&program), &own.args);
        let in_a_terminal = Apps::load()
            .for_commands()
            .and_then(|app| Some((app.program.clone(), terminal_args(&app, title, &words)?)));
        let (program, args) = in_a_terminal.unwrap_or((program, own.args));
        return started(launch::app(&program, &args, dir.as_deref()), what);
    }
    if let Some(app) = Apps::load().for_commands() {
        let resolved = launch::in_session(command)
            .map(|(program, args)| joined(&[program.to_string_lossy().into_owned()], &args));
        let words = match resolved {
            Ok(words) => words,
            Err(error) => return started(Err(error), what),
        };
        if let Some(args) = terminal_args(&app, title, &words) {
            return started(launch::terminal(&app.program, &args, dir.as_deref()), what);
        }
    }
    started(launch::console(command, dir.as_deref()), what)
}

/// `xdg-terminal-exec`: Omarchy also asks this one which terminal it would open.
pub fn terminal_exec(args: &[String]) -> Outcome {
    if asks_which(args) {
        out::say(format!("{}.desktop", Apps::load().terminal().stem()));
        return Ok(0);
    }
    terminal(args)
}

/// `winmakase-omarchy terminal-tab`: a new tab in the Windows Terminal that was used last, or a
/// window of whatever other terminal was chosen.
pub fn terminal_tab(_: &[String]) -> Outcome {
    let app = Apps::load().terminal();
    let mut args = app.args.clone();
    if app.stem() == "wt" {
        args.splice(0..0, strings(&["-w", "0", "new-tab"]));
    }
    started(launch::app(&app.program, &args, None), "a terminal")
}

/// Is this a question, and not a request to open one? A question must never
/// open a window: the menu asks it for every one of its terminal rows.
fn asks_which(args: &[String]) -> bool {
    args.iter()
        .take_while(|arg| arg.starts_with('-') && *arg != "-e" && *arg != "--")
        .any(|arg| arg.starts_with("--print-"))
}

/// `omarchy-launch-terminal [--pid=] [--dir=] [--app-id=] [-e] [command...]`
///
/// Windows cannot say which directory another terminal is in, so a new one opens
/// in the user's own folder.
pub fn terminal(args: &[String]) -> Outcome {
    let mut dir = None;
    let mut title = "";
    let mut command: &[String] = &[];
    for (at, arg) in args.iter().enumerate() {
        if let Some(path) = arg.strip_prefix("--dir=") {
            dir = Some(session::to_windows(path)).filter(|path| path.is_dir());
        } else if let Some(name) = arg.strip_prefix("--title=") {
            title = name;
        } else if arg == "-e" || arg == "--" {
            command = &args[at + 1..];
            break;
        } else if !arg.starts_with('-') {
            command = &args[at..];
            break;
        }
    }
    if command.is_empty() {
        let app = Apps::load().terminal();
        return started(
            launch::app(&app.program, &app.args, dir.as_deref()),
            "a terminal",
        );
    }
    in_terminal(title, command, dir)
}

/// `omarchy-launch-tui [--app-id=] [--title=] <command> [args...]`
pub fn tui(args: &[String]) -> Outcome {
    let mut title = "";
    let mut rest = args;
    while let Some(option) = rest.first().filter(|arg| arg.starts_with("--")) {
        if let Some(name) = option.strip_prefix("--title=") {
            title = name;
        }
        rest = &rest[1..];
    }
    let command = one_line(rest);
    let Some(first) = command.first() else {
        return Err(
            "Usage: omarchy-launch-tui [--app-id=<app-id>] [--title=<title>] <command> [args...]"
                .into(),
        );
    };
    if std::env::var_os(session::HERE).is_some() {
        return here(&command);
    }
    if let [only] = command.as_slice()
        && let Some(app) = Apps::load().stand_in(only)
    {
        return open_app(&app, &[], only);
    }
    let name = first.rsplit('/').next().unwrap_or(first).to_owned();
    // Omarchy's own says `--dir="$PWD"`.
    let dir = std::env::current_dir().ok();
    in_terminal(if title.is_empty() { &name } else { title }, &command, dir)
}

/// Some callers hand over a whole command as one word. Bash splits it, so that its quotes
/// mean what they say. A program of the user's own and plain words need no bash.
fn one_line(words: &[String]) -> Vec<String> {
    match words {
        [line] if line.contains(char::is_whitespace) => {
            let plain =
                |c: char| c.is_alphanumeric() || c.is_whitespace() || "@%+=:,./-_".contains(c);
            let split: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            if line.chars().all(plain) && launch::users_own(&split).is_some() {
                split
            } else {
                strings(&["bash", "-c", line])
            }
        }
        _ => words.to_vec(),
    }
}

/// Run a command in the terminal this was started in.
fn here(command: &[String]) -> Outcome {
    let done = match launch::users_own(command) {
        Some(own) => launch::here(&own),
        None => launch::session_here(command),
    };
    done.map_err(|error| format!("{}: {error}", command[0]))
}

/// `omarchy-launch-floating-terminal-with-presentation <command>`
pub fn presentation(args: &[String]) -> Outcome {
    let script = format!(
        "omarchy-show-logo; {}; code=$?; if (( code != 130 )); then omarchy-show-done $code; fi",
        args.join(" ")
    );
    in_terminal("Omarchy", &strings(&["bash", "-c", &script]), None)
}

/// `omarchy-launch-browser [--private] [url]`
pub fn browser(args: &[String]) -> Outcome {
    let Some(app) = Apps::load().browser() else {
        return no_browser("browser.notFound", "browser.notFoundHint");
    };
    let args: Vec<String> = args
        .iter()
        .map(|arg| {
            if arg == "--private" {
                app.private_flag().to_owned()
            } else {
                arg.clone()
            }
        })
        .collect();
    open_app(&app, &args, "the browser")
}

/// `omarchy-launch-webapp <url> [flags...]`
pub fn webapp(args: &[String]) -> Outcome {
    let Some((url, flags)) = args.split_first() else {
        return Err("Usage: omarchy-launch-webapp <url>".into());
    };
    let Some(app) = Apps::load().webapp_browser() else {
        return no_browser(
            "browser.webappNeedsChromium",
            "browser.webappNeedsChromiumHint",
        );
    };
    if app.is_chromium() {
        let args = joined(&[format!("--app={url}")], flags);
        open_app(&app, &args, url)
    } else {
        open_app(&app, std::slice::from_ref(url), url)
    }
}

fn no_browser(title: &str, hint: &str) -> Outcome {
    let title = i18n::text(title, &[]);
    let _ = notify::deliver("󰖟", &title, &i18n::text(hint, &[]), "critical");
    Err(title)
}

/// `omarchy-launch-editor [--inline|--terminal] <path>`
pub fn editor(args: &[String]) -> Outcome {
    let waits = args
        .first()
        .is_some_and(|arg| arg == "--inline" || arg == "--terminal");
    let app = Apps::load().editor();
    let files = joined(&app.args, &args[usize::from(waits)..]);
    if waits {
        return launch::app_and_wait(&app.program, &files, None)
            .map_err(|error| format!("could not open {}: {error}", app.program));
    }
    started(launch::app(&app.program, &files, None), "the editor")
}

pub fn files(args: &[String]) -> Outcome {
    open_app(&Apps::load().files(), args, "Files")
}

/// `winmakase-omarchy edit-config`: open the file app choices live in.
pub fn edit_config(_: &[String]) -> Outcome {
    let config = apps::config().ok_or("WINMAKASE_HOME is not set")?;
    editor(&[config.to_string_lossy().into_owned()])
}

/// `omarchy-launch-discord-community`
pub fn community(_: &[String]) -> Outcome {
    webapp(&["https://discord.gg/tXFUdasqhY".to_owned()])
}

/// `omarchy-launch-manual`: the site for the user's language.
pub fn manual(_: &[String]) -> Outcome {
    let sites = session::omarchy_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("default/i18n/locales.json")).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let site = sites
        .as_ref()
        .and_then(|sites| sites[i18n::language()]["site"].as_str())
        .unwrap_or("https://omarchy.org/")
        .trim_end_matches('/');
    webapp(&[format!("{site}/manual/")])
}

/// An app Omarchy knows by name, or its site when nobody set the app up.
pub fn named(role: &str, site: &str) -> Outcome {
    let apps = Apps::load();
    if let Some(app) = apps.chosen(role) {
        if focus(&[app.process.as_deref().unwrap_or(role)]) {
            return Ok(0);
        }
        return open_app(&app, &[], role);
    }
    if focus(&[role]) {
        return Ok(0);
    }
    webapp(&[site.to_owned()])
}

/// `omarchy-launch-or-focus <pattern> [<command>|-- <command> [args...]]`
pub fn or_focus(args: &[String]) -> Outcome {
    let Some((pattern, command)) = args.split_first() else {
        return Err(
            "Usage: omarchy-launch-or-focus [window-pattern] [launch-command|-- command [args...]]"
                .into(),
        );
    };
    let name = pattern.trim_start_matches('^').trim_end_matches('$');
    let process = Apps::load().chosen(name).and_then(|app| app.process);
    let names: Vec<&str> = std::iter::once(name).chain(process.as_deref()).collect();
    if focus(&names) {
        return Ok(0);
    }
    match command {
        [] => start(name, &[]),
        [dashes, rest @ ..] if dashes == "--" => run(rest),
        [line, ..] => {
            let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            // Quotes and variables need bash. Plain words do not.
            if line.contains(['"', '\'', '$', '|', '&', ';', '~', '\\', '(', '<', '>']) {
                run(&strings(&["bash", "-c", line]))
            } else {
                run(&words)
            }
        }
    }
}

/// Run a command line: in this process when it is one of ours.
fn run(words: &[String]) -> Outcome {
    let Some((command, args)) = words.split_first() else {
        return Ok(1);
    };
    match crate::command(command) {
        Some(ours) => ours(args),
        None => started(launch::session_command(words).map(drop), command),
    }
}

/// `omarchy-launch-or-focus-webapp <pattern> <url> [flags...]`
pub fn or_focus_webapp(args: &[String]) -> Outcome {
    let Some((pattern, rest)) = args.split_first() else {
        return Err(
            "Usage: omarchy-launch-or-focus-webapp [window-pattern] [url-and-flags...]".into(),
        );
    };
    if focus(&[pattern]) {
        return Ok(0);
    }
    webapp(rest)
}

/// `omarchy-launch-or-focus-tui [--app-id=<id>] <command> [args...]`
pub fn or_focus_tui(args: &[String]) -> Outcome {
    let (id, command) = match args.split_first() {
        Some((first, rest)) if first.starts_with("--app-id=") => {
            (Some(first["--app-id=".len()..].to_owned()), rest)
        }
        _ => (None, args),
    };
    let Some(first) = command.first() else {
        return Err(
            "Usage: omarchy-launch-or-focus-tui [--app-id=<app-id>] <command> [args...]".into(),
        );
    };
    let name = first.split_whitespace().next().unwrap_or(first);
    let name = name.rsplit('/').next().unwrap_or(name);
    // The window is titled after its command, which is what there is to go by.
    if focus(&[&id.unwrap_or_else(|| format!("org.omarchy.{name}")), name]) {
        return Ok(0);
    }
    tui(command)
}

/// Whether `name` stands in `text` as a word of its own, whatever its case.
fn has_word(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.to_lowercase());
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    !name.is_empty()
        && text.match_indices(&name).any(|(at, found)| {
            !word(text[..at].chars().next_back()) && !word(text[at + found.len()..].chars().next())
        })
}

/// The first window whose class or title has one of these names in it.
fn window<'a>(clients: &'a Value, names: &[&str]) -> Option<&'a str> {
    let clients = clients.as_array()?;
    names.iter().find_map(|name| {
        clients.iter().find_map(|client| {
            let found = ["class", "title"].iter().any(|field| {
                client[field]
                    .as_str()
                    .is_some_and(|text| has_word(text, name))
            });
            found.then(|| client["address"].as_str())?
        })
    })
}

/// Bring a window forward through the window manager. False when there is none.
fn focus(names: &[&str]) -> bool {
    let Some(clients) = ipc::hyprland("j/clients")
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return false;
    };
    let Some(address) = window(&clients, names) else {
        return false;
    };
    ipc::hyprland(&format!(
        "dispatch hl.dsp.focus({{ window = \"address:{address}\" }})"
    ))
    .is_ok()
}

/// `xdg-open <address or file>`
pub fn open(args: &[String]) -> Outcome {
    let Some(target) = args.first() else {
        return Ok(1);
    };
    let file = session::to_windows(target.strip_prefix("file://").unwrap_or(target));
    let target = if file.exists() {
        file.to_string_lossy().replace('/', "\\")
    } else {
        target.clone()
    };
    started(launch::open(&target), &target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use windows_sys::Win32::{Foundation::LocalFree, UI::Shell::CommandLineToArgvW};

    /// The line is Alacritty's, by `cmdline` in its tty/windows/mod.rs: what follows `-e`,
    /// with a space between and nothing else.
    #[test]
    fn alacritty_runs_the_command_as_it_is() {
        let app = App {
            program: "alacritty.exe".into(),
            args: Vec::new(),
            process: None,
        };
        let bash = r"C:\Program Files\Git\usr\bin\bash.exe";
        let words = strings(&[bash, "-c", r#"echo "$1"; exit"#, "", "{6D80-1}\\a", "it's"]);
        let args = terminal_args(&app, "A title", &words).unwrap();
        assert_eq!(args[..3], ["--title", "A title", "-e"]);
        let line: Vec<u16> = args[3..].join(" ").encode_utf16().chain([0]).collect();
        let mut count = 0;
        // SAFETY: the line ends in a NUL. What comes back is `count` strings that each do.
        let back: Vec<String> = unsafe {
            let list = CommandLineToArgvW(line.as_ptr(), &mut count);
            let read = |at: usize| {
                let word = *list.add(at);
                let length = (0..).take_while(|&i| *word.add(i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(word, length))
            };
            let back = (0..count as usize).map(read).collect();
            LocalFree(list.cast());
            back
        };
        assert_eq!(back, words);
    }

    #[test]
    fn asking_which_terminal_opens_none() {
        let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert!(asks_which(&words("--print-id")));
        assert!(asks_which(&words("--app-id=x --print-id")));
        assert!(!asks_which(&words("--app-id=x -e tool --print-id")));
        assert!(!asks_which(&words("tool --print-id")));
    }

    #[test]
    fn a_window_is_found_by_whole_words_only() {
        let clients = json!([
            { "class": "msedge", "title": "Signals and systems", "address": "0x1" },
            { "class": "Signal", "title": "Chat", "address": "0x2" },
        ]);
        assert_eq!(window(&clients, &["signal"]), Some("0x2"));
        assert_eq!(window(&clients, &["edge"]), None);
        assert_eq!(window(&clients, &["obsidian", "msedge"]), Some("0x1"));
    }
}
