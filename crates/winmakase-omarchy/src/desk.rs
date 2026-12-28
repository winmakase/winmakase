//! `omarchy-bar` and `omarchy-dock`: settings kept in `shell.json`.
//!
//! What the menu and the keys use is here. The rarer subcommands still run
//! Omarchy's own scripts, which work through bash.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::{Outcome, ipc, launch, menu, out, session};

fn config_file() -> PathBuf {
    session::config_dir().join("shell.json")
}

fn defaults_file() -> Option<PathBuf> {
    Some(session::omarchy_dir()?.join("config/omarchy/shell.json"))
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// The user's settings, or Omarchy's when they have none of their own.
pub fn settings() -> Result<Value, String> {
    let own = config_file();
    let path = if fs::metadata(&own).is_ok_and(|file| file.len() > 0) {
        own
    } else {
        defaults_file().ok_or("OMARCHY_PATH is not set")?
    };
    read(&path).ok_or_else(|| format!("could not read {}", path.display()))
}

/// The shape every edit leaves behind, the same as `omarchy-shell-config`.
fn normalize(settings: Value) -> Map<String, Value> {
    let mut settings = match settings {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    settings.insert("version".into(), json!(1));
    if let Some(Value::Object(bar)) = settings.get_mut("bar") {
        let layout = bar.entry("layout").or_insert_with(|| json!({}));
        if !layout.is_object() {
            *layout = json!({});
        }
        for section in ["left", "centerBegin", "center", "centerEnd", "right"] {
            if !layout[section].is_array() {
                layout[section] = json!([]);
            }
        }
    } else {
        settings.remove("bar");
    }
    if !settings.get("plugins").is_some_and(Value::is_array) {
        settings.insert("plugins".into(), json!([]));
    }
    settings
}

/// Keys in order all the way down, as `jq -S` writes them, so an edit from here
/// and one from Omarchy's scripts leave the same file.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

fn change(section: &str, edit: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    change_all(|settings| {
        let part = settings.entry(section).or_insert_with(|| json!({}));
        if !part.is_object() {
            *part = json!({});
        }
        if let Value::Object(part) = part {
            edit(part);
        }
    })
}

fn is_listed(settings: &Value, id: &str) -> bool {
    let off = settings["disabledPlugins"].as_array();
    off.is_some_and(|off| off.iter().any(|plugin| plugin == id))
}

/// Whether the settings turn one of Omarchy's own plugins off. When they can't be read,
/// the shell has it on.
pub fn is_off(id: &str) -> bool {
    settings().is_ok_and(|settings| is_listed(&settings, id))
}

/// Omarchy's own plugins are on unless they are listed, and the shell drops the list
/// when it is empty.
pub fn use_plugin(id: &str, on: bool) -> Result<(), String> {
    if is_listed(&settings()?, id) != on {
        // It is as it should be, but the menu may show what else has changed.
        menu::refresh();
        return Ok(());
    }
    change_all(|settings| list(settings, id, on))
}

/// Take one of Omarchy's own plugins off the list of those that are off, or put it there.
pub fn list(settings: &mut Map<String, Value>, id: &str, on: bool) {
    let mut off = match settings.remove("disabledPlugins") {
        Some(Value::Array(off)) => off,
        _ => Vec::new(),
    };
    off.retain(|plugin| plugin != id);
    if !on {
        off.push(json!(id));
    }
    if !off.is_empty() {
        settings.insert("disabledPlugins".into(), Value::Array(off));
    }
}

/// Keep the settings as they are under another name.
pub fn keep_copy(ending: &str) -> Result<PathBuf, String> {
    let copy = config_file().with_added_extension(ending);
    fs::copy(config_file(), &copy).map_err(|error| format!("{}: {error}", copy.display()))?;
    Ok(copy)
}

pub fn change_all(edit: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let mut settings = normalize(settings()?);
    edit(&mut settings);
    let mut text = serde_json::to_string_pretty(&sorted(Value::Object(settings)))
        .map_err(|error| error.to_string())?;
    text.push('\n');
    session::write_whole(&config_file(), text.as_bytes())?;
    if ipc::call(&["shell", "reloadConfig"]).is_err() {
        ipc::call_quietly(&["shell", "rescanPlugins"]);
    }
    menu::refresh();
    Ok(())
}

/// Hyprland blurs behind the bar or dock while a file of this name exists.
fn sync_glass(part: &str, glassy: bool) -> Result<(), String> {
    let name = format!("{part}-glassy.lua");
    let dir = session::state_home().join("omarchy/toggles/hypr");
    let flag = dir.join(&name);
    if flag.is_file() == glassy {
        return Ok(());
    }
    let changed = if glassy {
        let source = session::omarchy_dir()
            .ok_or("OMARCHY_PATH is not set")?
            .join("default/hypr/toggles")
            .join(&name);
        fs::create_dir_all(&dir).and_then(|()| fs::copy(source, &flag).map(drop))
    } else {
        fs::remove_file(&flag)
    };
    changed.map_err(|error| format!("could not change the blur behind the {part}: {error}"))?;
    // With no window manager running there is nothing to reload.
    let _ = ipc::hyprland("reload");
    Ok(())
}

fn bar_background(settings: &Value) -> String {
    let bar = &settings["bar"];
    match bar["background"].as_str() {
        Some(background) => background.into(),
        None if bar["transparent"] == json!(false) => "opaque".into(),
        None => "none".into(),
    }
}

fn dock_background(settings: &Value) -> String {
    let dock = &settings["dock"];
    match (dock["background"].as_str(), &dock["backdrop"]) {
        (Some(background), _) => background.into(),
        (None, Value::Bool(false)) => "none".into(),
        (None, Value::Bool(true)) => "glassy".into(),
        _ => "auto".into(),
    }
}

/// Whether the dock is turned off. One whose settings can't be read is not.
pub fn has_no_dock() -> bool {
    settings().is_ok_and(|settings| dock_visibility(&settings) == "off")
}

fn dock_visibility(settings: &Value) -> String {
    let dock = &settings["dock"];
    match dock["visibility"].as_str() {
        Some(visibility) => visibility.into(),
        None if dock["autohide"] == json!(true) => "hidden".into(),
        None => "first-app".into(),
    }
}

fn one_of(value: &str, allowed: &[&str], what: &str) -> Result<(), String> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(format!("{what} must be {}", allowed.join(", ")))
    }
}

