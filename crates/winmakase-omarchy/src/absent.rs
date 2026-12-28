//! What the shell keeps asking about and Windows does not have.
//!
//! Omarchy's scripts for these fail here, at the price of starting bash each
//! time, and the shell asks again on a timer. Each gets the answer Omarchy gives
//! where there is nothing to report, so its panel shows nothing it doesn't know.

use std::fs;
use std::ptr::null_mut;

use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, RegisterHotKey, UnregisterHotKey, VK_SNAPSHOT,
};
use windows_sys::w;

use crate::{Outcome, awake, i18n, ipc, launch, launch_commands, notify, out, session};

/// `omarchy-agent-usage-update [--force] [--limits-only] [--except <agent>] [agent...]`
///
/// Omarchy runs 23 Python scripts here, one for each agent, and each writes a
/// record of what that agent used. There is no Python here to run them with, and
/// no record is how Omarchy says that nothing is known. Records from elsewhere
/// are left as they are.
pub fn agent_usage_update(args: &[String]) -> Outcome {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--except" && args.next().is_none_or(String::is_empty) {
            return Err("--except needs an agent".into());
        }
    }
    // The widget lists this folder after every update, and that fails without it.
    let dir = session::state_home().join("omarchy/agents/usage");
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    Ok(0)
}

/// `omarchy-models`, a front for omarchy-local-ai, which only runs on Linux.
///
/// The three forms the shell runs by itself write what they find to files it
/// follows. No file means no models. Anybody else is told why.
pub fn models(args: &[String]) -> Outcome {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["refresh", "--quiet"] | ["network" | "status", "--write"] => Ok(0),
        _ => {
            eprintln!("Error: Omarchy's local models only run on Linux");
            Ok(127)
        }
    }
}

/// `omarchy-launch-versions`: the version the app grid shows under an app, from the
/// package it came with. No line means that nobody knows, and the grid shows none.
pub fn launch_versions(_: &[String]) -> Outcome {
    Ok(0)
}

/// `omarchy-capture-screenshot`: the same tool, which asks for the kind itself.
pub fn screenshot(_: &[String]) -> Outcome {
    launch_commands::open(&["ms-screenclip:".to_owned()])
}

/// `omarchy-capture-screenrecording`: Windows' Snipping Tool records, and it is not
/// asked how that goes. So nothing is ever running or to be stopped.
pub fn screenrecording(args: &[String]) -> Outcome {
    if args
        .iter()
        .any(|arg| arg == "--status" || arg == "--stop-recording")
    {
        return Ok(1);
    }
    launch_commands::open(&["ms-screenclip:?type=recording".to_owned()])
}

/// `winmakase-omarchy record`, for Alt and Print Screen, which windows.lua lets through to
/// Windows as well. Whoever took them with Windows, as screenshot programs do, has done his by
/// now, and nothing is recorded. Which program that is nobody has to know.
pub fn record(_: &[String]) -> Outcome {
    // SAFETY: the keys are for this thread, which has no window, and go back at once.
    let nobody_has_them = unsafe {
        RegisterHotKey(null_mut(), 1, MOD_ALT, u32::from(VK_SNAPSHOT)) != 0
            && UnregisterHotKey(null_mut(), 1) != 0
    };
    if nobody_has_them {
        return screenrecording(&[]);
    }
    Ok(0)
}

/// `omarchy-update-available`: updates come with Winmakase's installer and not
/// from pacman. It leaves one line for each in this file, and none means there is
/// nothing to update. That is exit code 1.
pub fn update_available(_: &[String]) -> Outcome {
    let file = session::state_home().join("winmakase/update-available");
    let updates = fs::read_to_string(file).unwrap_or_default();
    if updates.trim().is_empty() {
        return Ok(1);
    }
    out::say(updates.trim());
    Ok(0)
}

