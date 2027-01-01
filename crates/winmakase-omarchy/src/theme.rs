//! Switching themes: `omarchy-theme-*`.
//!
//! A theme is data. Its colours are checked, its pictures are copied, and the
//! files Omarchy renders from its colours are written next to them. The shell is
//! told once everything is in place, so the change is one movement on screen.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows_sys::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass,
};

use crate::{
    Outcome, apps_look, base64, history, i18n, ipc, launch, launch_commands, menu, notify, out,
    palette, session, small_pictures, trusted, wallpaper,
};

const PICTURES: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "webp"];

fn current() -> PathBuf {
    session::state_dir().join("current")
}

fn themes_dir() -> Option<PathBuf> {
    Some(session::omarchy_dir()?.join("themes"))
}

pub fn user_themes_dir() -> PathBuf {
    session::config_dir().join("themes")
}

/// The end of the folder with the pictures of the current theme's copy.
const COPIES: &str = "current/theme/backgrounds";

fn user_backgrounds(theme: &str) -> PathBuf {
    session::config_dir().join("backgrounds").join(theme)
}

/// Where the wallpapers stay that were drawn for themes without one.
fn drawn_backgrounds() -> PathBuf {
    session::state_home().join("winmakase/backgrounds")
}

pub fn colours() -> palette::Colors {
    let theme = current().join("theme");
    let colors = fs::read_to_string(theme.join("colors.toml")).unwrap_or_default();
    let light = theme.join("light.mode").is_file();
    palette::resolve(palette::parse(&colors), light)
}

/// Whether the current theme is a light one, by its colours or by its own word.
pub fn is_light() -> bool {
    colours().get("mode").is_some_and(|mode| mode == "light")
}

