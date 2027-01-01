//! Window rules: which windows they match, and what they then ask for.

use crate::log;
use regex::Regex;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// What a rule can look at.
#[derive(Clone, Debug, Default)]
pub struct Subject {
    pub class: String,
    pub class_alias: Option<&'static str>,
    pub title: String,
    pub initial_class: String,
    pub initial_title: String,
    pub workspace: String,
    pub floating: bool,
    pub fullscreen: bool,
    pub modal: bool,
    pub pinned: bool,
    /// Set by hand or by a script, without the asterisk a rule's own carry.
    pub tags: BTreeSet<String>,
    /// A coding agent opened it. Told only when a rule asks.
    pub agents: bool,
    /// Nobody knows yet whose it is. It is set apart until then.
    pub untold: bool,
}

#[derive(Debug)]
enum Test {
    Text(Regex, bool),
    Is(bool),
    Never,
}

#[derive(Debug)]
pub struct WindowRule {
    pub id: i64,
    pub name: Option<String>,
    pub enabled: bool,
    tests: Vec<(String, Test)>,
    effects: Map<String, Value>,
}

/// What every matching rule asked for together: later rules win.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// As Hyprland lists them: a rule's own end in an asterisk.
    pub tags: Vec<String>,
    pub effects: Map<String, Value>,
}

/// How solid a window is with focus, without, and fullscreen, from a rule such as
/// `"0.985 0.96"`. One number is for all three.
pub fn opacities(rule: &Value) -> [f64; 3] {
    let text = match rule {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    // "override" is about the opacities in decoration, which nothing here reads.
    let words = text.split_whitespace().filter(|word| *word != "override");
    let numbers: Vec<f64> = words.filter_map(|word| word.parse().ok()).collect();
    match numbers[..] {
        [all] => [all; 3],
        _ => [0, 1, 2].map(|at| numbers.get(at).copied().unwrap_or(1.0)),
    }
}

pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !matches!(text.as_str(), "" | "0" | "false" | "off" | "no"),
        _ => false,
    }
}

fn test(field: &str, value: &Value) -> Test {
    match field {
        "class" | "title" | "initial_class" | "initial_title" | "tag" | "workspace" => {
            let text = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let (pattern, wanted) = match text.strip_prefix("negative:") {
                Some(rest) => (rest, false),
                None => (text.as_str(), true),
            };
            match Regex::new(&format!("^(?:{pattern})$")) {
                Ok(regex) => Test::Text(regex, wanted),
                Err(error) => {
                    log::failure(&format!("WARN window rule on {field}"), &error.to_string());
                    Test::Never
                }
            }
        }
        // `agent` is not Hyprland's: whether a coding agent opened the window.
        "float" | "floating" | "fullscreen" | "modal" | "pin" | "agent" => Test::Is(truthy(value)),
        // Nothing here is an X11 window or in a group.
        "xwayland" | "group" if truthy(value) => Test::Never,
        "xwayland" | "group" => Test::Is(true),
        other => {
            log::once(&format!("WARN window rules on {other} never match here"));
            Test::Never
        }
    }
}

impl WindowRule {
    pub fn new(id: i64, rule: &Value) -> Self {
        let mut effects = rule.as_object().cloned().unwrap_or_default();
        let matches = effects.remove("match").unwrap_or_default();
        let name = effects
            .remove("name")
            .and_then(|n| n.as_str().map(str::to_owned));
        let enabled = ["enabled", "enable"]
            .iter()
            .filter_map(|key| effects.remove(*key))
            .all(|value| truthy(&value));
        let tests = matches.as_object().into_iter().flatten();
        let tests = tests
            .map(|(field, value)| (field.clone(), test(field, value)))
            .collect();
        Self {
            id,
            name,
            enabled,
            tests,
            effects,
        }
    }

    pub fn asks_for_agents(&self) -> bool {
        self.enabled && self.tests.iter().any(|(field, _)| field == "agent")
    }

    /// Where to, for a rule that sends every window of the agents to a workspace, unseen.
    pub fn sets_apart(&self) -> Option<String> {
        let [(field, Test::Is(true))] = &self.tests[..] else {
            return None;
        };
        let workspace = self.effects.get("workspace")?.as_str()?;
        let workspace = workspace.strip_suffix("silent")?.trim_end();
        (self.enabled && field == "agent").then(|| workspace.to_owned())
    }

    /// Whether it is about this window, whatever tags other rules give it.
    pub fn applies(&self, subject: &Subject) -> bool {
        self.enabled && self.matches(subject, &BTreeSet::new())
    }

