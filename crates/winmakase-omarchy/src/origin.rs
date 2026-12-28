//! Where a theme or a plugin came from.
//!
//! That is written down outside its folder, because it decides what the folder may do:
//! nothing in there can say that it is the user's own.

use std::fs;
use std::io;
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::git::{self, Fetched, Listing};
use crate::{session, theme};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Origin {
    pub address: String,
    pub commit: String,
    files: Listing,
}

/// A theme's or a plugin's folder, and the file that says where it came from.
#[derive(Debug, Clone)]
pub struct Place {
    pub folder: PathBuf,
    record: PathBuf,
}

fn records(kind: &str, name: &str) -> PathBuf {
    let all = session::state_home().join("winmakase/from-repositories");
    all.join(kind).join(format!("{}.json", name.to_lowercase()))
}

pub fn plugins() -> PathBuf {
    session::config_dir().join("plugins")
}

impl Place {
    pub fn theme(name: &str) -> Self {
        Self {
            folder: theme::user_themes_dir().join(name),
            record: records("themes", name),
        }
    }

    pub fn plugin(name: &str) -> Self {
        Self {
            folder: plugins().join(name),
            record: records("plugins", name),
        }
    }

    fn name(&self) -> String {
        let name = self.folder.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// Whether somebody else wrote it. A clone made by hand counts, a link to a folder
    /// of the user's own doesn't, as Omarchy has it.
    pub fn is_strangers(&self) -> bool {
        !self.folder.is_symlink() && (self.record.exists() || git::is_clone(&self.folder))
    }

    fn origin(&self) -> Option<Origin> {
        serde_json::from_str(&fs::read_to_string(&self.record).ok()?).ok()
    }

    /// The first file that isn't as it came.
    fn changed(&self, origin: &Origin) -> Option<String> {
        let now = git::listing(&self.folder);
        let mut files = origin.files.iter();
        let (path, _) = files.find(|(path, sign)| now.get(*path) != Some(sign))?;
        Some(path.clone())
    }

    /// Whether there is work of the user's own in it, which must not go.
    fn is_worked_on(&self) -> bool {
        match self.origin() {
            _ if self.folder.is_symlink() => false,
            Some(origin) => self.changed(&origin).is_some(),
            None => !git::is_clone(&self.folder),
        }
    }

    /// What its repository has by now, or nothing when it is this.
    pub fn newer(&self) -> Result<Option<Fetched>, String> {
        let name = self.name();
        let folder = self.folder.display();
        let origin = self.origin().ok_or_else(|| {
            format!("'{name}' was cloned by hand, so update it by hand: git pull in {folder}")
        })?;
        if let Some(file) = self.changed(&origin) {
            return Err(format!(
                "you have changed {file} in {folder}. To get the new '{name}', remove it and add it again: {}",
                origin.address
            ));
        }
        if git::newest(&origin.address)? == origin.commit {
            return Ok(None);
        }
        let among = self.folder.parent().unwrap_or(&self.folder);
        let new = git::fetch(&origin.address, among)?;
        // What was written there since is a plugin's own memory.
        for path in git::listing(&self.folder).keys() {
            let to = new.folder.join(path);
            if origin.files.contains_key(path) || fs::symlink_metadata(&to).is_ok() {
                continue;
            }
            let copied = fs::create_dir_all(to.parent().unwrap_or(&to))
                .and_then(|()| fs::copy(self.folder.join(path), &to));
            if let Err(error) = copied {
                git::discard(&new.folder);
                return Err(format!("{path}: {error}"));
            }
        }
        Ok(Some(new))
    }

    /// Put what was fetched here. What was there is only put aside.
    pub fn put(&self, new: &Fetched) -> Result<Swap, String> {
        let fail = |error: io::Error| format!("{}: {error}", self.folder.display());
        let keep = fs::symlink_metadata(&self.folder).is_ok() && self.is_worked_on();
        let swap = Swap {
            place: self.clone(),
            old_record: fs::read(&self.record).ok(),
            aside: fs::symlink_metadata(&self.folder)
                .is_ok()
                .then(|| git::backup(&self.folder)),
            keep,
        };
        let origin = Origin {
            address: new.address.clone(),
            commit: new.commit.clone(),
            files: new.files.clone(),
        };
        let text = serde_json::to_vec_pretty(&origin).map_err(|error| error.to_string())?;
        if let Some(aside) = &swap.aside {
            git::rename(&self.folder, aside).map_err(fail)?;
        }
        // First of all it says whose it is.
        let done = session::write_whole(&self.record, &text)
            .and_then(|()| git::rename(&new.folder, &self.folder).map_err(fail));
        match done {
            Ok(()) => Ok(swap),
            Err(error) => {
                swap.undo()?;
                Err(error)
            }
        }
    }

    /// Take it away. What the user has worked on is kept, under the name returned.
    pub fn remove(&self) -> Result<Option<PathBuf>, String> {
        let keep = self.is_worked_on();
        // Renamed first, so that it is gone in one step or not at all.
        let aside = git::backup(&self.folder);
        git::rename(&self.folder, &aside)
            .map_err(|error| format!("{}: {error}", self.folder.display()))?;
        let _ = fs::remove_file(&self.record);
        if keep {
            return Ok(Some(aside));
        }
        git::discard(&aside);
        Ok(None)
    }
}

/// Something new in its place, with what was there still at hand.
#[derive(Debug)]
pub struct Swap {
    place: Place,
    aside: Option<PathBuf>,
    old_record: Option<Vec<u8>>,
    keep: bool,
}

impl Swap {
    /// The new one is good. When the old one had the user's work in it, it stays under
    /// the name returned.
    pub fn done(self) -> Option<PathBuf> {
        let aside = self.aside?;
        if self.keep {
            return Some(aside);
        }
        git::discard(&aside);
        None
    }

