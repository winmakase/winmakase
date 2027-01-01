//! Bash and the programs that Omarchy's scripts call, from the Git for Windows of this PC.
//!
//! We copy them. Bash takes its mounts and its /tmp from the folder it lies in, and Git's isn't
//! ours to write in. So neither an update of Git nor its end reaches a desktop that is set up.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use std::{env, fs};

use crate::place::Place;
use crate::process::{self, Environment};
use crate::settings::Settings;
use crate::{command, registry};

/// The oldest that was tried. The scenario install-git runs a session on it.
const OLDEST: [u32; 2] = [2, 42];
const GET: &str = "Get it at git-scm.com, or type: winget install Git.Git";
const BIN: &str = r"usr\bin";
/// Written by `installer/v2/pack.ps1`: the programs that the scripts name, one a line.
const PROGRAMS: &str = r"git\programs.txt";
/// Names the files that perl needs for what the scripts do with it.
const PERL: &str = r"git\perl-modules.pl";
/// Git's version and then what was copied, one a line. Only there when all of it is.
const COPIED: &str = r"git\copied.txt";

/// A Git for Windows that is installed.
pub struct Git {
    folder: PathBuf,
    version: String,
}

/// Has one of Git's programs answer, with nothing of the user's settings.
fn ask(folder: &Path, program: &str, arguments: &[&str]) -> Result<String, String> {
    let windows = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let path = format!(r"{};{windows}\System32", folder.join(BIN).display());
    let environment = Environment::from([("SystemRoot".into(), windows), ("PATH".into(), path)]);
    let (program, limit) = (folder.join(program), Duration::from_secs(20));
    process::run(
        &program,
        arguments,
        Stdio::null(),
        folder,
        &environment,
        limit,
    )
    .into_answer(program.display())
}

/// As Git's own installer writes it down, for one user or for all.
fn installed(read: fn(&str, &str) -> Option<String>) -> Option<Git> {
    const KEY: &str = r"SOFTWARE\GitForWindows";
    Some(Git {
        folder: read(KEY, "InstallPath")?.into(),
        version: read(KEY, "CurrentVersion")?,
    })
}

/// One that no installer wrote down, as scoop's. Its `git` may be a small program that only
/// hands on, so it is asked where the rest lies.
fn on_path() -> Result<Option<Git>, String> {
    let folders = env::var_os("PATH").unwrap_or_default();
    let Some(folder) = env::split_paths(&folders)
        .find(|folder| folder.is_absolute() && folder.join("git.exe").is_file())
    else {
        return Ok(None);
    };
    let said = ask(&folder, "git.exe", &["--exec-path"])?;
    let Some(whole) = Path::new(&said).ancestors().find(|folder| has_bash(folder)) else {
        return Ok(None);
    };
    let version = ask(&folder, "git.exe", &["--version"])?;
    Ok(version_in(&version).map(|version| Git {
        folder: whole.to_owned(),
        version: version.to_owned(),
    }))
}

fn has_bash(folder: &Path) -> bool {
    folder.join(BIN).join("bash.exe").is_file()
}

fn version_in(said: &str) -> Option<&str> {
    said.strip_prefix("git version ")?.split_whitespace().next()
}

/// 2.56.1.windows.2 is 2, 56 and 1.
fn numbers(version: &str) -> Vec<u32> {
    let parts = version.split('.');
    parts.map_while(|part| part.parse().ok()).collect()
}

impl Git {
    /// The newest on this PC, or what to do when there is none that we can use.
    pub fn of_this_pc() -> Result<Self, String> {
        let installed = [installed(registry::text), installed(registry::machine_text)]
            .into_iter()
            .flatten()
            .filter(|git| has_bash(&git.folder))
            .max_by_key(|git| numbers(&git.version));
        // A broken shim on PATH must not hide a usable installation.
        let path = match on_path() {
            Err(_) if installed.is_some() => None,
            found => found?,
        };
        let newest = installed
            .into_iter()
            .chain(path)
            .max_by_key(|git| numbers(&git.version));
        let [major, minor] = OLDEST;
        match newest {
            None => Err(format!(
                "Winmakase needs Git for Windows {major}.{minor} or newer, for bash and the programs that come with it, and this PC has none. {GET}"
            )),
            Some(git) if numbers(&git.version).as_slice() < OLDEST.as_slice() => Err(format!(
                "Winmakase needs Git for Windows {major}.{minor} or newer, and the one in {} is {}. {GET}",
                git.folder.display(),
                git.version
            )),
            Some(git) => Ok(git),
        }
    }