    fn matches(&self, subject: &Subject, ruled: &BTreeSet<String>) -> bool {
        self.tests.iter().all(|(field, test)| match test {
            Test::Never => false,
            Test::Is(wanted) => {
                *wanted
                    == match field.as_str() {
                        "float" | "floating" => subject.floating,
                        "fullscreen" => subject.fullscreen,
                        "modal" => subject.modal,
                        "pin" => subject.pinned,
                        "agent" if subject.untold => self.sets_apart().is_some(),
                        "agent" => subject.agents,
                        _ => true,
                    }
            }
            Test::Text(regex, wanted) => {
                let found = match field.as_str() {
                    "class" => {
                        regex.is_match(&subject.class)
                            || subject
                                .class_alias
                                .is_some_and(|alias| regex.is_match(alias))
                    }
                    "title" => regex.is_match(&subject.title),
                    "initial_class" => regex.is_match(&subject.initial_class),
                    "initial_title" => regex.is_match(&subject.initial_title),
                    "workspace" => regex.is_match(&subject.workspace),
                    _ => subject
                        .tags
                        .iter()
                        .chain(ruled)
                        .any(|tag| regex.is_match(tag)),
                };
                found == *wanted
            }
        })
    }
}

/// What Hyprland settles once, as a window opens.
const AT_OPENING: [&str; 9] = [
    "workspace",
    "float",
    "tile",
    "size",
    "center",
    "move",
    "pin",
    "fullscreen",
    "maximize",
];

/// Lets a rule have its word after others. To float or not is one thing with two names, and so is
/// where a window goes: the middle, or a place.
pub fn say(effects: &mut Map<String, Value>, name: &str, value: &Value) {
    let (name, value) = match name {
        "tile" => ("float", (!truthy(value)).into()),
        name => (name, value.clone()),
    };
    match name {
        "center" => effects.remove("move"),
        "move" => effects.remove("center"),
        _ => None,
    };
    effects.insert(name.to_owned(), value);
}

/// Runs a window through the rules, in order: a tag one rule gives is there for
/// the rules after it. When there was one, those that ask for a tag have another go at what is
/// settled as a window opens, so that it does not matter where the tag came from.
pub fn evaluate(rules: &[WindowRule], subject: &Subject) -> Outcome {
    let mut ruled = BTreeSet::new();
    let mut effects = Map::new();
    let mut tagged = false;
    for rule in rules.iter().filter(|rule| rule.enabled) {
        if !rule.matches(subject, &ruled) {
            continue;
        }
        for (name, value) in &rule.effects {
            if name == "tag" {
                tagged = true;
                let tag = value.as_str().unwrap_or_default();
                if let Some(tag) = tag.strip_prefix('-') {
                    ruled.remove(tag);
                } else {
                    ruled.insert(tag.trim_start_matches('+').to_owned());
                }
            } else {
                say(&mut effects, name, value);
            }
        }
    }
    let by_tag = |rule: &&WindowRule| rule.enabled && rule.tests.iter().any(|(of, _)| of == "tag");
    for rule in rules.iter().filter(|rule| tagged && by_tag(rule)) {
        if rule.matches(subject, &ruled) {
            let settled = |name: &String| AT_OPENING.contains(&name.as_str());
            let again = rule.effects.iter().filter(|(name, _)| settled(name));
            again.for_each(|(name, value)| say(&mut effects, name, value));
        }
    }
    let mut tags: Vec<String> = subject.tags.iter().cloned().collect();
    tags.extend(ruled.difference(&subject.tags).map(|tag| format!("{tag}*")));
    Outcome { tags, effects }
}

/// Numbers a size or place in a rule can be written in terms of.
#[derive(Clone, Copy, Debug, Default)]
pub struct Terms {
    pub monitor: (f64, f64),
    pub window: (f64, f64),
}

/// Works out `600`, `"50%"` or `"(monitor_w-window_w-40)"`. `whole` is what a
/// percentage is of.
pub fn measure(value: &Value, terms: Terms, whole: f64) -> Option<f64> {
    if let Some(number) = value.as_f64() {
        return Some(number);
    }
    let text = value.as_str()?;
    if let Some(percent) = text.trim().strip_suffix('%') {
        return percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|n| whole * n / 100.0);
    }
    let mut reader = Reader {
        text: text.as_bytes(),
        at: 0,
        terms,
    };
    let result = reader.sum()?;
    reader.peek().is_none().then_some(result)
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    terms: Terms,
}

