//! What hyprctl and the shell ask over the request socket, and the answers.

use crate::core::Core;
use crate::lua::Engine;
use crate::met;
use crate::model::{Monitor, Reason, Window, Workspace};
use crate::options;
use serde_json::{Value, json};
use std::cell::RefCell;

/// The Hyprland whose answers these are shaped like.
pub const HYPRLAND: &str = "0.57.2";
const COMMIT: &str = "11cbc6c577b84ffb1edf4df3fc5b6128c3ae6947";
const UNKNOWN: &str = "unknown request";

pub fn answer(core: &RefCell<Core>, engine: &Engine, request: &str) -> String {
    if let Some(batch) = request.strip_prefix("[[BATCH]]") {
        let replies: Vec<String> = batch
            .split(';')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| one(core, engine, part))
            .collect();
        return replies.join("\n\n\n");
    }
    one(core, engine, request.trim())
}

/// Whether it asks for something to be done. The others only read.
pub fn changes(request: &str) -> bool {
    match kind(request) {
        "batch" => request.contains("dispatch ") || request.contains("eval "),
        kind => matches!(kind, "dispatch" | "eval"),
    }
}

/// Which kind of request it is, for the profile log. One we do not know is only that:
/// it could be anything.
pub fn kind(request: &str) -> &'static str {
    const KINDS: [&str; 29] = [
        "dispatch",
        "eval",
        "binds",
        "winmakase/screens",
        "winmakase/placeholder",
        "winmakase/typing",
        "status",
        "version",
        "monitors",
        "workspaces",
        "clients",
        "activeworkspace",
        "activewindow",
        "devices",
        "getoption",
        "cursorpos",
        "configerrors",
        "layers",
        "plugin",
        "layouts",
        "globalshortcuts",
        "animations",
        "reload",
        "hyprsunset",
        "keyword",
        "switchxkblayout",
        "notify",
        "getprop",
        "splash",
    ];
    if request.starts_with("[[BATCH]]") {
        return "batch";
    }
    let word = request.split_whitespace().next().unwrap_or("");
    let known = |word: &str| KINDS.iter().find(|kind| **kind == word);
    known(word)
        .or_else(|| known(word.split_once('/')?.1))
        .copied()
        .unwrap_or("other")
}