    /// What there is to copy, as paths below Git's folder.
    fn files(&self, app: &Path) -> Result<Vec<String>, String> {
        let failed = |file: &Path, error: std::io::Error| format!("{}: {error}", file.display());
        let bin = self.folder.join(BIN);
        let list = app.join(PROGRAMS);
        let programs = fs::read_to_string(&list).map_err(|error| failed(&list, error))?;
        let mut files = vec![r"etc\nsswitch.conf".to_owned()];
        // Some are scripts.
        let named = programs.lines().filter_map(|name| {
            let names = [format!("{name}.exe"), name.to_owned()];
            names.into_iter().find(|file| bin.join(file).is_file())
        });
        files.extend(named.map(|file| format!(r"{BIN}\{file}")));
        // All of the libraries, as another Git's programs may need others.
        for entry in fs::read_dir(&bin).map_err(|error| failed(&bin, error))? {
            let entry = entry.map_err(|error| failed(&bin, error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("msys-") && name.ends_with(".dll") {
                files.push(format!(r"{BIN}\{name}"));
            }
        }
        let script = app.join(PERL).display().to_string();
        let perl = ask(&self.folder, r"usr\bin\perl.exe", &[&script])?;
        let modules = perl
            .lines()
            .filter_map(|line| line.trim().strip_prefix('/'));
        files.extend(modules.map(|file| file.replace('/', r"\")));
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Copies them beside our programs and has bash, perl and jq show that they work there.
    pub fn copy(&self, place: &Place, settings: &Settings) -> Result<(), String> {
        let failed = |file: &Path, error: std::io::Error| format!("{}: {error}", file.display());
        let files = self.files(&place.app)?;
        let copied = place.app.join(COPIED);
        if copied.exists() {
            fs::remove_file(&copied).map_err(|error| failed(&copied, error))?;
        }
        for file in &files {
            let to = place.app.join("git").join(file);
            let folder = to.parent().expect("it is below ours");
            fs::create_dir_all(folder)
                .and_then(|()| fs::copy(self.folder.join(file), &to))
                .map_err(|error| failed(&to, error))?;
        }
        let script = place.app.join(PERL).display().to_string();
        let line = r#"perl "$0" > /dev/null && jq -n 1"#;
        let works = place.run(
            settings,
            r"git\usr\bin\bash.exe",
            &["-c", line, &script],
            60,
        );
        works.into_answer("bash").map_err(|why| {
            format!(
                "bash and its programs from Git for Windows {}, in {}, don't work in Winmakase: {why}",
                self.version,
                self.folder.display()
            )
        })?;
        let list = format!("{}\n{}\n", self.version, files.join("\n"));
        fs::write(&copied, list).map_err(|error| failed(&copied, error))
    }
}

/// For setup, before it changes anything: the Git to copy from. Nothing when all of it was copied
/// already, so that a version that was set up once needs no Git any more.
pub fn for_setup(app: &Path) -> Result<Option<Git>, String> {
    if is_there(app) && files(app).iter().all(|file| app.join(file).exists()) {
        return Ok(None);
    }
    Git::of_this_pc().map(Some)
}

/// Whether setup has copied it. A folder that somebody built by hand has its own.
pub fn is_there(app: &Path) -> bool {
    app.join(COPIED).exists() || !app.join(PROGRAMS).exists()
}

fn copied(app: &Path) -> String {
    fs::read_to_string(app.join(COPIED)).unwrap_or_default()
}

/// The version of Git that bash was copied from.
pub fn version(app: &Path) -> Option<String> {
    copied(app).lines().next().map(str::to_owned)
}

/// What was copied, by its names in our folder.
pub fn files(app: &Path) -> Vec<String> {
    let list = copied(app);
    let files = list.lines().skip(1).map(|file| format!(r"git\{file}"));
    files.collect()
}

/// `winmakase git`, for somebody whose Git is newer now. Nothing else copies it a second time.
pub fn again() -> Result<(), String> {
    let place = Place::here()?;
    let git = Git::of_this_pc()?;
    if command::runs(&place) {
        return Err("Winmakase runs with the ones it has. Type this first: winmakase stop".into());
    }
    git.copy(&place, &Settings::read(&place.data)?)?;
    println!(
        "Winmakase has bash from Git for Windows {} now",
        git.version
    );
    Ok(())
}

/// `winmakase git find`, which the installer asks before it unpacks anything.
pub fn find() -> Result<(), String> {
    let git = Git::of_this_pc()?;
    println!(
        "Git for Windows {}, in {}",
        git.version,
        git.folder.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_git_is_old_by_its_numbers_and_not_by_its_letters() {
        let is_old = |said| {
            let version = version_in(said).expect("a version");
            numbers(version).as_slice() < OLDEST.as_slice()
        };
        assert!(is_old("git version 2.9.3.windows.1"));
        assert!(is_old("git version 2.41.0.windows.3"));
        assert!(!is_old("git version 2.42.0.windows.2"));
        assert!(!is_old("git version 2.100.0.windows.1"));
        assert!(!is_old("git version 3.0.0.windows.1"));
        assert_eq!(version_in("'git' is not recognized"), None);
    }
}