pub fn current_name() -> Option<String> {
    let name = fs::read_to_string(current().join("theme.name")).ok()?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

fn folders(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        // One that is being fetched, or was put aside.
        .filter(|name| !name.starts_with('.'))
        .collect()
}

/// The folders of the themes somebody has added.
pub fn added() -> Vec<String> {
    let mut names = folders(&user_themes_dir());
    names.sort();
    names
}

/// Whether Omarchy brings a theme of this name.
pub fn is_shipped(name: &str) -> bool {
    themes_dir().is_some_and(|dir| dir.join(name).is_dir())
}

fn names() -> Vec<String> {
    let mut names = folders(&user_themes_dir());
    if let Some(dir) = themes_dir() {
        // A theme with a `hardware` file is made for one particular machine.
        names.extend(
            folders(&dir)
                .into_iter()
                .filter(|name| !dir.join(name).join("hardware").is_file()),
        );
    }
    names.sort();
    names.dedup();
    names
}

/// `tokyo-night` as people write it: Tokyo Night.
fn title(folder: &str) -> String {
    folder
        .split('-')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or(String::new(), |first| {
                first.to_ascii_uppercase().to_string() + letters.as_str()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `omarchy-theme-list [--folders]`
pub fn list(args: &[String]) -> Outcome {
    let plain = args.first().is_some_and(|arg| arg == "--folders");
    for name in names() {
        out::say(if plain { name } else { title(&name) });
    }
    Ok(0)
}

fn pictures(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_picture(path))
        .collect();
    found.sort();
    found
}

/// The wallpapers a theme offers: the user's own for it, then the theme's.
fn backgrounds(theme: &str, theme_dir: &Path) -> Vec<PathBuf> {
    let mut all = pictures(&user_backgrounds(theme));
    all.extend(theme_backgrounds(theme, theme_dir));
    all
}

/// The theme's, by the places they stay in.
///
/// The shell knows a picture by its path. The copies in `theme_dir` are new files after
/// every change, and those of two themes can have the same name: it would show the one it
/// has, or an empty desktop while it reads a file again that is gone.
fn theme_backgrounds(theme: &str, theme_dir: &Path) -> Vec<PathBuf> {
    let copies = pictures(&theme_dir.join("backgrounds"));
    copies
        .into_iter()
        .map(|copy| lasting(theme, copy))
        .collect()
}

/// Where the copy of a theme's picture came from. Only what was copied is looked for, as
/// not everything in a theme from a repository is.
fn lasting(theme: &str, copy: PathBuf) -> PathBuf {
    let size = |path: &Path| fs::metadata(path).ok().map(|file| file.len());
    let own = Some(user_themes_dir().join(theme).join("backgrounds"));
    let shipped = themes_dir().map(|dir| dir.join(theme).join("backgrounds"));
    [own, shipped, Some(drawn_backgrounds())]
        .into_iter()
        .flatten()
        .filter_map(|dir| Some(dir.join(copy.file_name()?)))
        .find(|path| size(path).is_some_and(|it| Some(it) == size(&copy)))
        .unwrap_or(copy)
}

/// Which of a theme's wallpapers this is. Omarchy's own themes are in another folder after
/// an update, so one from a theme's folder is also known by its name.
fn position(all: &[PathBuf], theme: &str, shown: &Path) -> Option<usize> {
    let own = Path::new("themes").join(theme).join("backgrounds");
    let is_themes = |path: &Path| {
        let folder = path.parent();
        folder.is_some_and(|folder| folder.ends_with(&own) || folder.ends_with(COPIES))
    };
    let same_name = |path: &PathBuf| is_themes(path) && path.file_name() == shown.file_name();
    let place = session::posix(shown);
    let at = all.iter().position(|path| session::posix(path) == place);
    at.or_else(|| all.iter().position(same_name).filter(|_| is_themes(shown)))
}

/// What Omarchy doesn't take from a theme from a repository either: these run code, and
/// `vscode.json` names an extension to install.
const DENIED: [&str; 5] = [
    "alacritty.toml",
    "foot.ini",
    "ghostty.conf",
    "kitty.conf",
    "vscode.json",
];

/// What files that only say something end in, such as `colors.toml` and `btop.theme`.
const DATA: [&str; 9] = [
    "colors", "css", "json", "mode", "rgb", "theme", "toml", "yaml", "yml",
];

fn is_picture(path: &Path) -> bool {
    let ending = path.extension().unwrap_or_default().to_string_lossy();
    PICTURES.contains(&&*ending.to_ascii_lowercase())
}

/// Whether a file of a theme only says something, and so is used whoever wrote it.
fn is_data(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    !DENIED.contains(&&*name) && (DATA.contains(&ending) || is_picture(Path::new(&name)))
}

/// Whether a file is one of the papers that every repository has.
fn is_paper(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["readme", "license", "changelog"]
        .iter()
        .any(|start| name.starts_with(start))
        || name.ends_with(".md")
        || name.ends_with(".txt")
}

/// Files by their path in a theme, with what is in them.
pub type Files = BTreeMap<String, Vec<u8>>;

/// What a theme has besides the data and the pictures that `copy_data` takes. What a link
/// leads to is in it as well.
pub fn besides_data(theme: &Path) -> io::Result<Files> {
    // Below a link nothing has been taken.
    fn walk(
        dir: &Path,
        at: &str,
        linked: bool,
        seen: &mut Vec<PathBuf>,
        all: &mut Files,
    ) -> io::Result<()> {
        // A link can lead back to a folder that it is in.
        let real = dir.canonicalize()?;
        if seen.contains(&real) {
            return Ok(());
        }
        seen.push(real);
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{at}{name}");
            let linked = linked || entry.file_type()?.is_symlink();
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{path}/"), linked, seen, all)?;
                continue;
            }
            let is_taken = match at.to_ascii_lowercase().as_str() {
                "" => is_data(&name),
                "backgrounds/" => is_picture(Path::new(&name)),
                _ => false,
            };
            if is_taken && !linked || at.is_empty() && is_paper(&name) {
                continue;
            }
            all.insert(path, fs::read(entry.path())?);
        }
        Ok(())
    }
    let mut all = Files::new();
    walk(theme, "", false, &mut Vec::new(), &mut all)?;
    Ok(all)
}

/// Copy a folder of a theme.
fn copy_theme(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if entry.path().is_dir() {
            copy_theme(&entry.path(), &to.join(name))?;
        } else {
            fs::copy(entry.path(), to.join(name))?;
        }
    }
    Ok(())
}

/// Copy a theme that somebody has added: its files of data and its pictures, and of its
/// folders only the one with the backgrounds. The rest is returned, but for the papers
/// that every repository has. A link can point at any file this user can read.
fn copy_data(from: &Path, to: &Path) -> io::Result<Vec<String>> {
    fs::create_dir_all(to)?;
    let mut ignored = Vec::new();
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (name, kind) = (
            entry.file_name().to_string_lossy().into_owned(),
            entry.file_type()?,
        );
        if name.starts_with('.') {
            continue;
        }
        if kind.is_file() && is_data(&name) {
            fs::copy(entry.path(), to.join(&name))?;
            continue;
        }
        if kind.is_dir() && name.eq_ignore_ascii_case("backgrounds") {
            let to = to.join("backgrounds");
            fs::create_dir_all(&to)?;
            for picture in fs::read_dir(entry.path())? {
                let picture = picture?;
                let path = picture.path();
                if picture.file_type()?.is_file() && is_picture(&path) {
                    fs::copy(&path, to.join(picture.file_name()))?;
                } else {
                    ignored.push(format!("{name}/{}", picture.file_name().to_string_lossy()));
                }
            }
            continue;
        }
        if !is_paper(&name) {
            ignored.push(if kind.is_dir() { name + "/" } else { name });
        }
    }
    Ok(ignored)
}