fn one(core: &RefCell<Core>, engine: &Engine, request: &str) -> String {
    // Flags come first and end at a slash: j/clients.
    let (flags, request) = match request.split_once('/') {
        Some((flags, rest))
            if flags.len() <= 4 && flags.bytes().all(|c| c.is_ascii_alphabetic()) =>
        {
            (flags, rest)
        }
        _ => ("", request),
    };
    let as_json = flags.contains('j');
    let (command, rest) = request
        .split_once(char::is_whitespace)
        .unwrap_or((request, ""));
    let rest = rest.trim();
    match command {
        "dispatch" => return dispatch(core, engine, rest),
        "eval" => return engine.eval(rest),
        "binds" => return binds(core, engine, as_json),
        _ => {}
    }
    let mut core = core.borrow_mut();
    if command == "winmakase/screens" {
        return match core.name_screens(rest) {
            Ok(()) => "ok".into(),
            Err(error) => error,
        };
    }
    if command == "winmakase/placeholder" {
        return match core.answer_about_monitor(rest) {
            Ok(()) => "ok".into(),
            Err(error) => error,
        };
    }
    if command == "winmakase/typing" {
        let holder = core.backend.holder();
        let window = |handle: u64| match handle {
            0 => String::new(),
            handle => format!("0x{handle:x}"),
        };
        return pretty(&json!({
            "window": window(holder.typing.window),
            "surface": holder.surface,
            "alone": holder.typing.alone,
            "refused": holder.typing.refused,
            "count": holder.typing.count,
            "before": window(holder.before),
        }));
    }
    core.sync();
    let show = |value: Value| {
        if as_json {
            pretty(&value)
        } else {
            plain(&value, 0)
        }
    };
    match command {
        "status" => pretty(&json!({
            "configProvider": "lua",
            "standIn": concat!("winmakase-hypr ", env!("CARGO_PKG_VERSION")),
        })),
        "version" => {
            let version = json!({
                "branch": format!("v{HYPRLAND}"),
                "commit": COMMIT,
                "version": HYPRLAND,
                "dirty": false,
                "commit_message": concat!("winmakase-hypr ", env!("CARGO_PKG_VERSION")),
                "tag": format!("v{HYPRLAND}"),
                "flags": [],
            });
            if as_json {
                pretty(&version)
            } else {
                format!("Hyprland {HYPRLAND} (winmakase-hypr)")
            }
        }
        "monitors" => {
            core.read_modes();
            let locked = core.backend.locked();
            let all = core.now.monitors.iter();
            let mut all: Vec<Value> = all.map(|m| monitor(&core, m, locked)).collect();
            if rest == "all" {
                let off = core.off();
                all.extend(off.iter().map(|m| {
                    let mut off = monitor(&core, m, locked);
                    off["disabled"] = true.into();
                    off
                }));
                // Omarchy's scripts take what is in the JSON for monitors that are there.
                // A person may be looking for one that comes and goes.
                if !as_json {
                    let now = (core.clock)().date;
                    let gone = core.met.gone();
                    let gone = gone.filter(|(who, ..)| off.iter().all(|m| m.description != *who));
                    all.extend(gone.map(|(who, name, last)| {
                        json!({
                            "name": if name.is_empty() { who } else { name },
                            "description": who,
                            "connected": false,
                            "lastSeen": met::ago(now.saturating_sub(last)),
                            "disabled": core.is_off(who, who),
                        })
                    }));
                }
            }
            show(all.into())
        }
        "workspaces" => show(
            core.now
                .workspaces
                .iter()
                .map(|ws| workspace(&core, ws))
                .collect(),
        ),
        "clients" => show(core.now.windows.iter().map(|w| client(&core, w)).collect()),
        "activeworkspace" => {
            let active = core.now.active_workspace();
            show(active.map_or_else(|| json!({}), |ws| workspace(&core, ws)))
        }
        "activewindow" => match core.window(&Value::Null) {
            Ok(window) => show(client(&core, window)),
            Err(_) if as_json => "{}".into(),
            Err(_) => "Invalid".into(),
        },
        "devices" => show(devices(&core)),
        "getoption" => option(&core, rest, as_json),
        "cursorpos" => {
            let (x, y) = core.machine.cursor();
            if as_json {
                pretty(&json!({ "x": x, "y": y }))
            } else {
                format!("{x}, {y}")
            }
        }
        "configerrors" => {
            if as_json {
                pretty(&json!(core.errors))
            } else {
                core.errors.join("\n")
            }
        }
        // No layer surfaces, plugins or animations to list.
        "layers" => {
            let empty = json!({ "levels": { "0": [], "1": [], "2": [], "3": [] } });
            let all = core
                .now
                .monitors
                .iter()
                .map(|m| (m.name.clone(), empty.clone()))
                .collect();
            show(Value::Object(all))
        }
        "plugin" | "layouts" | "globalshortcuts" => if as_json { "[]" } else { "" }.into(),
        "animations" => if as_json { "[[], []]" } else { "" }.into(),
        "reload" => {
            core.reload = true;
            "ok".into()
        }
        "hyprsunset" => match rest.split_whitespace().nth(1) {
            None if rest == "temperature" => "6500".into(),
            None if rest == "identity" => "ok".into(),
            // Saying ok would light the shell's switch over a screen that did not change.
            _ => {
                core.record("hyprsunset", rest);
                "error: night light is not available on Windows yet".into()
            }
        },
        "switchxkblayout" => {
            let which = rest.split_whitespace().next_back().unwrap_or("");
            match core.switch_layout(which) {
                Ok(()) => "ok".into(),
                Err(error) => error,
            }
        }
        "keyword" | "setcursor" | "output" | "notify" | "dismissnotify" | "seterror"
        | "setprop" => {
            core.record(&format!("hyprctl {command}"), rest);
            "ok".into()
        }
        "kill" => "error: kill needs a click, which is not available on Windows yet".into(),
        "getprop" => property(&core, rest, as_json),
        "splash" => "Winmakase".into(),
        _ => {
            core.record("hyprctl unknown request", request);
            UNKNOWN.into()
        }
    }
}

fn dispatch(core: &RefCell<Core>, engine: &Engine, source: &str) -> String {
    let (name, rest) = source
        .split_once(char::is_whitespace)
        .unwrap_or((source, ""));
    // Hyprland's older syntax first where it cannot be Lua: "workspace 2".
    if let Some((dispatcher, argument)) = legacy(name, rest.trim()) {
        return match core.borrow_mut().run(dispatcher, &[argument]) {
            Ok(()) => "ok".into(),
            Err(error) => format!("error: {}", error.trim_start_matches("warning: ")),
        };
    }
    engine
        .dispatch(source)
        .unwrap_or_else(|| format!("error: not a dispatcher: {source}"))
}

