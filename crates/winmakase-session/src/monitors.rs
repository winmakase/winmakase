//! `winmakase monitors`: every monitor the window manager knows, by the name that
//! `monitors.lua` wants. One that a KVM switch shows only while the user is away is no
//! longer there when somebody looks, so those that are gone are in the list.

use crate::place::Place;
use crate::settings::Settings;

#[derive(Debug, Default, PartialEq)]
struct Monitor {
    description: String,
    /// Its size and place, or when it was last there.
    now: String,
    disabled: bool,
}

/// What `hyprctl monitors all` says to a person: the JSON leaves out those that are gone.
fn read(said: &str) -> Vec<Monitor> {
    let mut all = Vec::new();
    // What stands deeper belongs to a workspace of the monitor's.
    let mut facts: Vec<(&str, &str)> = Vec::new();
    for line in said.lines().chain([":"]) {
        if let Some(fact) = line.strip_prefix('\t') {
            facts.extend(
                fact.split_once(": ")
                    .filter(|(name, _)| !name.starts_with('\t')),
            );
        } else if line.ends_with(':') {
            let of = |wanted| facts.iter().find(|(name, _)| *name == wanted);
            let of = |wanted| of(wanted).map_or("", |(_, value)| *value);
            if !facts.is_empty() {
                all.push(Monitor {
                    description: of("description").to_owned(),
                    now: if of("connected") == "false" {
                        format!("not connected, last here {}", of("lastSeen"))
                    } else {
                        let (width, height) = (of("width"), of("height"));
                        format!("{width}x{height} at {},{}", of("x"), of("y"))
                    },
                    disabled: of("disabled") == "true",
                });
            }
            facts.clear();
        }
    }
    all
}

/// The line for the config. What a monitor says of itself is anybody's text.
fn line(monitor: &Monitor) -> String {
    let name = monitor
        .description
        .replace('\\', r"\\")
        .replace('"', "\\\"");
    format!("hl.monitor({{ output = \"desc:{name}\", disabled = true }})")
}

/// Whether the window manager runs and has none to put a window on. A KVM switch that is on the
/// other computer leaves a screen of its own, which only the user's config says is none.
pub fn none_in_use(place: &Place, settings: &Settings) -> bool {
    let ran = place.run(settings, r"hypr\hyprctl.exe", &["-j", "monitors"], 5);
    let all = serde_json::from_str::<Vec<serde_json::Value>>(&ran.said);
    ran.well() && all.is_ok_and(|all| all.is_empty())
}

pub fn list(place: &Place) -> Result<String, String> {
    if !crate::command::runs(place) {
        return Err("Winmakase has to run for this. winmakase start starts it".into());
    }
    let settings = Settings::read(&place.data).unwrap_or_default();
    let ran = place.run(&settings, r"hypr\hyprctl.exe", &["monitors", "all"], 5);
    let all = read(&ran.said);
    if !ran.well() || all.is_empty() {
        return Err(format!("the window manager did not say: {}", ran.why()));
    }
    let long = all.iter().map(|one| one.description.chars().count()).max();
    let long = long.unwrap_or_default();
    let mut said = String::new();
    for one in &all {
        let left = if one.disabled {
            ", left alone by your config"
        } else {
            ""
        };
        said += &format!("  {:long$}  {}{left}\n", one.description, one.now);
    }
    // The last one is the likeliest: those that are gone come after those that are there.
    let example = all.last().map(line).unwrap_or_default();
    Ok(format!(
        "{said}\nTo have Winmakase leave one alone, add a line like this to {}\n  {example}",
        place.home().join(r".config\hypr\monitors.lua").display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the stand-in writes it, with a workspace inside a monitor.
    const SAID: &str = "DP-1:\n\tactiveWorkspace: 1\n\tdescription: DELL U2720Q: 8R\n\tdisabled: false\n\theight: 1440\n\tlist:\n\t\tx: 7\n\twidth: 2560\n\tx: -2560\n\ty: 0\n\nTXD HDMI:\n\tconnected: false\n\tdescription: TXD \"HDMI\" 16843009\n\tdisabled: true\n\tlastSeen: 3 minutes ago\n\tname: TXD HDMI\n";

    #[test]
    fn those_that_are_gone_are_in_the_list() {
        let all = read(SAID);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].description, "DELL U2720Q: 8R");
        assert_eq!(all[0].now, "2560x1440 at -2560,0");
        assert_eq!(all[1].now, "not connected, last here 3 minutes ago");
        assert!(all[1].disabled && !all[0].disabled);
        assert_eq!(
            line(&all[1]),
            r#"hl.monitor({ output = "desc:TXD \"HDMI\" 16843009", disabled = true })"#
        );
    }
}
