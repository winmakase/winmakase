//! Git, for the themes and plugins somebody else wrote.
//!
//! What comes from a repository is a stranger's, so nothing here goes by the user's own
//! settings for git, which can start programs and send passwords. A repository is
//! fetched without writing any of its files, its list of files is looked at, and only
//! then are they written, into a folder of their own.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOVABLE};

use crate::{Outcome, launch, session, terminal};

/// The names Windows keeps for devices, whatever comes behind a dot.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_lowercase();
    let port = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"))
        .is_some_and(|rest| {
            matches!(rest.chars().next(), Some('0'..='9' | '¹' | '²' | '³'))
                && rest.chars().count() == 1
        });
    port || matches!(&*stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
}

/// Whether Windows takes a name for a file or folder as it stands. It drops a dot or a
/// space at the end, and with that finds another one. A colon names a second stream.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c))
        && !is_device(name)
}

/// An address with nothing in it but a public server and a path there.
fn is_public(rest: &str) -> bool {
    let (server, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (server, port) = server.split_once(':').unwrap_or((server, "443"));
    let server = server.to_ascii_lowercase();
    let mut labels = server.split('.').rev();
    let last = labels.next().unwrap_or_default();
    // One of these is on this PC or in this network.
    let is_near = matches!(
        last,
        "localhost" | "local" | "internal" | "intranet" | "lan" | "home" | "corp" | "private"
    ) || server.ends_with(".home.arpa");
    let is_label = |label: &str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    server.contains('.')
        && server.split('.').all(is_label)
        // Four numbers are the address of anything.
        && last.starts_with(|c: char| c.is_ascii_alphabetic())
        && !is_near
        && port.parse::<u16>().is_ok()
        && !path.is_empty()
        && path.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/+%".contains(c))
}

/// A folder on a drive of this PC, however it was written.
fn local(address: &str) -> Option<PathBuf> {
    let path = match address.split_at_checked(7) {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("file://") => {
            // Git reads such a path with its %2F undone.
            if rest.contains('%') {
                return None;
            }
            // `file:///C:/x`, and `file://C:/x`, which git takes as well.
            match rest.strip_prefix('/') {
                Some(path) if path.get(1..2) == Some(":") => path,
                _ => rest,
            }
        }
        _ => address,
    };
    let path = if path.starts_with('/') && !path[1..].starts_with(['/', '\\', '?']) {
        session::to_windows(path).to_string_lossy().into_owned()
    } else {
        path.to_owned()
    };
    let path = path.replace('\\', "/");
    let (drive, rest) = path.split_at_checked(3)?;
    let whole = drive.starts_with(|c: char| c.is_ascii_alphabetic())
        && drive.ends_with(":/")
        && rest
            .split('/')
            .all(|part| part.is_empty() || part == ".." || is_name(part));
    let root: Vec<u16> = drive.replace('/', "\\").encode_utf16().chain([0]).collect();
    // A letter can stand for another PC's share.
    // SAFETY: the text ends with a zero and outlives the call.
    let here = whole
        && matches!(
            unsafe { GetDriveTypeW(root.as_ptr()) },
            DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_RAMDISK
        );
    here.then(|| PathBuf::from(path))
}

/// The address as git is to have it, when it names a repository that anybody can read or
/// a folder on this PC. Everything else is refused: other ways to a repository can start
/// programs or ask for passwords, and on a share Windows may sign in with the user's
/// account. This holds at each use, also for an address that was taken before.
pub fn check(address: &str) -> Result<String, String> {
    let fail = |why: String| Err(format!("omarchy-git-url-check: {why}"));
    if address.is_empty() {
        return fail("a git URL is required".into());
    }
    let word = address
        .find(|c: char| !(c.is_ascii_alphanumeric() || "+.-".contains(c)))
        .unwrap_or(address.len());
    if address.starts_with('-') || word > 0 && address[word..].starts_with("::") {
        return fail(format!(
            "'{address}' names a git option or transport helper, not a repository."
        ));
    }
    if let Some((scheme, rest)) = address.split_at_checked(8)
        && scheme.eq_ignore_ascii_case("https://")
    {
        if is_public(rest) {
            return Ok(format!("https://{rest}"));
        }
        return fail(format!(
            "'{address}' is not the address of a public repository, such as https://github.com/acme/omarchy-weather.git"
        ));
    }
    if let Some(folder) = local(address) {
        return Ok(format!("file:///{}", folder.to_string_lossy()));
    }
    let share = address.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == ':');
    if share.starts_with("//") && !address.contains("://")
        || share.starts_with('\\')
        || address.to_ascii_lowercase().starts_with("file:")
    {
        return fail(format!(
            "'{address}' is not on a drive of this PC. For a share on another one Windows may sign in to that PC with your account. Copy it here first."
        ));
    }
    fail(format!(
        "'{address}' can't be used. Take the https address that the repository's page shows."
    ))
}