/// Hyprland's dispatchers before Lua. The shell's own client still uses two, and
/// Omarchy's scripts fall back to others.
fn legacy(name: &str, rest: &str) -> Option<(&'static str, Value)> {
    let direction = json!({ "direction": rest });
    let (target, window) = rest.split_once(',').unwrap_or((rest, ""));
    let window = window.trim();
    let mut to = json!({ "workspace": target.trim() });
    if !window.is_empty() {
        to["window"] = json!(window);
    }
    let on_window = if rest.is_empty() {
        json!({})
    } else {
        json!({ "window": rest })
    };
    Some(match name {
        "exec" => ("exec_cmd", json!(rest)),
        "workspace" => ("focus", json!({ "workspace": rest })),
        "focuswindow" => ("focus", json!({ "window": rest })),
        "focusmonitor" => ("focus", json!({ "monitor": rest })),
        "movefocus" => ("focus", direction),
        "closewindow" => ("window.close", json!({ "window": rest })),
        "killactive" => ("window.close", json!({})),
        "movewindow" => ("window.move", direction),
        "swapwindow" => ("window.swap", direction),
        "movetoworkspace" => ("window.move", to),
        "movetoworkspacesilent" => {
            to["follow"] = json!(false);
            ("window.move", to)
        }
        "togglefloating" => ("window.float", on_window),
        "centerwindow" => ("window.center", json!({})),
        "fullscreen" => (
            "window.fullscreen",
            json!({ "mode": rest.parse::<i64>().unwrap_or(0) }),
        ),
        "fullscreenstate" => {
            let level = rest
                .split_whitespace()
                .next()
                .and_then(|n| n.parse::<i64>().ok());
            (
                "window.fullscreen_state",
                json!({ "internal": level, "action": "set" }),
            )
        }
        "togglespecialworkspace" => ("workspace.toggle_special", json!(rest)),
        "movecurrentworkspacetomonitor" => ("workspace.move", json!({ "monitor": rest })),
        "togglesplit" => ("layout", json!("togglesplit")),
        "sendshortcut" => {
            let mut parts = rest.splitn(3, ',').map(str::trim);
            (
                "send_shortcut",
                json!({ "mods": parts.next(), "key": parts.next() }),
            )
        }
        "dpms" => ("dpms", json!(rest)),
        _ => return None,
    })
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// The indented lines hyprctl prints for people.
fn plain(value: &Value, depth: usize) -> String {
    let indent = "\t".repeat(depth);
    match value {
        Value::Array(list) if list.iter().any(Value::is_object) => {
            let items: Vec<String> = list
                .iter()
                .map(|item| {
                    let name = item["name"]
                        .as_str()
                        .or(item["class"].as_str())
                        .unwrap_or("");
                    format!("{indent}{name}:\n{}", plain(item, depth + 1))
                })
                .collect();
            items.join("\n")
        }
        Value::Object(map) => {
            let mut text = String::new();
            for (name, value) in map {
                match value {
                    Value::Object(inner) if inner.contains_key("name") => {
                        text +=
                            &format!("{indent}{name}: {}\n", inner["name"].as_str().unwrap_or(""));
                    }
                    Value::Object(_) => {
                        text += &format!("{indent}{name}:\n{}", plain(value, depth + 1))
                    }
                    Value::Array(list) if list.iter().any(Value::is_object) => {
                        text += &format!("{indent}{name}:\n{}\n", plain(value, depth + 1));
                    }
                    Value::String(word) => text += &format!("{indent}{name}: {word}\n"),
                    value => text += &format!("{indent}{name}: {value}\n"),
                }
            }
            text
        }
        value => format!("{indent}{value}\n"),
    }
}

/// A workspace as monitors and windows name theirs. Only a numbered one has an
/// id; an empty address is no workspace.
fn place(ws: Option<&Workspace>) -> Value {
    let Some(ws) = ws else {
        return json!({ "address": "", "type": "", "name": "" });
    };
    let kind = if ws.special { "special" } else { "normal" };
    let mut place = json!({ "address": ws.address(), "type": kind, "name": ws.name });
    if ws.id > 0 {
        place["id"] = json!(ws.id);
    }
    place
}

/// What keeps Hyprland from handing the screen to one window. Omarchy asks it to
/// learn whether the session is locked.
fn solitary_blocked_by(core: &Core, m: &Monitor, locked: bool) -> Value {
    let here = core.now.windows.iter().filter(|w| w.workspace == m.active);
    let fullscreen = here.map(|w| w.fullscreen).max().unwrap_or(0);
    let reasons = [
        ("LOCK", locked),
        ("WINDOWED", fullscreen < 2),
        ("SPECIAL", m.special.is_some()),
        ("CANDIDATE", fullscreen == 0),
    ];
    let given: Vec<&str> = reasons.iter().filter(|r| r.1).map(|r| r.0).collect();
    if given.is_empty() {
        Value::Null
    } else {
        json!(given)
    }
}

pub fn monitor(core: &Core, m: &Monitor, locked: bool) -> Value {
    let special = m.special.as_deref();
    let (width, height) = m.panel();
    json!({
        "id": m.id,
        "name": m.name,
        "description": m.description,
        "make": m.make,
        "model": m.model,
        "serial": m.serial,
        "width": width,
        "height": height,
        "physicalWidth": m.size_mm[0],
        "physicalHeight": m.size_mm[1],
        "refreshRate": m.refresh,
        "x": m.rect.x,
        "y": m.rect.y,
        "activeWorkspace": place(core.now.workspace(&m.active)),
        "specialWorkspace": place(special.and_then(|name| core.now.workspace(name))),
        "reserved": m.reserved,
        "scale": m.scale,
        "transform": m.transform,
        "focused": core.now.focused_monitor.as_deref() == Some(&m.name),
        "dpmsStatus": true,
        "vrr": false,
        "solitary": "0",
        "solitaryBlockedBy": solitary_blocked_by(core, m, locked),
        "activelyTearing": false,
        "directScanoutTo": "0",
        "disabled": false,
        "currentFormat": "XRGB8888",
        "mirrorOf": "none",
        "availableModes": [format!("{width}x{height}@{:.2}Hz", m.refresh)],
    })
}

pub fn workspace(core: &Core, ws: &Workspace) -> Value {
    let used = core.now.history.iter();
    let last = used
        .filter_map(|address| core.now.window(*address))
        .find(|window| window.workspace == ws.name);
    let mut all = place(Some(ws));
    let rest = json!({
        "monitor": ws.monitor,
        "monitorID": core.now.monitor(&ws.monitor).map(|m| m.id),
        "windows": ws.windows,
        "hasfullscreen": ws.fullscreen,
        "lastwindow": format!("0x{:x}", last.map_or(0, |window| window.address)),
        "lastwindowtitle": last.map_or("", |window| &window.title),
        "ispersistent": false,
        "tiledLayout": core.layout(),
    });
    if let (Some(all), Value::Object(rest)) = (all.as_object_mut(), rest) {
        all.extend(rest);
    }
    all
}

pub fn client(core: &Core, w: &Window) -> Value {
    let (initial_class, initial_title) = core.initial_of(w);
    let mut history = core.now.history.iter();
    let history = history.position(|address| *address == w.address);
    // On Hyprland its program says so. Here it is one that Noren leaves alone with its monitor, as
    // the shell must know a game from a film. No other window that is not ours is a full screen.
    let left = matches!(w.unmanaged, Some(Reason::Theirs | Reason::Elevated));
    let game = left && w.fullscreen == 2;
    json!({
        "address": format!("0x{:x}", w.address),
        "mapped": true,
        "hidden": false,
        "at": [w.at.0, w.at.1],
        "size": [w.size.0, w.size.1],
        "workspace": place(core.now.workspace(&w.workspace)),
        "floating": w.floating,
        "pseudo": false,
        "monitor": core.now.monitor(&w.monitor).map(|m| m.id),
        "class": w.class,
        "title": w.title,
        "initialClass": initial_class,
        "initialTitle": initial_title,
        "pid": w.pid,
        "xwayland": false,
        "pinned": w.pinned,
        "fullscreen": w.fullscreen,
        "fullscreenClient": w.fullscreen,
        "overFullscreen": false,
        "grouped": [],
        "tags": core.tags_of(w),
        "swallowing": "0x0",
        "focusHistoryID": history,
        "inhibitingIdle": false,
        "xdgTag": "",
        "xdgDescription": "",
        "contentType": if game { "game" } else { "none" },
        "stableId": core.serial_of(w),
    })
}

fn devices(core: &Core) -> Value {
    let layouts = core.layouts.all.iter();
    let codes: Vec<&str> = layouts.map(|layout| layout.code.as_str()).collect();
    json!({
        "mice": [{ "address": "0x1", "name": "mouse", "defaultSpeed": 0.0 }],
        "keyboards": [{
            "address": "0x2",
            "name": "keyboard",
            "rules": "",
            "model": "",
            "layout": codes.join(","),
            "variant": vec![""; codes.len()].join(","),
            "options": core.option("input.kb_options").unwrap_or_else(|| json!("")),
            "active_layout_index": core.layouts.active,
            "active_keymap": core.layouts.name(),
            "capsLock": false,
            "numLock": false,
            "main": true,
        }],
        "tablets": [],
        "touch": [],
        "switches": [],
    })
}

/// `getprop <window> <property>`
fn property(core: &Core, request: &str, as_json: bool) -> String {
    let Some((window, name)) = request.rsplit_once(char::is_whitespace) else {
        return "not enough args".into();
    };
    let Ok(window) = core.window(&json!(window.trim())) else {
        return "window not found".into();
    };
    match core.prop(window, name) {
        Some(value) if as_json => format!("{{\"{name}\": {value}}}"),
        Some(value) => value,
        None => "prop not found".into(),
    }
}

fn option(core: &Core, name: &str, as_json: bool) -> String {
    let set = core.set_option(name);
    let (kind, text) = match options::told(name, set) {
        Ok(told) => told,
        Err(no) => return no.into(),
    };
    let parts = || {
        text.split(' ')
            .filter_map(|part| part.parse::<Value>().ok())
    };
    if as_json {
        let value = match kind {
            "bool" | "int" => parts().next().unwrap_or_default(),
            "float" => json!(text.parse::<f64>().unwrap_or_default()),
            "vec2" => parts().collect(),
            _ => json!(text),
        };
        return pretty(&json!({ "option": name, kind: value, "set": set.is_some() }));
    }
    let told = match kind {
        "float" => format!("float: {:.6}", text.parse::<f64>().unwrap_or_default()),
        "vec2" => format!("vec2: [{}]", text.replace(' ', ", ")),
        "css" => format!("css gap data: {text}"),
        "gradient" => format!("gradient data: {text}"),
        _ => format!("{kind}: {text}"),
    };
    format!("{told}\nset: {}", set.is_some())
}

/// Whether a bind is for window groups, which are not built. The key is ours all the same, as what
/// Windows has there moves windows about behind our back, and gets an error.
fn is_of_groups(runs: &str) -> bool {
    runs.starts_with("hl.dsp.group.") || runs.starts_with("hl.dsp.window.move({ into_group")
}

/// Lists the binds. The keybindings menu reads the plain form line by line. What does nothing
/// here, whoever presses it, is not enabled, and the menu leaves it out.
fn binds(core: &RefCell<Core>, engine: &Engine, as_json: bool) -> String {
    // Asking Lua what a bind runs must not happen while the core is held.
    let mut list = Vec::new();
    for bind in &core.borrow().binds {
        let flag = |name: &str| bind.is(name);
        list.push((
            bind.id,
            json!({
                "locked": flag("locked"),
                "mouse": flag("mouse"),
                "release": flag("release"),
                "repeat": flag("repeating"),
                "longPress": flag("long_press"),
                "non_consuming": flag("non_consuming"),
                "has_description": bind.options["description"].is_string(),
                "modmask": bind.chord.mods,
                "submap": "",
                "key": if bind.chord.code() == 0 { bind.chord.name.as_str() } else { "" },
                "keycode": bind.chord.code(),
                "catch_all": false,
                "description": bind.options["description"].as_str().unwrap_or(""),
                "enabled": bind.is_heard(),
            }),
        ));
    }
    let one_line = |text: String| text.replace('\r', "").replace('\n', " ");
    let mut text = String::new();
    let mut all = Vec::new();
    for (id, mut bind) in list {
        let (dispatcher, argument) = engine.describe(id, bind["has_description"] == true);
        if is_of_groups(&argument) {
            bind["enabled"] = json!(false);
        }
        bind["dispatcher"] = json!(one_line(dispatcher));
        bind["arg"] = json!(one_line(argument));
        if as_json {
            all.push(bind);
            continue;
        }
        let word = |name: &str| bind[name].as_str().unwrap_or("").to_owned();
        text += &format!(
            "bind\n\tmodmask: {}\n\tsubmap: \n\tkey: {}\n\tkeycode: {}\n\tcatchall: false\n\t\
             description: {}\n\tdispatcher: {}\n\targ: {}\n\n",
            bind["modmask"],
            word("key"),
            bind["keycode"],
            word("description"),
            word("dispatcher"),
            word("arg"),
        );
    }
    if as_json {
        pretty(&Value::Array(all))
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_dispatchers_still_read() {
        let (name, argument) = legacy("closewindow", "address:0x1f").unwrap();
        assert_eq!(
            (name, &argument["window"]),
            ("window.close", &json!("address:0x1f"))
        );
        let (name, argument) = legacy("movetoworkspacesilent", "3,address:0x1f").unwrap();
        assert_eq!(name, "window.move");
        assert_eq!(
            argument,
            json!({"workspace": "3", "window": "address:0x1f", "follow": false})
        );
        assert!(legacy("hl.dsp.focus({", "workspace = 3 })").is_none());
    }
}
