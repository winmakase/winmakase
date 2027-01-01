//! Where Winmakase lies on this machine, and what its programs are told about it.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use winmakase_paths::Mount;

use crate::process::{self, Environment};
use crate::rights;
use crate::session::SHELL;
use crate::settings::Settings;

/// The first folders bash has uses of its own for.
const TAKEN: [&str; 7] = ["bin", "cygdrive", "dev", "etc", "proc", "tmp", "usr"];

/// So many seconds the shell may take to compile Omarchy's files. A fast laptop takes 2.2. Whoever
/// asked for the setup or the update waits, with a desktop.
pub const COMPILING: u64 = 60;

/// Names Windows gives a program that people's settings don't come into.
const PLAIN: [&str; 32] = [
    "ALLUSERSPROFILE",
    "APPDATA",
    "CommonProgramFiles",
    "CommonProgramFiles(x86)",
    "CommonProgramW6432",
    "COMPUTERNAME",
    "ComSpec",
    "HOMEDRIVE",
    "HOMEPATH",
    "LOCALAPPDATA",
    "LOGONSERVER",
    "NUMBER_OF_PROCESSORS",
    "OS",
    "PATHEXT",
    "PROCESSOR_ARCHITECTURE",
    "PROCESSOR_IDENTIFIER",
    "PROCESSOR_LEVEL",
    "PROCESSOR_REVISION",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "PUBLIC",
    "SESSIONNAME",
    "SystemDrive",
    "SystemRoot",
    "TEMP",
    "TMP",
    "USERDOMAIN",
    "USERNAME",
    "USERPROFILE",
    "windir",
];

/// Fcitx's settings with one keyboard, as Omarchy has them after its own setup. There is no
/// Fcitx here, and Windows never sees this file. Omarchy's shell does, and without it keeps
/// a helper running that waits for Fcitx.
const ONE_KEYBOARD: &str = "[Groups/0]
Name=Default
Default Layout=us
DefaultIM=keyboard-us

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[GroupOrder]
0=Default
";

/// Beside the programs: where the settings are, when not in the usual place.
pub const CHOSEN: &str = "data-folder.txt";

/// In the data folder, and it says whose that is. No other folder has one by accident.
pub const MARK: &str = "winmakase-folder.txt";
const MARKED: &str = "This folder belongs to Winmakase.\r
\r
Your settings and themes are in here, and what Winmakase writes for itself.\r
\"winmakase remove\" takes away what \"winmakase setup\" has written down, and nothing\r
else. Without this file, setup takes the folder for somebody else's.\r
";

/// Marks an empty or new folder as ours. One that has something in it and no mark is
/// somebody else's, and stays as it is.
pub fn claim(data: &Path) -> Result<(), String> {
    let mark = data.join(MARK);
    let failed = |error: std::io::Error| format!("{}: {error}", data.display());
    if fs::read_to_string(&mark).is_ok_and(|text| text.lines().next() == MARKED.lines().next()) {
        return Ok(());
    }
    if data.exists() && fs::read_dir(data).map_err(failed)?.next().is_some() {
        return Err(format!(
            "{} has things in it that are not from Winmakase, so it stays as it is. Winmakase needs a folder of its own: winmakase setup --data <an empty folder>",
            data.display()
        ));
    }
    // Private from its first moment. A drive that keeps no rights is setup's to refuse.
    let _ = rights::make_private(data, &mut |_, _, _| Ok(()));
    fs::create_dir_all(data).map_err(failed)?;
    self::mark(data)
}

pub fn mark(data: &Path) -> Result<(), String> {
    let mark = data.join(MARK);
    fs::write(&mark, MARKED).map_err(|error| format!("{}: {error}", mark.display()))
}

#[derive(Clone, Debug)]
pub struct Place {
    /// The folder of one version: every program, Omarchy, bash.
    pub app: PathBuf,
    /// What the user keeps between versions.
    pub data: PathBuf,
    pub mount: Mount,
}

