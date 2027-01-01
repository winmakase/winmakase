//! A local, data-only extension for VS Code and Cursor. Never consult vscode.json.
use super::bundle::{Edit, Package, commit, files, read, render, template};
use super::*;
use serde_json::{Value, json};

#[cfg(test)]
mod tests;

const ID: &str = "local.omarchy-theme";
const KEY: &str = "workbench.colorTheme";
const LEGACY: &str = "Omarchy";
const NAME: &str = "Winmakase";
const FOLDER: &str = "omarchy-theme";
const PAIR: (&str, &str) = ("package.json", "themes/omarchy-color-theme.json");

fn initial_settings(name: &str) -> String {
    format!("{{\n    \"{KEY}\": \"{name}\"\n}}\n")
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Saved {
    choice: Option<String>,
    package: Package,
    created_registry: bool,
    created_settings: bool,
}

impl Saved {
    // The manifest in our record distinguishes a 15 install from a user
    // choosing the marketplace theme after the rename.
    fn label(&self) -> Result<&'static str> {
        let manifest: Value = serde_json::from_str(&self.package.manifest).map_err(|_| INVALID)?;
        match manifest["contributes"]["themes"][0]["label"].as_str() {
            Some(LEGACY) => Ok(LEGACY),
            Some(NAME) => Ok(NAME),
            _ => Err(INVALID),
        }
    }
}

// POSIX cksum, as used for the cache version by omarchy-theme-set-vscode.
fn version(text: &str) -> String {
    let mut n = text.len();
    let length = std::iter::from_fn(|| {
        if n == 0 {
            return None;
        }
        let low = n as u8;
        n >>= 8;
        Some(low)
    });
    let mut sum = 0u32;
    for byte in text.bytes().chain(length) {
        sum ^= u32::from(byte) << 24;
        for _ in 0..8 {
            sum = (sum << 1) ^ if sum >> 31 == 1 { 0x04c11db7 } else { 0 };
        }
    }
    // A new label needs a cache miss even if the palette did not change.
    format!("1.1.{}", !sum)
}

