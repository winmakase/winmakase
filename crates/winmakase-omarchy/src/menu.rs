//! The menu on Windows: Omarchy's own, less what cannot work here.
//!
//! Omarchy reads `~/.config/omarchy/extensions/omarchy-menu.jsonc` over its own
//! menu, row by row. This writes that file. `menu/windows.json` says which rows
//! stay as they are and which do their job another way. Every other row is
//! overridden with an empty one, which the menu does not draw. That includes rows
//! Omarchy adds later, until someone has looked at them.
//!
//! Rows also lose their conditions here, answered beforehand (see `guard`). A
//! menu with none left never starts bash when it opens.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{Outcome, guard, i18n, ipc, out, session};

const RULES: &str = include_str!("../menu/windows.json");

const MARK: &str = "// Written by winmakase-omarchy. Changes here are lost: put your own rows in\n// omarchy-menu.user.jsonc beside this file.\n";

type Rows = Map<String, Value>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    /// Rows that work as Omarchy wrote them. `a.b.*` is everything under `a.b`.
    keep: Vec<String>,
    /// Rows that need another action or name here, and the fields that change.
    change: Rows,
    /// Rows of our own.
    add: Rows,
}

fn rules() -> Rules {
    serde_json::from_str(RULES).expect("menu/windows.json is checked by a test")
}

impl Rules {
    fn keeps(&self, id: &str) -> bool {
        self.keep.iter().any(|kept| match kept.strip_suffix(".*") {
            Some(parent) => id
                .strip_prefix(parent)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.')),
            None => kept == id,
        })
    }
}

/// JSON with comments and trailing commas, as Omarchy writes its menus.
fn parse(text: &str) -> Result<Rows, String> {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = letters.next() {
        match c {
            '\\' if in_string => {
                plain.push(c);
                plain.extend(letters.next());
            }
            '"' => {
                in_string = !in_string;
                plain.push(c);
            }
            '/' if !in_string && letters.peek() == Some(&'/') => {
                while letters.next_if(|c| *c != '\n').is_some() {}
            }
            '/' if !in_string && letters.peek() == Some(&'*') => {
                let mut last = letters.next();
                for c in letters.by_ref() {
                    if last == Some('*') && c == '/' {
                        break;
                    }
                    last = Some(c);
                }
            }
            '}' | ']' if !in_string => {
                let kept = plain.trim_end();
                if kept.ends_with(',') {
                    plain.truncate(kept.len() - 1);
                }
                plain.push(c);
            }
            _ => plain.push(c),
        }
    }
    if plain.trim().is_empty() {
        return Ok(Rows::new());
    }
    match serde_json::from_str(&plain).map_err(|error| error.to_string())? {
        Value::Object(mut rows) => match rows.remove("items") {
            Some(Value::Object(items)) => Ok(items),
            _ => Ok(rows),
        },
        _ => Err("a menu is a set of rows".into()),
    }
}

/// The shell translates Omarchy's own rows and leaves a user's alone, which is
/// what a row written here looks like to it. So those are translated here. The
/// English name stays searchable, as the shell has it.
fn translate(id: &str, row: &mut Rows, words: &Rows) {
    let Some(words) = words.get(id).and_then(Value::as_object) else {
        return;
    };
    for name in ["label", "title", "description"] {
        let Some(text) = words.get(name).filter(|text| text.as_str() != Some("")) else {
            continue;
        };
        if name == "label"
            && let Some(english) = row.get(name).filter(|english| *english != text).cloned()
        {
            let terms = row.entry("searchTerms").or_insert_with(|| json!([]));
            if let Some(terms) = terms.as_array_mut() {
                terms.push(english);
            }
        }
        row.insert(name.into(), text.clone());
    }
}

/// Take a row's conditions out and answer them: whether it shows, and whether it has
/// a tick. One that cannot be told from here counts against the row.
fn answer(row: &mut Rows, run: guard::Runner) -> (bool, bool) {
    let mut ask = |name: &str, unsure: bool| {
        let condition = row.remove(name);
        let condition = condition.as_ref().and_then(Value::as_str)?;
        Some(guard::holds(condition, run).unwrap_or(unsure))
    };
    let (shown, checked, disabled) = (
        ask("when", false),
        ask("checked", false),
        ask("disabled", true),
    );
    (
        shown != Some(false) && disabled != Some(true),
        checked == Some(true),
    )
}

fn tick(id: &str, row: &mut Rows) {
    let label = row.get("label").and_then(Value::as_str).unwrap_or(id);
    let label = format!("{label} ✓");
    row.insert("label".into(), json!(label));
}

