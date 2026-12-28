//! Themes the user has said they trust: `omarchy theme trust <theme>`.
//!
//! A theme is data, however it got here: installed, renamed, copied, unpacked or brought
//! back from a backup. What else it brings can run commands, its Lua above all, so that is
//! left out until the user says otherwise about this one folder. What they agreed to is
//! kept outside the folder with each file's SHA-256: nothing in there can say it of itself,
//! and when a file changes, or one is added, the theme is data again.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null;

use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::origin::Place;
use crate::theme::{self, Files};
use crate::{Outcome, notify, out, session, terminal};

/// The files that were agreed to, each with its SHA-256.
type Agreed = BTreeMap<String, String>;

fn record(name: &str) -> PathBuf {
    let all = session::state_home().join("winmakase/trusted-themes");
    all.join(format!("{}.json", name.to_lowercase()))
}

fn sha256(content: &[u8]) -> Result<String, String> {
    let mut hash = [0_u8; 32];
    let length = u32::try_from(content.len()).map_err(|_| "too large".to_owned())?;
    // SAFETY: both buffers are as long as Windows is told.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            content.as_ptr(),
            length,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    if status == 0 {
        Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
    } else {
        Err(format!("Windows gave no SHA-256: {status:#x}"))
    }
}

fn signs(files: &Files) -> Result<Agreed, String> {
    let signs = files.iter().map(|(path, content)| {
        let sign = sha256(content).map_err(|error| format!("{path}: {error}"))?;
        Ok((path.clone(), sign))
    });
    signs.collect()
}

/// The files that aren't as they were agreed to, that are new, or that are gone.
fn changed(agreed: &Agreed, now: &Agreed) -> Vec<String> {
    let mut all: Vec<&String> = agreed.keys().chain(now.keys()).collect();
    all.sort();
    all.dedup();
    all.into_iter()
        .filter(|path| agreed.get(*path) != now.get(*path))
        .cloned()
        .collect()
}

/// What is used of a theme besides its data, or why nothing is.
pub fn files(name: &str, folder: &Path) -> Result<Files, String> {
    if Place::theme(name).is_strangers() {
        return Err("A theme installed from a git repo cannot supply Lua, a terminal config, or vscode.json. Of its folders only the backgrounds are used here.".into());
    }
    let agreed = fs::read(record(name)).ok();
    let agreed: Option<Agreed> = agreed.and_then(|text| serde_json::from_slice(&text).ok());
    let Some(agreed) = agreed else {
        return Err(format!(
            "These can run commands. If the theme is your own, or you have read them: omarchy theme trust {name}"
        ));
    };
    let files = theme::besides_data(folder).map_err(|error| error.to_string())?;
    let changed = changed(&agreed, &signs(&files)?);
    if changed.is_empty() {
        return Ok(files);
    }
    let what = format!(
        "{} changed since you said that you trust it. Look at that, then in a terminal: omarchy theme trust {name}",
        changed.join(", ")
    );
    let title = format!("Only the data of {name} is used");
    let _ = notify::deliver("󰸌", &title, &what, "normal");
    Err(what)
}

pub fn forget(name: &str) -> bool {
    fs::remove_file(record(name)).is_ok()
}

fn lay_out_again(name: &str) -> Outcome {
    if theme::current_name().as_deref() == Some(name) {
        return theme::refresh(&[]);
    }
    Ok(0)
}

/// `omarchy theme trust [--yes | --forget] <theme>`, which Omarchy doesn't have.
pub fn command(args: &[String]) -> Outcome {
    let (options, names): (Vec<&String>, Vec<&String>) =
        args.iter().partition(|arg| arg.starts_with("--"));
    let has = |option: &str| options.iter().any(|other| *other == option);
    let known = options
        .iter()
        .all(|option| ["--yes", "--forget"].contains(&option.as_str()));
    let ([given], true) = (&names[..], known) else {
        return Err("Usage: omarchy theme trust [--yes | --forget] <theme>".into());
    };
    let name = theme::folder_name(given)?;
    let place = Place::theme(&name);
    if has("--forget") {
        let was = if forget(&name) { "" } else { " as before" };
        out::say(format!("Of {name} only the data is used{was}."));
        return lay_out_again(&name);
    }
    if !place.folder.is_dir() {
        return Err(format!("'{name}' comes with Omarchy and is used as it is."));
    }
    if place.is_strangers() {
        return Err(format!(
            "'{name}' is from a git repo, and Omarchy uses only the data of those. To make it yours, copy {} under another name, read what is in it, and trust that.",
            place.folder.display()
        ));
    }
    let files = theme::besides_data(&place.folder).map_err(|error| error.to_string())?;
    if files.is_empty() {
        out::say(format!("{name} is all data, and all of it is used."));
        return Ok(0);
    }
    let list: Vec<String> = files.keys().map(|path| format!("  {path}")).collect();
    out::say(format!(
        "In {}, these can run commands as you, for as long as you use the theme:\n{}",
        place.folder.display(),
        list.join("\n")
    ));
    if !terminal::confirm("Is it your own theme, or have you read them?", has("--yes"))? {
        return Err("Nothing has changed.".into());
    }
    let agreed = serde_json::to_vec_pretty(&signs(&files)?).map_err(|error| error.to_string())?;
    session::write_whole(&record(&name), &agreed)?;
    out::say(format!(
        "All of {name} is used now. When one of these files changes, you are asked again."
    ));
    lay_out_again(&name)
}

/// Write the files into the theme that is being laid out.
pub fn copy(files: &Files, to: &Path) -> io::Result<()> {
    for (path, content) in files {
        let file = to.join(path);
        fs::create_dir_all(file.parent().unwrap_or(to))?;
        fs::write(file, content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git;

    #[test]
    fn a_sign_is_the_known_one() {
        // FIPS 180-2, appendix B.1.
        assert_eq!(
            sha256(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_change_of_what_can_run_is_noticed_and_a_change_of_data_is_not() {
        let dir = git::made_up::folder("trusted");
        let put = |file: &str, text: &str| {
            fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            fs::write(dir.join(file), text).unwrap();
        };
        put("hyprland.lua", "one");
        put("colors.toml", "one");
        put("README.md", "one");
        put("lib/deep/more.lua", "one");
        put("backgrounds/a.png", "one");
        let look = || signs(&theme::besides_data(&dir).unwrap()).unwrap();
        let agreed = look();
        let names: Vec<&str> = agreed.keys().map(String::as_str).collect();
        assert_eq!(names, ["hyprland.lua", "lib/deep/more.lua"]);
        for data in ["colors.toml", "README.md", "backgrounds/b.png"] {
            put(data, "two");
        }
        assert!(changed(&agreed, &look()).is_empty());
        put("lib/deep/more.lua", "two");
        put("backgrounds/x.lua", "one");
        fs::remove_file(dir.join("hyprland.lua")).unwrap();
        assert_eq!(
            changed(&agreed, &look()),
            ["backgrounds/x.lua", "hyprland.lua", "lib/deep/more.lua"]
        );
        git::discard(&dir);
    }
}
