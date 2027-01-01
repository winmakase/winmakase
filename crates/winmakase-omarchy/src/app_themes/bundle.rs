//! Shared publication of the two data files in a local editor theme.
use super::*;

pub(super) fn local(dir: &Path) -> bool {
    dir.is_absolute()
        && matches!(dir.components().next(),
        Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
}

pub(super) fn render(template: &str, colours: &Colors) -> Result<String> {
    // A theme may define arbitrary variables, including text and paths.
    // Give the pinned template only RGB data and the two known modes.
    let mut safe = Colors::new();
    for key in colours.keys() {
        if let Ok(value) = rgb(colours, key) {
            safe.insert(key.clone(), value.to_owned());
        }
    }
    if let Some(mode @ ("light" | "dark")) = colours.get("mode").map(String::as_str) {
        safe.insert("theme_type".into(), mode.into());
    }
    let text = crate::palette::render(template, &safe);
    if text.contains("{{") {
        return Err(INVALID);
    }
    Ok(text)
}

pub(super) fn template(name: &str) -> Result<String> {
    let dir = session::omarchy_dir().ok_or(INVALID)?;
    fs::read_to_string(dir.join("default/themed").join(name))
        .map_err(|_| "missing bundled template")
}

pub(super) fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(BUSY),
    }
}

pub(super) struct Edit {
    path: PathBuf,
    old: Option<String>,
    next: Option<String>,
}

impl Edit {
    pub(super) fn new(path: &Path, old: Option<String>, next: Option<String>) -> Self {
        Self {
            path: path.into(),
            old,
            next,
        }
    }

    fn write(&self, forward: bool) -> Result<()> {
        let (before, after) = if forward {
            (&self.old, &self.next)
        } else {
            (&self.next, &self.old)
        };
        if before == after {
            return Ok(());
        }
        match (before, after) {
            (Some(a), Some(b)) => replace(&self.path, a, b),
            (None, Some(b)) => {
                fs::create_dir_all(self.path.parent().ok_or(INVALID)?).map_err(|_| SAVE)?;
                let temp = self
                    .path
                    .with_added_extension(format!("stage-{}", std::process::id()));
                let mut staged = fs::File::create_new(&temp).map_err(|_| SAVE)?;
                let wrote = staged.write_all(b.as_bytes());
                drop(staged);
                let result = wrote.and_then(|_| fs::hard_link(&temp, &self.path));
                let _ = fs::remove_file(temp);
                result.map_err(|_| SAVE)
            }
            (Some(a), None) => {
                if read(&self.path)?.as_ref() != Some(a) {
                    return Err(BUSY);
                }
                fs::remove_file(&self.path).map_err(|_| SAVE)
            }
            (None, None) => Ok(()),
        }
    }
}

// Apply the record first on install, last on removal. Roll back only our own
// writes if the editor won a race for one of the files.
pub(super) fn commit(plan: &[Edit]) -> Result<()> {
    for (i, edit) in plan.iter().enumerate() {
        if let Err(reason) = edit.write(true) {
            for done in plan[..i].iter().rev() {
                done.write(false)?;
            }
            return Err(reason);
        }
    }
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Package {
    pub manifest: String,
    pub body: String,
}

pub(super) fn files(
    dir: &Path,
    names: (&str, &str),
    saved: Option<&Package>,
    next: Option<&Package>,
) -> Result<Vec<Edit>> {
    if saved.is_none() && dir.try_exists().map_err(|_| BUSY)? {
        return Err("theme folder already in use");
    }
    let mut plan = Vec::new();
    for (name, before, after) in [
        (names.1, saved.map(|p| &p.body), next.map(|p| &p.body)),
        (
            names.0,
            saved.map(|p| &p.manifest),
            next.map(|p| &p.manifest),
        ),
    ] {
        let path = dir.join(name);
        let actual = read(&path)?;
        if actual.as_ref() != before {
            if next.is_some() {
                return Err("theme file edited or removed");
            }
            continue;
        }
        plan.push(Edit::new(&path, actual, after.cloned()));
    }
    Ok(plan)
}
