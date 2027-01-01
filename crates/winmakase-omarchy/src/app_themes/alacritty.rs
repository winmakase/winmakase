//! One colour-only import. The user's Alacritty configuration stays theirs.
use super::*;

// A theme can replace the template output. Reject imports, commands and
// everything except non-empty colour tables containing literal RGB values.
fn validate(text: &str) -> Result<()> {
    fn colours(table: &toml::Table) -> bool {
        !table.is_empty()
            && table.values().all(|value| match value {
                toml::Value::Table(nested) => colours(nested),
                toml::Value::String(s) => {
                    s.len() == 7
                        && s.starts_with('#')
                        && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
                }
                _ => false,
            })
    }
    let root = text.parse::<toml::Table>().map_err(|_| INVALID)?;
    if root.len() != 1
        || !root
            .get("colors")
            .and_then(toml::Value::as_table)
            .is_some_and(colours)
    {
        return Err(INVALID);
    }
    Ok(())
}

pub(super) fn sync(dir: &Path, record: &Path, source: Option<&Path>) -> Result<()> {
    owned_file::sync(dir, record, source, "omarchy.toml", validate)
}
