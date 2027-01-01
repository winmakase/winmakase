//! `winmakase`, for a terminal.

use std::path::PathBuf;
use std::process::ExitCode;

use winmakase_session::command::{self, Stopped};
use winmakase_session::place::Place;
use winmakase_session::session::{GONE, LET_GO};
use winmakase_session::settings::{Settings, Theirs};
use winmakase_session::setup::{self, Options};
use winmakase_session::{
    autostart, banners, clipboard, desk, git, monitors, report, taskbar, update, watch, weather,
};

const HELP: &str = "\
winmakase: a keyboard-first desktop for Windows, with Omarchy's shell

  winmakase start                    start it. It runs on when the terminal closes.
                                     --without-plugins turns off those you added
  winmakase stop                     stop it, and have the ordinary desktop back
  winmakase status                   whether it runs, and where its settings and logs are
  winmakase check                    whether start would work. Changes nothing
  winmakase keys [ALT+TAB ...]       what a key does here, and what is wrong in your own
                                     changes to the keys
  winmakase monitors                 your monitors, also those that are gone, by the names
                                     that Omarchy's settings want
  winmakase autostart on|off         start by itself when you sign in
  winmakase taskbar leave|hide       the Windows taskbar while it runs
  winmakase banners hide|leave       Windows' own notification banners. It hides them, as Omarchy's
                                     cards show the same, by Windows' Do Not Disturb
  winmakase clipboard on|off         Omarchy's clipboard history. Off deletes at once what it kept
  winmakase weather on|off           the weather in the bar, for which services outside learn
                                     where this PC roughly is
  winmakase report                   one file for a bug report. Nothing is sent
  winmakase omarchy ...              one of Omarchy's commands, as omarchy theme list.
                                     After setup, omarchy works without the first word
  winmakase update [ZIP]             how to get a newer version. It asks nobody. With a zip on
                                     this PC, take that one: your settings stay, and when it
                                     doesn't start, this version comes back
  winmakase back                     go back to the version before
  winmakase git                      copy bash and its programs from Git for Windows again.
                                     Setup did it, and a newer Git changes nothing by itself
  winmakase version

  winmakase setup                    after unpacking: fonts, Start menu, PATH, for you only.
                                     Needs Git for Windows, and copies bash from it.
                                     --no-clipboard and --no-weather turn those off, and
                                     --leave-banners has Windows' notification banners stay
  winmakase remove [--everything]    undo that. Your settings and themes stay, unless
                                     you ask for everything";