/// The rows to lay over Omarchy's so that what is left works here. `words` is
/// Omarchy's menu catalog for the user's language, empty for English.
fn build(omarchy: &Rows, rules: &Rules, words: &Rows, run: guard::Runner) -> Rows {
    let mut rows = Rows::new();
    for (id, row) in omarchy {
        let change = rules.change.get(id).and_then(Value::as_object);
        if change.is_none() && !rules.keeps(id) {
            rows.insert(id.clone(), json!({}));
            continue;
        }
        let Some(original) = row.as_object() else {
            continue;
        };
        let mut row = original.clone();
        // A changed row answers for itself. Its condition was about the action
        // it no longer has.
        if let Some(change) = change {
            for name in ["when", "checked", "disabled", "provider", "target"] {
                row.remove(name);
            }
            row.extend(change.clone());
        }
        let (shown, checked) = answer(&mut row, run);
        if !shown {
            rows.insert(id.clone(), json!({}));
            continue;
        }
        if row == *original {
            continue;
        }
        if change.is_none_or(|change| !change.contains_key("label")) {
            translate(id, &mut row, words);
        }
        if checked {
            tick(id, &mut row);
        }
        rows.insert(id.clone(), Value::Object(row));
    }
    for (id, row) in &rules.add {
        let Value::Object(mut row) = row.clone() else {
            continue;
        };
        let (shown, checked) = answer(&mut row, run);
        if checked {
            tick(id, &mut row);
        }
        if shown {
            rows.insert(id.clone(), Value::Object(row));
        }
    }
    rows
}

fn folder() -> PathBuf {
    session::config_dir().join("extensions")
}

fn write() -> Result<bool, String> {
    let source = session::omarchy_dir()
        .ok_or("OMARCHY_PATH is not set")?
        .join("default/omarchy/omarchy-menu.jsonc");
    let read = |path: &PathBuf| {
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let omarchy = parse(&read(&source)?)?;
    let language = i18n::language();
    let words = session::omarchy_dir()
        .filter(|_| language != "en")
        .map(|dir| dir.join("default/i18n").join(language).join("menu.json"))
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| parse(&text).ok())
        .unwrap_or_default();
    // The same few questions come up for dozens of rows.
    let answers = RefCell::new(HashMap::new());
    let ask = |name: &str, args: &[String]| {
        let question = (name.to_owned(), args.to_vec());
        if let Some(answer) = answers.borrow().get(&question) {
            return Option::clone(answer);
        }
        let answer = crate::toggles::hypr_choice(name, args).or_else(|| guard::ours(name, args));
        answers.borrow_mut().insert(question, answer.clone());
        answer
    };
    let mut rows = build(&omarchy, &rules(), &words, &ask);

    let target = folder().join("omarchy-menu.jsonc");
    let own = folder().join("omarchy-menu.user.jsonc");
    let before = fs::read_to_string(&target).unwrap_or_default();
    if !before.is_empty() && !before.starts_with(MARK) && !own.exists() {
        // The user's own rows, from before this program wrote the file.
        fs::rename(&target, &own).map_err(|error| error.to_string())?;
    }
    if own.is_file() {
        match read(&own).and_then(|text| parse(&text)) {
            Ok(theirs) => rows.extend(theirs),
            Err(error) => eprintln!("{}: {error}", own.display()),
        }
    }
    let text = serde_json::to_string_pretty(&rows).map_err(|error| error.to_string())?;
    let text = format!("{MARK}{text}\n");
    if text == before {
        return Ok(false);
    }
    session::write_whole(&target, text.as_bytes())?;
    Ok(true)
}

/// `winmakase-omarchy build-menu`: write the menu's Windows rows. Run once
/// before the shell starts.
pub fn command(_: &[String]) -> Outcome {
    if write()? {
        ipc::call_quietly(&["shell", "call", "omarchy.menu", "refresh", "{}"]);
        out::say("The menu was updated.");
    }
    Ok(0)
}

/// Something a row's condition reads has changed. Does nothing until
/// `build-menu` has been run once.
pub fn refresh() {
    if let Err(error) = renew() {
        eprintln!("{error}");
    }
}

/// The same, for somebody who tries again.
pub fn renew() -> Result<(), String> {
    let rows = session::read(&folder().join("omarchy-menu.jsonc"));
    let rows = rows.map_err(|error| format!("the menu's rows: {error}"))?;
    if rows.starts_with(MARK) && write()? {
        ipc::call_quietly(&["shell", "call", "omarchy.menu", "refresh", "{}"]);
    }
    Ok(())
}

/// How long a list may stay open. The shell doesn't say when another menu took its place.
const PATIENCE: Duration = Duration::from_secs(600);

