//! Windows Terminal watches settings.json. Its fragment loader does not refresh
//! existing tabs. Leave every per-profile override above the shared defaults.
use super::*;
use jsonc_parser::cst::{CstArray, CstNode};
use jsonc_parser::json;
use serde::{Deserialize, Serialize};

const NAME: &str = "Winmakase";

#[derive(Serialize, Deserialize)]
struct Previous {
    theme: Option<String>,
    scheme: Option<Scheme>,
    // Only our two generated objects. A name alone cannot identify them in a
    // replacement settings file. Never record the rest of the user's file.
    written: [String; 2],
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Scheme {
    Named(String),
    Pair { light: String, dark: String },
}

fn string(value: CstNode) -> Result<String> {
    value
        .as_string_lit()
        .ok_or(INVALID)?
        .decoded_value()
        .map_err(|_| INVALID)
}

fn scheme_choice(value: CstNode) -> Result<Scheme> {
    if let Some(pair) = value.as_object() {
        unique(&pair)?;
        if pair.properties().len() != 2 {
            return Err(INVALID);
        }
        let side = |key| string(pair.get(key).and_then(|p| p.value()).ok_or(INVALID)?);
        Ok(Scheme::Pair {
            light: side("light")?,
            dark: side("dark")?,
        })
    } else {
        string(value).map(Scheme::Named)
    }
}

fn named(array: &CstArray) -> Result<Option<CstObject>> {
    let mut found = None;
    for item in array.elements() {
        let obj = item.as_object().ok_or(INVALID)?;
        unique(&obj)?;
        let name = string(obj.get("name").and_then(|p| p.value()).ok_or(INVALID)?)?;
        if name.eq_ignore_ascii_case(NAME) && (name != NAME || found.replace(obj).is_some()) {
            return Err("conflicting Terminal colour names");
        }
    }
    Ok(found)
}

const CONFLICT: &str = "name already in use or generated entry changed";

// Terminal capitalises RGB and writes an explicit opaque alpha on tab colours.
// Names and symbolic values like terminalBackground still have to match exactly.
fn same_value(written: &str, current: &str) -> bool {
    if written == current {
        return true;
    }
    if written.len() != 7
        || !written.starts_with('#')
        || !written[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }
    let bytes = current.as_bytes();
    bytes.get(..7).is_some_and(|rgb| {
        rgb.eq_ignore_ascii_case(written.as_bytes())
            && (bytes.len() == 7 || bytes[7..].eq_ignore_ascii_case(b"ff"))
    })
}

#[derive(Clone, Copy)]
enum Action {
    Check,
    Update,
}

// Walk only our fields, including inside tab and tabRow. Keep Terminal's
// defaults and comments in place without ever claiming them in the record.
fn fields(live: &CstObject, ours: &CstObject, action: Action) -> Result<()> {
    unique(live)?;
    unique(ours)?;
    for prop in ours.properties() {
        let key = prop.decoded_name().ok_or(INVALID)?;
        let from = prop.value().ok_or(INVALID)?;
        let to = live.get(&key).and_then(|p| p.value()).ok_or(CONFLICT)?;
        if let Some(child) = from.as_object() {
            fields(&to.as_object().ok_or(CONFLICT)?, &child, action)?;
        } else {
            let value = string(from)?;
            if !same_value(&value, &string(to)?) {
                match action {
                    Action::Check => return Err(CONFLICT),
                    Action::Update => set(live, &key, value.into()),
                }
            }
        }
    }
    Ok(())
}

fn check(live: &CstObject, written: &str) -> Result<()> {
    // Old records are JSONC strings and may have inherited trailing commas.
    let tree = parse(written)?;
    let ours = tree.object_value().ok_or(INVALID)?;
    if ours.properties().len() < 2 || ours.get("name").is_none() {
        return Err(INVALID);
    }
    fields(live, &ours, Action::Check)
}

fn install(array: &CstArray, node: Option<CstObject>, value: Input) -> Result<String> {
    let Some(live) = node else {
        return Ok(array.append(value).to_string());
    };
    let tree = parse("{}")?;
    tree.set_value(value);
    let ours = tree.object_value().ok_or(INVALID)?;
    fields(&live, &ours, Action::Update)?;
    Ok(ours.to_string())
}

fn settings(colours: &Colors) -> Result<(Input, Input)> {
    // Same ANSI order as Omarchy's alacritty.toml.tpl.
    let fields = [
        ("background", "background"),
        ("foreground", "foreground"),
        ("cursorColor", "bright_foreground"),
        ("selectionBackground", "selection"),
        ("black", "background"),
        ("red", "red"),
        ("green", "green"),
        ("yellow", "yellow"),
        ("blue", "blue"),
        ("purple", "magenta"),
        ("cyan", "cyan"),
        ("white", "foreground"),
        ("brightBlack", "muted"),
        ("brightRed", "bright_red"),
        ("brightGreen", "bright_green"),
        ("brightYellow", "bright_yellow"),
        ("brightBlue", "bright_blue"),
        ("brightPurple", "bright_magenta"),
        ("brightCyan", "bright_cyan"),
        ("brightWhite", "bright_foreground"),
    ];
    let mut scheme = vec![("name".to_owned(), Input::from(NAME))];
    for (key, role) in fields {
        scheme.push((key.into(), rgb(colours, role)?.into()));
    }
    let surface = rgb(colours, "background")?;
    let theme = json!({
        "name": NAME,
        "tabRow": {"background": surface, "unfocusedBackground": surface},
        "tab": {"background": "terminalBackground"}
    });
    Ok((scheme.into(), theme))
}

pub(super) fn edit(file: &Path, record: &Path, colours: Option<&Colors>) -> Result<()> {
    update(
        file,
        record,
        colours,
        |obj, before: &mut Option<Previous>| {
            let existing = |key| {
                obj.array_value(key)
                    .as_ref()
                    .map(named)
                    .transpose()
                    .map(Option::flatten)
            };
            let scheme = existing("schemes")?;
            let theme = existing("themes")?;
            match (&scheme, &theme, before.as_ref()) {
                (None, None, _) => {
                    *before = None;
                    if colours.is_none() {
                        return Ok(());
                    }
                }
                (Some(s), Some(t), Some(old)) => {
                    check(s, &old.written[0])?;
                    check(t, &old.written[1])?;
                }
                _ => return Err(CONFLICT),
            }
            let Some(colours) = colours else {
                let original = before.take().ok_or(INVALID)?;
                choose(obj, "theme", Some(NAME), original.theme.map(Input::from));
                if let Some(profiles) = obj.object_value("profiles") {
                    unique(&profiles)?;
                    if let Some(defaults) = profiles.object_value("defaults") {
                        unique(&defaults)?;
                        choose(
                            &defaults,
                            "colorScheme",
                            Some(NAME),
                            original.scheme.map(|s| match s {
                                Scheme::Named(name) => name.into(),
                                Scheme::Pair { light, dark } => {
                                    json!({"light": light,"dark": dark})
                                }
                            }),
                        );
                    }
                }
                scheme.ok_or(INVALID)?.remove();
                theme.ok_or(INVALID)?.remove();
                return Ok(());
            };
            let schemes = obj.array_value_or_create("schemes").ok_or(INVALID)?;
            let themes = obj.array_value_or_create("themes").ok_or(INVALID)?;
            let (new_scheme, new_theme) = settings(colours)?;
            if before.is_none() {
                let profiles = obj.object_value_or_create("profiles").ok_or(INVALID)?;
                unique(&profiles)?;
                let defaults = profiles.object_value_or_create("defaults").ok_or(INVALID)?;
                unique(&defaults)?;
                *before = Some(Previous {
                    written: Default::default(),
                    theme: obj
                        .get("theme")
                        .and_then(|p| p.value())
                        .map(string)
                        .transpose()?,
                    scheme: defaults
                        .get("colorScheme")
                        .and_then(|p| p.value())
                        .map(scheme_choice)
                        .transpose()?,
                });
                choose(obj, "theme", None, Some(NAME.into()));
                choose(&defaults, "colorScheme", None, Some(NAME.into()));
            }
            before.as_mut().ok_or(INVALID)?.written = [
                install(&schemes, scheme, new_scheme)?,
                install(&themes, theme, new_theme)?,
            ];
            Ok(())
        },
    )
}
