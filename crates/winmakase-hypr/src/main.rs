//! winmakase-hypr: the stand-in for Hyprland.

#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use winmakase_hypr::backend::Backend;
use winmakase_hypr::backend::mock::Mock;
use winmakase_hypr::keeper::Keeper;
use winmakase_hypr::model::Display;
use winmakase_hypr::server::{self, Options};
use winmakase_hypr::windows::Windows;
use winmakase_hypr::{keys, log, native, noren, paths, settings, summary, win_keys};
use winmakase_hypr_core::core::Bind;
use winmakase_hypr_core::server::{Displays, Server};

mod permission;

const HELP: &str = "\
winmakase-hypr: runs Omarchy's Hyprland config on Windows

  --config <file>     the config (default: ~/.config/hypr/hyprland.lua)
  --desk              start on a real desktop. Without it we start in Windows Sandbox and
                      on the rig's test machine only, and with --mock and --check anywhere
  --autostart         run the programs Omarchy starts at login
  --keeper <id>       the process that keeps the session: when it ends, stop the session
                      with winmakase-session.exe, in the folder above this program's
  --no-keys           leave the keyboard alone
  --log <file>        (default: hyprland.log in the instance's directory)
  --mock [monitors]   no window manager and no keyboard: windows are pretend, and
                      the log says which programs would have been started
  --check             load the config against the pretend window manager, say what
                      came of it, and exit 1 if it had errors
  --press <keys>      with --check, press these keys and say what the window
                      manager was asked to do; may be given many times
  --give-back         undo what one of us that was killed has left, when nothing of ours
                      runs any more, and exit: make see-through windows solid, and
                      give all their own edges. May be run again
  --forget            take away what we leave on windows so that the next start finds
                      them where they were, and exit. For an uninstall
  --profile-summary <log> [log]...
                      how long each chord took, from a profile log

WINMAKASE_PROFILE=1 writes one, to winmakase/logs in XDG_STATE_HOME: how long each
chord, request, config file and callback took. It never has a window title in it, a
command's arguments, or what is typed. Of what is pressed with Super it has the first
key, whether or not that does anything.

Nor does the ordinary log: it names the program that was started and the kind of
request that came in. WINMAKASE_HYPR_TRACE=1 puts everything in it, window titles and
command lines too, and its first line then says so.

Some keys stay Windows' own, such as Print Screen. To change one, bind it in
~/.config/hypr/bindings.lua: yours wins. In Winmakase's config.toml, [keys] alt_tab,
[keys] console and [agents] programs have a setting.

Left Ctrl+Space+Escape lets go of the keyboard and every window, and exits.";

struct Arguments {
    config: Option<PathBuf>,
    desk: bool,
    autostart: bool,
    keeper: Option<Keeper>,
    use_keys: bool,
    log: Option<PathBuf>,
    mock: Option<usize>,
    check: bool,
    give_back: bool,
    forget: bool,
    press: Vec<String>,
    summarise: Vec<PathBuf>,
}

fn arguments(given: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        config: None,
        desk: false,
        autostart: false,
        keeper: None,
        use_keys: true,
        log: None,
        mock: None,
        check: false,
        give_back: false,
        forget: false,
        press: Vec::new(),
        summarise: Vec::new(),
    };
    let mut given = given.peekable();
    while let Some(argument) = given.next() {
        let mut value = || given.next().ok_or(format!("{argument} needs a value"));
        let path = |text: String| PathBuf::from(paths::to_windows(&text));
        match argument.as_str() {
            "--config" => parsed.config = Some(path(value()?)),
            "--desk" => parsed.desk = true,
            "--log" => parsed.log = Some(path(value()?)),
            "--autostart" => parsed.autostart = true,
            "--keeper" => {
                let id = value()?;
                let id = id
                    .parse()
                    .map_err(|_| format!("--keeper {id}: no process id"))?;
                parsed.keeper = Some(Keeper::open(id));
            }
            "--no-keys" => parsed.use_keys = false,
            "--check" => parsed.check = true,
            "--give-back" => parsed.give_back = true,
            "--forget" => parsed.forget = true,
            "--press" => parsed.press.push(value()?),
            "--profile-summary" => {
                parsed.summarise.push(path(value()?));
                parsed.summarise.extend(given.by_ref().map(path));
            }
            "--mock" => {
                let count = given.peek().and_then(|next| next.parse().ok());
                if count.is_some() {
                    given.next();
                }
                parsed.mock = Some(count.unwrap_or(1));
            }
            other => return Err(format!("unknown option {other}\n\n{HELP}")),
        }
    }
    Ok(parsed)
}

