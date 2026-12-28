//! What the PC is doing, for Omarchy's commands. The numbers come from winmakase-stats.

use serde_json::Value;
use winmakase_stats::battery::{self, Supply};
use winmakase_stats::{brightness, power_mode, report};

use crate::{Outcome, i18n, ipc, launch, out, shell_commands};

fn told(text: Option<String>) -> Outcome {
    out::print(text.ok_or("Windows doesn't say")?);
    Ok(0)
}

/// `omarchy-system-stats [--bar-widget]`
pub fn system(args: &[String]) -> Outcome {
    match args.first().map(String::as_str) {
        None | Some("") => told(report::system()),
        Some("--bar-widget") => told(report::bar_widget()),
        Some(_) => Err("Usage: omarchy-system-stats [--bar-widget]".into()),
    }
}

/// `omarchy-battery-status [--shell]`. Without a battery it says nothing, as in Omarchy.
pub fn battery_status(args: &[String]) -> Outcome {
    let shell = match args.first().map(String::as_str) {
        None | Some("") => false,
        Some("--shell") => true,
        Some(_) => {
            eprintln!("Usage: omarchy-battery-status [--shell]");
            return Ok(2);
        }
    };
    out::print(report::battery(shell, &i18n::text).unwrap_or_default());
    Ok(0)
}

/// `omarchy-battery-present`
pub fn battery_present(_: &[String]) -> Outcome {
    Ok(i32::from(!battery::supply().has_battery))
}

/// The exit code of `omarchy-power-present`: 0 is yes. It is no where Windows can't say.
fn plugged_in(supply: &Supply) -> i32 {
    i32::from(supply.mains != Some(true))
}

/// `omarchy-power-present`
pub fn power_present(_: &[String]) -> Outcome {
    Ok(plugged_in(&battery::supply()))
}

fn on_battery() -> bool {
    battery::supply().mains == Some(false)
}

/// `omarchy-powerprofiles-list [--active-state]`
pub fn power_modes(args: &[String]) -> Outcome {
    let with_state = match args.first().map(String::as_str) {
        None | Some("") => false,
        Some("--active-state") => true,
        Some(_) => return Err("Usage: omarchy-powerprofiles-list [--active-state]".into()),
    };
    let source = match on_battery() {
        true => power_mode::Source::Battery,
        false => power_mode::Source::Mains,
    };
    out::print(power_mode::list(power_mode::chosen(source), with_state));
    Ok(0)
}

/// `omarchy-powerprofiles-set [autodetect|ac|battery] [profile]`. The shell hears of a
/// change from Windows.
pub fn set_power_mode(args: &[String]) -> Outcome {
    if let Some((source, name)) = power_mode::asked(args, on_battery())? {
        power_mode::choose(source, name)?;
    }
    Ok(0)
}

/// `omarchy-hw-display`: the screen that is part of the PC, if Windows can dim it.
pub fn own_screen(_: &[String]) -> Outcome {
    let screen = brightness::own_screen().filter(|screen| brightness::level(screen).is_some());
    Ok(match screen {
        Some(screen) => {
            out::say(screen.device);
            0
        }
        None => 1,
    })
}

fn focused() -> Option<String> {
    let monitors: Value = serde_json::from_str(&ipc::hyprland("j/monitors").ok()?).ok()?;
    let mut monitors = monitors.as_array()?.iter();
    let monitor = monitors.find(|monitor| monitor["focused"] == true)?;
    Some(monitor["name"].as_str()?.to_owned())
}

/// `omarchy-brightness-display [--no-osd] [--monitor <name>] [+N%|N%-|N%|off|on]`, for a
/// screen that is part of the PC. For any other it fails, as Omarchy's does for a screen that
/// takes no orders, and no other is dimmed in its place.
pub fn brightness(args: &[String]) -> Outcome {
    let (mut quiet, mut name, mut rest) = (false, None, args);
    loop {
        rest = match rest {
            [flag, more @ ..] if flag == "--no-osd" => {
                quiet = true;
                more
            }
            [flag, monitor, more @ ..] if flag == "--monitor" => {
                name = Some(monitor.clone()).filter(|name| !name.is_empty());
                more
            }
            [flag] if flag == "--monitor" => return Ok(1),
            _ => break,
        };
    }
    let step = rest.first().map(String::as_str);
    // The screens go off and on through Hyprland's part.
    if matches!(step, Some("off" | "on")) {
        return launch::original("omarchy-brightness-display", args);
    }
    let Some(screen) = brightness::own_screen() else {
        return Ok(1);
    };
    if name.or_else(focused).is_some_and(|name| !screen.is(&name)) {
        return Ok(1);
    }
    let Some(now) = brightness::level(&screen) else {
        return Ok(1);
    };
    let Some(step) = step else {
        out::say(now.to_string());
        return Ok(0);
    };
    let to = brightness::target(step, now).ok_or("A step is +5%, 5%- or 50%")?;
    if !brightness::set(&screen, to) {
        return Ok(1);
    }
    if !quiet {
        shell_commands::show_osd("brightness", "", &to.to_string(), "", "");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_hears_yes_on_the_mains_and_no_on_the_battery() {
        let on = |mains| {
            plugged_in(&Supply {
                mains,
                has_battery: true,
                percent: Some(80),
            })
        };
        assert_eq!((on(Some(true)), on(Some(false)), on(None)), (0, 1, 1));
    }
}