/// The palette of a theme from before there was a `colors.toml`.
fn older_palette(theme: &Path) -> Option<String> {
    let file = theme.join("alacritty.toml");
    let text = fs::read_to_string(&file)
        .ok()
        .filter(|_| !file.is_symlink())?;
    palette::from_alacritty(&text)
}

/// Whether a folder has the colours a theme is made of.
pub fn has_colors(theme: &Path) -> bool {
    let text = fs::read_to_string(theme.join("colors.toml")).ok();
    text.or_else(|| older_palette(theme))
        .is_some_and(|text| palette::is_whole(&palette::resolve(palette::parse(&text), false)))
}

/// Lay a theme's files out beside the current one's: Omarchy's, and the user's over them.
fn stage(name: &str) -> Result<PathBuf, String> {
    let text = |error: io::Error| error.to_string();
    let staged = current().join("next-theme");
    if staged.exists() {
        session::delete(&staged).map_err(text)?;
    }
    fs::create_dir_all(&staged).map_err(text)?;
    let shipped = themes_dir().ok_or("OMARCHY_PATH is not set")?.join(name);
    if shipped.is_dir() {
        copy_theme(&shipped, &staged).map_err(text)?;
    }
    let own = user_themes_dir().join(name);
    if own.is_dir() {
        let ignored = copy_data(&own, &staged).map_err(text)?;
        if !ignored.is_empty() {
            match trusted::files(name, &own) {
                Ok(files) => trusted::copy(&files, &staged).map_err(text)?,
                Err(why) => eprintln!(
                    "Ignored in {}: {}\n{why}",
                    session::posix(&own),
                    ignored.join(" ")
                ),
            }
        }
    }
    if !staged.join("colors.toml").exists()
        && let Some(colors) = older_palette(&own)
    {
        fs::write(staged.join("colors.toml"), colors).map_err(text)?;
    }
    Ok(staged)
}

/// Make `to` hold exactly what `from` does, file by file.
///
/// Swapping the two directories would be one step, but Windows refuses to rename
/// a directory while a program watches it, and the shell watches this one.
fn mirror(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(to)? {
        let entry = entry?;
        let replacement = from.join(entry.file_name());
        if entry.path().is_dir() {
            if !replacement.is_dir() {
                fs::remove_dir_all(entry.path())?;
            }
        } else if !replacement.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            mirror(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Write every file Omarchy derives from a theme's colours, leaving alone the
/// ones the theme brought itself.
pub fn render_templates(theme: &Path) -> Result<(), String> {
    let fail = |path: &Path, error: io::Error| format!("{}: {error}", path.display());
    if let Ok(text) = fs::read_to_string(theme.join("colors.toml")) {
        let light = theme.join("light.mode").is_file();
        let colors = palette::resolve(palette::parse(&text), light);
        let own = session::config_dir().join("themed");
        let shipped = session::omarchy_dir().map(|dir| dir.join("default/themed"));
        for dir in [Some(own), shipped].into_iter().flatten() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(name) = name.strip_suffix(".tpl") else {
                    continue;
                };
                let target = theme.join(name);
                if target.exists() {
                    continue;
                }
                let template = fs::read_to_string(&path).map_err(|error| fail(&path, error))?;
                fs::write(&target, palette::render(&template, &colors))
                    .map_err(|error| fail(&target, error))?;
            }
        }
    }
    let shell = theme.join("shell.toml");
    let Ok(mut text) = fs::read_to_string(&shell) else {
        return Ok(());
    };
    let mut files: Vec<PathBuf> = fs::read_dir(theme)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.sort();
    for path in files {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let name = file
            .strip_prefix("shell.")
            .and_then(|rest| rest.strip_suffix(".toml"))
            .filter(|name| !name.is_empty() && !name.contains('.'));
        if let Some(name) = name
            && let Ok(body) = fs::read_to_string(&path)
        {
            text = palette::override_section(&text, name, &body);
        }
    }
    fs::write(&shell, text).map_err(|error| fail(&shell, error))
}

/// `omarchy-theme-set-templates`, for the theme being staged.
pub fn set_templates(args: &[String]) -> Outcome {
    if !args.is_empty() {
        return launch::original("omarchy-theme-set-templates", args);
    }
    render_templates(&current().join("next-theme"))?;
    Ok(0)
}

pub fn folder_name(given: &str) -> Result<String, String> {
    let known = |name: &str| {
        themes_dir().is_some_and(|dir| dir.join(name).is_dir())
            || user_themes_dir().join(name).is_dir()
    };
    let safe =
        |name: &str| !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':']);
    let folder = given.to_lowercase().replace(' ', "-");
    let name = if safe(given) && known(given) {
        given
    } else {
        &folder
    };
    if !safe(name) {
        return Err(format!("Invalid theme name: {given}"));
    }
    if !known(name) {
        return Err(format!("Theme '{name}' does not exist"));
    }
    Ok(name.to_owned())
}

