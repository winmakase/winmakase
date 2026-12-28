//! Themes and plugins as files: the program itself, run in a made-up home without a shell.
//! What needs a screen, keys or the shell is in the Sandbox's scenarios.

use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::os::windows::io::FromRawHandle as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The shell's pipe is named after one.
#[path = "../src/md5.rs"]
mod md5;

const MARK: &str = "-- the author's own";

/// Git's own, which runs Omarchy's check of a plugin.
fn bash() -> PathBuf {
    let output = winmakase_start::quiet("git").arg("--exec-path").output();
    let path = PathBuf::from(String::from_utf8(output.unwrap().stdout).unwrap().trim());
    let mut above = path.ancestors().map(|root| root.join("usr/bin/bash.exe"));
    above.find(|bash| bash.is_file()).unwrap()
}

struct Home(PathBuf);

struct Said {
    code: i32,
    text: String,
}

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("winmakase-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for folder in [
            "home/.config/omarchy/themes",
            "run",
            "omarchy/shell",
            "omarchy/bin",
            "repos",
        ] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        fs::write(dir.join("omarchy/shell/shell.qml"), "").unwrap();
        for command in [
            "theme-set",
            "theme-install",
            "theme-update",
            "plugin-add",
            "plugin-update",
        ] {
            fs::write(
                dir.join("omarchy/bin").join(format!("omarchy-{command}")),
                "",
            )
            .unwrap();
        }
        // Omarchy's own takes any manifest here. What ours looks at itself is what is tried.
        fs::write(
            dir.join("omarchy/bin/omarchy-plugin-validate"),
            "#!/bin/bash\n",
        )
        .unwrap();
        Self(dir)
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn theme(&self, name: &str) -> PathBuf {
        self.at("home/.config/omarchy/themes").join(name)
    }

    /// `omarchy <words>`. Nothing of the session that this test may run in is passed on, so
    /// no shell hears of it.
    fn omarchy(&self, words: &str) -> Said {
        self.omarchy_by(Path::new(env!("CARGO_BIN_EXE_winmakase-omarchy")), words)
    }

    fn omarchy_by(&self, program: &Path, words: &str) -> Said {
        self.run(program, words.split(' '))
    }

    fn run<'a>(&self, program: &Path, words: impl Iterator<Item = &'a str>) -> Said {
        let mut command = winmakase_start::quiet(program);
        command.arg("omarchy").args(words).env_clear();
        for name in [
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "LOCALAPPDATA",
            "PATH",
        ] {
            command.envs(std::env::var_os(name).map(|value| (name, value)));
        }
        let output = command
            .env("HOME", self.at("home"))
            .env("OMARCHY_PATH", self.at("omarchy"))
            .env("XDG_RUNTIME_DIR", self.at("run"))
            .env("WAYLAND_DISPLAY", "made-up")
            .env("QS_BASH", bash())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].map(|text| String::from_utf8(text).unwrap());
        Said {
            code: output.status.code().unwrap(),
            text: text.concat(),
        }
    }

    /// A new commit with these files, and the repository's address.
    fn commit(&self, name: &str, files: &[(&str, &str)]) -> String {
        let folder = self.at("repos").join(name);
        write(&folder, files);
        let git = |args: &[&str]| {
            let mut git = winmakase_start::quiet("git");
            git.arg("-C").arg(&folder).args(args);
            assert!(git.status().unwrap().success(), "{args:?}");
        };
        if !folder.join(".git").exists() {
            git(&["init", "--quiet"]);
        }
        git(&["add", "--all"]);
        let who = ["-c", "user.name=T", "-c", "user.email=noreply@example.org"];
        git(&[&who[..], &["commit", "--quiet", "-m", "x"]].concat());
        format!("file:///{}", folder.to_string_lossy().replace('\\', "/"))
    }

    /// Set a theme. What was said, and which files of the author's that can run are used.
    fn put_on(&self, name: &str) -> (Said, Vec<&'static str>) {
        let said = self.omarchy(&format!("theme set {name}"));
        let state = self.at("home/.local/state/omarchy/current");
        assert_eq!(said.code, 0, "{}", said.text);
        let current = fs::read_to_string(state.join("theme.name")).unwrap();
        assert_eq!(current.trim(), name, "{}", said.text);
        let same = |file: &str| {
            fs::read(state.join("theme").join(file)).unwrap()
                == fs::read(self.theme(name).join(file)).unwrap()
        };
        assert!(same("colors.toml") && same("backgrounds/sea.png"), "{name}");
        (said, self.used())
    }

    fn used(&self) -> Vec<&'static str> {
        let theme = self.at("home/.local/state/omarchy/current/theme");
        ["hyprland.lua", "alacritty.toml", "extra.lua"]
            .into_iter()
            .filter(|file| fs::read_to_string(theme.join(file)).is_ok_and(|t| t.contains(MARK)))
            .collect()
    }

    fn is_only_data(&self, way: &str, name: &str) {
        let lua = fs::read_to_string(self.theme(name).join("hyprland.lua")).unwrap();
        assert!(lua.contains(MARK), "{way}: nothing to leave out");
        let (said, used) = self.put_on(name);
        assert!(used.is_empty(), "{way}: {used:?} {}", said.text);
        for word in [
            "hyprland.lua",
            "alacritty.toml",
            &format!("omarchy theme trust {name}"),
        ] {
            assert!(said.text.contains(word), "{way}: {word} in {}", said.text);
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(folder: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn colors(background: &str) -> String {
    let named = [
        "accent",
        "cursor",
        "foreground",
        "selection_foreground",
        "selection_background",
    ];
    let numbered = (0..16).map(|number| format!("color{number}"));
    let all = named.into_iter().map(str::to_owned).chain(numbered);
    all.map(|name| format!("{name} = \"#f0c040\"\n"))
        .chain([format!("background = \"{background}\"\n")])
        .collect()
}

fn commit_theme(home: &Home, name: &str) -> String {
    let files = [
        ("colors.toml", &*colors("#102040")),
        ("hyprland.lua", MARK),
        ("alacritty.toml", MARK),
        ("backgrounds/sea.png", "a picture"),
        ("README.md", "made up"),
    ];
    home.commit(name, &files)
}

/// A title, a file's name or an app's can have anything in it. Windows' own names for half the
/// programs in a start menu have a braced number, and bash takes the braces off a word that is
/// not quoted. The folder has a name that a user's can have.
#[test]
fn a_script_gets_every_word_as_it_is() {
    let home = Home::new("o'words");
    let script = "#!/bin/bash\nprintf '<%s>' \"$@\"\n";
    fs::write(home.at("omarchy/bin/omarchy-dock"), script).unwrap();
    #[rustfmt::skip]
    let words = [
        r"{6D80-1}\Git\bash.exe", "{a,b}", "*", "?", "[a-z]*", "~", "@Cargo.toml", "two words", "",
        "it's", r#"say "hi""#, r#"\"x"#, r#"a\\"b c"#, r"C:\two words\", r"\\server\share\", r"\",
        "$HOME", "$(echo no)", "`echo no`", "a;b", "a&b|c", ">x", "#x", "!x", "%PATH%", "^", "(x)",
        "one\ntwo", "\ttab", "caf\u{e9} \u{4eac}",
    ];
    let program = Path::new(env!("CARGO_BIN_EXE_winmakase-omarchy"));
    let said = home.run(program, ["dock", "not-ours"].into_iter().chain(words));
    let back: Vec<&str> = said.text.split_terminator('>').collect();
    assert_eq!(
        said.text,
        format!("<not-ours><{}>", words.join("><")),
        "{back:#?}"
    );
}

#[test]
fn the_dock_keeps_a_program_by_its_whole_name() {
    let home = Home::new("pins");
    fs::write(home.at("omarchy/bin/omarchy-dock"), "").unwrap();
    write(&home.at("omarchy/config/omarchy"), &[("shell.json", "{}")]);

    let said = home.omarchy(r"dock pinned A.{59E0-1}.desktop b {6D80-1}\Git\bash.exe b.desktop");
    assert_eq!((said.code, &*said.text), (0, ""));
    let said = home.omarchy("dock pinned");
    let pins = ["A.{59E0-1}", "b", r"{6D80-1}\Git\bash.exe"];
    assert_eq!(said.text.lines().collect::<Vec<_>>(), pins);
}

#[test]
fn a_theme_is_data_until_the_user_says_that_they_trust_it() {
    let home = Home::new("trust");
    let address = commit_theme(&home, "omarchy-blue-theme");
    let said = home.omarchy(&format!("theme install {address}"));
    assert_eq!(said.code, 0, "{}", said.text);
    assert!(home.used().is_empty(), "{}", said.text);
    // The three ordinary ways past a record that goes by the name of the folder.
    copy(&home.theme("blue"), &home.theme("copied"));
    home.is_only_data("copied", "copied");
    copy(
        &home.at("repos/omarchy-blue-theme"),
        &home.theme("unpacked"),
    );
    fs::remove_dir_all(home.theme("unpacked/.git")).unwrap();
    home.is_only_data("unpacked", "unpacked");
    fs::remove_dir_all(home.at("home/.local/state/winmakase")).unwrap();
    home.is_only_data("back from a backup", "blue");
    fs::rename(home.theme("blue"), home.theme("mine")).unwrap();
    home.is_only_data("renamed", "mine");

    // One that is known to be from a repository can't be trusted, and that is how it came.
    let said = home.omarchy(&format!("theme install {address}"));
    assert_eq!(said.code, 0, "{}", said.text);
    let said = home.omarchy("theme trust blue --yes");
    assert!(
        said.code == 1 && said.text.contains("is from a git repo"),
        "{}",
        said.text
    );

    // Without an answer nothing is agreed to.
    let said = home.omarchy("theme trust mine");
    assert!(
        said.code == 1 && said.text.contains("  hyprland.lua"),
        "{}",
        said.text
    );
    assert!(!said.text.contains("  colors.toml"), "{}", said.text);
    assert!(home.put_on("mine").1.is_empty());

    let both = ["hyprland.lua", "alacritty.toml"];
    let trust = || {
        let said = home.omarchy("theme trust mine --yes");
        assert_eq!((said.code, &*home.used()), (0, &both[..]), "{}", said.text);
    };
    trust();
    write(&home.theme("mine"), &[("colors.toml", &colors("#204010"))]);
    assert_eq!(home.put_on("mine").1, both, "its colours ask for nothing");

    for (file, text) in [
        ("hyprland.lua", "-- the author's own, and more"),
        ("extra.lua", MARK),
    ] {
        write(&home.theme("mine"), &[(file, text)]);
        let (said, used) = home.put_on("mine");
        assert!(used.is_empty(), "{used:?}");
        assert!(
            said.text.contains(&format!("{file} changed since")),
            "{}",
            said.text
        );
        if file == "extra.lua" {
            fs::remove_file(home.theme("mine").join(file)).unwrap();
            assert_eq!(home.put_on("mine").1, both, "as it was agreed to");
        } else {
            trust();
        }
    }
    let said = home.omarchy("theme trust --forget mine");
    assert!(said.code == 0 && home.used().is_empty(), "{}", said.text);
}

#[test]
fn an_update_of_a_theme_comes_in_whole_or_not_at_all() {
    let home = Home::new("theme-update");
    let address = commit_theme(&home, "omarchy-blue-theme");
    assert_eq!(home.omarchy(&format!("theme install {address}")).code, 0);
    let used = || {
        let theme = home.at("home/.local/state/omarchy/current/theme");
        fs::read_to_string(theme.join("colors.toml")).unwrap()
    };
    let said = home.omarchy("theme update");
    assert!(
        said.code == 0 && said.text.contains("blue is up to date"),
        "{}",
        said.text
    );

    home.commit("omarchy-blue-theme", &[("colors.toml", &colors("#401010"))]);
    let said = home.omarchy("theme update");
    assert!(
        said.code == 0 && used().contains("#401010"),
        "{}",
        said.text
    );

    home.commit(
        "omarchy-blue-theme",
        &[("colors.toml", "accent = \"#ffffff\"")],
    );
    let said = home.omarchy("theme update");
    assert!(
        said.code == 1 && said.text.contains("is not a theme"),
        "{}",
        said.text
    );
    assert!(used().contains("#401010"));

    let own = home.theme("blue").join("colors.toml");
    fs::write(&own, fs::read_to_string(&own).unwrap() + "# mine\n").unwrap();
    home.commit("omarchy-blue-theme", &[("colors.toml", &colors("#104010"))]);
    let said = home.omarchy("theme update");
    assert!(
        fs::read_to_string(&own).unwrap().ends_with("# mine\n"),
        "{}",
        said.text
    );
}

fn manifest(id: &str, version: &str) -> String {
    format!(
        r#"{{"schemaVersion": 1, "id": "{id}", "name": "One", "version": "{version}",
        "author": "t", "description": "made up", "kinds": ["bar-widget"],
        "entryPoints": {{"barWidget": "Main.qml"}}}}"#
    )
}

/// A shell that says which plugins there are for as long as the old one lies there, and then is
/// too busy to answer anybody.
fn busy_shell(home: &Home, old: (PathBuf, String), list: &str) {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};

    let posix = |path: &str| winmakase_paths::to_posix(&home.at(path).to_string_lossy());
    let id = md5::hex(format!("{}/shell\nmade-up", posix("omarchy")).as_bytes());
    let name = format!(
        r"\\.\pipe\{}/omarchy-shell-{}.sock",
        posix("run"),
        &id[..16]
    );
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let answer = format!("OK\u{1f}{list}\u{1e}");
    let open = move || {
        // SAFETY: the name ends in a zero, and there are no rights to pass on.
        let pipe = unsafe {
            let null = std::ptr::null();
            CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, 0, 8, 4096, 4096, 0, null)
        };
        assert_ne!(pipe, INVALID_HANDLE_VALUE);
        // SAFETY: just opened, and nobody else's.
        unsafe { File::from_raw_handle(pipe) }
    };
    let mut next = open();
    std::thread::spawn(move || {
        let mut waiting = Vec::new();
        loop {
            use std::os::windows::io::AsRawHandle as _;
            // SAFETY: the pipe is open, and nothing else is asked of it meanwhile.
            unsafe { ConnectNamedPipe(next.as_raw_handle(), std::ptr::null_mut()) };
            let mut pipe = std::mem::replace(&mut next, open());
            let mut asked = [0; 4096];
            // Somebody who only looks whether it is there asks nothing.
            let many = pipe.read(&mut asked).unwrap_or(0);
            let asks = String::from_utf8_lossy(&asked[..many]).contains("listPlugins");
            if asks && fs::read_to_string(&old.0).is_ok_and(|now| now == old.1) {
                let _ = pipe.write_all(answer.as_bytes());
            }
            waiting.push(pipe);
        }
    });
}

