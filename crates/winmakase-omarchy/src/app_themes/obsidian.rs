//! An Obsidian theme is a pair of files. Obsidian alone selects it.
use super::bundle::{Edit, Package, commit, files, read, render, template};
use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Vault {
    path: PathBuf,
}

#[derive(Deserialize)]
struct Registry {
    vaults: BTreeMap<String, Vault>,
}

const MANIFEST: &str = r#"{
  "name": "Winmakase",
  "version": "1.0.0",
  "minAppVersion": "0.16.0",
  "description": "Automatically syncs with your current Omarchy system theme colors and fonts",
  "author": "Omarchy",
  "authorUrl": "https://omarchy.org"
}
"#;

fn offer(dir: &Path, record: &Path, next: Option<&Package>) -> Result<()> {
    let saved = read(record)?;
    if saved.is_none() && next.is_none() {
        return Ok(());
    }
    let previous = saved
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| INVALID)?;
    let mut plan = files(dir, ("manifest.json", "theme.css"), previous.as_ref(), next)?;
    let after = next
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| SAVE)?;
    let history = Edit::new(record, saved, after);
    if next.is_some() {
        plan.insert(0, history);
    } else {
        plan.push(history);
    }
    commit(&plan)?;
    if next.is_none() {
        let _ = fs::remove_dir(dir);
    }
    Ok(())
}

pub(super) fn sync(registry: &Path, records: &Path, theme: Option<(&str, &Colors)>) -> Result<()> {
    let Some(text) = read(registry)? else {
        return Ok(());
    };
    let registry: Registry = serde_json::from_str(&text).map_err(|_| INVALID)?;
    let next = match theme {
        Some((tpl, c)) => Some(Package {
            manifest: MANIFEST.into(),
            body: render(tpl, c)?,
        }),
        None => None,
    };
    let mut result = Ok(());
    for (id, vault) in registry.vaults {
        if id.len() != 16
            || !id.bytes().all(|ch| ch.is_ascii_hexdigit())
            || !bundle::local(&vault.path)
        {
            continue;
        }
        let config = vault.path.join(".obsidian");
        if !config.is_dir() {
            continue;
        }
        // Retire 15's files only through its own record. A gallery theme
        // can already occupy the old folder, even while we have a record.
        for (name, record, package) in [
            ("Omarchy", format!("obsidian-{id}.json"), None),
            (
                "Winmakase",
                format!("obsidian-winmakase-{id}.json"),
                next.as_ref(),
            ),
        ] {
            if let Err(reason) = offer(
                &config.join("themes").join(name),
                &records.join(record),
                package,
            ) {
                result = Err(reason);
            }
        }
    }
    result
}

pub(super) fn follow(roaming: &Path, colours: Option<&Colors>) -> Result<()> {
    let registry = roaming.join("obsidian/obsidian.json");
    if !registry.is_file() {
        return Ok(());
    }
    let tpl = colours.map(|_| template("obsidian.css.tpl")).transpose()?;
    sync(&registry, &state(), tpl.as_deref().zip(colours))
}