/// `omarchy-theme-set <theme-name>`
pub fn set(args: &[String]) -> Outcome {
    let given = args
        .first()
        .ok_or("Usage: omarchy-theme-set <theme-name>")?;
    let name = folder_name(given)?;
    // Two switches at once would stage into the same directory.
    let _turn = turn()?;
    switch(&name).map_err(|error| format!("could not switch to {name}: {error}"))?;
    follow_theme();
    menu::refresh();
    ahead();
    hook("theme-set", &name);
    Ok(0)
}

fn follow_theme() {
    reload_borders();
    apps_look::together(|changes| {
        if !launch::dry_run("Windows app mode")
            && let Err(error) = apps_look::follow(changes)
        {
            eprintln!("{error}");
        }
        crate::app_themes::follow(changes);
    });
}

/// Have the picker's small pictures made, with nobody waiting for it.
pub fn ahead() {
    if launch::dry_run("small-pictures") {
        return;
    }
    if let Err(error) = launch::ourselves(&["small-pictures"]) {
        history::log(&format!(
            "the picker's small pictures are made when it opens: {error}"
        ));
    }
}

/// Wait until no other theme or wallpaper change is running.
fn turn() -> Result<fs::File, String> {
    let dir =
        session::runtime_dir().map_or_else(std::env::temp_dir, |dir| session::to_windows(&dir));
    let open = fs::create_dir_all(&dir).and_then(|()| {
        fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("omarchy-theme-set.lock"))
    });
    let file = open.map_err(|error| error.to_string())?;
    file.lock().map_err(|error| error.to_string())?;
    Ok(file)
}

fn switch(name: &str) -> Result<(), String> {
    let text = |error: io::Error| error.to_string();
    let current = current();
    let theme = current.join("theme");
    let previous = current_name();
    let shown = background_shown();
    if let (Some(previous), Some(shown)) = (&previous, &shown)
        && shown.is_file()
    {
        remember_background(previous, shown);
    }

    let staged = stage(name)?;
    if backgrounds(name, &staged).is_empty() {
        // Without one the desktop would be left on the last theme's wallpaper.
        let drawn = staged.join("backgrounds").join(format!("{name}.png"));
        if let Ok(palette) = fs::read_to_string(staged.join("colors.toml")) {
            let colors = palette::resolve(palette::parse(&palette), false);
            wallpaper::draw(&colors, &drawn)?;
            let picture = fs::read(&drawn).map_err(text)?;
            let stays = drawn_backgrounds().join(format!("{name}.png"));
            if fs::read(&stays).ok().as_ref() != Some(&picture) {
                session::write_whole(&stays, &picture)?;
            }
        }
    }
    render_templates(&staged)?;

    // The outgoing wallpaper is on the screen already. The shell looks for the file again
    // all the same, and it may be about to be replaced, or its theme was just removed and
    // only the copy is left.
    let shown = shown.as_deref();
    let outgoing = shown.filter(|path| !stays(path)).and_then(|path| {
        let copy = theme.join("backgrounds").join(path.file_name()?);
        snapshot(if path.is_file() { path } else { &copy }, "previous")
    });
    mirror(&staged, &theme).map_err(text)?;
    session::delete(&staged).map_err(text)?;
    session::write_whole(&current.join("theme.name"), format!("{name}\n").as_bytes())?;

    let encoded =
        |file: &str| fs::read(theme.join(file)).map_or(String::new(), |b| base64::encode(&b));
    let (colors, shell) = (encoded("colors.toml"), encoded("shell.toml"));
    let next = choose_background(name, previous.as_deref(), &theme);
    // The shell knows by its path that a picture is another one. If it is the same there is
    // nothing to slide in, and in the middle of a slide it would never start the next one.
    let same = |next: &Path| {
        stays(next) && shown.is_some_and(|shown| session::posix(shown) == session::posix(next))
    };
    let told = next
        .as_deref()
        .filter(|next| !same(next))
        .is_some_and(|next| {
            let path = session::posix(next);
            let from = outgoing.as_deref().map(session::posix).unwrap_or_default();
            // The shell measures each path it is told, one after the other and with three
            // programs each, before the lasting picture is ready below the one that slid in. If
            // the next change comes sooner, Windows' desktop shows. So it is told one path, and
            // of a copy only when the file at this path has just been replaced.
            let copy = (!stays(next)).then(|| snapshot(next, "next")).flatten();
            let shown = copy.map_or_else(|| path.clone(), |copy| session::posix(&copy));
            ipc::call(&[
                "background",
                "themeTransition",
                &from,
                &shown,
                &path,
                &colors,
                &shell,
            ])
            .is_ok()
        });
    if !told {
        apply(&colors, &shell);
    }
    if let Some(next) = next {
        session::link(&current.join("background"), &session::posix(&next))?;
        // A shell that starts reads the link once. It may have done so since it was told.
        if !told {
            ipc::call_quietly(&["background", "refresh"]);
        }
    }
    Ok(())
}

