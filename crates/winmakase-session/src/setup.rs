//! What an installer calls once the files are in place, and what undoes it.
//!
//! Everything done outside the two folders is written down first, in
//! `state\setup.json`. Removing goes through that backwards, and takes away only
//! what is still as we left it. The program folder itself belongs to whoever put it
//! there: the installer, scoop, or a person with a zip.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::command::{self, OMARCHY, Stopped};
use crate::desk::{self, Screen};
use crate::place::{CHOSEN, MARK, Place, claim};
use crate::process;
use crate::record::{Record, lock, read, save};
use crate::registry::{self, FONTS, RUN, RUN_ONCE};
use crate::say;
use crate::session::{STAND_IN, Session};
use crate::settings::{Settings, Theirs};
use crate::{
    aside, autostart, banners, check, clipboard, files, git, message, rights, shortcut, task,
    taskbar, weather,
};

/// The `winmakase` that ran "remove", and couldn't delete itself.
const OLD: &str = "old program";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Thing {
    Font {
        file: PathBuf,
        name: String,
        hash: String,
    },
    Shortcut {
        file: PathBuf,
    },
    /// `winmakase` or `omarchy` in this user's PATH. It hands on to the version that is set up.
    Launcher {
        file: PathBuf,
    },
    /// A folder in this user's PATH.
    Path {
        folder: String,
    },
    /// Something in our data folder. In one of `yours` is what a person has made.
    Data {
        path: PathBuf,
        yours: bool,
    },
    /// A version that `winmakase update` has unpacked.
    Version {
        folder: PathBuf,
    },
    /// Something that a newer version knows about.
    #[serde(untagged)]
    Later(serde_json::Value),
}