/// On a PC with three monitors the shell stood still for 3.8 s right after the keeper had
/// said that it is back (26 December 2026, 07:30:58), and an update that had gone well was
/// told as one that had not.
#[test]
fn a_shell_that_is_busy_after_an_update_has_come_back_with_it() {
    let home = Home::new("busy");
    let commit = |version: &str| {
        let manifest = manifest("acme.one", version);
        let files = [("manifest.json", &*manifest), ("Main.qml", "Item {}")];
        home.commit("one", &files)
    };
    home.omarchy(&format!("plugin add {} --yes", commit("1.0.0")));
    let there = home.at("home/.config/omarchy/plugins/acme.one/manifest.json");
    assert!(there.is_file());
    let on = r#"{"version": 1, "bar": {"layout": {"left": [{"id": "acme.one"}]}}}"#;
    fs::write(home.at("home/.config/omarchy/shell.json"), on).unwrap();

    // The commands as they are installed, and a keeper that has a new shell at once: this
    // program itself, which has no test of the name it is asked for and ends well.
    let (ours, keeper) = (home.at("app/cmds"), home.at("app/winmakase-session.exe"));
    fs::create_dir_all(&ours).unwrap();
    let ours = ours.join("winmakase-omarchy.exe");
    fs::copy(env!("CARGO_BIN_EXE_winmakase-omarchy"), &ours).unwrap();
    fs::copy(std::env::current_exe().unwrap(), keeper).unwrap();
    busy_shell(
        &home,
        (there.clone(), manifest("acme.one", "1.0.0")),
        r#"[{"id": "acme.one", "name": "One", "enabled": true, "canDisable": true, "firstParty": false}]"#,
    );

    commit("1.0.1");
    let said = home.omarchy_by(&ours, "plugin update acme.one --yes");
    assert_eq!(
        fs::read_to_string(&there).unwrap(),
        manifest("acme.one", "1.0.1")
    );
    let words = "Updated acme.one; the shell was restarted to load it.";
    assert!(
        said.code == 0 && said.text.contains(words),
        "{} {}",
        said.code,
        said.text
    );
}

