//! The language of Omarchy's own text, and the words themselves.

use std::fs;

use serde_json::Value;

use crate::{Outcome, i18n, launch, menu, notify, out, session};

fn languages() -> Result<serde_json::Map<String, Value>, String> {
    let path = session::omarchy_dir()
        .ok_or("OMARCHY_PATH is not set")?
        .join("default/i18n/locales.json");
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn field<'a>(language: &'a Value, name: &str) -> &'a str {
    language.get(name).and_then(Value::as_str).unwrap_or("")
}

/// `omarchy-language [<code>|list|locale [<code>]]`
///
/// Choosing one changes Omarchy's own text. The language Windows and its apps
/// use stays as it is: that is a setting of Windows.
pub fn language(args: &[String]) -> Outcome {
    let known = languages()?;
    let unknown = |code: &str| format!("Unknown language code: {code}");
    match args.first().map(String::as_str) {
        None => out::say(i18n::language()),
        Some("list") => {
            let mut rows: Vec<_> = known.iter().collect();
            // English first, the rest by the name English gives them.
            rows.sort_by_key(|(code, language)| {
                (*code != "en", field(language, "englishName").to_owned())
            });
            for (code, language) in rows {
                let (name, english) = (field(language, "name"), field(language, "englishName"));
                out::say(format!("{name}\t{code}\t{english}"));
            }
        }
        Some("locale") => {
            let code = args.get(1).cloned().unwrap_or_else(i18n::language);
            let language = known.get(&code).ok_or_else(|| unknown(&code))?;
            out::say(field(language, "locale"));
        }
        Some(code) => {
            let language = known.get(code).ok_or_else(|| unknown(code))?;
            let file = session::config_dir().join("language");
            session::write_whole(&file, format!("{code}\n").as_bytes())?;
            let changed = i18n::text("language.changed", &[field(language, "name")]);
            let _ = notify::deliver("", &changed, "", "low");
            menu::refresh();
        }
    }
    Ok(0)
}

/// `omarchy-i18n [--count <n>] <key> [args...] | --number <value>`
pub fn lookup(args: &[String]) -> Outcome {
    let number = |text: &String| text.parse::<f64>().is_ok();
    let first = args.first().map_or("", String::as_str);
    // Plurals and numbers follow rules of their own in most languages. Omarchy
    // keeps those in jq, and one copy of them is enough.
    if first.starts_with("--") || (i18n::language() != "en" && args.iter().skip(1).any(number)) {
        return launch::original("omarchy-i18n", args);
    }
    let Some((key, rest)) = args.split_first() else {
        return Err("Usage: omarchy-i18n [--count <n>] <key> [args...]".into());
    };
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    out::print(i18n::text(key, &rest));
    Ok(0)
}

fn region() -> String {
    let file = std::env::var("OMARCHY_REGION_FILE").ok();
    file.and_then(|path| fs::read_to_string(session::to_windows(&path)).ok())
        .map(|text| text.trim().to_owned())
        .filter(|region| !region.is_empty())
        .unwrap_or_else(|| "global".into())
}

/// `omarchy-region`
pub fn show(_: &[String]) -> Outcome {
    out::say(region());
    Ok(0)
}

/// `omarchy-region-global`
pub fn global(_: &[String]) -> Outcome {
    Ok(i32::from(region() != "global"))
}

/// `omarchy-region-cn`
pub fn cn(_: &[String]) -> Outcome {
    Ok(i32::from(region() != "cn"))
}