impl Reader<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.text.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.text.get(self.at).copied()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut total = self.product()?;
        while let Some(sign @ (b'+' | b'-')) = self.peek() {
            self.at += 1;
            let next = self.product()?;
            total += if sign == b'+' { next } else { -next };
        }
        Some(total)
    }

    fn product(&mut self) -> Option<f64> {
        let mut total = self.atom()?;
        while let Some(sign @ (b'*' | b'/')) = self.peek() {
            self.at += 1;
            let next = self.atom()?;
            total = if sign == b'*' {
                total * next
            } else {
                total / next
            };
        }
        total.is_finite().then_some(total)
    }

    fn atom(&mut self) -> Option<f64> {
        match self.peek()? {
            b'(' => {
                self.at += 1;
                let inner = self.sum()?;
                (self.peek()? == b')').then(|| self.at += 1)?;
                Some(inner)
            }
            b'-' => {
                self.at += 1;
                self.atom().map(|n| -n)
            }
            _ => {
                let start = self.at;
                while self
                    .text
                    .get(self.at)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
                {
                    self.at += 1;
                }
                match std::str::from_utf8(&self.text[start..self.at]).ok()? {
                    "monitor_w" => Some(self.terms.monitor.0),
                    "monitor_h" => Some(self.terms.monitor.1),
                    "window_w" => Some(self.terms.window.0),
                    "window_h" => Some(self.terms.window.1),
                    number => number.parse().ok(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn folder_and_console_rules_leave_the_users_class_in_place() {
        let rules = [
            WindowRule::new(
                1,
                &json!({"match": {"class": "org[.]gnome[.]Nautilus"}, "tag": "+files"}),
            ),
            WindowRule::new(
                2,
                &json!({"match": {"class": "conhost"}, "tag": "+terminal"}),
            ),
            WindowRule::new(
                3,
                &json!({"match": {"class": "(cmd|explorer)"}, "opacity": "0.9"}),
            ),
        ];
        let apply = |class: &str, native| {
            evaluate(
                &rules,
                &Subject {
                    class: class.into(),
                    class_alias: crate::model::rule_alias(class, native),
                    ..Subject::default()
                },
            )
        };
        for (class, native, tag) in [
            ("explorer", "CabinetWClass", "files*"),
            ("cmd", "ConsoleWindowClass", "terminal*"),
        ] {
            let result = apply(class, native);
            assert_eq!(result.tags, [tag]);
            assert_eq!(result.effects["opacity"], "0.9");
        }
        assert!(apply("explorer", "Shell_TrayWnd").tags.is_empty());
        assert!(apply("other", "CabinetWClass").tags.is_empty());
        assert!(apply("cmd", "#32770").tags.is_empty());
    }

    #[test]
    fn omarchys_floating_apps_float() {
        let rules: Vec<WindowRule> = [
            json!({"match": {"tag": "floating-window"}, "float": false}),
            json!({"match": {"class": "^([bB]itwarden)$"}, "tag": "+floating-window"}),
            json!({"match": {"tag": "floating-window"}, "float": true, "size": [875, 600]}),
            json!({"match": {"class": "negative:Bitwarden"}, "float": false}),
        ]
        .iter()
        .enumerate()
        .map(|(id, rule)| WindowRule::new(id as i64, rule))
        .collect();
        let subject = Subject {
            class: "Bitwarden".into(),
            ..Subject::default()
        };
        let outcome = evaluate(&rules, &subject);
        assert_eq!(outcome.tags, ["floating-window*"]);
        assert_eq!(outcome.effects["float"], true);
        // A pattern has to cover the whole class.
        let other = Subject {
            class: "Bitwarden Helper".into(),
            ..Subject::default()
        };
        assert_eq!(evaluate(&rules, &other).effects["float"], false);
    }

    /// By Hyprland 0.57.2's readStaticRules and recheckStaticRules, which its Window.cpp calls one
    /// after the other as a window opens.
    #[test]
    fn rules_count_in_the_order_hyprland_has_them_count() {
        let of = |rules: &[Value]| {
            let rules: Vec<WindowRule> = (0..)
                .zip(rules)
                .map(|(n, r)| WindowRule::new(n, r))
                .collect();
            evaluate(&rules, &Subject::default())
        };
        let float = json!({"float": true});
        let tile = json!({"tile": true});
        assert_eq!(of(&[float.clone(), tile.clone()]).effects["float"], false);
        assert_eq!(of(&[tile.clone(), float.clone()]).effects["float"], true);
        // The later of the two says where it is.
        let (center, place) = (json!({"center": true}), json!({"move": [1, 2]}));
        assert_eq!(
            of(&[place.clone(), center.clone()]).effects.get("move"),
            None
        );
        assert_eq!(of(&[center, place]).effects.get("center"), None);
        // One that asks for a tag has another go when all have theirs, and then comes last.
        let by_tag = json!({"match": {"tag": "dialog"}, "float": true, "opacity": "0.5"});
        let gives = json!({"tag": "+dialog"});
        let all = of(&[by_tag.clone(), gives.clone(), tile.clone()]);
        assert_eq!(all.effects["float"], true);
        // Not for what changes while a window is open.
        assert_eq!(all.effects.get("opacity"), None);
        assert_eq!(
            of(&[gives.clone(), by_tag.clone()]).effects["opacity"],
            "0.5"
        );
        // A tag that is taken away again was there for the rules in between.
        let takes = json!({"tag": "-dialog"});
        assert_eq!(of(&[gives, by_tag.clone(), takes]).effects["float"], true);
        assert_eq!(of(&[by_tag, tile]).effects["float"], false);
    }

    #[test]
    fn places_are_worked_out() {
        let terms = Terms {
            monitor: (1920.0, 1080.0),
            window: (600.0, 338.0),
        };
        let of = |text: &str| measure(&json!(text), terms, 1000.0);
        assert_eq!(of("(monitor_w-window_w-40)"), Some(1280.0));
        assert_eq!(of("(monitor_h*0.04)"), Some(43.2));
        assert_eq!(of("50%"), Some(500.0));
        assert_eq!(of("(monitor_w"), None);
        assert_eq!(measure(&json!(875), terms, 0.0), Some(875.0));
    }
}
