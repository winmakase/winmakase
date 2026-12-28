//! Themes from somebody's repository: `omarchy-theme-install`, `-update`, `-remove` and
//! `-extras`.
//!
//! As Omarchy's scripts have it, except that a new or newer theme is fetched beside the
//! one that is there, which goes only when the new one is on.

use crate::origin::{Place, Swap};
use crate::{Outcome, git, i18n, menu, notify, out, session, terminal, theme, trusted};

/// The theme's name, as Omarchy takes it from the address: `omarchy-blue-theme.git` is
/// blue. Nothing when that would not do for a folder.
fn name_of(address: &str) -> Option<String> {
    // `host:path` is git's short way to write an ssh address.
    let path = match address.split_once(':') {
        Some((host, path)) if !address.contains("://") && !host.contains('/') => path,
        _ => address,
    };
    let path = path.trim_end_matches(['/', '\\']);
    let last = path.rsplit(['/', '\\']).next()?;
    let last = last
        .strip_suffix(".git")
        .filter(|name| !name.is_empty())
        .unwrap_or(last);
    let name = last.strip_prefix("omarchy-").unwrap_or(last);
    let name = name.strip_suffix("-theme").unwrap_or(name);
    let name = name.to_lowercase();
    let starts = name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    let plain = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
    (starts && plain && git::is_name(&name)).then_some(name)
}

/// `omarchy-theme-install [git-repo-url]`
pub fn install(args: &[String]) -> Outcome {
    git::is_here()?;
    let address = match args.first() {
        Some(address) => address.clone(),
        None if terminal::is_here() => {
            out::say("See https://omarchy.org/themes/\n");
            let question = i18n::text("theme.repoPlaceholder", &[]);
            terminal::ask(&format!("{question}\n> ")).unwrap_or_default()
        }
        None => return Err("Usage: omarchy-theme-install <git-repo-url>".into()),
    };
    if address.is_empty() {
        return Ok(1);
    }
    let name = name_of(&address)
        .ok_or_else(|| format!("Error: '{address}' does not give a usable theme name."))?;
    let swap = add(&address, &name, &Place::theme(&name))?;
    let done = theme::set(std::slice::from_ref(&name));
    if done.is_err() {
        swap.undo()?;
        return done;
    }
    if let Some(kept) = swap.done() {
        out::say(format!(
            "What you had made of '{name}' is now in {}",
            kept.display()
        ));
    }
    done
}

/// One that only brings backgrounds goes over Omarchy's theme of that name.
fn is_theme(new: &git::Fetched, name: &str) -> Result<(), String> {
    if theme::has_colors(&new.folder) || theme::is_shipped(name) {
        return Ok(());
    }
    git::discard(&new.folder);
    Err(format!(
        "Error: '{}' is not a theme: it has no colors.toml with a background and a foreground.",
        new.address
    ))
}

fn add(address: &str, name: &str, place: &Place) -> Result<Swap, String> {
    let among = place.folder.parent().unwrap_or(&place.folder);
    let new = git::fetch(address, among)?;
    is_theme(&new, name)?;
    place.put(&new).inspect_err(|_| git::discard(&new.folder))
}

/// The themes that came from a repository.
fn cloned() -> Vec<String> {
    let mut names = theme::added();
    names.retain(|name| Place::theme(name).is_strangers());
    names
}

/// `omarchy-theme-extras`: fails when there are none, for whoever only wants to know.
pub fn list(_: &[String]) -> Outcome {
    let names = cloned();
    for name in &names {
        out::say(session::posix(&theme::user_themes_dir().join(name)));
    }
    Ok(i32::from(names.is_empty()))
}

/// `omarchy-theme-update`
pub fn update(_: &[String]) -> Outcome {
    let mut failed = false;
    for name in cloned() {
        out::say(format!("Updating: {name}"));
        match update_one(&name) {
            Ok(true) => {}
            Ok(false) => out::say(format!("{name} is up to date.")),
            Err(error) => {
                eprintln!("{error}");
                failed = true;
            }
        }
    }
    Ok(i32::from(failed))
}