/// Where a folder really is, after every link and made-up drive letter. It need not
/// be there yet: then it is below the first one above it that is.
fn real(folder: &Path) -> Result<PathBuf, String> {
    let there = folder
        .ancestors()
        .find(|above| above.exists())
        .ok_or_else(|| format!("{} can't be found", folder.display()))?;
    let below = folder.strip_prefix(there).unwrap_or(Path::new(""));
    let whole = fs::canonicalize(there)
        .map_err(|error| format!("{}: {error}", there.display()))?
        .join(below);
    let mut parts = whole.components();
    let drive = match parts.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::VerbatimDisk(letter) | Prefix::Disk(letter) => letter as char,
            _ => {
                return Err(format!(
                    "{} is on a network share or a drive without a letter, and Winmakase needs a folder on a drive",
                    folder.display()
                ));
            }
        },
        _ => return Err(format!("{} is on no drive", folder.display())),
    };
    let rest: PathBuf = parts.collect();
    Ok(PathBuf::from(format!("{drive}:{}", rest.display())))
}

/// The folder at the top of the drive that both lie below, which is what bash mounts.
fn mount(app: &Path, data: &Path) -> Result<Mount, String> {
    let top = |path: &Path| {
        let text = path.to_string_lossy().replace('\\', "/");
        let folders: Vec<&str> = text.split('/').collect();
        (folders.len() > 2).then(|| format!("{}/{}", folders[0], folders[1]))
    };
    let (Some(ours), Some(theirs)) = (top(app), top(data)) else {
        return Err("Winmakase can't lie at the top of a drive".into());
    };
    if ours.to_lowercase() != theirs.to_lowercase() {
        return Err(format!(
            "the programs are in {} and the settings in {}. Both have to be on one drive and below the same first folder",
            app.display(),
            data.display()
        ));
    }
    let name = &ours[3..];
    if name.len() == 1 || TAKEN.iter().any(|taken| name.eq_ignore_ascii_case(taken)) {
        return Err(format!(
            "{ours} can't be used: bash keeps /{name} for itself"
        ));
    }
    if name.contains(' ') {
        return Err(format!(
            "{ours} can't be used: bash finds nothing below a first folder with a space in its name"
        ));
    }
    for path in [app, data] {
        let text = path.to_string_lossy();
        if text.contains(';') {
            return Err(format!("{text} has a ; in it, which PATH can't hold"));
        }
    }
    Mount::parse(&ours).ok_or_else(|| format!("{ours} can't be used"))
}

impl Place {
    /// Looks, and makes nothing.
    pub fn new(app: &Path, data: &Path) -> Result<Self, String> {
        let (app, data) = (real(app)?, real(data)?);
        let mount = mount(&app, &data)?;
        Ok(Self { app, data, mount })
    }

    /// Have this version keep its settings somewhere else than usual.
    pub fn choose_data(data: &Path) -> Result<(), String> {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        let app = program.parent().ok_or("this program is in no folder")?;
        // Refused here, before it is written down.
        Self::new(app, data)?;
        claim(data)?;
        let file = app.join(CHOSEN);
        fs::write(&file, data.to_string_lossy().as_bytes())
            .map_err(|error| format!("{}: {error}", file.display()))
    }

    /// The folder with this program's version.
    pub fn app_here() -> Result<PathBuf, String> {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        real(program.parent().ok_or("this program is in no folder")?)
    }

