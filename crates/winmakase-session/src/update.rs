//! `winmakase update <zip>`: the next version beside this one, set up and started, and
//! this one again when the next doesn't come up.
//!
//! The version that is here does it, so whatever is wrong with the next can't keep it
//! from going back.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::check::{self, Finding};
use crate::command;
use crate::files;
use crate::git::Git;
use crate::monitors;
use crate::place::{CHOSEN, Place};
use crate::process::{self, Ran};
use crate::settings::Settings;
use crate::setup;

/// In every package: its version and its commit, as `installer/v2/pack.ps1` writes them.
const VERSION: &str = "version.txt";

/// The folder for a version, from its version and commit. A zip says these, so nothing
/// else than plain words is taken.
fn folder_name(version: &str, commit: &str) -> Option<String> {
    let plain = |word: &str| {
        let fine = |c: char| c.is_ascii_alphanumeric() || ".-".contains(c);
        !word.is_empty() && word.len() < 40 && word.chars().all(fine)
    };
    (plain(version) && plain(commit))
        .then(|| format!("winmakase-{version}-{}", crate::short(commit)))
}

fn name_in(text: &str) -> Option<String> {
    let mut words = text.split_whitespace();
    let name = folder_name(words.next()?, words.next()?);
    name.filter(|_| words.next().is_none())
}

fn tar(arguments: &[&str], zip: &Path, folder: &Path) -> Result<Ran, String> {
    let zip = File::open(zip).map_err(|error| error.to_string())?;
    let limit = Duration::from_secs(300);
    Ok(process::tar(arguments, zip.into(), folder, limit))
}

fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| error.to_string())?;
    let ran = tar(&["-xf", "-"], zip, to)?;
    if !ran.well() {
        return Err(ran.why());
    }
    match files::changed(to).as_deref() {
        Some([]) => Ok(()),
        Some([first, rest @ ..]) => Err(format!("{first}, and {} more", rest.len())),
        None => Err("it has no list of its files".into()),
    }
}

/// Has a version do what `words` say, in this terminal.
fn has(app: &Path, words: &[&str]) -> bool {
    let program = app.join("winmakase.exe");
    match process::in_this_terminal(&program).args(words).status() {
        Ok(status) => status.success(),
        Err(error) => {
            println!("{}: {error}", program.display());
            false
        }
    }
}