/// The user's config. A session's first start gives them Omarchy's, as its installer does,
/// and nothing of ours: what is different on Windows is in the program.
fn default_config() -> Result<PathBuf, String> {
    let from = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let home = from("XDG_CONFIG_HOME")
        .or_else(|| from("HOME").map(|home| format!("{home}/.config")))
        .ok_or("neither XDG_CONFIG_HOME nor HOME is set, and there is no --config")?;
    let directory = PathBuf::from(paths::to_windows(&home)).join("hypr");
    let config = directory.join("hyprland.lua");
    if !directory.exists()
        && let Some(omarchy) = from("OMARCHY_PATH")
    {
        let ours = PathBuf::from(paths::to_windows(&omarchy))
            .join("config")
            .join("hypr");
        let copy = || -> std::io::Result<()> {
            std::fs::create_dir_all(&directory)?;
            for entry in std::fs::read_dir(&ours)? {
                let entry = entry?;
                std::fs::copy(entry.path(), directory.join(entry.file_name()))?;
            }
            Ok(())
        };
        copy().map_err(|error| format!("setting up {}: {error}", directory.display()))?;
    }
    Ok(config)
}

/// Where programs keep what they want to remember, for the profile log.
fn state() -> Result<PathBuf, String> {
    let from = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let home = from("XDG_STATE_HOME").or_else(|| Some(from("HOME")? + "/.local/state"));
    let home = home.ok_or("neither XDG_STATE_HOME nor HOME is set")?;
    Ok(PathBuf::from(paths::to_windows(&home)))
}

/// Pretend monitors that have names, as real ones do.
fn pretend_displays(count: usize) -> Displays {
    Box::new(move || {
        (1..=count)
            .map(|number| {
                let device = format!(r"\\.\DISPLAY{number}");
                let display = Display {
                    device: device.clone(),
                    make: "Winmakase".into(),
                    model: "Pretend".into(),
                    serial: number.to_string(),
                    refresh: 60.0,
                    ..Display::default()
                };
                (device, display)
            })
            .collect()
    })
}

/// Most of Omarchy's keys start a program, and some need more than what is pretended here.
const CHANGED_NOTHING: &str = "  \
It changed no window of the pretend desktop it was tried on. That is so for what starts a
  program, and for what needs another monitor.";

/// What a key is for, in the words of whoever put it there.
fn does(bind: &Bind) -> &str {
    let said = bind.options["description"].as_str();
    said.unwrap_or("something that has no description")
}

/// The pretend window manager, with two windows to act on.
fn pretend(monitors: usize) -> Mock {
    let mut mock = Mock::new(monitors);
    mock.open(0x1001, "Alacritty", "~", "1");
    mock.open(0x1002, "chrome", "Omarchy", "1");
    mock
}

fn check(config: PathBuf, monitors: usize, press: &[String]) -> Result<bool, String> {
    let mock = pretend(monitors);
    let trace = mock.trace.clone();
    let mut server = Server::new(
        Box::new(mock),
        Rc::new(Windows::default()),
        pretend_displays(monitors),
        config,
        true,
    )?;
    server.settings = settings::path();
    server.core.borrow_mut().pretend = true;
    server.load();
    server.settle();
    server.start(true);
    server.settle();
    for text in press {
        let chord = keys::parse(text);
        let ids: Vec<i64> = server
            .core
            .borrow()
            .binds
            .iter()
            .filter(|bind| bind.chord.reads_as(&chord))
            .map(|bind| bind.id)
            .collect();
        trace.borrow_mut().clear();
        for id in &ids {
            server.key(*id, true, None);
        }
        server.settle();
        let core = server.core.borrow();
        if ids.is_empty() {
            println!("{text}: nothing is on it");
        }
        for bind in core.binds.iter().filter(|bind| ids.contains(&bind.id)) {
            println!("{text}: {}", does(bind));
        }
        match &**trace.borrow() {
            [] if ids.is_empty() => {}
            [] => println!("{CHANGED_NOTHING}"),
            did => println!("  On the pretend desktop it was tried on: {did:?}"),
        }
        if win_keys::is_kept(&chord) {
            println!("  Windows keeps it for its own screen, and nothing can be put on it.");
        }
        if let Some(note) = win_keys::of(&core.binds, &core.settings, &chord) {
            println!("  On the Windows key: {note}.");
        }
    }
    // Before the summary, which goes to the same terminal.
    log::finish();
    let core = server.core.borrow();
    if press.is_empty() {
        println!("{}", win_keys::all(&core.binds, &core.settings));
        println!("Every key that has something on it, but for those that Windows does not report:");
        for bind in core.binds.iter().filter(|bind| bind.is_heard()) {
            println!("  {:32} {}", bind.chord.label(), does(bind));
        }
        println!();
    }
    let deaf = core
        .binds
        .iter()
        .filter(|bind| bind.chord.key.is_none())
        .count();
    println!(
        "binds: {} ({deaf} on keys Windows does not report)",
        core.binds.len()
    );
    println!("window rules: {}", core.rules.len());
    let there = core.loaded.iter().filter(|(_, changed)| changed.is_some());
    println!("files loaded: {}", there.count());
    println!("\nasked for and not done:");
    for (what, details) in &core.recorded {
        println!("  {what}: {}", details.len());
        for detail in details {
            println!("    {detail}");
        }
    }
    println!(
        "\noptions kept and not acted on:\n  {}",
        core.unused_options().join("\n  ")
    );
    println!("\nerrors: {}", core.errors.len());
    for error in &core.errors {
        println!("  {error}");
    }
    Ok(core.errors.is_empty())
}

