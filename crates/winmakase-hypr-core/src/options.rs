//! Hyprland's options: of which kind each is, what it is when nobody has set it, and how it is told.

use crate::core::sides;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

static TABLE: LazyLock<HashMap<String, Known>> = LazyLock::new(|| {
    let lines = include_str!("options.txt").lines();
    let lines = lines.filter(|line| !line.starts_with('#'));
    lines.filter_map(Known::read).collect()
});

/// An option there is.
struct Known {
    kind: &'static str,
    /// As Hyprland tells it when nobody has set it.
    text: &'static str,
}

impl Known {
    fn read(line: &'static str) -> Option<(String, Self)> {
        let (kind, rest) = line.split_once(' ')?;
        let (name, text) = rest.split_once(' ').unwrap_or((rest, ""));
        Some((plain(name), Self { kind, text }))
    }
}

/// What it is when nobody has set it, as a config would have it.
pub fn default(name: &str) -> Option<Value> {
    let Known { kind, text } = TABLE.get(&plain(name))?;
    Some(match *kind {
        "none" => return None,
        "bool" => json!(*text == "true"),
        "int" => json!(text.parse::<i64>().ok()?),
        "colour" => json!(format!("0x{:08X}", text.parse::<u32>().ok()?)),
        "float" => json!(text.parse::<f64>().ok()?),
        "vec2" => json!(pair(&json!(text))?),
        "gradient" => json!(format!("0x{}", text.split(' ').next()?)),
        _ => json!(text.replace("[[EMPTY]]", "")),
    })
}

/// What getoption calls its kind, and its value. Err is all there is to say.
pub fn told(name: &str, set: Option<&Value>) -> Result<(&'static str, String), &'static str> {
    let Some(Known { kind, text }) = TABLE.get(&plain(name)) else {
        // Hyprland takes no such name. A plugin's can be one.
        let value = set.ok_or("no such option")?;
        let kind = match value {
            Value::Bool(_) => "bool",
            Value::Number(number) if number.is_i64() => "int",
            Value::Number(_) => "float",
            _ => "str",
        };
        return Ok((kind, tell(kind, value).unwrap_or_else(|| value.to_string())));
    };
    let text = set
        .and_then(|value| tell(kind, value))
        .unwrap_or_else(|| (*text).to_owned());
    match *kind {
        "none" => Err("invalid type (internal error)"),
        "colour" => Ok(("int", text)),
        kind => Ok((kind, text)),
    }
}

/// A name as this keeps it. Hyprland takes . for : and - for _, and the other way round.
pub fn plain(name: &str) -> String {
    name.replace(':', ".").replace('-', "_")
}

/// None for what is not of that kind.
fn tell(kind: &str, value: &Value) -> Option<String> {
    let number = value
        .as_f64()
        .or(value.as_bool().map(|on| f64::from(u8::from(on))));
    Some(match kind {
        "bool" => (number? != 0.0).to_string(),
        "int" => (number?.round() as i64).to_string(),
        "colour" => argb(value)?.to_string(),
        "float" => number?.to_string(),
        "vec2" => {
            let [x, y] = pair(value)?;
            format!("{x} {y}")
        }
        "css" => sides(value)?.map(|side| side.to_string()).join(" "),
        "gradient" => gradient(value)?,
        _ => value.as_str()?.to_owned(),
    })
}

/// What Hyprland calls a vec2: two numbers in a table, or in a text.
pub fn pair(value: &Value) -> Option<[f64; 2]> {
    let parts: Vec<f64> = match value {
        Value::Array(list) => list.iter().filter_map(Value::as_f64).collect(),
        Value::String(text) => text
            .split([' ', ','])
            .filter_map(|part| part.parse().ok())
            .collect(),
        _ => return None,
    };
    parts.try_into().ok()
}

/// Its colours and its angle.
pub(crate) fn stops(value: &Value) -> Option<(Vec<u32>, f64)> {
    Some(match value {
        Value::Object(map) => {
            let colours = map.get("colors")?.as_array()?.iter().filter_map(argb);
            let angle = map.get("angle").and_then(Value::as_f64);
            (colours.collect(), angle.unwrap_or(0.0))
        }
        Value::String(text) => {
            let part = |part: &str| argb(&json!(part));
            let angle = text
                .split_whitespace()
                .find_map(|part| part.strip_suffix("deg")?.parse().ok());
            (
                text.split_whitespace().filter_map(part).collect(),
                angle.unwrap_or(0.0),
            )
        }
        Value::Array(list) => (list.iter().filter_map(argb).collect(), 0.0),
        _ => (vec![argb(value)?], 0.0),
    })
}

fn gradient(value: &Value) -> Option<String> {
    let (colours, angle) = stops(value)?;
    let mut parts: Vec<String> = colours
        .iter()
        .map(|colour| format!("{colour:08x}"))
        .collect();
    parts.push(format!("{angle}deg"));
    Some(parts.join(" "))
}

/// Alpha first, as Hyprland tells it: rgba(RRGGBBAA), rgb(RRGGBB), #RRGGBB or 0xAARRGGBB.
pub fn argb(value: &Value) -> Option<u32> {
    if let Some(number) = value.as_u64() {
        return number.try_into().ok();
    }
    let text = value.as_str()?.trim();
    let hex = |text: &str, long: usize| {
        let all = text.len() == long && text.bytes().all(|c| c.is_ascii_hexdigit());
        all.then(|| u32::from_str_radix(text, 16).ok()).flatten()
    };
    let solid = |text: &str| hex(text, 6).map(|rgb| 0xff00_0000 | rgb);
    if let Some(hex8) = text.strip_prefix("0x") {
        return hex(hex8, 8);
    }
    let inside = |kind: &str| text.strip_prefix(kind)?.strip_suffix(')');
    if let Some(inside) = inside("rgba(") {
        return hex(inside, 8).map(|rgba| rgba.rotate_right(8));
    }
    solid(inside("rgb(").unwrap_or(text.trim_start_matches('#')))
}