// Compare in linear light, including the 0.05 offset in both sides of the ratio.
fn light(rgb: [u8; 3]) -> f64 {
    let [r, g, b] = rgb.map(|byte| {
        let c = f64::from(byte) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
}

fn channels(value: &Value) -> Option<[u8; 3]> {
    let digits = value.as_str()?.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

// Only these text roles move. Borders and fills also use muted.
fn lift_text(theme: &mut Value) -> Option<()> {
    let colors = &theme["colors"];
    let start = channels(&colors["editorLineNumber.foreground"])?;
    let end = channels(&colors["foreground"])?;
    let surfaces = [
        light(channels(&colors["editor.background"])?),
        light(channels(&colors["editor.lineHighlightBackground"])?),
    ];
    // First whole percent toward the theme's text that clears 3:1 on both.
    let [r, g, b] = (0u32..=100)
        .map(|percent| {
            std::array::from_fn(|i| {
                ((u32::from(start[i]) * (100 - percent) + u32::from(end[i]) * percent + 50) / 100)
                    as u8
            })
        })
        .find(|&rgb| {
            let text = light(rgb);
            surfaces
                .iter()
                .all(|&bg| text.max(bg) >= 3.0 * text.min(bg))
        })?;
    if [r, g, b] == start {
        return None;
    }

    let text = json!(format!("#{r:02x}{g:02x}{b:02x}"));
    let comment = theme["tokenColors"]
        .as_array_mut()?
        .iter_mut()
        .find(|rule| {
            rule["scope"]
                .as_array()
                .is_some_and(|scopes| scopes.iter().any(|s| s == "comment"))
        })?;
    *comment.pointer_mut("/settings/foreground")? = text.clone();
    for path in [
        "/semanticTokenColors/comment/foreground",
        "/semanticTokenColors/comment.documentation/foreground",
        "/colors/editorLineNumber.foreground",
        "/colors/panelTitle.inactiveForeground",
        "/colors/activityBar.inactiveForeground",
    ] {
        *theme.pointer_mut(path)? = text.clone();
    }
    Some(())
}

fn package(dir: &Path, tpl: &str, colours: &Colors) -> Result<(Package, Value)> {
    let body = render(tpl, colours)?;
    let mut theme: Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
    let body = if lift_text(&mut theme).is_some() {
        serde_json::to_string(&theme).map_err(|_| INVALID)?
    } else {
        body
    };
    let ui = match theme["type"].as_str() {
        Some("light") => "vs",
        Some("dark") => "vs-dark",
        _ => return Err(INVALID),
    };
    let v = version(&body);
    let manifest = json!({
        "name": FOLDER, "displayName": NAME, "version": v, "publisher":"local",
        "engines":{"vscode":"^1.70.0"},"categories":["Themes"],
        "contributes":{"themes":[{
            "label":NAME,"uiTheme":ui,"path":"./themes/omarchy-color-theme.json","_watch":true
        }]}
    })
    .to_string();
    let path = format!("/{}", dir.to_str().ok_or(INVALID)?.replace('\\', "/"));
    let mut uri = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/:-_.~".contains(&b) {
            uri.push(char::from(b));
        } else {
            use std::fmt::Write as _;
            write!(&mut uri, "%{b:02X}").map_err(|_| INVALID)?;
        }
    }
    let entry = json!({
        "identifier":{"id":ID}, "version":v,"relativeLocation":FOLDER,
        "location":{"$mid":1,"fsPath":dir,"path":path,"external":uri,"scheme":"file"}
    });
    Ok((Package { manifest, body }, entry))
}

fn read_choice(obj: &CstObject) -> Result<Option<String>> {
    obj.get(KEY)
        .map(|prop| {
            prop.value()
                .and_then(|v| v.as_string_lit())
                .ok_or(INVALID)?
                .decoded_value()
                .map_err(|_| INVALID)
        })
        .transpose()
}

pub(super) fn sync(
    settings: &Path,
    extensions: &Path,
    record: &Path,
    theme: Option<(&str, &Colors)>,
) -> Result<()> {
    let saved = read(record)?;
    let old: Option<Saved> = saved
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| INVALID)?;
    if old.is_none() && (theme.is_none() || !settings.parent().is_some_and(Path::is_dir)) {
        return Ok(());
    }
    let installed = old.as_ref().map(Saved::label).transpose()?;
    let prior = old.as_ref().and_then(|o| o.choice.as_deref());
    let original = read(settings)?;
    let mut choice = None;
    let mut changed = original
        .as_deref()
        .map(|text| {
            change(text, |obj| {
                choice = read_choice(obj)?;
                let current = choice.as_deref();
                if theme.is_some() {
                    // A pre-existing Omarchy selection belongs to the user.
                    let first = old.is_none() && current != Some(LEGACY);
                    let migrate = installed == Some(LEGACY) && prior != installed;
                    if first || migrate {
                        choose(obj, KEY, installed, Some(NAME.into()));
                    }
                } else if installed != prior {
                    choose(obj, KEY, installed, prior.map(Input::from));
                }
                Ok(())
            })
        })
        .transpose()?;
    if theme.is_some() && old.is_none() && original.is_none() {
        changed = Some(initial_settings(NAME));
    } else if theme.is_none()
        && old.as_ref().is_some_and(|o| o.created_settings)
        && installed.is_some_and(|name| original.as_ref() == Some(&initial_settings(name)))
    {
        changed = None;
    }
    if theme.is_some() && installed == Some(NAME) && choice.as_deref() != Some(NAME) {
        return Ok(()); // A manual selection or deletion wins until switch-off.
    }
    let dir = extensions.join(FOLDER);
    let registry = extensions.join("extensions.json");
    let before = read(&registry)?;
    let mut list: Vec<Value> =
        serde_json::from_str(before.as_deref().unwrap_or("[]")).map_err(|_| INVALID)?;
    let mut found = None;
    for (i, item) in list.iter().enumerate() {
        let id = item["identifier"]["id"].as_str().ok_or(INVALID)?;
        if id.eq_ignore_ascii_case(ID) && found.replace(i).is_some() {
            return Err(INVALID);
        }
    }
    // The editor rewrites metadata and URI fields when it updates other extensions.
    let ours = old.is_some() && found.is_some_and(|i| list[i]["relativeLocation"] == FOLDER);
    let created_settings = old
        .as_ref()
        .map_or(original.is_none(), |o| o.created_settings);
    let settings_edit = Edit::new(settings, original, changed);
    let previous = old.as_ref().map(|o| &o.package);
    if let Some((tpl, colours)) = theme {
        if (found.is_some() || old.is_some()) && !ours {
            return Err("extension registration changed");
        }
        let (package, entry) = package(&dir, tpl, colours)?;
        if let Some(text) = read(&extensions.join(".obsolete"))? {
            let gone: Value = serde_json::from_str(&text).map_err(|_| INVALID)?;
            if gone
                .as_object()
                .ok_or(INVALID)?
                .keys()
                .any(|k| k.starts_with("local.omarchy-theme-"))
            {
                return Ok(());
            }
        }
        let changes = files(&dir, PAIR, previous, Some(&package))?;
        if let Some(i) = found {
            list[i] = entry;
        } else {
            list.push(entry);
        }
        let next = Saved {
            choice: old.as_ref().map_or(choice, |o| o.choice.clone()),
            package,
            created_settings,
            created_registry: old
                .as_ref()
                .map_or(before.is_none(), |o| o.created_registry),
        };
        let mut plan = vec![Edit::new(
            record,
            saved,
            Some(serde_json::to_string(&next).map_err(|_| SAVE)?),
        )];
        plan.extend(changes);
        plan.push(Edit::new(
            &registry,
            before,
            Some(serde_json::to_string(&list).map_err(|_| SAVE)?),
        ));
        plan.push(settings_edit);
        commit(&plan)
    } else {
        let mut plan = vec![settings_edit];
        if let Some(i) = found.filter(|_| ours) {
            list.remove(i);
            let after = if list.is_empty() && old.as_ref().is_some_and(|o| o.created_registry) {
                None
            } else {
                Some(serde_json::to_string(&list).map_err(|_| SAVE)?)
            };
            plan.push(Edit::new(&registry, before, after));
        }
        plan.extend(files(&dir, PAIR, previous, None)?);
        plan.push(Edit::new(record, saved, None));
        commit(&plan)?;
        let _ = fs::remove_dir(dir.join("themes"));
        let _ = fs::remove_dir(dir);
        Ok(())
    }
}

pub(super) fn follow(roaming: &Path, profile: &Path, colours: Option<&Colors>) -> Result<()> {
    if !bundle::local(roaming) || !bundle::local(profile) {
        return Err(INVALID);
    }
    let tpl = colours
        .map(|_| template("vscode-theme.json.tpl"))
        .transpose()?;
    for (editor, folder, record) in [
        ("Code", ".vscode", "code-package.json"),
        ("Cursor", ".cursor", "cursor-package.json"),
    ] {
        if let Err(reason) = sync(
            &roaming.join(editor).join("User/settings.json"),
            &profile.join(folder).join("extensions"),
            &state().join(record),
            tpl.as_deref().zip(colours),
        ) {
            history::log(&format!("{editor} theme skipped: {reason}"));
        }
    }
    Ok(())
}
