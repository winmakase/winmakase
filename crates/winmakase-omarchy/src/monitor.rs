//! The displays, as whoever plays Hyprland describes them.

use serde_json::{Map, Value, json};
use winmakase_stats::brightness::{self, built_in};

use crate::{Outcome, ipc, launch_commands, out, session};

/// `omarchy-monitor-state`: nine lines for the monitor panel.
pub fn state(_: &[String]) -> Outcome {
    let monitors = ipc::hyprland("j/monitors all")
        .ok()
        .and_then(|answer| serde_json::from_str(&answer).ok())
        .unwrap_or_default();
    let mirror = session::state_dir().join("toggles/hypr/internal-monitor-mirror.lua");
    let own = brightness::own_screen()
        .and_then(|screen| brightness::level(&screen).map(|level| (screen, level)));
    let level = |name: &str| {
        let (screen, level) = own.as_ref()?;
        screen.is(name).then_some(*level)
    };
    out::say(describe(monitors, mirror.is_file(), level));
    Ok(0)
}

/// Something Omarchy sets for one display and Windows keeps to its own settings.
///
/// Without a value it prints the current one, as Omarchy's script does. Asked for
/// another, it opens the page where that is done.
fn setting(
    args: &[String],
    usage: &str,
    accepts: impl Fn(&str) -> bool,
    read: impl Fn(&Value) -> Option<String>,
) -> Outcome {
    let usage = format!("Usage: {usage}");
    let (name, wanted) = match args {
        [flag, name, rest @ ..] if flag == "--monitor" && !name.is_empty() => {
            (Some(name), rest.first())
        }
        [flag, ..] if flag == "--monitor" => return Err(usage),
        _ => (None, args.first()),
    };
    match wanted.map(String::as_str) {
        None => {
            let answer = ipc::hyprland("j/monitors").map_err(|error| error.to_string())?;
            let monitors: Vec<Value> =
                serde_json::from_str(&answer).map_err(|error| error.to_string())?;
            let value = monitors
                .iter()
                .find(|monitor| match name {
                    Some(name) => monitor["name"] == name.as_str(),
                    None => monitor["focused"] == true,
                })
                .and_then(read)
                .ok_or_else(|| {
                    format!(
                        "No such monitor: {}",
                        name.map_or("focused", String::as_str)
                    )
                })?;
            out::say(value);
            Ok(0)
        }
        Some("-h" | "--help") => {
            out::say(usage);
            Ok(0)
        }
        Some(wanted) if accepts(wanted) => left_to_windows(),
        Some(_) => Err(usage),
    }
}

/// Windows' own page for it opens. Nothing was changed, so this never counts as a success.
fn left_to_windows() -> Outcome {
    launch_commands::open(&["ms-settings:display".to_owned()])?;
    Ok(1)
}

/// `omarchy-hyprland-monitor-scaling`. Windows documents no way for a program to
/// set the scale.
pub fn scaling(args: &[String]) -> Outcome {
    setting(
        args,
        "omarchy-hyprland-monitor-scaling [--monitor NAME] [up|down|SCALE]",
        |wanted| {
            matches!(wanted, "up" | "down")
                || wanted
                    .parse::<f64>()
                    .is_ok_and(|scale| (1.0..=4.0).contains(&scale))
        },
        |monitor| Some(short(monitor["scale"].as_f64()?)),
    )
}

/// `omarchy-hyprland-monitor-resolution`. The panel's refresh rates come here too.
pub fn resolution(args: &[String]) -> Outcome {
    setting(
        args,
        "omarchy-hyprland-monitor-resolution [--monitor NAME] [WIDTHxHEIGHT[@RATE]]",
        |wanted| {
            let (size, rate) = wanted.split_once('@').unwrap_or((wanted, "0"));
            let whole = |text: &str| text.parse::<u32>().is_ok();
            rate.parse::<f64>().is_ok()
                && size
                    .split_once('x')
                    .is_some_and(|(w, h)| whole(w) && whole(h))
        },
        |monitor| {
            Some(format!(
                "{}x{}",
                monitor["width"].as_u64()?,
                monitor["height"].as_u64()?
            ))
        },
    )
}