fn main() -> ExitCode {
    desk::see_real_pixels();
    let words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words.first() {
        // It gets the words as they were typed, and its exit code is ours.
        Some(&"omarchy") => command::omarchy(std::env::args_os().skip(2)),
        Some(&"keys") => command::keys(&words[1..]),
        // Only when the keeper's own program can't.
        Some(&GONE) => Ok(command::keeper_gone()),
        Some(&LET_GO) => Ok(command::let_go()),
        _ => run(&words).map(|well| i32::from(!well)),
    };
    match done {
        Ok(code) => std::process::exit(code),
        Err(why) => {
            eprintln!("winmakase: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<bool, String> {
    match words {
        ["start"] => command::start(false),
        ["start", command::WITHOUT_PLUGINS] => command::start(true),
        ["stop"] => command::stop("winmakase stop", true).map(|stopped| match stopped {
            Stopped::Whole => true,
            Stopped::WasNotRunning => {
                println!("Winmakase isn't running.");
                true
            }
            Stopped::With(_) => false,
        }),
        ["status"] => command::status().map(|()| true),
        ["check"] => command::look(),
        ["monitors"] => {
            println!("{}", monitors::list(&Place::here()?)?);
            Ok(true)
        }
        ["autostart", turn @ ("on" | "off")] => {
            let place = Place::here()?;
            let refused = autostart::turn(&place, *turn == "on")?;
            println!(
                "Winmakase {}.",
                if *turn == "on" {
                    "starts by itself from your next sign-in"
                } else {
                    "no longer starts by itself"
                }
            );
            if let Some(why) = refused {
                println!(
                    "It comes after your other programs that do, as Windows refused a task for it: {why}"
                );
            }
            Ok(true)
        }
        ["autostart"] => {
            println!("{}", if autostart::is_on() { "on" } else { "off" });
            Ok(true)
        }
        ["taskbar"] => settings().map(|settings| {
            println!("{}", settings.taskbar.word());
            true
        }),
        ["taskbar", what] => {
            let settings = change("taskbar", what)?;
            println!(
                "From the next start the Windows taskbar {}.",
                if settings.taskbar == Theirs::Hide {
                    "hides while Winmakase runs. Ctrl+Esc still opens Start"
                } else {
                    "stays, with Omarchy's dock above it"
                }
            );
            if let Some(why) = taskbar::covers_the_dock(settings.taskbar) {
                println!("Note: {why}");
            }
            Ok(true)
        }
        ["banners"] => settings().map(|settings| {
            println!("{}", settings.banners.word());
            true
        }),
        ["banners", what] => {
            let settings = change("banners", what)?;
            println!("From the next start {}.", banners::about(settings.banners));
            if settings.banners == Theirs::Hide && !banners::cards_come() {
                println!("Note: {}", banners::NO_CARDS);
            }
            Ok(true)
        }
        ["clipboard"] => {
            let on = clipboard::is_on(&Place::here()?)?;
            println!("{}", if on { "on" } else { "off" });
            Ok(true)
        }
        ["clipboard", turn @ ("on" | "off")] => {
            let place = Place::here()?;
            clipboard::turn(&place, *turn == "on")?;
            println!(
                "{}",
                if *turn == "on" {
                    "Omarchy keeps what you copy, in files in your Winmakase folder, which other users of this PC can't read."
                } else {
                    "Omarchy no longer keeps what you copy, and what it had is deleted."
                }
            );
            Ok(true)
        }
        ["weather"] => {
            let on = weather::is_on(&Place::here()?)?;
            println!("{}", if on { "on" } else { "off" });
            Ok(true)
        }
        ["weather", turn @ ("on" | "off")] => {
            let place = Place::here()?;
            weather::turn(&place, *turn == "on")?;
            println!("{}", weather::about(&place));
            Ok(true)
        }
        ["report", rest @ ..] => match rest {
            [] => report::write(false),
            ["--yes"] => report::write(true),
            _ => help(false),
        },
        // -y is for the ways of installing that can do more than say how.
        ["update"] | ["update", "-y"] => {
            println!("{}", command::update(&Place::here()?));
            Ok(true)
        }
        ["update", zip] if !zip.starts_with('-') => update::from_zip(zip),
        ["back"] => setup::back(),
        ["setup", rest @ ..] => {
            let mut options = Options {
                data: None,
                path: true,
                clipboard: true,
                weather: true,
                banners: true,
                by: None,
            };
            let mut rest = rest.iter();
            while let Some(word) = rest.next() {
                match (*word, rest.as_slice().first()) {
                    ("--no-path", _) => options.path = false,
                    ("--no-clipboard", _) => options.clipboard = false,
                    ("--no-weather", _) => options.weather = false,
                    ("--leave-banners", _) => options.banners = false,
                    ("--by", Some(who)) if setup::BY.contains(who) => {
                        options.by = Some((*who).to_owned());
                        rest.next();
                    }
                    ("--data", Some(folder)) => {
                        options.data = Some(PathBuf::from(folder));
                        rest.next();
                    }
                    _ => return help(false),
                }
            }
            setup::setup(options).map(|()| true)
        }
        ["git"] => git::again().map(|()| true),
        ["git", "find"] => git::find().map(|()| true),
        ["wait-for-colours", app] => {
            setup::wait_for_colours(std::path::Path::new(app));
            Ok(true)
        }
        ["remove"] => setup::remove(false),
        ["remove", "--everything"] => setup::remove(true),
        ["version" | "--version"] => {
            let build = winmakase_session::build();
            println!(
                "winmakase {} ({}, {})",
                build.version, build.commit, build.profile
            );
            Ok(true)
        }
        [] | ["help" | "--help" | "-h"] => help(true),
        _ => help(false),
    }
}

fn help(asked: bool) -> Result<bool, String> {
    println!(
        "{HELP}\n\nIf the keyboard stops answering, {} stops it too.",
        watch::KEY
    );
    Ok(asked)
}

fn settings() -> Result<Settings, String> {
    Settings::read(&Place::here()?.data)
}

fn change(name: &str, value: &str) -> Result<Settings, String> {
    Settings::change(&Place::here()?.data, name, value)
}