#[test]
fn an_update_of_a_plugin_keeps_its_name() {
    let home = Home::new("plugin-update");
    let commit = |id: &str, version: &str| {
        home.commit(
            "one",
            &[
                ("manifest.json", &manifest(id, version)),
                ("Main.qml", "Item {}"),
            ],
        )
    };
    let address = commit("acme.one", "1.0.0");
    let said = home.omarchy(&format!("plugin add {address} --yes"));
    let there = home.at("home/.config/omarchy/plugins/acme.one/manifest.json");
    // Without a shell to tell of it that ends in an error, as Omarchy's does.
    assert!(there.is_file(), "{}", said.text);

    commit("acme.two", "1.0.1");
    let said = home.omarchy("plugin update acme.one --yes");
    assert!(
        said.code == 1 && said.text.contains("calls itself 'acme.two'"),
        "{}",
        said.text
    );
    assert_eq!(
        fs::read_to_string(&there).unwrap(),
        manifest("acme.one", "1.0.0")
    );

    commit("acme.one", "1.0.2");
    let said = home.omarchy("plugin update acme.one --yes");
    assert_eq!(said.code, 0, "{}", said.text);
    assert_eq!(
        fs::read_to_string(&there).unwrap(),
        manifest("acme.one", "1.0.2")
    );
}
