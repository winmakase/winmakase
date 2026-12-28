//! Our two folders are for this user alone, and what another account put there before that
//! doesn't stay where it would be run or read.
//!
//! Below a profile that is so already. Elsewhere on a drive Windows often lets every account of
//! the PC change and read what is in a new folder.

use std::fmt::Display;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::{fs, mem};

use crate::place::Place;
use crate::rights::{self, Kind};
use crate::{files, links, place, say};

/// In the data folder. Nothing reads what is in there.
pub const ASIDE: &str = "set-aside";
const LIST: &str = "list.txt";

pub fn keep_to_ourselves(place: &Place) -> Result<(), String> {
    keep_programs(place)?;
    keep_data(place)
}

fn refuse(folder: &Path, could_do: &str, why: &dyn Display) -> String {
    format!(
        "other accounts of this PC may {could_do} in {}, and that can't be taken away from them: {why}. Winmakase needs a folder of your own, such as {}",
        folder.display(),
        r"%LOCALAPPDATA%\Programs\Winmakase"
    )
}

/// Whoever owns a folder can always open it up again, and what is in it may be theirs too.
fn is_ours(folder: &Path) -> Result<(), String> {
    match rights::other_owner(folder) {
        Ok(None) => Ok(()),
        Ok(Some(who)) => Err(format!(
            "{} belongs to {who}, who can always change what is in it. Winmakase needs a folder of your own",
            folder.display()
        )),
        Err(error) => Err(format!("{}: {error}", folder.display())),
    }
}

fn is_closed(folder: &Path, these: u32, could_do: &str) -> Result<(), String> {
    match rights::others(folder, these) {
        Ok(others) if others.is_empty() => Ok(()),
        Ok(_) => Err(refuse(folder, could_do, &"this drive keeps no rights")),
        Err(error) => Err(refuse(folder, could_do, &error)),
    }
}

fn below(folder: &Path, path: &Path) -> String {
    let below = path.strip_prefix(folder).unwrap_or(path);
    below.display().to_string()
}

fn keep_programs(place: &Place) -> Result<(), String> {
    let (app, could_do) = (&place.app, "change the programs");
    let failed = |error: io::Error| refuse(app, could_do, &error);
    is_ours(app)?;
    // Others may go on reading them.
    if !rights::others(app, rights::CHANGE)
        .map_err(failed)?
        .is_empty()
    {
        let mut missing = files::packed(app);
        let mut gone = Vec::new();
        let mut delete = |path: &Path, kind: Kind, who: &str| {
            match kind {
                Kind::Link => links::remove(path)?,
                Kind::Folder => fs::remove_dir_all(path)?,
                Kind::File => fs::remove_file(path)?,
            }
            gone.push(format!("{} ({who})", below(app, path)));
            Ok(())
        };
        let could = rights::make_private(app, &mut delete).map_err(failed)?;
        is_closed(app, rights::CHANGE, could_do)?;
        println!(
            "  {} could {could_do}, and no longer can. If one of them may have done that, unpack Winmakase again, below your own folder",
            could.join(", ")
        );
        if !gone.is_empty() {
            println!(
                "  deleted, because another account had put it beside the programs: {}",
                gone.join(", ")
            );
            missing.retain(|name| !app.join(name).exists());
            if !missing.is_empty() {
                return Err(format!(
                    "{} of Winmakase's own files belonged to another account, so they were deleted. Unpack it again, below your own folder",
                    missing.len()
                ));
            }
        }
    }
    match links::out_of(place, app).first() {
        None => Ok(()),
        Some(out) => Err(leads_out(out)),
    }
}

/// Nobody has a reason for a link of their own beside the programs.
pub fn leads_out(out: &links::Out) -> String {
    format!(
        "{} is a link that leads out of Winmakase's programs, to {}, and what is there would run as you. Delete the link, or unpack Winmakase again",
        out.link.display(),
        out.to.display()
    )
}

fn keep_data(place: &Place) -> Result<(), String> {
    let (data, could_do) = (&place.data, "read or change your settings");
    is_ours(data)?;
    let mut aside = Aside::of(data);
    let could = rights::make_private(data, &mut |path, kind, who| aside.take(path, kind, who))
        .map_err(|error| refuse(data, could_do, &error))?;
    is_closed(data, rights::READ | rights::CHANGE, could_do)?;
    // The mark may have been theirs.
    place::mark(data)?;
    if !could.is_empty() {
        println!("  {} could {could_do}, and no longer can", could.join(", "));
    }
    let links = mem::take(&mut aside.links);
    if !links.is_empty() {
        println!(
            "  deleted, because another account had made these links: {}",
            links.join(", ")
        );
    }
    if !aside.moved.is_empty() {
        println!(
            "  moved to {}, where nothing reads it, because another account had put it there: {}",
            aside.folder.display(),
            aside.moved.join(", ")
        );
    }
    Ok(())
}

/// A folder for one setup, with a list of what is in it.
struct Aside {
    data: PathBuf,
    folder: PathBuf,
    moved: Vec<String>,
    links: Vec<String>,
}

impl Aside {
    fn of(data: &Path) -> Self {
        Self {
            data: data.to_owned(),
            folder: data.join(ASIDE).join(say::now().replace([':', ' '], "-")),
            moved: Vec::new(),
            links: Vec::new(),
        }
    }

    /// A copy is the user's own. The file itself keeps its owner and their rights wherever it
    /// goes, and that can't always be changed.
    fn take(&mut self, path: &Path, kind: Kind, who: &str) -> io::Result<()> {
        let from = below(&self.data, path);
        if kind == Kind::Link {
            links::remove(path)?;
            self.links.push(format!("{from} ({who})"));
            return Ok(());
        }
        fs::create_dir_all(&self.folder)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{}-{name}", self.moved.len() + 1);
        copy(path, &self.folder.join(&name))?;
        let mut list = fs::OpenOptions::new();
        let list = list.create(true).append(true);
        writeln!(list.open(self.folder.join(LIST))?, "{name}\t{who}\t{from}")?;
        if kind == Kind::Folder {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
        self.moved.push(format!("{from} ({who})"));
        Ok(())
    }
}

/// Without the links in it.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let facts = fs::symlink_metadata(from)?;
    if facts.is_file() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if !entry.file_type()?.is_symlink() {
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_set_aside_is_gone_from_its_place_and_on_the_list() {
        let data = std::env::temp_dir().join(format!("winmakase-aside-{}", std::process::id()));
        let hypr = data.join(r"home\.config\hypr");
        fs::create_dir_all(hypr.join("more")).unwrap();
        fs::write(hypr.join("more").join("a.lua"), "a").unwrap();
        let file = data.join(r"home\.bashrc");
        fs::write(&file, "b").unwrap();

        let mut aside = Aside::of(&data);
        aside.take(&hypr, Kind::Folder, "Pat").unwrap();
        aside.take(&file, Kind::File, "Pat").unwrap();
        assert!(!hypr.exists() && !file.exists());
        let kept = |name: &str| fs::read_to_string(aside.folder.join(name)).unwrap();
        assert_eq!(kept(r"1-hypr\more\a.lua"), "a");
        assert_eq!(kept("2-.bashrc"), "b");
        assert_eq!(
            kept(LIST),
            "1-hypr\tPat\thome\\.config\\hypr\n2-.bashrc\tPat\thome\\.bashrc\n"
        );
        fs::remove_dir_all(&data).unwrap();
    }
}