/// `omarchy-git-url-check <git-url>`
pub fn url_check(args: &[String]) -> Outcome {
    check(args.first().map_or("", String::as_str)).map(|_| 0)
}

fn program() -> Option<PathBuf> {
    launch::find_program("git").or_else(|| {
        let git = session::git_usr()?.parent()?.join("cmd/git.exe");
        git.is_file().then_some(git)
    })
}

const NOT_HERE: &str = "This needs Git, which is not on this PC. Its page is git-scm.com, and in a terminal it is: winget install Git.Git";

/// Whether there is a git to work with, and what to do if not.
pub fn is_here() -> Result<(), String> {
    program().map(drop).ok_or_else(|| NOT_HERE.into())
}

/// `winmakase-omarchy has-git`, for the menu.
pub fn known(_: &[String]) -> Outcome {
    Ok(i32::from(is_here().is_err()))
}

/// The user's git with none of his settings: no credential store, no other ssh, no
/// address in place of another, no filters, no hooks. It asks for nothing.
fn git(args: &[&str]) -> Result<Command, String> {
    let program = program().ok_or(NOT_HERE)?;
    let environment = launch::user_environment().into_iter().filter(|(name, _)| {
        let name = name.to_string_lossy().to_ascii_uppercase();
        !name.starts_with("GIT_") && !name.starts_with("GCM_") && name != "SSH_ASKPASS"
    });
    let mut command = winmakase_start::quiet(program);
    // Not every Git brings the program that shows things page by page.
    command.arg("--no-pager");
    for setting in [
        "credential.helper=",
        "core.hooksPath=/dev/null",
        "core.protectNTFS=true",
        "core.fsmonitor=false",
        "submodule.recurse=false",
        // GitLab sends the address that a browser shows on to the one with .git. Git says
        // where it was sent, and goes nowhere but to https.
        "http.followRedirects=initial",
        "http.emptyAuth=false",
        // Windows' own list of whom to trust.
        "http.sslBackend=schannel",
    ] {
        command.args(["-c", setting]);
    }
    command
        .args(args)
        .env_clear()
        .envs(environment)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_ALLOW_PROTOCOL", "https:file")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .env("GIT_PAGER", "")
        .env("PAGER", "");
    std::os::windows::process::CommandExt::creation_flags(&mut command, terminal::flags());
    Ok(command)
}

/// Run git where whoever asked can see it.
pub fn run(args: &[&str]) -> Result<bool, String> {
    let status = git(args)?.status().map_err(|error| error.to_string())?;
    Ok(status.success())
}

/// What git answers. What it complains about is there to see.
fn answer(args: &[&str]) -> Result<Option<String>, String> {
    let mut command = git(args)?;
    let output = command.stderr(std::process::Stdio::inherit()).output();
    let output = output.map_err(|error| error.to_string())?;
    let text = String::from_utf8(output.stdout).map_err(|_| "a name in it is not text")?;
    Ok(output.status.success().then_some(text))
}

/// Whether git has a folder in its hands. One that is a link is somebody's own work.
pub fn is_clone(dir: &Path) -> bool {
    !dir.is_symlink() && dir.join(".git").exists()
}

fn unread(address: &str) -> String {
    if address.starts_with("file:") {
        return format!("could not read {address}");
    }
    format!(
        "could not read {address}. It may be private or gone: see whether a browser that isn't signed in opens it."
    )
}

/// The commit an address stands at.
pub fn newest(address: &str) -> Result<String, String> {
    let address = check(address)?;
    let failed = || unread(&address);
    let answer = answer(&["ls-remote", "--", &address, "HEAD"])?.ok_or_else(failed)?;
    let commit = answer.split_whitespace().next().ok_or_else(failed)?;
    Ok(commit.to_owned())
}

