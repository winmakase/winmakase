//! The numbers as Omarchy's commands print them.

use std::fmt::Write as _;
use std::time::Duration;

use crate::battery::{self, Battery, State, Supply};
use crate::cpu::Cpu;
use crate::memory;

const GIB: f64 = 1_073_741_824.0;

/// Between the two looks that a load is the difference of.
const LOOK: Duration = Duration::from_millis(250);

/// `omarchy-system-stats`
pub fn system() -> Option<String> {
    let mut cpu = Cpu::default();
    cpu.read();
    std::thread::sleep(LOOK);
    let busy = cpu.read()?.all.busy;
    let memory = memory::read()?;
    let (used, total) = (memory.used() as f64 / GIB, memory.total as f64 / GIB);
    Some(format!(
        "cpu\t{busy:.0}%\nmemory\t{used:.1}GB / {total:.0}GB\n"
    ))
}

/// `omarchy-system-stats --bar-widget`: how long the processor was idle, and all the time
/// there was, for whoever compares two of them. Omarchy has a line for the load average
/// too, which Windows doesn't have.
pub fn bar_widget() -> Option<String> {
    let (idle, all) = Cpu::default().since_start()?;
    let memory = memory::read()?;
    let used = memory.used() as f64 / memory.total as f64 * 100.0;
    Some(format!("cpu\t{idle}\t{all}\nmemory\t{used:.2}\n"))
}

/// Omarchy's words in the user's language: the key, and what goes into it.
pub type Words<'a> = &'a dyn Fn(&str, &[&str]) -> String;

/// `omarchy-battery-status`, for people or with `--shell` for the power panel. None on a PC
/// without a battery.
pub fn battery(shell: bool, words: Words) -> Option<String> {
    let supply = battery::supply();
    if !supply.has_battery {
        return None;
    }
    let battery = battery::together(&battery::read())?;
    Some(if shell {
        battery_for_the_panel(&battery, &supply, words)
    } else {
        battery_line(&battery, &supply, words)
    })
}

fn duration(minutes: Option<u32>, words: Words) -> String {
    let minutes = minutes.unwrap_or(0);
    let (hours, rest) = ((minutes / 60).to_string(), (minutes % 60).to_string());
    match (minutes / 60, minutes % 60) {
        (0, 0) => String::new(),
        (0, _) => words("battery.durationMinutes", &[&rest]),
        (_, 0) => words("battery.durationHours", &[&hours]),
        _ => words("battery.durationHoursMinutes", &[&hours, &rest]),
    }
}

/// Watts with one digit behind the point, unless it is 0.
fn watts(battery: &Battery) -> String {
    let watts = format!("{:.1}", f64::from(battery.power.unwrap_or(0)) / 1000.0);
    watts.trim_end_matches(".0").to_owned()
}

fn percent(battery: &Battery, supply: &Supply) -> u32 {
    battery.percent(supply).unwrap_or(0.0) as u32
}

/// Below this nothing flows that is worth telling.
fn idle(battery: &Battery) -> bool {
    battery.power.unwrap_or(0) <= 200
}

fn minutes(battery: &Battery) -> Option<u32> {
    battery.minutes().filter(|_| !idle(battery))
}

fn battery_for_the_panel(battery: &Battery, supply: &Supply, words: Words) -> String {
    // UPower's names for them.
    let state = match battery.state(supply) {
        State::Charging => "charging",
        State::Discharging => "discharging",
        State::Full => "fully-charged",
        State::Held => "pending-charge",
        State::Unknown => "unknown",
    };
    let mut told = format!(
        "percentage\t{}%\nstate\t{state}\nrate\t{}W\nsize\t{}Wh\ntime\t{}\n",
        percent(battery, supply),
        watts(battery),
        battery.full.unwrap_or(0) / 1000,
        duration(minutes(battery), words),
    );
    if let Some(health) = battery.health() {
        let _ = writeln!(told, "health\t{}%", health.clamp(1.0, 100.0).round());
    }
    if let Some(cycles) = battery.cycles {
        let _ = writeln!(told, "cycles\t{cycles}");
    }
    // Every maker has a way of its own, and Windows none for all.
    told + "limit_supported\t0\n"
}

fn battery_line(battery: &Battery, supply: &Supply, words: Words) -> String {
    let percent = percent(battery, supply);
    let state = battery.state(supply);
    let full = state == State::Full
        || (supply.mains == Some(true)
            && percent >= 100
            && (state != State::Discharging || idle(battery)));
    let mut parts = vec![words("battery.statusLabel", &[&percent.to_string()])];
    let time = duration(minutes(battery), words);
    if full {
        parts.push(words("battery.fullyCharged", &[]));
    } else if !time.is_empty() {
        let key = if state == State::Charging {
            "battery.toFull"
        } else {
            "battery.timeLeft"
        };
        parts.push(words(key, &[&time]));
    }
    let size = battery.full.map(|full| format!("{}Wh", full / 1000));
    let arrow = if state == State::Charging {
        '\u{f062}'
    } else {
        '\u{f063}'
    };
    let draw = (!full && !idle(battery)).then(|| format!("{arrow}\u{a0}{}W", watts(battery)));
    let reading = [draw, size].into_iter().flatten().collect::<Vec<_>>();
    if !reading.is_empty() {
        parts.push(reading.join("\u{a0}/\u{a0}"));
    }
    parts.join("  \u{b7}  ") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(key: &str, args: &[&str]) -> String {
        // From Omarchy's default/i18n/en/cli.json.
        match (key, args) {
            ("battery.durationHoursMinutes", [hours, minutes]) => format!("{hours}h {minutes}m"),
            ("battery.statusLabel", [percent]) => format!("Battery {percent}%"),
            ("battery.toFull", [time]) => format!("{time} to full"),
            ("battery.timeLeft", [time]) => format!("{time} left"),
            ("battery.fullyCharged", []) => "Fully charged".into(),
            _ => panic!("{key}"),
        }
    }

    const ON_BATTERY: Supply = Supply {
        mains: Some(false),
        percent: Some(71),
        has_battery: true,
    };

    fn running() -> Battery {
        Battery {
            discharging: true,
            energy: Some(38_000),
            full: Some(53_400),
            design: Some(60_000),
            power: Some(13_100),
            cycles: Some(212),
            ..Battery::default()
        }
    }

    #[test]
    fn a_battery_reads_as_omarchys_script_writes_it() {
        // 38 Wh at 13.1 W are 2.9 hours.
        assert_eq!(
            battery_for_the_panel(&running(), &ON_BATTERY, &words),
            "percentage\t71%\nstate\tdischarging\nrate\t13.1W\nsize\t53Wh\ntime\t2h 54m\nhealth\t89%\ncycles\t212\nlimit_supported\t0\n"
        );
        assert_eq!(
            battery_line(&running(), &ON_BATTERY, &words),
            "Battery 71%  ·  2h 54m left  ·  \u{f063}\u{a0}13.1W\u{a0}/\u{a0}53Wh\n"
        );
    }

    #[test]
    fn a_full_battery_has_no_time_and_no_draw() {
        let supply = Supply {
            mains: Some(true),
            percent: Some(100),
            ..ON_BATTERY
        };
        let full = Battery {
            discharging: false,
            power: Some(0),
            ..running()
        };
        assert_eq!(
            battery_line(&full, &supply, &words),
            "Battery 100%  ·  Fully charged  ·  53Wh\n"
        );
    }
}
