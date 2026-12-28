//! `omarchy-menu-keybindings`: what every key does, for the menu to list.
//!
//! Omarchy's script reads the Lua source and a keyboard map to learn what the
//! compositor will not say. The stand-in for Hyprland does say it, so what is left
//! is naming the chords and putting the ones people look for first.

use std::fs;

use serde::Deserialize;
use serde_json::Value;

use crate::{Outcome, i18n, ipc, out, session};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Bind {
    modmask: u32,
    key: String,
    keycode: u32,
    description: String,
    dispatcher: String,
    arg: String,
    enabled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    chord: String,
    action: String,
    dispatcher: String,
    arg: String,
}

/// The column the arrows line up in.
const COLUMN: usize = 35;

/// Actions whose second chord is a true alternative to the first.
const ONE_ROW: [&str; 2] = ["Close window", "Calculator"];

fn modifiers(mask: u32) -> String {
    [(64, "SUPER"), (1, "SHIFT"), (4, "CTRL"), (8, "ALT")]
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join(" ")
}

/// X11 key codes a bind can name, on a US keyboard.
fn key_name(bind: &Bind) -> String {
    let key = bind.key.rsplit(" + ").next().unwrap_or("");
    let code = key
        .strip_prefix("code:")
        .and_then(|code| code.parse().ok())
        .unwrap_or(if key.is_empty() { bind.keycode } else { 0 });
    let named = match code {
        10..=18 => return (code - 9).to_string(),
        19 => "0",
        20 => "MINUS",
        21 => "EQUAL",
        49 => "~",
        59 => "COMMA",
        60 => "PERIOD",
        61 => "SLASH",
        0 => match key {
            "comma" => "COMMA",
            "grave" => "~",
            "period" => "PERIOD",
            "minus" => "MINUS",
            "equal" => "EQUAL",
            "slash" => "SLASH",
            "mouse:272" => "LEFT MOUSE BUTTON",
            "mouse:273" => "RIGHT MOUSE BUTTON",
            "mouse:274" => "MIDDLE MOUSE BUTTON",
            other => other,
        },
        _ => return format!("code:{code}"),
    };
    named.to_owned()
}

fn records(binds: &[Bind]) -> Vec<Record> {
    let mut records: Vec<Record> = Vec::new();
    for bind in binds.iter().filter(|bind| bind.enabled != Some(false)) {
        // Code 201 is the Copilot key, which only repeats another chord.
        if bind.description.is_empty() || bind.keycode == 201 {
            continue;
        }
        let (held, key) = (modifiers(bind.modmask), key_name(bind));
        let chord = if held.is_empty() {
            key
        } else {
            format!("{held} + {key}")
        };
        let same = records.iter_mut().rev().find(|record| {
            record.action == bind.description
                && record.dispatcher == bind.dispatcher
                && record.arg == bind.arg
        });
        if let Some(first) = same {
            if first.chord == chord {
                continue;
            }
            let together = format!("{} / {chord}", first.chord);
            if ONE_ROW.contains(&&*first.action)
                && !bind.dispatcher.is_empty()
                && together.chars().count() <= COLUMN
            {
                first.chord = together;
                continue;
            }
        }
        records.push(Record {
            chord,
            action: bind.description.clone(),
            dispatcher: bind.dispatcher.clone(),
            arg: bind.arg.clone(),
        });
    }
    records.sort_by_cached_key(|record| (rank(record), row(record, &record.action)));
    records
}

/// Where a binding goes in the list. The order is Omarchy's.
fn rank(record: &Record) -> u32 {
    let action = record.action.as_str();
    let chord = record.chord.split(" / ").next().unwrap_or("");
    let has = |text: &str| action.contains(text) || chord.contains(text);
    let second_browser = chord.contains("SUPER SHIFT") && chord.contains('B') && has("Browser");
    let moves_workspace = ["Switch", "Next", "Former", "Previous"].iter().any(|word| {
        action
            .find(word)
            .is_some_and(|at| action[at..].contains("workspace"))
    });
    // The last that applies wins, as in the script this follows.
    [
        (has("Keybindings"), 0),
        (has("Omarchy menu"), 1),
        (has("Terminal"), 2),
        (has("Browser") && !has("Browser (") && !second_browser, 3),
        (has("File manager") && !has("File manager (cwd)"), 4),
        (has("Launch apps"), 5),
        (has("System menu"), 6),
        (has("Theme menu"), 7),
        (has("Full screen"), 8),
        (has("Full width"), 9),
        (has("Close window"), 10),
        (has("Close all windows"), 11),
        (has("Lock system"), 12),
        (has("Toggle window floating"), 13),
        (has("Toggle window split"), 14),
        (has("Pop window"), 15),
        (has("Universal"), 16),
        (has("Clipboard"), 17),
        (has("Audio controls"), 18),
        (has("Bluetooth controls"), 19),
        (has("Wifi controls"), 20),
        (has("Emojis"), 21),
        (has("Color picker"), 22),
        (has("Screenshot"), 23),
        (has("Screenrecording"), 24),
        (has("Tmux"), 25),
        (has("Herdr"), 26),
        (second_browser, 27),
        (has("File manager (cwd)"), 28),
        (moves_workspace, 29),
        (has("Move window to workspace"), 30),
        (has("Move window silently to workspace"), 31),
        (has("Swap window"), 32),
        (has("Focus"), 33),
        (action.ends_with("Move window"), 34),
        (has("Resize window"), 35),
        (has("Expand window"), 36),
        (has("Shrink window"), 37),
        (has("scratchpad") || has("Quake console"), 38),
        (has("notification"), 39),
        (has("Toggle window transparency"), 40),
        (has("Toggle workspace gaps"), 41),
        (has("Toggle nightlight"), 42),
        (has("Toggle locking"), 43),
        (has("group"), 94),
        (has("Scroll active workspace"), 95),
        (has("Cycle to"), 96),
        (has("Reveal active"), 97),
        (has("Apple Display"), 98),
        (has("XF86"), 99),
        (has("Tmux keybindings"), 100),
        (has("Herdr keybindings"), 101),
    ]
    .iter()
    .rev()
    .find(|(applies, _)| *applies)
    .map_or(50, |(_, rank)| *rank)
}