const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];

/// `omarchy-bar <command> [args...]`
pub fn bar(args: &[String]) -> Outcome {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["position"] => {
            out::say(settings()?["bar"]["position"].as_str().unwrap_or("top"));
        }
        ["position", side] => {
            one_of(side, &SIDES, "position")?;
            change("bar", |bar| {
                bar.insert("position".into(), json!(side));
            })?;
        }
        ["background"] => out::say(bar_background(&settings()?)),
        ["background", wanted] => {
            one_of(wanted, &["opaque", "glassy", "none", "cycle"], "background")?;
            set_bar_background(wanted)?;
        }
        ["transparent", wanted @ ("true" | "false" | "toggle")] => {
            let clear = match *wanted {
                "toggle" => bar_background(&settings()?) != "none",
                other => other == "true",
            };
            set_bar_background(if clear { "none" } else { "opaque" })?;
        }
        ["sync-glass"] => sync_glass("bar", bar_background(&settings()?) == "glassy")?,
        ["get", id, key] => match widget_option(&settings()?, id, key) {
            Some(Value::String(text)) => out::say(text),
            Some(other) => out::say(other.to_string()),
            None => return Ok(1),
        },
        ["set", id, key, value] => {
            let value = json!(value).to_string();
            let answer = ipc::call(&["shell", "setBarWidget", id, key, &value, "{}"])
                .map_err(|error| error.to_string())?;
            if answer != "ok" {
                return Err(format!("omarchy-bar: {answer}"));
            }
            menu::refresh();
        }
        _ => return launch::original("omarchy-bar", args),
    }
    Ok(0)
}

