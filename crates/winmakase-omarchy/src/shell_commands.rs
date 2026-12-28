//! The commands that only pass something on to the running shell.

use serde_json::json;

use crate::{Outcome, ipc, menu, out};

const SHELL_USAGE: &str = "Usage: omarchy-shell [-q] <target> <method> [args...]";

/// `omarchy-shell [-q] <target> <method> [args...]`
pub fn shell(args: &[String]) -> Outcome {
    let quiet = args.first().is_some_and(|arg| arg == "-q");
    let words: Vec<&str> = args
        .iter()
        .skip(usize::from(quiet))
        .map(String::as_str)
        .collect();
    if matches!(words.first(), None | Some(&("-h" | "--help"))) {
        out::say(SHELL_USAGE);
        return Ok(0);
    }
    let answer = if words.len() < 2 {
        Err(SHELL_USAGE.to_owned())
    } else {
        ipc::call(&words).map_err(|error| error.to_string())
    };
    let code = match answer {
        _ if quiet => Ok(0),
        Ok(output) => {
            if !output.is_empty() {
                out::say(output);
            }
            Ok(0)
        }
        Err(error) => Err(error),
    };
    if words.get(2) == Some(&"omarchy.menu") {
        opened();
    }
    code
}

/// The menu is on its way up. What its rows were last built from may have been
/// changed since by the shell itself, so look again without holding it back.
fn opened() {
    menu::refresh();
}

fn pass_on(words: &[&str]) -> Outcome {
    let output = ipc::call(words).map_err(|error| error.to_string())?;
    if !output.is_empty() {
        out::say(output);
    }
    Ok(0)
}

/// `omarchy-menu [toggle|summon|close|refresh|ping] [route]`
pub fn menu(args: &[String]) -> Outcome {
    let verb = args.first().map_or("toggle", String::as_str);
    let route = args.get(1).map_or("root", String::as_str);
    let payload = json!({ "menu": route }).to_string();
    match verb {
        "toggle" | "summon" => {
            let code = pass_on(&["shell", verb, "omarchy.menu", &payload])?;
            opened();
            Ok(code)
        }
        "close" => pass_on(&["shell", "hide", "omarchy.menu"]),
        "refresh" | "ping" => {
            if verb == "refresh" {
                // The shell only reads our rows again, and what they depend on may have changed.
                menu::refresh();
            }
            pass_on(&["shell", "call", "omarchy.menu", verb, "{}"])
        }
        "-h" | "--help" | "help" => {
            out::say("Usage: omarchy menu [toggle|summon|close|refresh|ping] [route]");
            Ok(0)
        }
        other => {
            eprintln!("omarchy-menu: unknown verb '{other}'. Try 'omarchy menu --help'.");
            Ok(2)
        }
    }
}

/// `omarchy-menu-emoji`
pub fn emojis(_: &[String]) -> Outcome {
    pass_on(&["shell", "toggle", "omarchy.emojis"])
}

/// `omarchy-osd [-i icon] [-m message] [-p 0-100] [-d ms] [--audio-sink name]`
pub fn osd(args: &[String]) -> Outcome {
    let (mut icon, mut message, mut progress, mut duration, mut sink) = ("", "", "", "", "");
    let mut words = args.iter().map(String::as_str);
    while let Some(option) = words.next() {
        let slot = match option {
            "-i" | "--icon" => &mut icon,
            "-m" | "--message" => &mut message,
            "-p" | "--progress" => &mut progress,
            "-d" | "--duration" => &mut duration,
            "--audio-sink" => &mut sink,
            other => return Err(format!("Unknown OSD option: {other}")),
        };
        *slot = words.next().unwrap_or("");
    }
    show_osd(icon, message, progress, duration, sink);
    Ok(0)
}

pub fn show_osd(icon: &str, message: &str, progress: &str, duration: &str, sink: &str) {
    let progress_text = if progress.is_empty() {
        String::new()
    } else {
        format!("{progress}%")
    };
    let payload = json!({
        "icon": icon,
        "message": message,
        "value": progress,
        "progressText": progress_text,
        "max": "100",
        "duration": duration,
        "audioSink": sink,
    });
    ipc::call_quietly(&["osd", "show", &payload.to_string()]);
}