/// What a repository brought.
#[derive(Debug)]
pub struct Fetched {
    pub folder: PathBuf,
    pub address: String,
    pub commit: String,
    /// Its links, which are not written.
    pub links: Vec<String>,
    /// Its files as they were written.
    pub files: Listing,
}

/// Files by their path below a folder, with their size and time.
pub type Listing = BTreeMap<String, (u64, u64)>;

pub fn listing(folder: &Path) -> Listing {
    let sign = |about: fs::Metadata| {
        let time = about.modified().ok();
        let time = time.and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok());
        (about.len(), time.map_or(0, |time| time.as_micros() as u64))
    };
    let all = files(folder).into_iter();
    all.map(|(path, about)| (path, sign(about))).collect()
}

const STAGED: &str = ".add.tmp.";

/// Fetch a repository into a folder of its own beside the ones that are there. It has
/// nothing but the repository's files, with names that mean the same to Windows.
pub fn fetch(address: &str, among: &Path) -> Result<Fetched, String> {
    let address = check(address)?;
    fs::create_dir_all(among).map_err(|error| format!("{}: {error}", among.display()))?;
    sweep(among);
    let folder = among.join(format!("{STAGED}{}", std::process::id()));
    let done = bring(&address, &folder);
    if done.is_err() {
        discard(&folder);
    }
    let (commit, links) = done?;
    Ok(Fetched {
        files: listing(&folder),
        folder,
        address,
        commit,
        links,
    })
}

fn bring(address: &str, folder: &Path) -> Result<(String, Vec<String>), String> {
    let at = folder.to_string_lossy();
    let cloned = run(&[
        "clone",
        "--no-checkout",
        "--depth=1",
        "--no-tags",
        "--template=",
        // Git for Windows can be set to change line ends, and bash can't read a script then.
        "-c",
        "core.autocrlf=false",
        "-c",
        "core.symlinks=false",
        "-c",
        "core.longpaths=true",
        "--",
        address,
        &at,
    ])?;
    if !cloned {
        return Err(unread(address));
    }
    let ask = |args: &[&str]| -> Result<String, String> {
        let failed = || format!("there is nothing in {address}");
        answer(&[&["-C", &at], args].concat())?.ok_or_else(failed)
    };
    let commit = ask(&["rev-parse", "HEAD"])?.trim().to_owned();
    let links = look(&ask(&["ls-tree", "-r", "-z", "--full-tree", "HEAD"])?)?;
    ask(&["read-tree", "HEAD"])?;
    ask(&["checkout-index", "--all"])?;
    for link in &links {
        let _ = fs::remove_file(folder.join(link));
    }
    // What is left has no memory of git, whose settings in there could run programs too.
    session::delete(&folder.join(".git")).map_err(|error| error.to_string())?;
    Ok((commit, links))
}

/// Look at the list of what a repository has before any of it is written, and give back
/// its links.
fn look(list: &str) -> Result<Vec<String>, String> {
    let mut links = Vec::new();
    // Each file and folder as Windows would find it, and as it is written.
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    for entry in list.split_terminator('\0') {
        let (kind, path) = entry.split_once('\t').ok_or("git gave no list")?;
        if let Some(name) = path.split('/').find(|name| !is_name(name)) {
            return Err(format!(
                "Windows can't have a file called '{name}', in {path}"
            ));
        }
        let ends = path
            .match_indices('/')
            .map(|(at, _)| at)
            .chain([path.len()]);
        for end in ends {
            let part = &path[..end];
            let other = known
                .entry(part.to_lowercase())
                .or_insert_with(|| part.to_owned());
            if other != part {
                return Err(format!("to Windows '{part}' and '{other}' are the same"));
            }
        }
        match &kind[..kind.find(' ').unwrap_or_default()] {
            "100644" | "100755" => {}
            "120000" => links.push(path.to_owned()),
            // Another repository, of which only an empty folder comes.
            "160000" => {}
            other => return Err(format!("'{path}' is of the kind {other}")),
        }
    }
    Ok(links)
}