/// `omarchy-hyprland-monitor-rotate`
pub fn rotate(args: &[String]) -> Outcome {
    setting(
        args,
        "omarchy-hyprland-monitor-rotate [--monitor NAME] [0|90|180|270]",
        |wanted| matches!(wanted, "0" | "90" | "180" | "270"),
        // Hyprland counts quarter turns, and from four on they are mirrored too.
        |monitor| {
            Some(match monitor["transform"].as_u64().unwrap_or(0) {
                turns @ 0..4 => (turns * 90).to_string(),
                _ => "flipped".into(),
            })
        },
    )
}

/// `omarchy-hyprland-monitor-layout NAME=XxY...`, for a display dragged to another place.
pub fn layout(args: &[String]) -> Outcome {
    if args.is_empty() {
        return Err("Usage: omarchy-hyprland-monitor-layout NAME=XxY [NAME=XxY...]".into());
    }
    left_to_windows()
}

/// `omarchy-hyprland-monitor-internal-mirror <on|off|toggle|recover>`
pub fn mirror(args: &[String]) -> Outcome {
    match args.first().map(String::as_str) {
        Some("on" | "off" | "toggle") => left_to_windows(),
        // Nobody asks for this one: it undoes Omarchy's own mirroring when a display
        // goes away, and there is none to undo.
        Some("recover") => Ok(0),
        _ => Err("Usage: omarchy-hyprland-monitor-internal-mirror {on|off|toggle|recover}".into()),
    }
}

/// Five decimals at most, as `printf %g` leaves them.
fn short(scale: f64) -> String {
    ((scale * 1e5).round() / 1e5).to_string()
}