/// The parts of Windows we touch, as somebody could compare them by hand.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Look {
    screens: Vec<Screen>,
    taskbar: u32,
    fonts: Vec<String>,
    run: Vec<String>,
    path: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct List {
    version: String,
    app: PathBuf,
    /// The version before this one, to go back to.
    previous: Option<Version>,
    done: String,
    /// What installed it, for the way to the next version.
    by: Option<String>,
    before: Look,
    things: Vec<Thing>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Version {
    version: String,
    app: PathBuf,
    by: Option<String>,
}

impl List {
    /// This version is the one that is set up from now on. Whoever runs setup once more by
    /// hand, or goes back, doesn't say what had installed it, so that stays as it was.
    fn turn_to(&mut self, version: &str, app: &Path, by: Option<String>) {
        if self.app != app {
            let before = self.previous.take().filter(|old| old.app == app);
            if !self.app.as_os_str().is_empty() {
                self.previous = Some(Version {
                    version: self.version.clone(),
                    app: self.app.clone(),
                    by: self.by.clone(),
                });
            }
            self.by = before.and_then(|old| old.by);
        }
        if by.is_some() {
            self.by = by;
        }
        self.version = version.into();
        self.app = app.into();
    }
}

impl Look {
    fn now() -> Self {
        let mut run = registry::names(RUN);
        run.extend(registry::names(RUN_ONCE));
        run.extend(task::state().and_then(|_| task::name().ok()));
        // Our own, for a file that is still in use. It goes with that.
        run.retain(|name| !name.starts_with(&at_sign_in(OLD)));
        Self {
            screens: desk::screens(),
            taskbar: taskbar::get_state().unwrap_or_default(),
            fonts: registry::names(FONTS),
            run,
            path: registry::path().map_or_else(|why| why, |(path, _)| path),
        }
    }

    /// One line for each part, as it was or not.
    fn compare(&self, before: &Self) -> Vec<(bool, String)> {
        let more = |now: &[String], then: &[String]| {
            let of = |a: &[String], b: &[String]| -> Vec<String> {
                a.iter().filter(|name| !b.contains(name)).cloned().collect()
            };
            let (new, gone) = (of(now, then), of(then, now));
            match (new.is_empty(), gone.is_empty()) {
                (true, true) => None,
                _ => Some(format!(
                    "new: {}; gone: {}",
                    new.join(", "),
                    gone.join(", ")
                )),
            }
        };
        let line = |what: &str, changed: Option<String>| match changed {
            None => (true, format!("{what}: as before")),
            Some(how) => (false, format!("{what}: {how}")),
        };
        let edges = desk::more_reserved(&self.screens, &before.screens);
        vec![
            line(
                "space at the edges of the screens",
                edges.then(|| {
                    let (now, then) = (&self.screens, &before.screens);
                    format!("{}, before {}", desk::say_edges(now), desk::say_edges(then))
                }),
            ),
            line(
                "Windows taskbar",
                (self.taskbar != before.taskbar)
                    .then(|| format!("setting {}, before {}", self.taskbar, before.taskbar)),
            ),
            line("this user's fonts", more(&self.fonts, &before.fonts)),
            line(
                "programs that start at sign-in",
                more(&self.run, &before.run),
            ),
            line(
                "this user's PATH",
                (self.path != before.path)
                    .then(|| format!("{}\n        before: {}", self.path, before.path)),
            ),
        ]
    }
}

fn list_file(place: &Place) -> PathBuf {
    place.state("setup.json")
}

struct Setup {
    place: Place,
    list: List,
}

/// All that we make in the data folder, but for the PATH's folder, and whether a
/// person's own work may be in it.
/// What a person copied and was told by other programs goes even when their settings stay.
const DATA: [(&str, bool); 14] = [
    ("state", false),
    ("home", true),
    (clipboard::KEPT[0], false),
    (clipboard::KEPT[1], false),
    (clipboard::KEPT[2], false),
    (clipboard::KEPT[3], false),
    // The profile logs, and the one of the commands.
    (r"home\.local\state\winmakase\logs", false),
    (aside::ASIDE, true),
    ("config.toml", true),
    ("session.toml", false),
    ("cache", false),
    ("run", false),
    ("logs", false),
    ("report", false),
];

/// Which of `desk::FONTS` a file is part of.
fn family_of(font: &Path) -> Option<usize> {
    let name = font.file_name()?.to_string_lossy().to_lowercase();
    desk::FONTS
        .iter()
        .position(|font| name.starts_with(font.files))
}

impl Setup {
    /// Write it down, then do it. What is written down and was never done is simply
    /// not there when it is taken away.
    fn put(&mut self, thing: Thing) -> Result<(), String> {
        if !self.list.things.contains(&thing) {
            self.list.things.push(thing);
        }
        save(&self.list, &list_file(&self.place))
    }

    fn fonts(&mut self) -> Result<(), String> {
        let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
        let to = PathBuf::from(local).join(r"Microsoft\Windows\Fonts");
        let from = self.place.app.join("fonts");
        let mut files: Vec<PathBuf> = fs::read_dir(&from)
            .map_err(|error| format!("{}: {error}", from.display()))?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|file| family_of(file).is_some())
            .collect();
        files.sort();
        // Another program can have one loaded that is gone after the next sign-in. So this asks
        // what Windows loads each time, and before the first one goes in.
        let known = registry::font_files();
        let lasts = |file: &PathBuf| {
            let name = file.file_name().unwrap_or_default();
            known.iter().any(|known| name.eq_ignore_ascii_case(known))
        };
        let there = desk::FONTS.iter().enumerate().map(|(at, font)| {
            let mut of_it = files.iter().filter(|file| family_of(file) == Some(at));
            (font.family, of_it.all(lasts))
        });
        for (family, there) in there {
            println!(
                "  {}",
                if there {
                    format!("the font {family} is there already")
                } else {
                    format!("put in the font {family}, for you only")
                }
            );
        }
        for file in files {
            let name = file.file_name().unwrap_or_default().to_owned();
            let target = to.join(&name);
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            let kind = file.extension().unwrap_or_default();
            let kind = if kind.eq_ignore_ascii_case("otf") {
                "OpenType"
            } else {
                "TrueType"
            };
            let title = format!("{stem} ({kind})");
            // Removed a moment ago, and waiting for the next sign-in to be deleted.
            let going = registry::text(RUN_ONCE, &at_sign_in(&title)).is_some();
            registry::remove(RUN_ONCE, &at_sign_in(&title));
            if !going && (lasts(&file) || target.exists()) {
                continue;
            }
            let failed = |error: io::Error| format!("{}: {error}", target.display());
            let bytes = fs::read(&file).map_err(failed)?;
            self.put(Thing::Font {
                file: target.clone(),
                name: title.clone(),
                hash: files::sha256(&bytes),
            })?;
            fs::create_dir_all(&to).map_err(failed)?;
            if fs::read(&target).ok().as_ref() != Some(&bytes) {
                fs::write(&target, bytes).map_err(failed)?;
            }
            registry::set(FONTS, &title, &target.to_string_lossy())?;
            desk::add_font(&target);
        }
        desk::announce_fonts();
        Ok(())
    }

    fn menu(&mut self) -> Result<(), String> {
        let folder = shortcut::menu()?.join(crate::NAME);
        let program = self.place.app.join("winmakase-session.exe");
        for (name, argument, about) in [
            ("Start Winmakase", "open", "Start the Winmakase desktop"),
            (
                "Stop Winmakase",
                "stop",
                "Stop it, and have the ordinary desktop back",
            ),
        ] {
            let file = folder.join(format!("{name}.lnk"));
            self.put(Thing::Shortcut { file: file.clone() })?;
            shortcut::make(&file, &program, argument, about)?;
        }
        println!("  Start Winmakase and Stop Winmakase are in the Start menu");
        Ok(())
    }

    /// One small folder with one program in it, the same for every version. Nothing
    /// below the programs' own folder may be in there: our commands have names like
    /// sudo and python, and are not for the user's own terminals. The one exception is
    /// `omarchy`, which the page of every theme and plugin has people type.
    fn path(&mut self, wanted: bool) -> Result<(), String> {
        let folder = self.place.data.join("bin");
        if !wanted {
            let ours = |thing: &Thing| matches!(thing, Thing::Launcher { .. } | Thing::Path { .. });
            while let Some(at) = self.list.things.iter().rposition(ours) {
                undo(&self.list.things[at])?;
                self.list.things.remove(at);
            }
            return save(&self.list, &list_file(&self.place));
        }
        let from = self.place.app.join(r"launcher\winmakase.exe");
        let bytes = fs::read(&from).map_err(|error| format!("{}: {error}", from.display()))?;
        let has_omarchy = self.place.app.join(OMARCHY).exists();
        let names = [("winmakase", true), ("omarchy", has_omarchy)];
        let names: Vec<&str> = names
            .into_iter()
            .filter_map(|(name, there)| there.then_some(name))
            .collect();
        for name in &names {
            let file = folder.join(format!("{name}.exe"));
            let failed = |error: io::Error| format!("{}: {error}", file.display());
            self.put(Thing::Launcher { file: file.clone() })?;
            if fs::read(&file).ok().as_ref() != Some(&bytes) {
                fs::create_dir_all(&folder).map_err(failed)?;
                delete_program(&file)?;
                fs::write(&file, &bytes).map_err(failed)?;
            }
        }
        let names = names.join(" and ");
        let folder = folder.display().to_string();
        if let Err(why) = registry::path() {
            println!("  your PATH can't be read ({why}), so it was left alone.");
            println!("  To have {names} in every terminal, add this folder to it yourself:");
            println!("{folder}");
            return Ok(());
        }
        self.put(Thing::Path {
            folder: folder.clone(),
        })?;
        registry::change_path(&folder, true)?;
        println!("  every new terminal knows {names}");
        Ok(())
    }
}