/// Hand the shell a theme's colours. One that isn't there reads them when it starts, but one
/// that is there and doesn't take them keeps the last theme's.
fn apply(colors: &str, shell: &str) {
    match ipc::call(&["shell", "applyTheme", colors, shell]) {
        Ok(_) | Err(ipc::CallError::NotRunning) => {}
        Err(error) => history::log(&format!("the shell didn't take a theme's colours: {error}")),
    }
}

/// Whether a picture is still at its path after the current theme's copy is made anew.
fn stays(picture: &Path) -> bool {
    picture.is_file()
        && !picture
            .parent()
            .is_some_and(|folder| folder.ends_with(COPIES))
}

/// The wallpaper on screen now.
fn background_shown() -> Option<PathBuf> {
    session::read_link(&current().join("background"))
}

/// Before the shell starts: after an update the link still names the picture in the folder
/// of the version before.
pub fn settle_background() -> Result<(), String> {
    let (Some(theme), Some(shown)) = (current_name(), background_shown()) else {
        return Ok(());
    };
    let all = backgrounds(&theme, &current().join("theme"));
    match position(&all, &theme, &shown).map(|at| &all[at]) {
        Some(now) if session::posix(now) != session::posix(&shown) => {
            session::link(&current().join("background"), &session::posix(now))
        }
        _ => Ok(()),
    }
}

fn remember_background(theme: &str, shown: &Path) {
    let file = session::state_dir().join("theme-backgrounds").join(theme);
    let _ = session::write_whole(&file, format!("{}\n", session::posix(shown)).as_bytes());
}

/// Copy a wallpaper aside for the length of a cross-fade, and clear out the
/// copies left from earlier ones.
fn snapshot(path: &Path, name: &str) -> Option<PathBuf> {
    let dir = session::home().join(".cache/omarchy/background-transitions");
    fs::create_dir_all(&dir).ok()?;
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let age = entry
            .metadata()
            .and_then(|file| file.created())
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok());
        if age.is_some_and(|age| age > Duration::from_secs(30)) {
            let _ = fs::remove_file(entry.path());
        }
    }
    let extension = path.extension()?.to_string_lossy();
    let copy = dir.join(format!("{name}-{}.{extension}", std::process::id()));
    fs::copy(path, &copy).ok()?;
    Some(copy)
}

/// The next wallpaper after this one, coming round to the first again.
fn after<'a>(all: &'a [PathBuf], theme: &str, shown: Option<&Path>) -> Option<&'a PathBuf> {
    let at = shown.and_then(|shown| position(all, theme, shown));
    all.get(at.map_or(0, |at| (at + 1) % all.len()))
}