/// `omarchy-version`: the script asks pacman. It is written in Omarchy's folder too.
pub fn version(_: &[String]) -> Outcome {
    let file = session::omarchy_dir().map(|dir| dir.join("version"));
    let version = file.and_then(|file| fs::read_to_string(file).ok());
    let version = version.ok_or("There is no Omarchy here to ask for its version")?;
    out::say(version.trim());
    Ok(0)
}

fn night_light_is_windows() -> Result<(), String> {
    let page = "ms-settings:nightlight";
    notify::point_to_settings(
        "󰔎",
        "Windows has its own night light",
        "Switch it on the page in Settings that opens now.",
        page,
    )
    .map_err(|error| error.to_string())?;
    launch_commands::open(&[page.to_owned()]).map(drop)
}

/// `omarchy-toggle-nightlight [--status]`. Windows documents no way to switch its
/// night light or to ask about it, so it counts as off.
pub fn night_light(args: &[String]) -> Outcome {
    if args.first().is_some_and(|arg| arg == "--status") {
        out::say(r#"{"enabled":false,"temperature":null}"#);
        return Ok(0);
    }
    night_light_is_windows()?;
    Ok(1)
}

/// `omarchy-runs-hyprsunset`: Linux' night light. The shell only asks when somebody
/// switches the light, and starts that program unless the answer is yes.
pub fn runs_hyprsunset(_: &[String]) -> Outcome {
    night_light_is_windows()?;
    Ok(0)
}

/// For a window of Omarchy's that shows what its script says on stderr. The menu
/// leaves its rows for them out. The network panel can't: its buttons go by the
/// device's name and type, and so do its ping figures and the network's name.
pub fn not_yet(why: &str) -> Outcome {
    Err(why.into())
}

/// `omarchy-reminder`: they are systemd timers, so none is ever set, and whoever
/// asks for one has to know.
pub fn reminder(args: &[String]) -> Outcome {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["show" | "list", "-j" | "--json"] => {
            // The bar's row of signs asks this when it comes up. The one for Stay Awake
            // is among them, and doesn't tell anybody when it is clicked.
            awake::follow();
            let none = serde_json::json!({
                "count": 0,
                "active": false,
                "tooltip": i18n::text("reminder.setTooltip", &[]),
                "reminders": [],
            });
            out::say(none.to_string());
            Ok(0)
        }
        // Windows' Clock has timers and alarms, to set, to look at and to clear.
        ["-i" | "--interactive" | "show" | "clear"] => {
            launch_commands::open(&["ms-clock:".to_owned()])
        }
        [minutes, ..] if minutes.parse::<u32>().is_ok_and(|minutes| minutes > 0) => {
            notify::failure(
                "This reminder was not set",
                "Reminders don't work on Windows yet.",
            );
            Err("reminders don't work on Windows yet".into())
        }
        _ => launch::original("omarchy-reminder", args),
    }
}

/// For a key that somebody has just pressed. Pressing it again replaces the card.
fn say_absent(glyph: &str, headline: &str, body: &str) -> Outcome {
    ipc::call_quietly(&["notifications", "dismiss", headline]);
    notify::deliver(glyph, headline, body, "normal").map_err(|error| error.to_string())?;
    Ok(1)
}

/// `omarchy-menu-share [clipboard|file|folder] [path...]`: it hands them to LocalSend.
pub fn share(_: &[String]) -> Outcome {
    say_absent(
        "",
        "Nothing was shared",
        "Sharing with LocalSend doesn't work on Windows yet. Windows has its own: right-click a file and choose Share.",
    )
}

/// What there is instead of what a key of Omarchy's does: a name for windows.lua, an icon and
/// two lines.
const INSTEAD: &[(&str, &str, &str, &str)] = &[
    (
        "tiled-full-screen",
        "󰊓",
        "The window stays as it is",
        "Full screen inside a tile doesn't work on Windows. Super+F gives the window the whole screen.",
    ),
    (
        "transcode",
        "󰧸",
        "Nothing was converted",
        "Transcode doesn't work on Windows yet. Windows' Paint saves a picture in another format.",
    ),
    (
        "webcam",
        "󰖠",
        "There is no webcam picture",
        "Omarchy shows one while it records the screen. That doesn't work on Windows yet.",
    ),
];

