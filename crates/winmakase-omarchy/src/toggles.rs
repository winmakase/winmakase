//! The switches Omarchy keeps as empty files under `~/.local/state/omarchy`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Outcome, awake, ipc, launch, menu, out, session};

fn flag(name: &str) -> PathBuf {
    session::state_dir().join("toggles").join(name)
}

pub fn is_on(name: &str) -> bool {
    flag(name).is_file()
}

fn set(path: &Path, on: bool) -> Result<(), String> {
    let done = if on {
        path.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| {
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .map(drop)
            })
    } else {
        match fs::remove_file(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    };
    done.map_err(|error| format!("{}: {error}", path.display()))
}

fn switch(name: &str, action: &str) -> Result<(), String> {
    let on = match action {
        "toggle" | "" => !is_on(name),
        "on" => true,
        "off" => false,
        _ => return Err("Usage: omarchy-toggle <flag-name> [toggle|on|off]".into()),
    };
    set(&flag(name), on)
}

/// `omarchy-toggle <flag-name> [toggle|on|off]`
pub fn toggle(args: &[String]) -> Outcome {
    let name = args
        .first()
        .ok_or("Usage: omarchy-toggle <flag-name> [toggle|on|off]")?;
    switch(name, args.get(1).map_or("toggle", String::as_str))?;
    menu::refresh();
    Ok(0)
}

/// `omarchy-toggle-enabled <flag-name>`
pub fn enabled(args: &[String]) -> Outcome {
    Ok(i32::from(!args.first().is_some_and(|name| is_on(name))))
}

/// `omarchy-toggle-bar [toggle|on|off]`, where on hides the bar.
pub fn bar(args: &[String]) -> Outcome {
    switch("bar-off", args.first().map_or("toggle", String::as_str))?;
    // The shell watches the flag, but can miss two changes close together.
    ipc::call_quietly(&["omarchy.bar", "syncHidden"]);
    menu::refresh();
    Ok(0)
}

/// `omarchy-toggle-idle [toggle|stay-awake|allow-idle|status]`
pub fn idle(args: &[String]) -> Outcome {
    let file = awake::switch();
    let awake = file.is_file();
    let wanted = match args.first().map_or("toggle", String::as_str) {
        "toggle" => !awake,
        "stay-awake" | "awake" | "on" => true,
        "allow-idle" | "idle" | "off" => false,
        "status" | "--status" => {
            out::say(if awake {
                r#"{"enabled":true,"class":"enabled","tooltip":"Allow Idle Lock & Screensaver"}"#
            } else {
                r#"{"enabled":false,"class":"disabled","tooltip":"Stay Awake"}"#
            });
            return Ok(0);
        }
        _ => {
            return Err("Usage: omarchy-toggle-idle [toggle|stay-awake|allow-idle|status]".into());
        }
    };
    set(&file, wanted)?;
    awake::follow();
    out::say(if wanted { "disabled" } else { "enabled" });
    menu::refresh();
    Ok(0)
}

/// `omarchy-toggle-notification-silencing`
pub fn silence(_: &[String]) -> Outcome {
    ipc::call_quietly(&["notifications", "toggleDnd"]);
    ipc::call_quietly(&["omarchy.indicators", "refresh"]);
    awake::follow();
    Ok(0)
}

/// Where the shell writes whether it is silent, within a quarter of a second, whether the
/// menu, a key or the bar's sign made it so.
pub fn silence_file() -> PathBuf {
    session::state_dir().join("notifications/quiet.json")
}

pub fn silent() -> Result<bool, String> {
    let text = session::read(&silence_file());
    let text = text.map_err(|error| format!("whether notifications are silenced: {error}"))?;
    let read = serde_json::from_str::<serde_json::Value>(&text).unwrap_or_default();
    Ok(read["dnd"] == true)
}

/// `winmakase-omarchy silenced`: for the menu, which is built before there is a shell to ask.
pub fn silenced(_: &[String]) -> Outcome {
    Ok(i32::from(!silent()?))
}

/// `omarchy-toggle-screensaver`: Windows has the screen saver and the lock, so its own dialog
/// for both opens.
pub fn screensaver(_: &[String]) -> Outcome {
    let dialog = ["shell32.dll,Control_RunDLL", "desk.cpl,,1"].map(str::to_owned);
    launch::app("rundll32.exe", &dialog, None).map_err(|error| error.to_string())?;
    Ok(0)
}

fn saved_layout(file: &str, name: &str) -> Option<String> {
    let folder = session::state_home().join("omarchy/workspace-layouts");
    let text = fs::read_to_string(folder.join(file)).ok()?;
    let (_, rest) = text.split_once(&format!("{name} = \""))?;
    Some(rest.split_once('"')?.0.to_owned())
}