    /// The new one is no good, so the old one comes back.
    pub fn undo(self) -> Result<(), String> {
        let folder = &self.place.folder;
        let fail = |error: io::Error| format!("{}: {error}", folder.display());
        if fs::symlink_metadata(folder).is_ok() {
            let bad = git::backup(folder);
            git::rename(folder, &bad).map_err(fail)?;
            git::discard(&bad);
        }
        if let Some(aside) = &self.aside {
            git::rename(aside, folder).map_err(fail)?;
        }
        match &self.old_record {
            Some(record) => session::write_whole(&self.place.record, record),
            None => {
                let _ = fs::remove_file(&self.place.record);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
pub fn made_up(dir: &Path, name: &str) -> Place {
    Place {
        folder: dir.join("all").join(name),
        record: dir.join("records").join(format!("{name}.json")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::made_up::{address, commit, folder};

    fn says(place: &Place, file: &str) -> String {
        fs::read_to_string(place.folder.join(file)).unwrap_or_default()
    }

    #[test]
    fn what_works_stays_until_the_new_one_is_good() {
        let dir = folder("origin");
        let (from, place) = (dir.join("from"), made_up(&dir, "tides"));
        commit(&from, &[("a.qml", "one"), ("b.qml", "one")]);
        let first = git::fetch(&address(&from), place.folder.parent().unwrap()).unwrap();
        assert_eq!(place.put(&first).unwrap().done(), None);
        // Without a .git folder it is a stranger's all the same.
        assert!(place.is_strangers() && !git::is_clone(&place.folder));
        assert!(place.newer().unwrap().is_none());

        // The plugin has written something down since.
        fs::write(place.folder.join("memory.json"), "mine").unwrap();
        commit(&from, &[("a.qml", "two")]);
        let next = place.newer().unwrap().unwrap();
        assert_eq!(says(&place, "a.qml"), "one");
        let swap = place.put(&next).unwrap();
        assert_eq!(says(&place, "a.qml"), "two");
        assert_eq!(says(&place, "memory.json"), "mine");
        swap.undo().unwrap();
        assert_eq!(says(&place, "a.qml"), "one");
        let next = place.newer().unwrap().unwrap();
        assert_eq!(place.put(&next).unwrap().done(), None);
        assert!(place.newer().unwrap().is_none());

        // A repository that is gone, or a change of one's own, leaves everything alone.
        fs::write(place.folder.join("b.qml"), "my own").unwrap();
        commit(&from, &[("a.qml", "three")]);
        assert!(place.newer().unwrap_err().contains("b.qml"));
        let kept = place.remove().unwrap().unwrap();
        assert_eq!(fs::read_to_string(kept.join("b.qml")).unwrap(), "my own");
        assert!(!place.is_strangers());
        // Nothing else is left lying about.
        assert_eq!(fs::read_dir(dir.join("all")).unwrap().count(), 1);
        git::discard(&dir);
    }

    #[test]
    fn of_a_link_only_the_link_goes() {
        let dir = folder("link");
        let (work, place) = (dir.join("work"), made_up(&dir, "blue"));
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(place.folder.parent().unwrap()).unwrap();
        fs::write(work.join("mine"), "").unwrap();
        let made = winmakase_start::quiet("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&place.folder, &work])
            .output()
            .unwrap();
        assert!(made.status.success());
        assert!(!place.is_strangers());
        assert_eq!(place.remove(), Ok(None));
        assert!(!place.folder.exists() && work.join("mine").is_file());
        git::discard(&dir);
    }
}