/// `winmakase-omarchy instead <what>`, for the keys that windows.lua gives it.
pub fn instead(args: &[String]) -> Outcome {
    let asked = args.first().map_or("", String::as_str);
    let (_, glyph, headline, body) = INSTEAD
        .iter()
        .find(|(name, ..)| *name == asked)
        .ok_or_else(|| format!("nothing is said here about {asked:?}"))?;
    say_absent(glyph, headline, body)
}

/// `sudo` and `pkexec`: Omarchy's scripts get no administrator rights here, also
/// where Windows' own `sudo` is switched on. The session finds ours first.
pub fn as_administrator(args: &[String]) -> Outcome {
    // The one the desktop asks for by itself, when another city is chosen in the
    // clock's panel. It would end without a word.
    if args
        .iter()
        .any(|arg| arg.ends_with("/omarchy-apply-timezone"))
    {
        notify::point_to_settings(
            "󰥔",
            "Windows sets the time zone",
            "Change it in Settings, under Time & language and then Date & time.",
            "ms-settings:dateandtime",
        )
        .map_err(|error| error.to_string())?;
    }
    Err(
        "not available in this Winmakase session; this would change Windows as an administrator"
            .into(),
    )
}

/// `omarchy-tailscale-bridge`: it runs a second Tailscale beside the one this PC
/// may have, so there are never any bridges, and none can be added.
pub fn tailscale_bridge(args: &[String]) -> Outcome {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["list", "--json"] => out::say("[]"),
        ["list"] | ["browsers"] => {}
        _ => return Err("not available here: it would run a second Tailscale".into()),
    }
    Ok(0)
}

/// `omarchy-audio-sink-availability [sources]`
///
/// Omarchy lists the devices with nothing in their jack here, so that the audio
/// panel can leave them out. Windows takes such a device out of the list itself,
/// and the panel shows every device it is told nothing about.
pub fn audio_sink_availability(_: &[String]) -> Outcome {
    Ok(0)
}

/// `omarchy-audio-output-sink [sink]`
///
/// On Linux an output can be a sound effect with the real speakers behind it.
/// Windows keeps effects inside the device, so each output is its own. Without a
/// name Omarchy means the default one, and the panel takes an empty answer for that.
pub fn audio_output_sink(args: &[String]) -> Outcome {
    out::say(args.first().map_or("", String::as_str));
    Ok(0)
}

/// Whether Windows keeps restore points. It says 0 where that is off, and nothing where
/// it was never on.
fn restore_points_are_kept() -> bool {
    let (mut on, mut size) = (0_u32, 4);
    // SAFETY: the names end in a NUL, and Windows gets the size of what it writes to.
    let failed = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore"),
            w!("RPSessionInterval"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut on).cast(),
            &raw mut size,
        )
    };
    failed == 0 && on != 0
}

/// `omarchy-snapshot restore`: Windows' own System Restore, whose list is empty where
/// System Protection is off. The answer to anything else is that of Omarchy's script on
/// a PC without snapshots, which an update takes for a no.
pub fn snapshot(args: &[String]) -> Outcome {
    if !matches!(args, [word] if word == "restore") {
        return Ok(127);
    }
    if restore_points_are_kept() {
        return launch_commands::open(&["rstrui.exe".to_owned()]);
    }
    notify::point_to_settings(
        "󰁯",
        "There is nothing to restore",
        "Windows keeps no restore points while System Protection is off, and it is off on this PC. A click opens Windows' page for it.",
        "SystemPropertiesProtection.exe",
    )
    .map_err(|error| error.to_string())?;
    Ok(0)
}