/// Show what is different between two folders beside each other. An error is that nobody
/// has seen it.
pub fn compare(old: &Path, new: &Path) -> Result<(), String> {
    let name = |folder: &Path| {
        folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let among = old.parent().unwrap_or(old).to_string_lossy();
    let shown = git(&[
        "-C",
        &among,
        "diff",
        "--no-index",
        "--",
        &name(old),
        &name(new),
    ])?
    .status()
    .map_err(|error| error.to_string())?;
    match shown.code() {
        // 1 is that there is something.
        Some(0 | 1) => Ok(()),
        _ => Err("git could not show what is new, so nothing was changed".into()),
    }
}

/// Every ordinary file below a folder, by its path in there. Links are left out.
fn files(folder: &Path) -> Vec<(String, fs::Metadata)> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Of a link this is about the link itself.
        let Ok(about) = entry.metadata() else {
            continue;
        };
        if about.is_dir() {
            let below = files(&entry.path()).into_iter();
            all.extend(below.map(|(path, about)| (format!("{name}/{path}"), about)));
        } else if about.is_file() {
            all.push((name, about));
        }
    }
    all
}

/// Delete a folder that isn't wanted. Of a link only the link goes.
pub fn discard(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

/// What an earlier run left when its terminal was closed.
fn sweep(among: &Path) {
    for entry in fs::read_dir(among).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .and_then(|folder| folder.modified())
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok())
            .is_some_and(|age| age > Duration::from_secs(3600));
        if old && entry.file_name().to_string_lossy().starts_with(STAGED) {
            discard(&entry.path());
        }
    }
}

/// Rename a folder. Windows refuses while anybody has a file in it open, and a virus
/// scanner looks at each new one.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    session::put(from, to, Duration::from_secs(5))
}

/// A name beside `place` that nothing has, and that nobody lists. People are told it, so
/// it is written as Windows does.
pub fn backup(place: &Path) -> PathBuf {
    let place: PathBuf = place.components().collect();
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    (0..)
        .map(|more| place.with_file_name(format!(".{name}.bak.{}", now + more)))
        .find(|name| fs::symlink_metadata(name).is_err())
        .unwrap_or_default()
}

/// Repositories made up on disk, for tests.
#[cfg(test)]
pub mod made_up {
    use super::*;

