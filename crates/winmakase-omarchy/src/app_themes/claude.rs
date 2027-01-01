//! Claude Code discovers the theme itself. Only the user chooses it.
use super::*;
use std::ffi::OsString;

use super::owned_file::local;

pub(super) fn config(vars: Vec<(OsString, OsString)>) -> Option<PathBuf> {
    let get = |key: &str| {
        vars.iter()
            .find(|(k, v)| k.eq_ignore_ascii_case(key) && !v.is_empty())
            .map(|(_, v)| PathBuf::from(v))
    };
    get("CLAUDE_CONFIG_DIR")
        .or_else(|| get("USERPROFILE").map(|home| home.join(".claude")))
        .filter(|dir| local(dir))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Palette {
    name: String,
    base: String,
    overrides: Colors,
}

// A theme can supply its own claude.json in place of the rendered template.
fn validate(text: &str) -> Result<()> {
    let p: Palette = serde_json::from_str(text).map_err(|_| INVALID)?;
    if p.name != "Omarchy" || !matches!(p.base.as_str(), "dark" | "light") || p.overrides.is_empty()
    {
        return Err(INVALID);
    }
    for key in p.overrides.keys() {
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(INVALID);
        }
        rgb(&p.overrides, key)?;
    }
    Ok(())
}

pub(super) fn sync(dir: &Path, record: &Path, source: Option<&Path>) -> Result<()> {
    owned_file::sync(dir, record, source, "themes/omarchy.json", validate)
}