/// The menu asks the read-only forms of these shell scripts before the shell starts.
/// Read their saved choices in the same order, without running Bash.
pub fn hypr_choice(name: &str, args: &[String]) -> Option<(i32, String)> {
    let flag = |key: &str| {
        session::state_home()
            .join("omarchy/toggles/hypr")
            .join(format!("{key}.lua"))
            .is_file()
    };
    let choice = match (name, args) {
        ("omarchy-hyprland-toggle-enabled", [key]) => {
            let enabled = is_on(&format!("hypr/{key}.lua"));
            return Some((i32::from(!enabled), String::new()));
        }
        ("omarchy-hyprland-corners", []) => {
            if flag("corners-sharp") {
                "sharp"
            } else if flag("corners-rounded") {
                "rounded"
            } else {
                "theme"
            }
        }
        ("omarchy-hyprland-window-transparency", []) => {
            if flag("window-opaque") {
                "opaque"
            } else if flag("window-glassy") {
                "glassy"
            } else {
                "transparent"
            }
        }
        ("omarchy-hyprland-workspace-layout-default", []) => {
            return Some((0, saved_layout("default.lua", "default")?));
        }
        _ => return None,
    };
    Some((0, choice.into()))
}

/// The layout of a workspace, by what Omarchy's commands have saved for it.
fn layout_of(workspace: &Value) -> String {
    saved_layout(&format!("{}.lua", workspace["id"]), "mode")
        .or_else(|| saved_layout("default.lua", "default"))
        .or_else(|| Some(workspace["tiledLayout"].as_str()?.to_owned()))
        .unwrap_or_else(|| "dwindle".into())
}

/// Omarchy's third layout, scrolling, isn't built here: the windows would stay tiles, and its
/// card would say otherwise. So there are two to go between.
fn next_layout(now: &str, back: bool) -> &'static str {
    match now {
        "dwindle" => "floating",
        "scrolling" if back => "floating",
        _ => "dwindle",
    }
}

/// `omarchy-hyprland-workspace-layout-toggle [back|dwindle|floating|scrolling]`
pub fn layout(args: &[String]) -> Outcome {
    const NAME: &str = "omarchy-hyprland-workspace-layout-toggle";
    let back = match args.first().map(String::as_str) {
        None | Some("next") => false,
        Some("back") => true,
        Some("scrolling") => return Err("The scrolling layout doesn't work on Windows yet".into()),
        Some(_) => return launch::original(NAME, args),
    };
    let workspace = ipc::hyprland("j/activeworkspace").map_err(|error| error.to_string())?;
    let workspace = serde_json::from_str(&workspace).map_err(|error| error.to_string())?;
    let next = next_layout(&layout_of(&workspace), back);
    launch::original(NAME, &[next.to_owned()])
}

/// `omarchy-state <set|clear> <state-name-or-pattern>`
pub fn state(args: &[String]) -> Outcome {
    const USAGE: &str = "Usage: omarchy-state <set|clear> <state-name-or-pattern>";
    let [action, name] = args else {
        return Err(USAGE.into());
    };
    let dir = session::state_dir();
    match action.as_str() {
        "set" if name.contains(['/', '\\']) || name == "." || name == ".." => {
            eprintln!("Invalid state name: {name}");
            Ok(2)
        }
        "set" => set(&dir.join(name), true).map(|()| 0),
        "clear" => {
            let entries = fs::read_dir(&dir).into_iter().flatten().flatten();
            for entry in entries.filter(|entry| entry.path().is_file()) {
                if glob(name, &entry.file_name().to_string_lossy()) {
                    set(&entry.path(), false)?;
                }
            }
            Ok(0)
        }
        _ => Err(USAGE.into()),
    }
}

/// `*` and `?`, as `find -name` reads them.
fn glob(pattern: &str, name: &str) -> bool {
    let mut letters = pattern.chars();
    match letters.next() {
        None => name.is_empty(),
        Some('*') => name
            .char_indices()
            .map(|(at, _)| at)
            .chain([name.len()])
            .any(|at| glob(letters.as_str(), &name[at..])),
        Some(wanted) => {
            let mut rest = name.chars();
            rest.next().is_some_and(|c| {
                (wanted == '?' || wanted == c) && glob(letters.as_str(), rest.as_str())
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{glob, next_layout};

    #[test]
    fn no_way_round_the_layouts_stops_at_scrolling() {
        for back in [false, true] {
            assert_eq!(next_layout("dwindle", back), "floating");
            assert_eq!(next_layout("floating", back), "dwindle");
            assert_ne!(next_layout("scrolling", back), "scrolling");
        }
    }

    #[test]
    fn clearing_a_pattern_takes_only_what_it_names() {
        // What omarchy-system clears before a reboot.
        assert!(glob("re*-required", "reboot-required"));
        assert!(glob("re*-required", "restart-shell-required"));
        assert!(!glob("re*-required", "preinstalls-removed"));
        assert!(!glob("re*-required", "reboot-required.bak"));
    }
}