pub struct Options {
    /// Where the settings go, when not in the usual place. scoop has one of its own.
    pub data: Option<PathBuf>,
    /// Whether terminals should find `winmakase`. scoop sees to that itself.
    pub path: bool,
    /// Omarchy has both on. False turns one off, and true leaves it as it is.
    pub clipboard: bool,
    pub weather: bool,
    /// Hides Windows' own notification banners. False has them stay, and true leaves the setting as it is.
    pub banners: bool,
    /// What installs it, one of [`BY`], when that wasn't somebody with a zip.
    pub by: Option<String>,
}

pub const BY: [&str; 3] = ["installer", "winget", "scoop"];

/// What installed this version, or nothing for a zip.
pub fn came_by(place: &Place) -> Option<String> {
    let list: List = read(&list_file(place)).ok()??;
    list.by.filter(|_| process::is_same(&list.app, &place.app))
}

pub fn setup(options: Options) -> Result<(), String> {
    check::windows_is_supported()?;
    let git = git::for_setup(&Place::app_here()?)?;
    if let Some(data) = options.data {
        let data = std::path::absolute(&data).map_err(|e| format!("{}: {e}", data.display()))?;
        Place::choose_data(&data)?;
    }
    let place = Place::here()?;
    claim(&place.data)?;
    println!(
        "Setting up Winmakase {}, in {}",
        crate::label(),
        place.app.display()
    );
    aside::keep_to_ourselves(&place)?;
    let file = list_file(&place);
    let _held = lock(&place.state("setup-lock"), Duration::from_secs(30))
        .ok_or("another setup is at work")?;
    let mut list: List = read(&file)?.unwrap_or_else(|| List {
        before: Look::now(),
        ..List::default()
    });
    list.turn_to(&crate::label(), &place.app, options.by);
    list.done = String::new();
    save(&list, &file)?;

    Settings::write_first(&place.data)?;
    if !options.banners {
        Settings::change(&place.data, "banners", Theirs::Leave.word())?;
    }
    let settings = Settings::read(&place.data)?;
    lay_out_commands(&place, &settings)
        .map_err(|why| format!("Omarchy's commands could not be laid out: {why}"))?;
    if let Some(git) = git {
        git.copy(&place, &settings)?;
    }
    place.lay_out(&settings)?;
    // Some hundred files. The first start would write them otherwise, with no desktop meanwhile.
    // It still does when this fails, and says why.
    place.run(
        &settings,
        r"cmds\winmakase-omarchy.exe",
        &["lay-out-git"],
        120,
    );
    // The same goes for these.
    place.compile(&settings);
    if !options.clipboard {
        clipboard::turn(&place, false)?;
    }
    if !options.weather {
        weather::turn(&place, false)?;
    }
    println!("  settings and themes are in {}", place.data.display());
    println!("  {}", clipboard::about(&place));
    println!("  {}", weather::about(&place));

    let mut setup = Setup { place, list };
    for (name, yours) in DATA {
        let path = setup.place.data.join(name);
        setup.put(Thing::Data { path, yours })?;
    }
    setup.fonts()?;
    setup.menu()?;
    setup.path(options.path)?;
    autostart::repoint(&setup.place)?;
    match (taskbar::covers_the_dock(settings.taskbar), settings.taskbar) {
        (Some(why), _) => println!("  note: {why}"),
        (None, Theirs::Leave) => println!(
            "  the Windows taskbar stays, with Omarchy's dock above it. To hide it while Winmakase runs: winmakase taskbar hide"
        ),
        (None, Theirs::Hide) => println!(
            "  the Windows taskbar hides while Winmakase runs. To keep it: winmakase taskbar leave"
        ),
    }
    println!(
        "  {}. To change that: winmakase banners {}",
        banners::about(settings.banners),
        match settings.banners {
            Theirs::Leave => Theirs::Hide.word(),
            Theirs::Hide => Theirs::Leave.word(),
        }
    );
    println!(
        "  its main key, which Omarchy calls Super, is the Windows key. By itself it opens your apps, and Ctrl+Esc opens Start"
    );
    if settings.profile {
        println!(
            "  Winmakase writes down which key bindings you press, which programs they start and how long that takes. No window titles, nothing you type, and nothing is sent. It is in {}, 2 MB a file, for 14 days and at most 256 MB for each of our programs. To turn it off, write profile = false in {}",
            setup
                .place
                .home()
                .join(r".local\state\winmakase\logs")
                .display(),
            setup.place.data.join("session.toml").display()
        );
    }
    setup.list.done = say::now();
    save(&setup.list, &file)?;
    println!("Done. Start it with winmakase start, or from the Start menu.");
    if let Some(old) = previous(&setup.place) {
        println!(
            "Winmakase {} is still in {}. Once this version has run, you can delete that folder.",
            old.version,
            old.app.display()
        );
    }
    Ok(())
}