fn set_bar_background(wanted: &str) -> Result<(), String> {
    let next = match (wanted, bar_background(&settings()?).as_str()) {
        ("cycle", "none") => "glassy",
        ("cycle", "glassy") => "opaque",
        ("cycle", _) => "none",
        (other, _) => other,
    };
    sync_glass("bar", next == "glassy")?;
    change("bar", |bar| {
        bar.insert("background".into(), json!(next));
        bar.remove("transparent");
    })
}

fn widget_option(settings: &Value, id: &str, key: &str) -> Option<Value> {
    settings["bar"]["layout"]
        .as_object()?
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|widget| widget["id"] == json!(id))
        .find_map(|widget| widget.get(key).filter(|value| !value.is_null()).cloned())
}

const WEATHER: &str = "omarchy.weather";

fn is_widget(entry: &Value, id: &str) -> bool {
    entry["id"] == json!(id) || *entry == json!(id)
}

fn weather_is_on(settings: &Value) -> bool {
    settings["bar"]["layout"].as_object().is_some_and(|layout| {
        let mut widgets = layout.values().filter_map(Value::as_array).flatten();
        widgets.any(|entry| is_widget(entry, WEATHER))
    })
}

/// Take the weather off the bar, or put it where Omarchy has it: after the world
/// clock, or at the end of that group when the clock is somewhere else.
fn put_weather(layout: &mut Value, on: bool) {
    for entries in layout.as_object_mut().into_iter().flat_map(Map::values_mut) {
        if let Value::Array(entries) = entries {
            entries.retain(|entry| !is_widget(entry, WEATHER));
        }
    }
    if on && let Value::Array(group) = &mut layout["centerEnd"] {
        let clock = |entry| is_widget(entry, "omarchy.elsewhen");
        let after = group
            .iter()
            .position(clock)
            .map_or(group.len(), |at| at + 1);
        group.insert(after, json!({ "id": WEATHER }));
    }
}

/// `winmakase-omarchy weather [on|off|toggle]`: whether the weather is on the bar.
/// Without it the shell loads none of it, and asks nobody where this computer is.
pub fn weather(args: &[String]) -> Outcome {
    let now = weather_is_on(&settings()?);
    let on = match args.first().map(String::as_str) {
        None => {
            out::say(if now { "on" } else { "off" });
            return Ok(0);
        }
        Some("on") => true,
        Some("off") => false,
        Some("toggle") => !now,
        Some(_) => return Err("Usage: winmakase-omarchy weather [on|off|toggle]".into()),
    };
    if on != now {
        change("bar", |bar| {
            if let Some(layout) = bar.get_mut("layout") {
                put_weather(layout, on);
            }
        })?;
    }
    Ok(0)
}

/// `omarchy-dock <command> [args...]`
pub fn dock(args: &[String]) -> Outcome {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["position"] => {
            out::say(settings()?["dock"]["position"].as_str().unwrap_or("bottom"));
        }
        ["position", side] => {
            one_of(side, &SIDES, "position")?;
            change("dock", |dock| {
                dock.insert("position".into(), json!(side));
            })?;
        }
        ["visibility"] => out::say(dock_visibility(&settings()?)),
        ["visibility", wanted] => {
            one_of(
                wanted,
                &["always", "first-app", "hidden", "off"],
                "visibility",
            )?;
            change("dock", |dock| {
                dock.insert("visibility".into(), json!(wanted));
                dock.remove("autohide");
            })?;
            sync_dock_glass()?;
        }
        ["background"] => out::say(dock_background(&settings()?)),
        ["background", wanted] => {
            one_of(wanted, &["auto", "glassy", "none"], "background")?;
            change("dock", |dock| {
                dock.insert("background".into(), json!(wanted));
                dock.remove("backdrop");
            })?;
            sync_dock_glass()?;
        }
        ["sync-glass"] => sync_dock_glass()?,
        ["pinned"] => pinned()?.iter().for_each(out::say),
        ["pinned", ids @ ..] => {
            let mut pins: Vec<String> = Vec::new();
            for id in ids {
                let id = app_id(id)?;
                if !pins.iter().any(|pin| pin == id) {
                    pins.push(id.to_owned());
                }
            }
            pin(pins)?;
        }
        ["pin", id] => {
            let id = app_id(id)?;
            let mut pins = pinned()?;
            if !pins.iter().any(|pin| pin == id) {
                pins.push(id.to_owned());
            }
            pin(pins)?;
        }
        ["unpin", id] => {
            let id = app_id(id)?;
            let mut pins = pinned()?;
            pins.retain(|pin| pin != id);
            pin(pins)?;
        }
        _ => return launch::original("omarchy-dock", args),
    }
    Ok(0)
}