/// Choosing the theme already in use moves on to its next wallpaper. Coming back
/// to a theme brings back the one last seen in it.
fn choose_background(name: &str, previous: Option<&str>, theme: &Path) -> Option<PathBuf> {
    let all = backgrounds(name, theme);
    let remembered = fs::read_to_string(session::state_dir().join("theme-backgrounds").join(name))
        .map(|text| session::to_windows(text.trim()))
        .ok();
    if previous == Some(name) {
        return after(&all, name, remembered.as_deref()).cloned();
    }
    let at = remembered.and_then(|path| position(&all, name, &path));
    all.into_iter().nth(at.unwrap_or(0))
}

/// `omarchy-theme-refresh`: render the current theme again.
pub fn refresh(_: &[String]) -> Outcome {
    let theme = current().join("theme");
    let Some(name) = current_name() else {
        return Ok(0);
    };
    let _turn = turn()?;
    let text = |error: io::Error| error.to_string();
    let staged = stage(&name)?;
    // Keep a wallpaper drawn for this theme: the desktop is showing it.
    let drawn = theme.join("backgrounds");
    if drawn.is_dir() && !staged.join("backgrounds").is_dir() {
        copy_theme(&drawn, &staged.join("backgrounds")).map_err(text)?;
    }
    render_templates(&staged)?;
    mirror(&staged, &theme).map_err(text)?;
    session::delete(&staged).map_err(text)?;
    let encoded =
        |file: &str| fs::read(theme.join(file)).map_or(String::new(), |b| base64::encode(&b));
    apply(&encoded("colors.toml"), &encoded("shell.toml"));
    follow_theme();
    Ok(0)
}

/// The colours of the windows' borders are Hyprland's to read. Without one there is nothing
/// to do.
fn reload_borders() {
    let _ = ipc::hyprland("reload");
}

/// Run the user's own scripts for an event, as `omarchy-hook` does.
fn hook(event: &str, argument: &str) {
    let path = session::config_dir().join("hooks").join(event);
    let extra = path.with_added_extension("d");
    let mut scripts: Vec<PathBuf> = hook_scripts(&extra);
    if path.is_file() {
        scripts.insert(0, path);
    }
    for script in scripts {
        let words = [
            "bash".to_owned(),
            session::posix(&script),
            argument.to_owned(),
        ];
        if let Err(error) = launch::session_command(&words) {
            eprintln!("Hook failed: {}: {error}", script.display());
        }
    }
}

fn hook_scripts(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut scripts: Vec<PathBuf> = entries
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_none_or(|ext| ext != "sample"))
        .collect();
    scripts.sort();
    scripts
}

/// `omarchy-theme-bg-set <path>`
pub fn background_set(args: &[String]) -> Outcome {
    let given = args
        .first()
        .filter(|given| !given.is_empty())
        .ok_or("Usage: omarchy-theme-bg-set <path-to-media>")?;
    // Whole, as the shell and the next start don't stand in the caller's folder.
    let whole = std::path::absolute(session::to_windows(given));
    let mut path = whole.map_err(|error| format!("{given}: {error}"))?;
    if !path.is_file() {
        return Err(format!("File does not exist: {given}"));
    }
    let _turn = turn()?;
    if path.parent().is_some_and(|folder| folder.ends_with(COPIES))
        && let Some(theme) = current_name()
    {
        path = lasting(&theme, path);
    }
    show_background(&path)?;
    Ok(0)
}

fn show_background(path: &Path) -> Result<(), String> {
    let shown = session::posix(path);
    // The shell sequences the change itself. The link is what it reads when it
    // next starts, so that is written either way.
    let answer = ipc::call(&["shell", "switchBackground", &shown, ""]);
    session::link(&current().join("background"), &shown)?;
    if answer.as_deref() != Ok("ok") {
        ipc::call_quietly(&["background", "set", &shown]);
    }
    if let Some(theme) = current_name() {
        remember_background(&theme, path);
    }
    Ok(())
}

/// `omarchy-theme-bg-install`: open the folder for one's own wallpapers for this theme.
pub fn background_install(_: &[String]) -> Outcome {
    let theme = current_name().ok_or("No theme is in use.")?;
    let folder = user_backgrounds(&theme);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    launch_commands::files(&[folder.to_string_lossy().replace('/', "\\")])
}

/// `omarchy-theme-bg-next`
pub fn background_next(_: &[String]) -> Outcome {
    let theme = current_name().unwrap_or_default();
    let all = backgrounds(&theme, &current().join("theme"));
    let shown = ipc::call(&["shell", "selectedBackground"])
        .ok()
        .filter(|path| !path.is_empty())
        .map(|path| session::to_windows(&path))
        .or_else(background_shown);
    let _turn = turn()?;
    match after(&all, &theme, shown.as_deref()) {
        Some(next) => show_background(next)?,
        None => no_background(),
    }
    Ok(0)
}