/// Which version is set up in this data folder. The `winmakase` in the PATH asks.
pub fn current(data: &Path) -> Result<PathBuf, String> {
    let list: Option<List> = read(&data.join(r"state\setup.json"))?;
    match list {
        Some(list) if list.app.join("winmakase.exe").exists() => Ok(list.app),
        Some(list) => Err(format!("Winmakase is no longer in {}", list.app.display())),
        None => Err("Winmakase is not set up".into()),
    }
}

/// Only when replacing the file or one of its links. A stop or handover
/// leaves the notice alone. Watch the exact process with query rights only.
pub fn wait_for_colours(app: &Path) {
    let file = app.join(r"cmds\winmakase-tell-mode.exe");
    for notice in process::named(&["winmakase-tell-mode"]) {
        if process::is_same(&file, &notice.path)
            && let Some(held) = notice.watch()
        {
            while !held.ended() {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// One program answers to all of Omarchy's commands, and gets a link for each name. A package
/// lists the names it wants: the program may know some that are not ready.
fn lay_out_commands(place: &Place, settings: &Settings) -> Result<(), String> {
    wait_for_colours(&place.app);
    let folder = place.app.join("cmds");
    let program = folder.join("winmakase-omarchy.exe");
    let Some(names) = files::commands(&place.app) else {
        // A folder somebody built by hand has them all.
        let all = ["install", &folder.display().to_string()];
        let ran = place.run(settings, r"cmds\winmakase-omarchy.exe", &all, 120);
        return if ran.well() { Ok(()) } else { Err(ran.why()) };
    };
    for link in names.iter().map(|name| place.app.join(name)) {
        let failed = |error: io::Error| format!("{}: {error}", link.display());
        if link.exists() {
            fs::remove_file(&link).map_err(failed)?;
        }
        fs::hard_link(&program, &link)
            .or_else(|_| fs::copy(&program, &link).map(drop))
            .map_err(failed)?;
    }
    Ok(())
}

/// Writes down a folder that an update is about to fill. What an earlier one has left in it goes.
pub fn will_unpack(place: &Place, folder: &Path) -> Result<(), String> {
    let file = list_file(place);
    let _held = lock(&place.state("setup-lock"), Duration::from_secs(30))
        .ok_or("another setup is at work")?;
    let mut list: List = read(&file)?.ok_or("Winmakase is not set up")?;
    let thing = Thing::Version {
        folder: folder.into(),
    };
    if !list.things.contains(&thing) {
        if folder.exists() {
            return Err(format!(
                "{} is there already, and no update has made it",
                folder.display()
            ));
        }
        list.things.push(thing);
        save(&list, &file)?;
    }
    wait_for_colours(folder);
    delete(folder)
}

/// Of the versions that updates have unpacked only the one that is set up stays, and the
/// one to go back to. One that is still in use goes the next time.
pub fn tidy(place: &Place) -> Result<(), String> {
    let file = list_file(place);
    let _held = lock(&place.state("setup-lock"), Duration::from_secs(30))
        .ok_or("another setup is at work")?;
    let mut list: List = read(&file)?.ok_or("Winmakase is not set up")?;
    let mut stay = vec![list.app.clone()];
    stay.extend(list.previous.iter().map(|old| old.app.clone()));
    list.things.retain(|thing| match thing {
        Thing::Version { folder } => stay.contains(folder) || delete(folder).is_err(),
        _ => true,
    });
    save(&list, &file)
}

/// Whether `winmakase` works in a terminal.
pub fn is_typed(place: &Place) -> bool {
    let list: Option<List> = read(&list_file(place)).ok().flatten();
    list.is_some_and(|list| list.things.iter().any(|t| matches!(t, Thing::Path { .. })))
}

/// What to type in a terminal here to have `winmakase` do this.
pub fn typed(place: &Place, verb: &str) -> String {
    let program = place.app.join("winmakase.exe").display().to_string();
    if is_typed(place) {
        format!("winmakase {verb}")
    } else if program.contains(' ') {
        // As PowerShell has it, which Windows' terminal opens with.
        format!("& \"{program}\" {verb}")
    } else {
        format!("{program} {verb}")
    }
}

/// The version before this one, if it is still there.
fn previous(place: &Place) -> Option<Version> {
    let list: List = read(&list_file(place)).ok()??;
    let old = list.previous?;
    (old.app != place.app && old.app.join("winmakase.exe").exists()).then_some(old)
}

pub struct WayBack {
    pub why: String,
    pub command: String,
}

impl std::fmt::Display for WayBack {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{} {}", self.why, self.command)
    }
}

/// How to go back, when this version didn't come up the last time. It is said and not
/// done: somebody whose desktop suddenly behaves like last month's should know why.
pub fn way_back(place: &Place) -> Option<WayBack> {
    let last = Record::read(&Session::file(place)).ok()??;
    if last.ran || !last.is_over() || last.app != place.app {
        return None;
    }
    let old = previous(place)?;
    Some(WayBack {
        why: format!(
            "To go back to Winmakase {}, run this in a terminal:",
            old.version
        ),
        command: typed(place, "back"),
    })
}

/// Sets up the version before this one again.
pub fn back() -> Result<bool, String> {
    let place = Place::here()?;
    let old = previous(&place).ok_or("there is no version before this one here")?;
    let program = old.app.join("winmakase.exe");
    let mut setup = process::in_this_terminal(&program);
    setup.arg("setup");
    if !is_typed(&place) {
        setup.arg("--no-path");
    }
    let done = setup
        .status()
        .map_err(|error| format!("{}: {error}", program.display()))?;
    if done.success() {
        autostart::hand_to(&old.app)?;
        let selected = Place {
            app: old.app,
            ..place
        };
        println!(
            "Winmakase {} is selected for the next start. A running session keeps its current version. To switch now, run {} then {}.",
            old.version,
            typed(&selected, "stop"),
            typed(&selected, "start")
        );
    }
    Ok(done.success())
}

/// Noren leaves on each window where it belongs, for its next start. That is a number that does
/// nothing and goes with the window, so a failure is told and keeps nobody from removing.
fn forget_windows(place: &Place) {
    let settings = Settings::read(&place.data).unwrap_or_default();
    let ran = place.run(&settings, STAND_IN, &["--forget"], 10);
    if !ran.well() {
        println!(
            "  note: open windows keep a mark of ours until they close: {}",
            ran.why()
        );
    }
}

/// The name of the value that has Windows delete something at the next sign-in.
fn at_sign_in(what: &str) -> String {
    format!("Winmakase {what}")
}

fn delete_at_sign_in(what: &str, file: &Path) -> Result<(), String> {
    let line = format!("cmd.exe /d /c del /q \"{}\"", file.display());
    registry::set(RUN_ONCE, &at_sign_in(what), &line)
}

/// One that runs can't be deleted, but moved: `winmakase remove` in a terminal is
/// started by the very program that has to go.
fn delete_program(file: &Path) -> Result<(), String> {
    if !file.exists() || fs::remove_file(file).is_ok() {
        return Ok(());
    }
    // Two of them can be running at once.
    let called = file.file_stem().unwrap_or_default().to_string_lossy();
    let name = format!("winmakase-old-{called}-{}.exe", std::process::id());
    let mut aside = std::env::temp_dir().join(&name);
    let mut moved = fs::rename(file, &aside);
    // Only on its own drive, and TEMP may be on another: then beside the data folder.
    if let (Err(_), Some(near)) = (&moved, file.ancestors().nth(3)) {
        aside = near.join(&name);
        moved = fs::rename(file, &aside);
    }
    moved.map_err(|error| format!("{}: {error}", file.display()))?;
    delete_at_sign_in(&format!("{OLD} {called}"), &aside)
}

/// Takes one thing away. An error is something a person has to look at.
fn undo(thing: &Thing) -> Result<(), String> {
    match thing {
        // It stays in the list, for the version that can.
        Thing::Later(what) => {
            return Err(format!(
                "a newer version of Winmakase made this, and only that one can take it away: {what}"
            ));
        }
        Thing::Shortcut { file } => {
            let _ = fs::remove_file(file);
            // Only when nothing else is in it.
            let _ = file.parent().map(fs::remove_dir);
            if file.exists() {
                return Err(format!("{} could not be deleted", file.display()));
            }
        }
        Thing::Launcher { file } => {
            delete_program(file)?;
            let _ = file.parent().map(fs::remove_dir);
        }
        Thing::Path { folder } => {
            registry::change_path(folder, false)?;
        }
        Thing::Data { path, .. } => delete(path)?,
        // Not the one that is doing this: it can't, and says at the end where it is.
        Thing::Version { folder } => {
            if !std::env::current_exe().is_ok_and(|us| process::is_below(&us, folder)) {
                delete(folder)?;
            }
        }
        Thing::Font { file, name, hash } => {
            if registry::text(FONTS, name).as_deref() == Some(&*file.to_string_lossy()) {
                registry::remove(FONTS, name);
            }
            let Ok(bytes) = fs::read(file) else {
                return Ok(());
            };
            if files::sha256(&bytes) != *hash {
                println!("  left {}, which somebody has changed", file.display());
                return Ok(());
            }
            desk::remove_font(file);
            if fs::remove_file(file).is_err() {
                // A program still shows it. Windows does this at the next sign-in.
                delete_at_sign_in(name, file)?;
                println!(
                    "  {} is in use, so it goes at your next sign-in",
                    file.display()
                );
            }
        }
    }
    Ok(())
}

fn delete(path: &Path) -> Result<(), String> {
    let gone = match fs::symlink_metadata(path) {
        Err(_) => return Ok(()),
        // Not through a link: what it leads to is somebody else's.
        Ok(facts) if facts.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    };
    gone.map_err(|error| format!("{}: {error}", path.display()))
}

/// What is in the data folder besides its mark.
fn in_folder(data: &Path) -> Vec<String> {
    let entries = fs::read_dir(data).into_iter().flatten().flatten();
    let mut paths: Vec<String> = entries
        .filter(|entry| entry.file_name() != MARK)
        .map(|entry| entry.path().display().to_string())
        .collect();
    paths.sort();
    paths
}

/// Nothing but folders, however deep. A link counts as something.
fn holds_no_file(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|mut entries| {
        entries.all(|entry| {
            entry.is_ok_and(|entry| {
                entry.file_type().is_ok_and(|kind| kind.is_dir()) && holds_no_file(&entry.path())
            })
        })
    })
}

/// True when Windows is as it was. What the user made in there stays, unless they
/// want `everything` gone.
pub fn remove(everything: bool) -> Result<bool, String> {
    let place = Place::here()?;
    match command::stop("winmakase remove", true)? {
        Stopped::Whole | Stopped::WasNotRunning => {}
        Stopped::With(_) => {
            return Err(
                "it did not stop cleanly, so nothing was removed. winmakase start starts it again. To remove it, try once more, and if it says the same, restart this PC first"
                    .into(),
            );
        }
    }
    let held = lock(&Session::lock_file(&place), Duration::from_secs(10))
        .ok_or("another start or stop is at work")?;
    // One that is still at work would write down more, and has its lock in what goes last.
    let setup =
        lock(&place.state("setup-lock"), Duration::from_secs(30)).ok_or("a setup is at work")?;
    // Whoever shows a message still runs from the programs' folder.
    message::close();
    let file = list_file(&place);
    // Whoever can change this list can have anything of this user's deleted.
    let state = place.data.join("state");
    let others = if state.exists() {
        rights::others(&state, rights::CHANGE)
            .map_err(|error| format!("{}: {error}", state.display()))?
    } else {
        Vec::new()
    };
    if !others.is_empty() {
        return Err(format!(
            "{} may change the list of what to delete. winmakase setup takes that away from them, and then winmakase remove works",
            others.join(", ")
        ));
    }
    let list: Option<List> = read(&file)?;
    println!("Removing Winmakase");
    // A plain stop leaves application colours in place. Return them before
    // removing either the commands or the private state that holds the originals.
    if place
        .home()
        .join(r".local\state\winmakase\theme-apps")
        .is_dir()
    {
        let ran = place.run(
            &Settings::default(),
            r"cmds\winmakase-omarchy.exe",
            &["give-back"],
            10,
        );
        if ran.code != Some(0) {
            println!("  Some programs may keep their last colours.");
        }
    }
    wait_for_colours(&place.app);
    forget_windows(&place);
    let mut trouble = false;
    let mut note = |done: Result<(), String>| {
        if let Err(error) = &done {
            println!("  TROUBLE: {error}");
            trouble = true;
        }
        done.is_ok()
    };
    note(autostart::forget());
    let before = list.as_ref().map(|list| list.before.clone());
    // This list is in there, and the lock, so it goes last.
    let recorded = list.is_some();
    if recorded && !everything && place.home().exists() {
        note(clipboard::forget(&place));
    }
    if let Some(mut list) = list {
        let mut fonts = BTreeSet::new();
        for at in (0..list.things.len()).rev() {
            if let Thing::Data { path, yours } = &list.things[at]
                && (*yours && !everything || process::is_same(path, &state))
            {
                continue;
            }
            // One that fails stays in the list, and can be tried again.
            if note(undo(&list.things[at])) {
                if let Thing::Font { file, .. } = list.things.remove(at) {
                    fonts.extend(family_of(&file).map(|at| desk::FONTS[at].family));
                }
                save(&list, &file)?;
            }
        }
        desk::announce_fonts();
        // The file and its place in the registry are gone. Windows keeps a list of its own for
        // some programs, such as those made with .NET, and that one stays.
        for font in fonts {
            println!("  some programs may go on showing the font {font} until you sign out");
        }
        let ours = |thing: &Thing| matches!(thing, Thing::Data { .. });
        if list.things.iter().all(ours) {
            println!("  taken away: our fonts, the Start menu entries, the place in your PATH");
        }
    }
    // The shell leaves this one behind, with nothing but folders in it. With a file in
    // there, it is somebody else's Quickshell's.
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let folder = Path::new(&local).join("quickshell");
        if holds_no_file(&folder) {
            note(delete(&folder));
        }
    }
    if !recorded {
        println!(
            "  it was never set up, so there is no list of what to delete. {} stays as it is",
            place.data.display()
        );
    } else if !trouble {
        drop((held, setup));
        trouble = delete(&state).is_err();
        let _ = fs::remove_file(place.app.join(CHOSEN));
        println!(
            "  deleted: the cache, the logs, the session's own files, and what Omarchy kept of your copies and notifications"
        );
        // The mark stays with what stays, so that setup knows the folder again.
        let kept = in_folder(&place.data);
        if kept.is_empty() {
            let _ = fs::remove_file(place.data.join(MARK));
            let _ = fs::remove_dir(&place.data);
        } else {
            println!("  kept, because it is yours: {}", kept.join(" and "));
        }
    }
    if let Some(before) = before {
        println!("Compared with before it was installed:");
        for (same, line) in Look::now().compare(&before) {
            println!("  {}  {line}", if same { "ok  " } else { "note" });
        }
    }
    println!(
        "The programs are still in {}. An installer takes them away itself; if you unpacked them, delete that folder.",
        place.app.display()
    );
    Ok(!trouble)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_installed_a_version_is_known_until_it_goes() {
        let (one, two) = (Path::new(r"C:\1"), Path::new(r"C:\2"));
        let mut list = List::default();
        list.turn_to("1", one, Some("winget".into()));
        list.turn_to("1", one, None);
        assert_eq!(list.by.as_deref(), Some("winget"));
        list.turn_to("2", two, None);
        assert_eq!(list.by, None);
        list.turn_to("1", one, None);
        assert_eq!(list.by.as_deref(), Some("winget"));
        assert_eq!(list.previous.unwrap().app, two);
    }

    #[test]
    fn an_older_version_keeps_what_a_newer_one_wrote_down() {
        let newer =
            r#"{"later": 1, "things": [{"task": {"name": "x"}}, {"path": {"folder": "C:\\a"}}]}"#;
        let list: List = serde_json::from_str(newer).unwrap();
        assert!(matches!(
            &list.things[..],
            [Thing::Later(_), Thing::Path { .. }]
        ));
        let again = serde_json::to_string(&list.things).unwrap();
        assert_eq!(
            again,
            r#"[{"task":{"name":"x"}},{"path":{"folder":"C:\\a"}}]"#
        );
    }
}
