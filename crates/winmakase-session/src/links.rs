//! Links in a session's folders. What is written into one, or run from it, is somewhere else.

use std::fs::{self, Metadata};
use std::io::Read as _;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_SYSTEM;

use crate::place::Place;
use crate::rights::{self, Kind};

/// How MSYS begins the small system file that it reads as a link. The session makes its links
/// this way, because Windows' own need a right that most accounts don't have.
const MARK: &[u8] = b"!<symlink>\xff\xfe";
const LONGEST: u64 = 0x1_0000;

pub fn is_marked(path: &Path, facts: &Metadata) -> bool {
    let mut begins = [0u8; MARK.len()];
    facts.file_attributes() & FILE_ATTRIBUTE_SYSTEM != 0
        && facts.len() <= LONGEST
        && fs::File::open(path).is_ok_and(|mut file| file.read_exact(&mut begins).is_ok())
        && begins == MARK
}

/// The link and never what it leads to.
pub fn remove(link: &Path) -> std::io::Result<()> {
    fs::remove_file(link).or_else(|_| fs::remove_dir(link))
}

/// Where it leads, as Windows writes it.
fn target(place: &Place, link: &Path) -> Option<PathBuf> {
    let beside = link.parent()?;
    if let Ok(target) = fs::read_link(link) {
        return Some(beside.join(target));
    }
    let bytes = fs::read(link).ok()?;
    let units = bytes.strip_prefix(MARK)?.as_chunks::<2>().0.iter();
    let units = units.map(|pair| u16::from_le_bytes(*pair));
    let text: Vec<u16> = units.take_while(|unit| *unit != 0).collect();
    let text = String::from_utf16_lossy(&text);
    let session = place.mount.to_windows(&text);
    if let Some(path) = session.or_else(|| winmakase_paths::to_windows(&text)) {
        return Some(path.into());
    }
    Some(match text.strip_prefix('/') {
        Some(rest) => place.app.join("git").join(rest),
        None => beside.join(text),
    })
}

/// Of a place that isn't there yet, the folder that somebody would make it in.
fn real(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find_map(|path| fs::canonicalize(path).ok())
}

/// A link that leads out of our folders.
pub struct Out {
    pub link: PathBuf,
    pub to: PathBuf,
    /// The other accounts that may change what is there.
    pub who: Vec<String>,
}