/// True when the version in the zip is set up, and runs if this one did.
pub fn from_zip(zip: &str) -> Result<bool, String> {
    let began = Instant::now();
    let place = Place::here()?;
    if setup::current(&place.data)? != place.app {
        return Err(format!(
            "the Winmakase in {} isn't the one that is set up. Type winmakase update in a new terminal",
            place.app.display()
        ));
    }
    if let Some(by @ ("winget" | "scoop")) = setup::came_by(&place).as_deref() {
        return Err(format!(
            "this one came by {by}, which keeps its own list of versions\n{}",
            command::update(&place)
        ));
    }
    let zip = std::path::absolute(zip).map_err(|error| format!("{zip}: {error}"))?;
    if !zip.is_file() {
        return Err(format!("there is no file {}", zip.display()));
    }
    let named = zip.display();
    let said = tar(&["-xOqf", "-", VERSION], &zip, &place.data)?;
    let name = if said.well() {
        name_in(&said.said)
    } else {
        None
    };
    let name = name.ok_or_else(|| {
        format!(
            "{named} is no package of Winmakase, or one from before winmakase update. Unpack such a one into a folder of its own and run winmakase setup there"
        )
    })?;
    let build = crate::build();
    let beside = place.app.parent().ok_or("this version is in no folder")?;
    let next = beside.join(&name);
    if folder_name(build.version, build.commit).as_ref() == Some(&name)
        || process::is_same(&next, &place.app)
    {
        println!("{name} is the version that is here already.");
        return Ok(true);
    }
    // What start would refuse. Afterwards there would be no session to go back to.
    let settings = Settings::read(&place.data)?;
    let findings = check::look(&place, &settings);
    let no: Vec<_> = findings
        .iter()
        .filter(|f| matches!(f, Finding::No(_)))
        .collect();
    if !no.is_empty() {
        no.iter().for_each(|found| println!("{found}"));
        println!("So nothing was updated, and nothing has changed.");
        return Ok(false);
    }
    // The next version copies its bash from there.
    Git::of_this_pc()?;
    // The next session would take every window to the one place there is.
    let ran = command::runs(&place);
    if ran && monitors::none_in_use(&place, &settings) {
        println!("No screen is connected. Update when your screens are back.");
        return Ok(false);
    }

    setup::will_unpack(&place, &next)?;
    println!("Unpacking {name} into {}", next.display());
    if let Err(why) = unpack(&zip, &next) {
        setup::tidy(&place)?;
        return Err(format!(
            "{named} could not be unpacked: {why}. Nothing has changed"
        ));
    }

    let chosen = place.app.join(CHOSEN).exists();
    let data = place.data.to_string_lossy();
    let typed = setup::is_typed(&place);
    let set_up = |app: &Path| {
        let mut words = vec!["setup"];
        if !typed {
            words.push("--no-path");
        }
        if chosen {
            words.extend(["--data", &data]);
        }
        has(app, &words)
    };
    // The next version ends this one's session, once it is ready itself.
    let up = set_up(&next) && (!ran || has(&next, &["start"]));
    if up {
        setup::tidy(&place)?;
        println!(
            "\n{name} {}, after {:.0} s. winmakase back goes back to the one before.",
            if ran { "runs" } else { "is set up" },
            began.elapsed().as_secs_f32()
        );
        return Ok(true);
    }
    println!("\n{name} didn't come up, so this goes back to the version before.");
    if !set_up(&place.app) {
        return Err(format!("{} could not be set up again", place.app.display()));
    }
    if ran {
        command::start(false)?;
    }
    println!(
        "\n{name} is still in {}, for whoever looks why.",
        next.display()
    );
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn a_package_names_its_folder_and_nothing_else() {
        let name = name_in("0.1.18 41cdff1abcde\r\n");
        assert_eq!(name.as_deref(), Some("winmakase-0.1.18-41cdff1"));
        let dirty = name_in("0.1.18 41cdff1abcde-dirty\n");
        assert_eq!(dirty.as_deref(), Some("winmakase-0.1.18-41cdff1-dirty"));
        for text in [
            "",
            "0.1.18",
            "0.1.18 a b",
            r"0.1.18 ..\..\evil",
            "0.1.18 a/b",
            "C: x",
        ] {
            assert_eq!(name_in(text), None, "{text}");
        }
    }

    /// Whichever code page a Windows has, it lacks one of these.
    #[test]
    fn a_version_unpacks_below_a_name_of_any_letters() {
        let top = std::env::temp_dir().join(format!("winmakase-unpack-{}", std::process::id()));
        let below = top.join("Pat O'Brien & José 田中 Жук 100% #1");
        std::fs::create_dir_all(&below).unwrap();
        std::fs::write(below.join(VERSION), "0.1.18 41cdff1abcde\n").unwrap();
        let list = format!("{}  {VERSION}\n", files::sha256(b"0.1.18 41cdff1abcde\n"));
        std::fs::write(below.join("files.sha256"), list).unwrap();
        let all = ["-a", "-cf", "next.zip", VERSION, "files.sha256"];
        let made = process::tar(&all, Stdio::null(), &below, Duration::from_secs(60));
        assert!(made.well(), "{}", made.why());

        let zip = below.join("next.zip");
        let said = tar(&["-xOqf", "-", VERSION], &zip, &top).unwrap().said;
        let next = below.join(name_in(&said).unwrap());
        assert_eq!(unpack(&zip, &next), Ok(()));
        assert!(next.join(VERSION).exists());
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn this_build_can_be_told_from_the_next() {
        let build = crate::build();
        assert!(folder_name(build.version, build.commit).is_some());
    }
}