    /// The version this program belongs to, and the data folder setup chose, which
    /// is written down beside the programs when it is not the usual one.
    pub fn here() -> Result<Self, String> {
        let app = Self::app_here()?;
        let data = match fs::read_to_string(app.join(CHOSEN)) {
            Ok(chosen) => PathBuf::from(chosen.trim()),
            Err(_) => {
                PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?)
                    .join("Winmakase")
            }
        };
        Self::new(&app, &data)
    }

    pub fn home(&self) -> PathBuf {
        self.data.join("home")
    }

    pub fn log(&self) -> PathBuf {
        self.data.join(r"logs\session.log")
    }

    pub fn state(&self, name: &str) -> PathBuf {
        self.data.join("state").join(name)
    }

    pub fn shell(&self) -> PathBuf {
        self.app.join(r"qs\bin\quickshell.exe")
    }

    /// Omarchy's shell, as every word to ours has to name it. What was compiled for a path is
    /// found again only by that very path.
    pub fn omarchys_shell(&self) -> String {
        self.unix(&self.app.join(r"omarchy\shell"))
    }

    /// Has the shell compile Omarchy's files. The first start would do it otherwise, with the desktop
    /// gone, and a menu that somebody asks for at once came four seconds later.
    pub fn compile(&self, settings: &Settings) -> process::Ran {
        let what = ["compile", "-p", &self.omarchys_shell()];
        self.run(settings, SHELL, &what, COMPILING)
    }

    /// A path of ours as the session writes it.
    pub fn unix(&self, path: &Path) -> String {
        let text = path.to_string_lossy();
        self.mount
            .to_posix(&text)
            .unwrap_or_else(|| text.into_owned())
    }

    /// The one line that makes bash read session paths as Qt does, and the two that
    /// keep drives and /tmp where Git for Windows has them.
    pub fn fstab(&self) -> String {
        let Mount { drive, name } = &self.mount;
        format!(
            "none / cygdrive binary,posix=0,noacl,user 0 0\n\
             none /tmp usertemp binary,posix=0,noacl 0 0\n\
             {drive}{name} {name} ntfs binary,posix=0,noacl,user 0 0\n"
        )
    }

    /// Everything a session expects to find: folders, bash's mounts and a theme.
    pub fn lay_out(&self, settings: &Settings) -> Result<(), String> {
        let failed = |path: &Path, error: io::Error| format!("{}: {error}", path.display());
        // Bash says so each time when it has no /tmp, although it uses Windows' own.
        let tmp = self.app.join(r"git\tmp");
        let ours = [r"home\.config", "run", "cache", "state", "logs"].map(|f| self.data.join(f));
        for folder in ours.into_iter().chain([tmp]) {
            fs::create_dir_all(&folder).map_err(|error| failed(&folder, error))?;
        }
        let fstab = self.app.join(r"git\etc\fstab");
        let wanted = self.fstab();
        if fs::read_to_string(&fstab).ok().as_ref() != Some(&wanted) {
            fs::write(&fstab, wanted).map_err(|error| failed(&fstab, error))?;
        }
        let keyboard = self.home().join(r".config\fcitx5\profile");
        if !keyboard.exists() {
            let folder = keyboard.with_file_name("");
            fs::create_dir_all(&folder).map_err(|error| failed(&folder, error))?;
            fs::write(&keyboard, ONE_KEYBOARD).map_err(|error| failed(&keyboard, error))?;
        }
        let theme = r".local\state\omarchy\current\theme.name";
        if !self.home().join(theme).exists() {
            let set = self.run(
                settings,
                r"cmds\omarchy-theme-set.exe",
                &["tokyo-night"],
                60,
            );
            if !set.well() {
                return Err(format!("the first theme could not be set: {}", set.why()));
            }
        }
        Ok(())
    }

    /// The theme in use, when its background is the one Omarchy draws for a theme without a
    /// picture, and this version brings pictures for it. A theme's pictures are copied when
    /// it is set, so a home from before has none of them.
    pub fn has_pictures_now(&self) -> Option<String> {
        let current = self.home().join(r".local\state\omarchy\current");
        let name = fs::read_to_string(current.join("theme.name")).ok()?;
        let name = name.trim();
        let drawn = format!("{name}.png");
        // A link as MSYS makes it: a file with the target in it, in UTF-16.
        let link = fs::read(current.join("background")).ok()?;
        let units: Vec<u16> = link
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let target = String::from_utf16_lossy(&units);
        // The copy that earlier versions named, and where a drawn one stays.
        let shown = ["omarchy/current/theme", "winmakase"]
            .map(|at| format!("/.local/state/{at}/backgrounds/{drawn}"));
        let target = target.trim_end_matches('\0');
        if !shown.iter().any(|shown| target.ends_with(shown)) {
            return None;
        }
        let ours = self
            .app
            .join(r"omarchy\themes")
            .join(name)
            .join("backgrounds");
        let some = fs::read_dir(&ours).ok()?.next().is_some();
        (some && !ours.join(drawn).exists()).then(|| name.to_owned())
    }

    /// Where our programs start, and so whatever is opened from the desktop: in the user's
    /// own folder, as in Omarchy. Never in ours, because Windows can't delete a folder that
    /// some program still works in. Qt reads session paths on the drive it is on, so from a
    /// profile on another drive it is the folder both of ours lie below.
    pub fn starts_in(&self) -> PathBuf {
        let Mount { drive, name } = &self.mount;
        std::env::home_dir()
            .filter(|home| home.starts_with(format!(r"{drive}\")))
            .unwrap_or_else(|| PathBuf::from(format!("{drive}{name}")))
    }

    /// Run one of our programs to its end, in the session.
    pub fn run(
        &self,
        settings: &Settings,
        program: &str,
        arguments: &[&str],
        seconds: u64,
    ) -> crate::process::Ran {
        crate::process::run(
            &self.app.join(program),
            arguments,
            std::process::Stdio::null(),
            &self.starts_in(),
            &self.session(settings),
            std::time::Duration::from_secs(seconds),
        )
    }

    /// What a program gets at any sign-in, and nothing of the terminal we were started in.
    pub fn plain() -> Environment {
        let mut plain: Environment = PLAIN
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
            .collect();
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        plain.insert(
            "PATH".into(),
            format!(
                r"{windows}\System32;{windows};{windows}\System32\Wbem;{windows}\System32\WindowsPowerShell\v1.0"
            ),
        );
        plain
    }

    /// Where the window manager takes requests, by the name that `XDG_RUNTIME_DIR` gives it.
    pub fn hypr_pipe(&self) -> String {
        let run = self.unix(&self.data.join("run"));
        format!(r"\\.\pipe\{run}/hypr/winmakase/.socket.sock")
    }

    /// What our programs get: Windows' own names, and Omarchy's session.
    pub fn session(&self, settings: &Settings) -> Environment {
        let mut all = Self::plain();
        let app = self.app.display().to_string();
        let slashed = app.replace('\\', "/");
        let home = self.unix(&self.home());
        let ours: Vec<String> = [
            "cmds",
            r"qs\bin",
            "hypr",
            "tools",
            r"git\usr\bin",
            r"omarchy\bin",
        ]
        .iter()
        .map(|folder| format!(r"{app}\{folder}"))
        .collect();
        let ours = format!("{};{}", ours.join(";"), all["PATH"]);
        let users = process::users_environment().unwrap_or_default();
        let users = users
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("PATH"));
        let path = path_of(&ours, users.map_or("", |(_, folders)| folders));
        let user = std::env::var("USERNAME").unwrap_or_default();
        for (name, value) in [
            ("PATH", path),
            ("HOME", home.clone()),
            ("USER", user),
            ("LANG", "en_US.UTF-8".into()),
            ("OMARCHY_PATH", self.unix(&self.app.join("omarchy"))),
            // Some keep their whole profile in Git. In Omarchy's folder, which is no checkout
            // here, `omarchy update dev` would take that one for Omarchy's and pull it.
            ("GIT_CEILING_DIRECTORIES", slashed.clone()),
            ("OMARCHY_STARTUP_NO_INTRO", "1".into()),
            ("XDG_RUNTIME_DIR", self.unix(&self.data.join("run"))),
            ("XDG_STATE_HOME", format!("{home}/.local/state")),
            ("XDG_CONFIG_HOME", format!("{home}/.config")),
            ("XDG_CACHE_HOME", self.unix(&self.data.join("cache"))),
            ("HYPRLAND_INSTANCE_SIGNATURE", "winmakase".into()),
            ("WAYLAND_DISPLAY", "wayland-1".into()),
            ("QS_DISABLE_FILE_WATCHER", "1".into()),
            ("QS_NO_RELOAD_POPUP", "1".into()),
            ("QML_IMPORT_PATH", format!("{slashed}/standins")),
            ("QS_BASH", format!("{slashed}/git/usr/bin/bash.exe")),
            ("MSYS", "winsymlinks:sys".into()),
            ("MSYS2_ARG_CONV_EXCL", "*".into()),
            ("MSYS_NO_PATHCONV", "1".into()),
            (
                "WINMAKASE_MOUNT",
                format!("{}{}", self.mount.drive, self.mount.name),
            ),
            // config.toml, which says which app does which job, is read from here.
            ("WINMAKASE_HOME", self.data.display().to_string()),
            (
                "WINMAKASE_THEME_APPS",
                u8::from(settings.theme_apps).to_string(),
            ),
            // For `omarchy-update`. PATH may lead to another program of this name.
            (
                "WINMAKASE_PROGRAM",
                self.app.join("winmakase.exe").display().to_string(),
            ),
        ] {
            all.insert(name.into(), value);
        }
        if settings.profile {
            all.insert("WINMAKASE_PROFILE".into(), "1".into());
        }
        // For `omarchy-restart-shell`, which starts the shell as the keeper does.
        if settings.full_logs {
            all.insert("WINMAKASE_FULL_LOGS".into(), "1".into());
        }
        all
    }
}

/// Our folders and Windows', then those of the user, for the programs that plugins and scripts
/// ask for by name. Ours come first, so no other bash or jq stands in for one of ours. Each folder
/// is in it once, and only with its whole path: bash takes an empty one for the folder it is in.
fn path_of(ours: &str, users: &str) -> String {
    let mut seen = BTreeSet::new();
    let folders = ours.split(';').chain(users.split(';'));
    let folders = folders.map(|folder| folder.trim().trim_matches('"'));
    let folders = folders.filter(|f| Path::new(f).is_absolute() && seen.insert(bare(f)));
    folders.collect::<Vec<_>>().join(";")
}

/// A folder in the one way that two spellings of it have in common.
fn bare(folder: &str) -> String {
    let folder = folder.replace('/', r"\").to_lowercase();
    folder.trim_end_matches('\\').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_folders_come_last_and_each_only_once() {
        let ours = r"C:\W\cmds;C:\W\git\usr\bin;C:\Windows\System32;C:\Windows";
        let users = r#"C:\Windows\system32\;c:/windows;;.;tools;%GONE%\bin;"C:\Program Files\Git\cmd";C:\Users\Pat\scoop\shims; C:\program files\git\cmd ;C:\w\CMDS;D:\"#;
        let all = [
            ours,
            r"C:\Program Files\Git\cmd",
            r"C:\Users\Pat\scoop\shims",
            r"D:\",
        ];
        assert_eq!(path_of(ours, users), all.join(";"));
        assert_eq!(path_of(ours, ""), ours);
    }

    #[test]
    fn only_a_drawn_background_gives_way_to_a_picture() {
        let root = std::env::temp_dir().join(format!("winmakase-pictures-{}", std::process::id()));
        let place = Place {
            app: root.join("app"),
            data: root.join("data"),
            mount: Mount::parse("C:/Users").unwrap(),
        };
        let current = place.home().join(r".local\state\omarchy\current");
        fs::create_dir_all(&current).unwrap();
        fs::write(current.join("theme.name"), "nord\n").unwrap();
        let shows = |target: &str| {
            let mut bytes = b"!<symlink>\xff\xfe".to_vec();
            bytes.extend(target.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            fs::write(current.join("background"), bytes).unwrap();
            place.has_pictures_now()
        };
        let drawn = "/Users/Pat/home/.local/state/omarchy/current/theme/backgrounds/nord.png";
        assert_eq!(shows(drawn), None);

        let theme = place.app.join(r"omarchy\themes\nord\backgrounds");
        fs::create_dir_all(&theme).unwrap();
        assert_eq!(shows(drawn), None);
        fs::write(theme.join("0-city-view.webp"), "").unwrap();
        assert_eq!(shows(drawn).as_deref(), Some("nord"));
        let stays = "/Users/Pat/home/.local/state/winmakase/backgrounds/nord.png";
        assert_eq!(shows(stays).as_deref(), Some("nord"));
        for theirs in [
            "/Users/Pat/home/.config/omarchy/backgrounds/nord/nord.png",
            &drawn.replace("nord.png", "0-city-view.webp"),
        ] {
            assert_eq!(shows(theirs), None, "{theirs}");
        }
        // A picture of the theme's own by that name isn't a drawn one.
        fs::write(theme.join("nord.png"), "").unwrap();
        assert_eq!(shows(drawn), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_session_has_the_path_of_a_new_sign_in_behind_ours() {
        let place = Place {
            app: r"C:\Users\Pat\p".into(),
            data: r"C:\Users\Pat\d".into(),
            mount: Mount::parse("C:/Users").unwrap(),
        };
        let session = place.session(&Settings::default());
        let folders: Vec<&str> = session["PATH"].split(';').collect();
        assert_eq!(folders[0], r"C:\Users\Pat\p\cmds");
        let at = |what: &str| folders.iter().position(|f| bare(f) == bare(what));
        let users = process::users_environment().unwrap();
        let (_, users) = users
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
            .unwrap();
        for folder in users.split(';').filter(|f| Path::new(f).is_absolute()) {
            assert!(at(folder).is_some_and(|place| place > 5), "{folder}");
        }
    }

    fn at(app: &str, data: &str) -> Result<Mount, String> {
        mount(Path::new(app), Path::new(data))
    }

    #[test]
    fn the_mount_is_the_first_folder_wherever_the_profile_is() {
        for (app, data, drive, name) in [
            (r"C:\Users\Pat\p", r"C:\Users\Pat\d", "C:", "/Users"),
            (r"D:\Profiles\p", r"D:\profiles\d", "D:", "/Profiles"),
        ] {
            let found = at(app, data).unwrap();
            assert_eq!((&*found.drive, &*found.name), (drive, name));
        }
    }

    #[test]
    fn programs_start_in_the_users_folder_and_on_our_drive() {
        let home = std::env::home_dir().unwrap();
        let own = home.to_string_lossy()[..2].to_owned();
        for (drive, there) in [(&*own, home), ("Q:", PathBuf::from(r"Q:\Pat"))] {
            let [app, data] = ["p", "d"].map(|last| PathBuf::from(format!(r"{drive}\Pat\{last}")));
            let mount = mount(&app, &data).unwrap();
            assert_eq!(Place { app, data, mount }.starts_in(), there);
        }
    }

    #[test]
    fn only_a_new_empty_or_marked_folder_becomes_ours() {
        let folder = std::env::temp_dir().join(format!("winmakase-claim-{}", std::process::id()));
        let logs = folder.join("logs");
        fs::create_dir_all(&logs).unwrap();
        assert!(claim(&folder).is_err() && !folder.join(MARK).exists());
        // A file of that name alone says nothing.
        fs::write(folder.join(MARK), "something else").unwrap();
        assert!(claim(&folder).is_err());
        fs::remove_file(folder.join(MARK)).unwrap();
        fs::remove_dir(&logs).unwrap();
        claim(&folder).unwrap();
        fs::create_dir(&logs).unwrap();
        claim(&folder).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        claim(&folder).unwrap();
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_place_that_cannot_work_is_refused() {
        for (app, data) in [
            (r"C:\Users\Pat\p", r"D:\Users\Pat\d"),
            (r"C:\Apps\p", r"C:\Users\Pat\d"),
            (r"C:\Winmakase", r"C:\Winmakase"),
            (r"C:\tmp\p", r"C:\tmp\d"),
            (r"C:\t\p", r"C:\t\d"),
            (r"C:\Users\a;b\p", r"C:\Users\a;b\d"),
            (r"D:\My Profiles\p", r"D:\My Profiles\d"),
        ] {
            assert!(at(app, data).is_err(), "{app}");
        }
        assert!(at(r"C:\Users\O'Brien\p", r"C:\Users\O'Brien\d").is_ok());
    }
}