/// Those in `folder`, which is one of ours.
pub fn out_of(place: &Place, folder: &Path) -> Vec<Out> {
    let ours: Vec<PathBuf> = [&place.app, &place.data]
        .into_iter()
        .filter_map(|folder| fs::canonicalize(folder).ok())
        .collect();
    let mut found = Vec::new();
    rights::walk(folder, &mut |link, kind| {
        if kind != Kind::Link {
            return;
        }
        let Some(to) = target(place, link).and_then(|to| real(&to)) else {
            return;
        };
        if ours.iter().any(|folder| to.starts_with(folder)) {
            return;
        }
        found.push(Out {
            link: link.to_owned(),
            who: rights::others_at(&to, rights::CHANGE).unwrap_or_default(),
            to: PathBuf::from(to.to_string_lossy().trim_start_matches(r"\\?\")),
        });
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt as _;

    fn mark(link: &Path, target: &str) {
        let units = target.encode_utf16().chain([0]).flat_map(u16::to_le_bytes);
        let bytes: Vec<u8> = MARK.iter().copied().chain(units).collect();
        let mut new = fs::OpenOptions::new();
        let new = new
            .write(true)
            .create(true)
            .attributes(FILE_ATTRIBUTE_SYSTEM);
        std::io::Write::write_all(&mut new.open(link).unwrap(), &bytes).unwrap();
    }

    fn run(program: &str, arguments: &[&str]) {
        let ran = winmakase_start::quiet(program)
            .args(arguments)
            .output()
            .unwrap();
        assert!(ran.status.success(), "{program} {arguments:?}");
    }

    #[test]
    fn sign_in_checks_the_program_folder_itself_and_all_the_data() {
        use crate::check::{self, Finding, Scope};

        let all = std::env::temp_dir().join(format!("winmakase-sign-in-{}", std::process::id()));
        let (app, data) = (all.join("app"), all.join("data"));
        rights::make_private(&all, &mut |_, _, _| panic!("unexpected owner")).unwrap();
        fs::create_dir(&app).unwrap();
        fs::create_dir(&data).unwrap();
        let place = Place::new(&app, &data).unwrap();
        let refused = |scope| {
            check::rights(&place, scope)
                .into_iter()
                .any(|finding| matches!(finding, Finding::No(_)))
        };
        let grant = |path: &Path| {
            run(
                "icacls",
                &[path.to_str().unwrap(), "/grant", "*S-1-5-32-545:M"],
            )
        };
        assert!(!refused(Scope::Full));
        let child = app.join("child");
        fs::write(&child, "").unwrap();
        grant(&child);
        assert!(refused(Scope::Full));
        let child_refused = refused(Scope::SignIn);
        fs::remove_file(&child).unwrap();

        let link = app.join("link");
        mark(&link, "..");
        assert!(refused(Scope::Full));
        let link_refused = refused(Scope::SignIn);
        remove(&link).unwrap();

        let setting = data.join("setting");
        fs::write(&setting, "").unwrap();
        grant(&setting);
        assert!(refused(Scope::SignIn));
        fs::remove_file(&setting).unwrap();
        assert!(!refused(Scope::SignIn));
        grant(&app);
        assert!(refused(Scope::SignIn));
        fs::remove_dir_all(&all).unwrap();
        assert_eq!((child_refused, link_refused), (false, false));
    }

    #[test]
    fn a_link_that_leads_out_of_our_folders_is_found_with_who_may_change_what_is_there() {
        let temp = fs::canonicalize(std::env::temp_dir()).unwrap();
        let temp = PathBuf::from(temp.to_string_lossy().trim_start_matches(r"\\?\"));
        let all = temp.join(format!("winmakase-links-{}", std::process::id()));
        let (app, data) = (all.join("app"), all.join("data"));
        let (many, mine) = (all.join("many"), all.join("mine"));
        rights::make_private(&all, &mut |_, _, _| panic!("nobody else was here")).unwrap();
        for folder in [&app, &data, &many, &mine] {
            fs::create_dir_all(folder).unwrap();
        }
        let users = "*S-1-5-32-545:(OI)(CI)M";
        run("icacls", &[many.to_str().unwrap(), "/grant", users]);
        let place = Place::new(&app, &data).unwrap();
        let session = |path: &Path| place.mount.to_posix(path.to_str().unwrap()).unwrap();

        mark(&data.join("inside"), &session(&app));
        mark(&data.join("to-mine"), &session(&mine));
        mark(&data.join("beside"), "../many");
        mark(&data.join("new"), &session(&many.join("deep").join("new")));
        let junction = data.join("junction");
        let (from, to) = (junction.to_str().unwrap(), many.to_str().unwrap());
        run("cmd", &["/d", "/c", "mklink", "/j", from, to]);

        let mut found: Vec<(String, bool)> = out_of(&place, &data)
            .iter()
            .map(|out| (out.link.file_name().unwrap(), !out.who.is_empty()))
            .map(|(name, is_open)| (name.to_string_lossy().into_owned(), is_open))
            .collect();
        found.sort();
        let wanted = [
            ("beside", true),
            ("junction", true),
            ("new", true),
            ("to-mine", false),
        ];
        assert_eq!(
            found,
            wanted.map(|(name, is_open)| (name.to_owned(), is_open))
        );

        // Taken away without what it leads to.
        fs::write(many.join("theirs"), "").unwrap();
        for name in ["junction", "beside"] {
            remove(&data.join(name)).unwrap();
        }
        assert!(many.join("theirs").exists() && !junction.exists());
        fs::remove_dir_all(&all).unwrap();
    }
}
