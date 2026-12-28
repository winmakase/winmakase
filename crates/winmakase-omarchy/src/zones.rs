//! The world's time zones, for Omarchy's world clock.
//!
//! It asks for the time in a city with `TZ=Asia/Tokyo date`. The `date` that
//! comes with Git can answer that from the files Linux has in
//! `/usr/share/zoneinfo`. Git does not bring them, and then any name means GMT.

use std::path::Path;
use std::{fs, io};

use windows::Globalization::Calendar;

use crate::{Outcome, out, session};

const NOTE: &str = "+VERSION";
const KNOWN: &str = "America/New_York";

/// Give the session's Git the zone files, unless it has them.
pub fn lay_out() -> Result<(), String> {
    session::git_usr().map_or(Ok(()), |usr| lay_out_in(&usr.join("share")))
}

fn lay_out_in(share: &Path) -> Result<(), String> {
    let folder = share.join("zoneinfo");
    let (staged, old) = (share.join("zoneinfo.new"), share.join("zoneinfo.old"));
    // The folder alone says nothing. Something that tidies up Git's folder takes our
    // files and leaves theirs, empty.
    let works = fs::read(folder.join(KNOWN)).is_ok_and(|zone| zone.starts_with(b"TZif"));
    match fs::read_to_string(folder.join(NOTE)) {
        Ok(version) if works && version == jiff_tzdb::VERSION => return Ok(()),
        // Without our note, somebody else put them there.
        Err(_) if works => return Ok(()),
        _ => {}
    }
    let write = || -> io::Result<()> {
        for left in [&staged, &old] {
            if left.exists() {
                fs::remove_dir_all(left)?;
            }
        }
        for (name, data) in jiff_tzdb::available().filter_map(jiff_tzdb::get) {
            let file = staged.join(name);
            fs::create_dir_all(file.parent().unwrap_or(&staged))?;
            fs::write(file, data)?;
        }
        fs::write(staged.join(NOTE), jiff_tzdb::VERSION)?;
        // Aside in one step, so that a file in use can't leave half of it.
        if folder.exists() {
            fs::rename(&folder, &old)?;
        }
        fs::rename(&staged, &folder)?;
        // What can't go now goes next time.
        let _ = fs::remove_dir_all(&old);
        Ok(())
    };
    write().map_err(|error| format!("{}: {error}", folder.display()))
}

/// `timedatectl`, for the two things the panel asks it: this computer's zone, and
/// the names of all zones.
pub fn timedatectl(args: &[String]) -> Outcome {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["show", "-p", "Timezone", "--value"] => {
            let zone = Calendar::new().and_then(|calendar| calendar.GetTimeZone());
            out::say(zone.map_err(|error| error.message())?.to_string());
        }
        ["list-timezones"] => {
            let mut names: Vec<&str> = jiff_tzdb::available().collect();
            names.sort_unstable();
            out::say(names.join("\n"));
        }
        _ => return Err("timedatectl: only \"show -p Timezone --value\" and \"list-timezones\" are answered here".into()),
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_folders_are_not_zone_files() {
        let share = std::env::temp_dir().join(format!("winmakase-zones-{}", std::process::id()));
        let folder = share.join("zoneinfo");
        let zone = |name: &str| fs::read(folder.join(name)).unwrap_or_default();

        // As a tidy-up left them on a real desk: every folder, and no file.
        fs::create_dir_all(folder.join("America")).unwrap();
        lay_out_in(&share).unwrap();
        assert!(zone("America/New_York").starts_with(b"TZif"));
        assert!(zone("Asia/Tokyo").starts_with(b"TZif"));

        // Somebody else's that work stay as they are.
        fs::remove_file(folder.join(NOTE)).unwrap();
        fs::write(folder.join("Asia/Tokyo"), "theirs").unwrap();
        lay_out_in(&share).unwrap();
        assert_eq!(zone("Asia/Tokyo"), b"theirs");
        fs::remove_dir_all(&share).unwrap();
    }
}