fn update_one(name: &str) -> Result<bool, String> {
    let place = Place::theme(name);
    let Some(new) = place.newer()? else {
        return Ok(false);
    };
    is_theme(&new, name)?;
    let swap = place.put(&new).inspect_err(|_| git::discard(&new.folder))?;
    // What is on screen are copies of its files.
    if theme::current_name().as_deref() == Some(name)
        && let Err(error) = theme::refresh(&[])
    {
        swap.undo()?;
        let _ = theme::refresh(&[]);
        return Err(format!("the new '{name}' does not load: {error}"));
    }
    swap.done();
    Ok(true)
}

/// `omarchy-theme-remove [theme-name]`
pub fn remove(args: &[String]) -> Outcome {
    let given = match args.first() {
        Some(name) => name.clone(),
        None => {
            let themes = theme::added();
            if themes.is_empty() {
                let none = "No extra themes installed.";
                let _ = notify::deliver("󰸌", none, "", "normal");
                return Err(none.into());
            }
            match menu::pick(&i18n::text("theme.removeExtraTitle", &[]), &themes)? {
                Some(name) => name,
                None => return Ok(1),
            }
        }
    };
    let name = theme::folder_name(&given)?;
    let place = Place::theme(&name);
    if !place.folder.is_dir() {
        return Err(format!(
            "Error: Theme '{name}' comes with Omarchy and cannot be removed."
        ));
    }
    let kept = place.remove()?;
    trusted::forget(&name);
    if theme::current_name().as_ref() == Some(&name) {
        let next = if theme::is_shipped(&name) {
            name.clone()
        } else {
            "tokyo-night".into()
        };
        theme::set(&[next])?;
    } else {
        menu::refresh();
    }
    let _ = notify::deliver("󰸌", &i18n::text("theme.removed", &[]), &name, "normal");
    match kept {
        Some(kept) => out::say(format!("Removed {name}. Backup at: {}", kept.display())),
        None => out::say(format!("Removed {name}")),
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_is_called_what_omarchy_would_call_it() {
        // What Omarchy's script makes of the same addresses.
        for (address, name) in [
            ("https://github.com/example/omarchy-blue-theme.git", "blue"),
            ("https://github.com/example/Aetheria/", "aetheria"),
            ("git@github.com:example/omarchy-c-b-r-theme.git", "c-b-r"),
            ("host:omarchy-blue-theme.git", "blue"),
            (
                "https://github.com/example/Omarchy-X-Theme",
                "omarchy-x-theme",
            ),
        ] {
            assert_eq!(name_of(address).as_deref(), Some(name), "{address}");
        }
        for address in [
            "https://github.com/example/..",
            "host:-s/.git",
            "https://github.com/example/a';'id",
            "https://github.com/example/é",
            // On Windows these are a printer, a device and the folder "nord".
            "https://github.com/example/omarchy-prn-theme",
            "https://github.com/example/aux.blue",
            "https://github.com/example/nord.",
        ] {
            assert_eq!(name_of(address), None, "{address}");
        }
    }

    #[test]
    fn a_theme_is_replaced_only_by_one_that_arrived() {
        let dir = git::made_up::folder("extras");
        let (blue, bare) = (dir.join("blue"), dir.join("bare"));
        let place = crate::origin::made_up(&dir, "blue");
        let colors = "background = \"#101010\"\nforeground = \"#f0f0f0\"\n";
        git::made_up::commit(&blue, &[("colors.toml", colors), ("says", "first")]);
        git::made_up::commit(&bare, &[("README.md", "no theme")]);
        let says = || std::fs::read_to_string(place.folder.join("says")).unwrap();
        let get = |from: &std::path::Path| add(&git::made_up::address(from), "blue", &place);
        assert_eq!(get(&blue).unwrap().done(), None);
        assert_eq!(says(), "first");
        assert!(get(&dir.join("nowhere")).is_err());
        assert!(get(&bare).is_err());
        assert_eq!(says(), "first");
        git::made_up::commit(&blue, &[("says", "second")]);
        assert_eq!(get(&blue).unwrap().done(), None);
        assert_eq!(says(), "second");
        // Nothing is left lying about.
        assert_eq!(std::fs::read_dir(dir.join("all")).unwrap().count(), 1);
        git::discard(&dir);
    }
}