fn no_background() {
    let _ = notify::deliver("", &i18n::text("theme.noBackground", &[]), "", "low");
}

/// `omarchy-theme-bg-current`: `2-foggy-hills.png` is Foggy Hills.
pub fn background_current(_: &[String]) -> Outcome {
    let name = background_shown().and_then(|path| {
        let stem = path.file_stem()?.to_string_lossy().into_owned();
        let digits = stem.trim_start_matches(|c: char| c.is_ascii_digit());
        let bare = digits
            .strip_prefix('-')
            .filter(|_| digits.len() < stem.len());
        Some(title(bare.unwrap_or(&stem)))
    });
    out::say(name.as_deref().unwrap_or("Unknown"));
    Ok(0)
}

/// The rows of the shell's picture picker: what to choose, and what to show.
fn rows(pictures: &[PathBuf]) -> Vec<String> {
    let shown = small_pictures::of(pictures, Some(small_pictures::PATIENCE));
    let rows = pictures.iter().zip(&shown);
    rows.map(|(picture, small)| format!("{}\t{}", session::posix(picture), session::posix(small)))
        .collect()
}

/// The pictures that the switcher of wallpapers offers now.
fn current_backgrounds() -> Vec<PathBuf> {
    let theme = current_name().unwrap_or_default();
    let mut all = theme_backgrounds(&theme, &current().join("theme"));
    all.extend(pictures(&user_backgrounds(&theme)));
    all
}

/// `winmakase-omarchy small-pictures`, before somebody opens the picker for the first time:
/// when the shell starts, and after a change of theme.
pub fn make_small_pictures(_: &[String]) -> Outcome {
    // The shell starts beside it, or fades from one theme to the next.
    // SAFETY: it is about this process alone.
    unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) };
    small_pictures::of(&theme_previews()?, None);
    small_pictures::of(&current_backgrounds(), None);
    Ok(0)
}

/// `omarchy-theme-switcher [--print-rows]`
pub fn switcher(args: &[String]) -> Outcome {
    if args.first().is_none_or(|arg| arg != "--print-rows") {
        return summon_picker("themes");
    }
    rows(&theme_previews()?).iter().for_each(out::say);
    Ok(0)
}

/// The picker reads the theme's name off the file's, so each preview is copied out under
/// the name of its theme.
fn theme_previews() -> Result<Vec<PathBuf>, String> {
    let dir = session::home().join(".cache/omarchy/theme-selector/previews");
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let mut previews = Vec::new();
    for name in names() {
        let Some(source) = [Some(user_themes_dir()), themes_dir()]
            .into_iter()
            .flatten()
            .find_map(|dir| preview(&dir.join(&name)))
        else {
            continue;
        };
        let extension = source.extension().unwrap_or_default().to_ascii_lowercase();
        let copy = dir.join(format!("{name}.{}", extension.to_string_lossy()));
        if stamp(&copy) != stamp(&source) {
            // fs::copy keeps the time a file was last changed, so this matches
            // again next time.
            fs::copy(&source, &copy).map_err(|error| error.to_string())?;
        }
        previews.push(copy);
    }
    for stale in pictures(&dir) {
        if !previews.contains(&stale) {
            small_pictures::forget(&stale);
            let _ = fs::remove_file(stale);
        }
    }
    Ok(previews)
}

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let file = fs::metadata(path).ok()?;
    Some((file.len(), file.modified().ok()?))
}

fn preview(theme: &Path) -> Option<PathBuf> {
    let own = pictures(theme).into_iter().find(|path| {
        path.file_stem()
            .is_some_and(|stem| stem.eq_ignore_ascii_case("preview"))
    });
    own.or_else(|| pictures(&theme.join("backgrounds")).into_iter().next())
}

/// `omarchy-theme-bg-switcher [--print-rows]`
pub fn background_switcher(args: &[String]) -> Outcome {
    let all = current_backgrounds();
    if args.first().is_some_and(|arg| arg == "--print-rows") {
        rows(&all).iter().for_each(out::say);
        return Ok(0);
    }
    if all.is_empty() {
        no_background();
        return Ok(3);
    }
    summon_picker("backgrounds")
}