fn sync_dock_glass() -> Result<(), String> {
    let settings = settings()?;
    let shows = dock_background(&settings) != "none" && dock_visibility(&settings) != "off";
    sync_glass("dock", shows)
}

/// As `desktop_id` in Omarchy's own script has it.
fn app_id(id: &str) -> Result<&str, String> {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    let empty = || "desktop id must not be empty".to_owned();
    (!id.is_empty()).then_some(id).ok_or_else(empty)
}

fn pinned() -> Result<Vec<String>, String> {
    let list = |settings: &Value| {
        let pins = settings["dock"]["pinned"].as_array()?;
        Some(
            pins.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        )
    };
    let own = list(&settings()?);
    Ok(own
        .or_else(|| list(&read(&defaults_file()?)?))
        .unwrap_or_default())
}

fn pin(pins: Vec<String>) -> Result<(), String> {
    change("dock", |dock| {
        dock.insert("pinned".into(), json!(pins));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_leaves_the_file_omarchys_own_command_would() {
        // Taken from `omarchy-bar position left` run on the same input.
        let before = json!({ "plugins": 3, "bar": { "position": "top", "layout": { "left": [{ "id": "b", "a": 1 }] } } });
        let after = sorted(Value::Object(normalize(before)));
        assert_eq!(
            after.to_string(),
            r#"{"bar":{"layout":{"center":[],"centerBegin":[],"centerEnd":[],"left":[{"a":1,"id":"b"}],"right":[]},"position":"top"},"plugins":[],"version":1}"#
        );
        // A file with no bar keeps none, so the shell's fallback bar stays.
        assert!(!normalize(json!({ "bar": null })).contains_key("bar"));
    }

    #[test]
    fn the_weather_goes_and_comes_back_to_its_place() {
        // From Omarchy's own config/omarchy/shell.json.
        let omarchys = json!({
            "center": [{ "id": "omarchy.clock" }],
            "centerEnd": [{ "id": "omarchy.elsewhen" }, { "id": "omarchy.weather" }, { "id": "omarchy.system-update" }],
        });
        let on = |layout: &Value| weather_is_on(&json!({ "bar": { "layout": layout } }));
        let mut layout = omarchys.clone();
        put_weather(&mut layout, false);
        assert!(on(&omarchys) && !on(&layout));
        put_weather(&mut layout, true);
        assert_eq!(layout, omarchys);
        // Somebody moved it, and has no world clock.
        let mut moved = json!({ "left": [{ "id": "omarchy.weather" }, { "id": "a" }], "centerEnd": [{ "id": "b" }] });
        put_weather(&mut moved, false);
        assert_eq!(
            moved,
            json!({ "left": [{ "id": "a" }], "centerEnd": [{ "id": "b" }] })
        );
        put_weather(&mut moved, true);
        assert_eq!(
            moved["centerEnd"],
            json!([{ "id": "b" }, { "id": "omarchy.weather" }])
        );
    }

    #[test]
    fn older_settings_still_mean_what_they_did() {
        assert_eq!(
            bar_background(&json!({ "bar": { "transparent": false } })),
            "opaque"
        );
        assert_eq!(
            bar_background(&json!({ "bar": { "transparent": true } })),
            "none"
        );
        assert_eq!(
            dock_background(&json!({ "dock": { "backdrop": true } })),
            "glassy"
        );
        assert_eq!(
            dock_visibility(&json!({ "dock": { "autohide": true } })),
            "hidden"
        );
        assert_eq!(dock_visibility(&json!({})), "first-app");
    }
}
