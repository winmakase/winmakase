//! Omarchy's own words for things, in the language the user picked.

use serde_json::{Map, Value};

use crate::session;

fn catalog(language: &str, file: &str) -> Option<Map<String, Value>> {
    let path = session::omarchy_dir()?
        .join("default/i18n")
        .join(language)
        .join(file);
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// The language code in `~/.config/omarchy/language`, or English.
pub fn language() -> String {
    let chosen = std::fs::read_to_string(session::config_dir().join("language"))
        .ok()
        .and_then(|text| text.lines().next().map(|line| line.trim().to_owned()));
    chosen
        .filter(|code| {
            !code.is_empty()
                && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && session::omarchy_dir()
                    .is_some_and(|dir| dir.join("default/i18n").join(code).is_dir())
        })
        .unwrap_or_else(|| "en".into())
}

fn fill(text: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let digits: String = rest[at + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        // The longest number that names an argument, so %12 with two of them
        // is the first one followed by a 2.
        let named = (1..=digits.len()).rev().find_map(|length| {
            let index: usize = digits[..length].parse().ok()?;
            Some((length, args.get(index.checked_sub(1)?)?))
        });
        match named {
            Some((length, arg)) => {
                out.push_str(arg);
                rest = &rest[at + 1 + length..];
            }
            None => {
                out.push('%');
                rest = &rest[at + 1..];
            }
        }
    }
    out + rest
}

fn plain(entry: &Value) -> Option<&str> {
    match entry {
        Value::Object(forms) => forms.get("other")?.as_str(),
        other => other.as_str(),
    }
    .filter(|text| !text.is_empty())
}

/// The string called `key`, or the key itself when nobody wrote one.
pub fn text(key: &str, args: &[&str]) -> String {
    let language = language();
    let found = [language.as_str(), "en"].iter().find_map(|language| {
        let catalog = catalog(language, "cli.json")?;
        plain(catalog.get(key)?).map(str::to_owned)
    });
    fill(&found.unwrap_or_else(|| key.to_owned()), args)
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn an_argument_that_looks_like_a_token_stays_as_it_is() {
        assert_eq!(fill("%2 on %1", &["a%2", "b"]), "b on a%2");
        assert_eq!(fill("50% off %1", &["x"]), "50% off x");
        assert_eq!(fill("%3", &["x"]), "%3");
    }
}