/// Have one of the options picked in the menu, or nothing. An option is an icon, a name
/// and a line below it, with tabs in between, and comes back without the icon.
pub fn pick(prompt: &str, options: &[String]) -> Result<Option<String>, String> {
    let runtime = session::runtime_dir().ok_or("XDG_RUNTIME_DIR is not set")?;
    let folder = format!("{runtime}/winmakase-pick-{}", std::process::id());
    let here = session::to_windows(&folder);
    fs::create_dir_all(&here).map_err(|error| format!("{}: {error}", here.display()))?;
    let asked = json!({
        "mode": "select",
        "prompt": prompt,
        "options": options,
        "selectionFile": format!("{folder}/selection"),
        "doneFile": format!("{folder}/done"),
    });
    let shown = ipc::call(&["shell", "summon", "omarchy.menu", &asked.to_string()]);
    let until = Instant::now() + PATIENCE;
    while shown.is_ok() && !here.join("done").exists() && Instant::now() < until {
        thread::sleep(Duration::from_millis(50));
    }
    let picked = fs::read_to_string(here.join("selection")).unwrap_or_default();
    let _ = fs::remove_dir_all(&here);
    shown.map_err(|error| error.to_string())?;
    Ok(Some(picked.trim_end().to_owned()).filter(|picked| !picked.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_go_and_addresses_stay() {
        let rows = parse(
            "{ // a menu\n \"a\": {\"action\": \"open 'https://x/*y*/'\"}, /* b */\n \"c\": {\"label\": \"// \\\" ,}\",},\n}",
        )
        .unwrap();
        assert_eq!(rows["a"]["action"], "open 'https://x/*y*/'");
        assert_eq!(rows["c"]["label"], "// \" ,}");
        assert!(parse("// nothing\n").unwrap().is_empty());
    }

    #[test]
    fn what_nobody_vouched_for_is_not_shown() {
        let omarchy = parse(
            r#"{
                "same": {"label": "Same", "action": "a"},
                "on": {"label": "On", "action": "a", "when": "yes", "checked": "yes"},
                "off": {"label": "Off", "action": "a", "when": "! yes"},
                "unsure": {"label": "Unsure", "action": "a", "when": "systemctl -q x"},
                "linux": {"label": "Linux", "action": "pacman"},
                "moved": {"icon": "i", "label": "Moved", "action": "linux", "when": "never-heard-of-it"}
            }"#,
        )
        .unwrap();
        let words = parse(r#"{"on": {"label": "Til"}, "same": {"label": "Samme"}}"#).unwrap();
        let rules: Rules = serde_json::from_str(
            r#"{ "keep": ["same", "on", "off", "unsure"],
                 "change": { "moved": { "action": "windows" } },
                 "add": { "ours": { "label": "Ours", "action": "b", "checked": "yes" }, "ours-off": { "label": "Off", "action": "b", "checked": "no" } } }"#,
        )
        .unwrap();
        let rows = build(&omarchy, &rules, &words, &|name, _| {
            (name == "yes").then(|| (0, String::new()))
        });
        assert!(
            !rows.contains_key("same"),
            "an unchanged row needs no override"
        );
        assert_eq!(
            rows["on"],
            json!({"label": "Til ✓", "action": "a", "searchTerms": ["On"]})
        );
        for hidden in ["off", "unsure", "linux"] {
            assert_eq!(rows[hidden], json!({}), "{hidden}");
        }
        assert_eq!(
            rows["moved"],
            json!({"icon": "i", "label": "Moved", "action": "windows"})
        );
        assert_eq!(rows["ours"], json!({"label": "Ours ✓", "action": "b"}));
        assert_eq!(rows["ours-off"], json!({"label": "Off", "action": "b"}));
    }

    #[test]
    fn documented_menu_paths_have_visible_ancestors_and_actions() {
        // The paths in the user guide, limits and changelog, including Windows'
        // names for Snapshots and Update > Omarchy. Assume an installed plugin.
        let paths = [
            "appearance.windows.transparency.glassy",
            "trigger.toggle.screensaver-off",
            "trigger.toggle.idle-lock-on",
            "trigger.toggle.clipboard-history.on",
            "trigger.capture.color",
            "trigger.capture.qr",
            "trigger.capture.text",
            "install.style.background",
            "setup.plugin.enable",
            "setup.default.terminal.wt",
            "setup.default.editor.plain",
            "update.plugins",
            "update.omarchy",
            "system.snapshots",
            "system.lock",
        ];
        let mut source = Rows::new();
        for path in paths {
            let mut id = path;
            loop {
                source.insert(id.into(), json!({"label": id}));
                let Some((parent, _)) = id.rsplit_once('.') else {
                    break;
                };
                id = parent;
            }
            source[path]["action"] = json!(path);
        }
        let installed = |_: &str, _: &[String]| Some((0, String::new()));
        let overlay = build(&source, &rules(), &Rows::new(), &installed);
        source.extend(overlay);
        for (id, row) in &source {
            assert!(row.get("label").is_some(), "hidden menu row: {id}");
        }
        for path in paths {
            assert!(source[path]["action"].is_string(), "no action: {path}");
        }
    }

    #[test]
    fn the_rules_file_is_well_formed() {
        assert!(rules().keeps("appearance.dock.position.left"));
        assert!(!rules().keeps("install.package"));
    }
}