fn run() -> Result<bool, String> {
    if let [flag, id] = std::env::args().skip(1).collect::<Vec<_>>().as_slice()
        && flag == "--show-permission"
    {
        return Ok(permission::activate(id));
    }
    if std::env::args().any(|argument| argument == "--help" || argument == "-h") {
        println!("{HELP}");
        return Ok(true);
    }
    let arguments = arguments(std::env::args().skip(1))?;
    if !arguments.summarise.is_empty() {
        let mut text = String::new();
        for path in &arguments.summarise {
            let log = std::fs::read(path);
            let log = log.map_err(|error| format!("{}: {error}", path.display()))?;
            text += &String::from_utf8_lossy(&log);
        }
        print!("{}", summary::summarise(&text));
        return Ok(true);
    }
    if arguments.give_back {
        println!("{}", noren::give_back());
        return Ok(true);
    }
    if arguments.forget {
        println!("{}", noren::forget());
        return Ok(true);
    }
    // It moves every window there is. The other two only pretend.
    if arguments.mock.is_none() && !arguments.check {
        noren::may_start(arguments.desk)?;
    }
    native::see_real_pixels();
    let config = arguments.config.map_or_else(default_config, Ok)?;
    let trace = std::env::var("WINMAKASE_HYPR_TRACE").is_ok_and(|value| value == "1");
    if arguments.check {
        log::open(arguments.log.as_deref(), true, trace, native::hurry);
        return check(config, arguments.mock.unwrap_or(1), &arguments.press);
    }
    native::end_after_apps();

    let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| "XDG_RUNTIME_DIR is not set")?;
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .ok()
        .filter(|signature| !signature.is_empty())
        .unwrap_or_else(|| format!("winmakase_{}", std::process::id()));
    // SAFETY: nothing else runs yet. Everything we start finds us by it.
    unsafe { std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", &signature) };
    // An agent may have started us, but what a key starts is not the agent's.
    let text = settings::path().and_then(|path| std::fs::read_to_string(path).ok());
    for name in settings::parse(&text.unwrap_or_default()).0.agent_marks {
        // SAFETY: the same.
        unsafe { std::env::remove_var(name) };
    }
    let home = PathBuf::from(paths::to_windows(&runtime))
        .join("hypr")
        .join(&signature);
    std::fs::create_dir_all(&home).map_err(|error| format!("{}: {error}", home.display()))?;
    log::open(
        Some(&arguments.log.unwrap_or_else(|| home.join("hyprland.log"))),
        false,
        trace,
        native::hurry,
    );

    let started = winmakase_profile::start("hypr", winmakase_profile::build!(), &state()?);
    match started {
        Ok(Some(folder)) => log::line(&format!("profile log in {}", folder.display())),
        Ok(None) => {}
        Err(error) => log::error(&format!("no profile log: {error}")),
    }

    let live = arguments.mock.is_none();
    if live && arguments.keeper.is_some() {
        noren_win::permission::listen(permission::changed);
    }
    let (backend, displays): (Box<dyn Backend>, Displays) = match arguments.mock {
        Some(monitors) => (Box::new(pretend(monitors)), pretend_displays(monitors)),
        None => (
            Box::new(noren::start(arguments.keeper.is_some())?),
            Box::new(native::displays),
        ),
    };
    // Of pretend monitors and windows there is nothing to remember.
    let met = || Ok::<_, String>(state()?.join("winmakase").join("monitors.json"));
    let options = Options {
        config,
        settings: settings::path(),
        // Commands default to on. Only the keeper opts this process in, so a
        // stand-alone window manager leaves existing caption colours alone.
        palette: (std::env::var("WINMAKASE_THEME_APPS").as_deref() == Ok("1"))
            .then(|| std::env::var("HOME").ok())
            .flatten()
            .map(|home| {
                PathBuf::from(paths::to_windows(&home))
                    .join(".local/state/omarchy/current/theme/colors.toml")
            }),
        met: live.then(met).transpose()?,
        runtime,
        signature,
        keys: live && arguments.use_keys,
        autostart: arguments.autostart,
        live,
        dry_run: !live,
        keeper: arguments.keeper,
    };
    server::run(options, backend, displays)?;
    Ok(true)
}

fn main() -> ExitCode {
    let ended = run();
    if let Err(error) = &ended {
        log::error(error);
        // Writes nothing when the profile log is not on yet.
        winmakase_profile::end("error");
    }
    log::finish();
    match ended {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("winmakase-hypr: {error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Arguments, String> {
        arguments(words.iter().map(ToString::to_string))
    }

    #[test]
    fn a_word_nobody_knows_is_named_beside_those_we_do_know() {
        // What started us while GlazeWM was a choice. Started all the same, we would go on
        // without what it wanted.
        let said = read(&["--autostart", "--backend", "noren", "--desk"]);
        let said = said.map(|_| ()).unwrap_err();
        assert!(said.starts_with("unknown option --backend\n"), "{said}");
        assert!(said.contains("\n  --desk "), "{said}");
        assert!(read(&["--autostart", "--desk"]).is_ok_and(|all| all.desk));
    }
}