fn summon_picker(source: &str) -> Outcome {
    let payload = serde_json::json!({ "source": source }).to_string();
    ipc::call(&["shell", "summon", "omarchy.image-picker", &payload])
        .map(|_| 0)
        .map_err(|error| error.to_string())
}

/// `omarchy-menu-images --print-rows [options] <dir>...`. The other ways of
/// calling it run Omarchy's script.
pub fn images(args: &[String]) -> Outcome {
    let prints = args.iter().any(|arg| arg == "--print-rows");
    let prepares = args
        .iter()
        .any(|arg| arg == "--prepare-only" || arg == "--cache-only");
    if !prints && !prepares {
        return launch::original("omarchy-menu-images", args);
    }
    let mut words = args.iter();
    let mut all = Vec::new();
    while let Some(word) = words.next() {
        if word == "--selected" {
            words.next();
        } else if !word.starts_with("--") {
            all.extend(pictures(&session::to_windows(word)));
        }
    }
    if prints {
        rows(&all).iter().for_each(out::say);
    } else {
        small_pictures::of(&all, None);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git;

    #[test]
    fn a_cloned_theme_cannot_bring_code() {
        for name in [
            "neovim.lua",
            "Hyprland.LUA",
            "kitty.conf",
            "vscode.json",
            "a.png.ps1",
            "x",
        ] {
            assert!(!is_data(name), "{name}");
        }
        for name in ["colors.toml", "shell.toml", "btop.theme", "preview.png"] {
            assert!(is_data(name), "{name}");
        }
    }

    #[test]
    fn what_a_cloned_theme_may_not_bring_is_named() {
        let dir = git::made_up::folder("staging");
        // The names and kinds that the twenty themes from cmds-themes-1224-092731 bring.
        let files = [
            "alacritty.toml",
            "backgrounds/a.png",
            "backgrounds/b.lua",
            "backgrounds/loop.mp4",
            "backgrounds/more/c.lua",
            "btop.theme",
            "cava_theme",
            "colors.toml",
            "dimming.sh",
            "extras/d.lua",
            "foot.ini",
            "ghostty.conf",
            "gtk-3.0/gtk.css",
            "hyprland.lua",
            "hyprlock.conf",
            "kitty.conf",
            "mako.ini",
            "neovim.lua",
            "NOTICE",
            "README.md",
            "vscode.json",
        ];
        for file in files {
            fs::create_dir_all(dir.join("from").join(file).parent().unwrap()).unwrap();
            fs::write(dir.join("from").join(file), "").unwrap();
        }
        let ignored = copy_data(&dir.join("from"), &dir.join("to")).unwrap();
        assert_eq!(
            ignored,
            [
                "alacritty.toml",
                "backgrounds/b.lua",
                "backgrounds/loop.mp4",
                "backgrounds/more",
                "cava_theme",
                "dimming.sh",
                "extras/",
                "foot.ini",
                "ghostty.conf",
                "gtk-3.0/",
                "hyprland.lua",
                "hyprlock.conf",
                "kitty.conf",
                "mako.ini",
                "neovim.lua",
                "NOTICE",
                "vscode.json"
            ]
        );
        let brought = git::listing(&dir.join("to"));
        let brought: Vec<_> = brought.keys().map(String::as_str).collect();
        assert_eq!(brought, ["backgrounds/a.png", "btop.theme", "colors.toml"]);
        git::discard(&dir);
    }

    #[test]
    fn an_update_keeps_the_wallpaper_that_was_chosen() {
        let all = ["1.png", "2.png"]
            .map(|name| PathBuf::from("C:/app-2/omarchy/themes/nord/backgrounds").join(name));
        let at = |shown: &str| position(&all, "nord", Path::new(shown));
        assert_eq!(
            at("C:/app-1/omarchy/themes/nord/backgrounds/2.png"),
            Some(1)
        );
        assert_eq!(
            at("C:/home/state/omarchy/current/theme/backgrounds/2.png"),
            Some(1)
        );
        // The user's own picture, which only has the same name.
        assert_eq!(at("C:/home/Pictures/2.png"), None);
        assert_eq!(
            at("C:/app-1/omarchy/themes/gruvbox/backgrounds/2.png"),
            None
        );
    }

    #[test]
    fn a_theme_name_cannot_leave_the_themes_folder() {
        for name in ["../../secrets", "..", "", "C:", "a/b"] {
            assert!(folder_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn names_read_the_way_people_write_them() {
        assert_eq!(title("tokyo-night"), "Tokyo Night");
        assert_eq!(title("retro-82"), "Retro 82");
    }
}