    pub fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("winmakase-{name}-{}", std::process::id()));
        discard(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Write files and commit them.
    pub fn commit(repository: &Path, files: &[(&str, &str)]) {
        let at = repository.to_string_lossy();
        if !repository.exists() {
            assert!(run(&["init", "--quiet", &at]).unwrap());
        }
        for (name, text) in files {
            let file = repository.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        assert!(run(&["-C", &at, "add", "--all"]).unwrap());
        let who = ["-c", "user.name=T", "-c", "user.email=noreply@example.org"];
        let commit = ["commit", "--quiet", "-m", "x"];
        assert!(run(&[&["-C", &at], &who[..], &commit[..]].concat()).unwrap());
    }

    /// A commit with one more file, which this disk need not be able to have.
    pub fn add(repository: &Path, mode: &str, name: &str) {
        let at = repository.to_string_lossy();
        let ask = |args: &[&str]| answer(&[&["-C", &at], args].concat()).unwrap().unwrap();
        let (tree, list) = (ask(&["ls-tree", "HEAD"]), repository.join(".git/list"));
        let object = ask(&["hash-object", "-w", "--", ".git/HEAD"]);
        fs::write(
            &list,
            format!("{tree}{mode} blob {}\t{name}\n", object.trim()),
        )
        .unwrap();
        let mut make = git(&["-C", &at, "mktree"]).unwrap();
        let made = make.stdin(fs::File::open(&list).unwrap()).output().unwrap();
        let tree = String::from_utf8(made.stdout).unwrap();
        let who = ["-c", "user.name=T", "-c", "user.email=noreply@example.org"];
        let commit = ["commit-tree", "-m", "x", tree.trim()];
        let commit = ask(&[&who[..], &commit[..]].concat());
        assert!(run(&["-C", &at, "update-ref", "HEAD", commit.trim()]).unwrap());
    }

    pub fn address(repository: &Path) -> String {
        format!(
            "file:///{}",
            repository.to_string_lossy().replace('\\', "/")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_a_public_one_or_a_folder_here() {
        for good in [
            "https://github.com/example/omarchy-example-theme.git",
            "HTTPS://git.example.org:8443/a/b",
            "https://codeberg.org/~x/y%20z/",
        ] {
            let address = check(good).unwrap();
            assert_eq!(address[8..], good[8..], "{good}");
        }
        for folder in [
            "file:///C:/repos/x",
            "file://C:/repos/x",
            r"C:\repos\x",
            "/c/repos/x",
        ] {
            assert_eq!(
                check(folder).as_deref(),
                Ok("file:///C:/repos/x"),
                "{folder}"
            );
        }
        for bad in [
            "",
            "--upload-pack=calc.exe",
            "ext::calc.exe",
            "EXT::calc.exe",
            "ext://calc.exe",
            "fd::17",
            // Ways that ask for a password or that anybody on the way can change.
            "http://github.com/example/x",
            "git://github.com/example/x",
            "git@github.com:example/x.git",
            "ssh://git@github.com/example/x.git",
            "https://name:word@github.com/example/x",
            "https://github.com@evil.example/x",
            // Servers of this PC and this network.
            "https://localhost/x",
            "https://printer/x",
            "https://127.0.0.1/x",
            "https://[::1]/x",
            "https://2130706433/x",
            "https://nas.local/x",
            "https://router.home.arpa/x",
            "https://github.com",
            "https://github.com/x?y=1",
            "https://github.com/x y",
            // Another computer, in each way Windows reads one.
            "file://evil.example/share/x",
            "file:////evil.example/share/x",
            "file:///%2Fevil.example/share/x",
            r"file:///\evil.example\share\x",
            "//evil.example/share/x",
            r"\\evil.example\share\x",
            r"\\?\UNC\evil.example\share\x",
            r"\\.\C:\x",
            r"\??\UNC\evil.example\share\x",
            "file:///C:/repos/x:stream",
            "C:/repos/con",
            "../x",
            "C:x",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_name_means_to_windows_what_it_says() {
        for good in [
            "colors.toml",
            ".gitignore",
            "é.png",
            "console",
            "com10",
            "a b",
        ] {
            assert!(is_name(good), "{good}");
        }
        for bad in [
            "", ".", "..", "con", "AUX.png", "nul .txt", "Com1", "lpt9.x", "com²", "CONIN$", "a:b",
            "a.", "a ", "a\\b", "a?", "a\u{1}",
        ] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn git_has_no_settings_but_ours() {
        let dir = made_up::folder("settings");
        let at = dir.to_string_lossy();
        let all = answer(&["-C", &at, "config", "--list", "--show-origin"]);
        for line in all.unwrap().unwrap().lines() {
            assert!(line.starts_with("command line:"), "{line}");
        }
        discard(&dir);
    }

    #[test]
    fn a_list_with_a_name_that_windows_reads_otherwise_is_refused() {
        let list = |last: &str| format!("100644 blob 1\ta/b.sh\0100755 blob 2\tc\0{last}\0");
        assert_eq!(
            look(&list("120000 blob 3\ta/c")),
            Ok(vec!["a/c".to_owned()])
        );
        assert_eq!(look(&list("160000 commit 3\tlib")), Ok(vec![]));
        for bad in [
            "A/c", "a/B.SH", "C", "aux/x", "x:y", "a./x", r"..\x", "../x", "/x",
        ] {
            assert!(
                look(&list(&format!("100644 blob 3\t{bad}"))).is_err(),
                "{bad}"
            );
        }
        assert!(look(&list("100600 blob 3\tx")).is_err());
    }

    #[test]
    fn a_repository_brings_ordinary_files_only() {
        let dir = made_up::folder("fetch");
        let (from, among) = (dir.join("from"), dir.join("among"));
        let get = || fetch(&made_up::address(&from), &among);
        made_up::commit(
            &from,
            &[("a/b.sh", "one\ntwo\n"), (".gitattributes", "* filter=x\n")],
        );
        made_up::add(&from, "120000", "link");
        let new = get().unwrap();
        let has: Vec<_> = new.files.keys().map(String::as_str).collect();
        assert_eq!(has, [".gitattributes", "a/b.sh"]);
        assert_eq!(new.links, ["link"]);
        assert_eq!(fs::read(new.folder.join("a/b.sh")).unwrap(), b"one\ntwo\n");
        assert_eq!(newest(&made_up::address(&from)).unwrap(), new.commit);
        assert!(!is_clone(&new.folder));
        discard(&new.folder);

        made_up::add(&from, "100644", "con.png");
        assert!(get().unwrap_err().contains("con.png"));
        // Nothing is left lying about.
        assert_eq!(fs::read_dir(&among).unwrap().count(), 0);
        discard(&dir);
    }
}
