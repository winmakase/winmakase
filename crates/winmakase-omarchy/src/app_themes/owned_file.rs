//! Keep a rendered file only while it still matches our last write.
use super::*;

pub(super) fn local(dir: &Path) -> bool {
    dir.is_absolute()
        && matches!(dir.components().next(),
        Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Owned {
    dir: PathBuf,
    text: String,
}

// Publish a complete file without replacing a name someone else got to first.
fn install(file: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(file.parent().ok_or(INVALID)?).map_err(|_| SAVE)?;
    let temp = file.with_added_extension(format!("winmakase-{}", std::process::id()));
    let mut staged = fs::File::create_new(&temp).map_err(|_| SAVE)?;
    let result = staged.write_all(text.as_bytes());
    drop(staged);
    let result = result.and_then(|_| fs::hard_link(&temp, file));
    let _ = fs::remove_file(temp);
    result.map_err(|_| SAVE)
}

pub(super) fn sync(
    dir: &Path,
    record: &Path,
    source: Option<&Path>,
    relative: &str,
    validate: fn(&str) -> Result<()>,
) -> Result<()> {
    let saved = match fs::read(record) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(BUSY),
    };
    let old: Option<Owned> = saved
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(|_| INVALID)?;
    let mut previous = None;
    if let Some(old) = &old {
        if !local(&old.dir) {
            return Err(INVALID);
        }
        validate(&old.text)?;
        let file = old.dir.join(relative);
        let ours = match fs::read(&file) {
            Ok(bytes) => bytes == old.text.as_bytes(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(_) => return Err(BUSY),
        };
        if source.is_none() || old.dir != dir {
            if ours {
                fs::remove_file(file).map_err(|_| BUSY)?;
            }
            fs::remove_file(record).map_err(|_| SAVE)?;
        } else if !ours {
            // Keep the record until switch-off so a manual deletion sticks.
            return Ok(());
        } else {
            previous = Some(old.text.as_str());
        }
    }
    let Some(source) = source else {
        return Ok(());
    };
    let file = dir.join(relative);
    if !local(dir)
        || !dir.is_dir()
        || (previous.is_none() && file.try_exists().map_err(|_| BUSY)?)
    {
        return Ok(());
    }
    let text = fs::read_to_string(source).map_err(|_| "theme unavailable")?;
    validate(&text)?;
    if previous == Some(text.as_str()) {
        return Ok(());
    }
    let next = Owned {
        dir: dir.to_path_buf(),
        text,
    };
    let bytes = serde_json::to_vec(&next).map_err(|_| SAVE)?;
    session::write_whole(record, &bytes).map_err(|_| SAVE)?;
    if let Some(before) = previous {
        if let Err(reason) = replace(&file, before, &next.text) {
            session::write_whole(record, saved.as_deref().ok_or(INVALID)?).map_err(|_| SAVE)?;
            return Err(reason);
        }
    } else if let Err(reason) = install(&file, &next.text) {
        fs::remove_file(record).map_err(|_| SAVE)?;
        return Err(reason);
    }
    Ok(())
}