fn row(record: &Record, action: &str) -> String {
    let Record {
        chord,
        dispatcher,
        arg,
        ..
    } = record;
    format!("{chord:<COLUMN$} → {action}\t{dispatcher}\t{arg}")
}

/// The description in the user's language. "Switch to workspace 3" is listed as
/// "Switch to workspace %1".
fn translated(action: &str, catalog: &Value) -> String {
    let found = |text: &str| {
        let text = catalog.get(text)?.as_str()?;
        (!text.is_empty()).then(|| text.to_owned())
    };
    if let Some(exact) = found(action) {
        return exact;
    }
    let mut pattern = String::new();
    let mut numbers: Vec<String> = Vec::new();
    let mut in_number = false;
    for c in action.chars() {
        if c.is_ascii_digit() {
            if !in_number {
                numbers.push(String::new());
                pattern.push_str(&format!("%{}", numbers.len()));
            }
            numbers.last_mut().expect("just added").push(c);
        } else {
            pattern.push(c);
        }
        in_number = c.is_ascii_digit();
    }
    let Some(mut text) = found(&pattern).filter(|_| !numbers.is_empty()) else {
        return action.to_owned();
    };
    for (index, number) in numbers.iter().enumerate() {
        text = text.replace(&format!("%{}", index + 1), number);
    }
    text
}

fn list() -> Result<Vec<String>, String> {
    let answer = ipc::hyprland("j/binds").map_err(|error| error.to_string())?;
    let binds: Vec<Bind> = serde_json::from_str(&answer).map_err(|error| error.to_string())?;
    let language = i18n::language();
    let catalog = session::omarchy_dir()
        .filter(|_| language != "en")
        .map(|dir| {
            dir.join("default/i18n")
                .join(language)
                .join("keybindings.json")
        })
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    Ok(records(&binds)
        .iter()
        .map(|record| row(record, &translated(&record.action, &catalog)))
        .collect())
}

fn dispatch(dispatcher: &str, arg: &str) -> Outcome {
    let request = match dispatcher {
        "" => return Ok(1),
        "exec" => format!("dispatch hl.dsp.exec_cmd({})", Value::from(arg)),
        "lua" => format!("dispatch {arg}"),
        other => format!("dispatch {other} {arg}").trim_end().to_owned(),
    };
    let answer = ipc::hyprland(&request).map_err(|error| error.to_string())?;
    if answer.trim().is_empty() || answer.trim() == "ok" {
        Ok(0)
    } else {
        Err(answer.trim().to_owned())
    }
}

/// `omarchy-menu-keybindings [--records|--print|--dispatch <dispatcher> <arg>]`
pub fn menu(args: &[String]) -> Outcome {
    let word = |at: usize| args.get(at).map_or("", String::as_str);
    match word(0) {
        "--records" => list()?.iter().for_each(out::say),
        "--print" | "-p" => {
            for row in list()? {
                out::say(row.split('\t').next().unwrap_or(""));
            }
        }
        "--dispatch" => return dispatch(word(1), word(2)),
        _ => {
            ipc::call(&[
                "shell",
                "toggle",
                "omarchy.menu",
                r#"{"mode":"keybindings"}"#,
            ])
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(modmask: u32, key: &str, description: &str) -> Bind {
        Bind {
            modmask,
            key: key.into(),
            description: description.into(),
            dispatcher: "lua".into(),
            arg: description.to_lowercase(),
            ..Bind::default()
        }
    }

    #[test]
    fn rows_are_in_the_order_people_look_for_them() {
        let listed = records(&[
            bind(64, "code:12", "Switch to workspace 3"),
            bind(64, "J", "Toggle window split"),
            bind(64, "Q", "Close window"),
            bind(64, "W", "Close window"),
            bind(64, "K", "Keybindings"),
            bind(65, "F", "File manager"),
            bind(0, "", ""),
        ]);
        let shown: Vec<&str> = listed.iter().map(|record| &*record.chord).collect();
        assert_eq!(
            shown,
            [
                "SUPER + K",
                "SUPER SHIFT + F",
                "SUPER + Q / SUPER + W",
                "SUPER + J",
                "SUPER + 3"
            ]
        );
    }

    #[test]
    fn a_numbered_action_finds_its_translation() {
        let catalog = serde_json::json!({ "Switch to workspace %1": "Skift til %1" });
        assert_eq!(
            translated("Switch to workspace 10", &catalog),
            "Skift til 10"
        );
        assert_eq!(translated("My own thing", &catalog), "My own thing");
    }
}