/// The panel reads the lines by their number: brightness, the internal display,
/// the external one, the internal one if it is on, the one being mirrored, the
/// focused one, its scale, all displays as JSON, and whether Omarchy set up the
/// mirroring itself. The brightness is the focused one's, and empty where nobody can set it.
fn describe(
    mut monitors: Vec<Value>,
    omarchy_mirrors: bool,
    level: impl Fn(&str) -> Option<u32>,
) -> String {
    let ids: Vec<(String, Value)> = monitors
        .iter()
        .map(|monitor| (monitor["id"].to_string(), monitor["name"].clone()))
        .collect();
    for monitor in &mut monitors {
        // Hyprland gives the id of the display that is mirrored, as text or a number.
        let of = match &monitor["mirrorOf"] {
            Value::Null => json!("none"),
            of => {
                let id = of.as_str().map_or_else(|| of.to_string(), str::to_owned);
                let named = ids.iter().find(|(known, _)| *known == id);
                named.map_or_else(|| of.clone(), |(_, name)| name.clone())
            }
        };
        monitor["mirrorOf"] = of;
    }

    let name = |monitor: &Value| monitor["name"].as_str().unwrap_or_default().to_owned();
    let on = |monitor: &Value| monitor["disabled"] != true;
    let first = |wanted: &dyn Fn(&Value) -> bool| {
        monitors
            .iter()
            .find(|monitor| wanted(monitor))
            .map(name)
            .unwrap_or_default()
    };
    let focused = monitors.iter().find(|monitor| monitor["focused"] == true);
    let level = |monitor: &Value| on(monitor).then(|| level(&name(monitor))).flatten();
    let mirrored = monitors
        .iter()
        .find(|monitor| monitor["mirrorOf"] != "none")
        .map(|monitor| match name(monitor) {
            name if built_in(&name) => monitor["mirrorOf"].as_str().unwrap_or_default().to_owned(),
            name => name,
        });
    let displays: Vec<Value> = monitors
        .iter()
        .map(|monitor| {
            let mut display = Map::new();
            for key in ["name", "make", "model"] {
                display.insert(key.into(), monitor[key].clone());
            }
            display.insert("enabled".into(), on(monitor).into());
            display.insert("focused".into(), (monitor["focused"] == true).into());
            for key in [
                "width",
                "height",
                "physicalWidth",
                "physicalHeight",
                "refreshRate",
                "scale",
                "x",
                "y",
                "transform",
                "mirrorOf",
            ] {
                display.insert(key.into(), monitor[key].clone());
            }
            let modes = Some(&monitor["availableModes"]).filter(|modes| !modes.is_null());
            display.insert(
                "availableModes".into(),
                modes.cloned().unwrap_or_else(|| json!([])),
            );
            display.insert("brightness".into(), level(monitor).into());
            display.into()
        })
        .collect();
    [
        focused
            .and_then(level)
            .map_or_else(String::new, |level| level.to_string()),
        first(&|monitor| built_in(&name(monitor))),
        first(&|monitor| !built_in(&name(monitor))),
        first(&|monitor| built_in(&name(monitor)) && on(monitor)),
        mirrored.unwrap_or_default(),
        focused.map(name).unwrap_or_default(),
        focused
            .and_then(|monitor| monitor["scale"].as_f64())
            .map_or_else(String::new, short),
        Value::from(displays).to_string(),
        if omarchy_mirrors { "on" } else { "" }.into(),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Omarchy's own script printed for these displays, run with a `hyprctl`
    /// that answers with them. The brightness is where the script puts it.
    #[test]
    fn the_panel_gets_what_omarchys_script_would_print() {
        let monitors = r##"[{"id":0,"name":"eDP-1","width":1920,"height":1200,"scale":1.6666666,"focused":true,"disabled":false,"mirrorOf":"none"},{"id":1,"name":"Panel 00002+","width":3440,"height":1600,"scale":1,"focused":false,"disabled":false,"mirrorOf":0,"availableModes":["3440x1600@59.97Hz"]},{"id":2,"name":"\\\\.\\DISPLAY3","disabled":true,"mirrorOf":"none"}]"##;
        let expected = [
            r##"56"##,
            r##"eDP-1"##,
            r##"Panel 00002+"##,
            r##"eDP-1"##,
            r##"Panel 00002+"##,
            r##"eDP-1"##,
            r##"1.66667"##,
            r##"[{"name":"eDP-1","make":null,"model":null,"enabled":true,"focused":true,"width":1920,"height":1200,"physicalWidth":null,"physicalHeight":null,"refreshRate":null,"scale":1.6666666,"x":null,"y":null,"transform":null,"mirrorOf":"none","availableModes":[],"brightness":56},{"name":"Panel 00002+","make":null,"model":null,"enabled":true,"focused":false,"width":3440,"height":1600,"physicalWidth":null,"physicalHeight":null,"refreshRate":null,"scale":1,"x":null,"y":null,"transform":null,"mirrorOf":"eDP-1","availableModes":["3440x1600@59.97Hz"],"brightness":null},{"name":"\\\\.\\DISPLAY3","make":null,"model":null,"enabled":false,"focused":false,"width":null,"height":null,"physicalWidth":null,"physicalHeight":null,"refreshRate":null,"scale":null,"x":null,"y":null,"transform":null,"mirrorOf":"none","availableModes":[],"brightness":null}]"##,
            r##"on"##,
        ];
        let answer = describe(serde_json::from_str(monitors).unwrap(), true, |name| {
            built_in(name).then_some(56)
        });
        let lines: Vec<&str> = answer.split('\n').collect();
        assert_eq!(lines.len(), expected.len());
        for (line, expected) in lines.iter().zip(expected) {
            let json = |text: &str| serde_json::from_str::<Value>(text).ok();
            assert!(
                *line == expected || (json(line).is_some() && json(line) == json(expected)),
                "{line} instead of {expected}"
            );
        }
    }
}
