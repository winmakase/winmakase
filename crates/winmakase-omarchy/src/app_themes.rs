//! Only the commands change an application's own colours. A normal stop leaves
//! them in place. Keep one original choice per field across starts and switches.
use std::fs;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue as Input, CstObject, CstRootNode};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_SHARE_READ, GetFileInformationByHandle,
};

use crate::{Outcome, apps_look, history, launch, palette::Colors, session, theme};

mod accent;
mod alacritty;
mod bundle;
mod claude;
mod editors;
mod obsidian;
mod owned_file;
mod windows_terminal;

// muxel reads our file through its own control command.
mod muxel;

#[cfg(test)]
mod tests;

// Error messages are logged. Never include a path, contents or parser diagnostics.
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "invalid or ambiguous settings";
const BUSY: &str = "settings changed or are busy";
const SAVE: &str = "could not save settings";

fn rgb<'a>(colours: &'a Colors, role: &str) -> Result<&'a str> {
    colours
        .get(role)
        .map(String::as_str)
        .filter(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
        })
        .ok_or("missing or invalid colour")
}

fn update<T: serde::Serialize + serde::de::DeserializeOwned>(
    file: &Path,
    record: &Path,
    colours: Option<&Colors>,
    edit: impl FnOnce(&CstObject, &mut Option<T>) -> Result<()>,
) -> Result<()> {
    let saved = match fs::read(record) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err("could not read saved choice"),
    };
    if saved.is_none() && colours.is_none() {
        return Ok(());
    }
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("could not read settings"),
    };
    let mut before = saved
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(|_| "invalid saved choice")?;
    let changed = change(&text, |obj| edit(obj, &mut before))?;
    if let Some(prior) = before {
        let bytes = serde_json::to_vec(&prior).map_err(|_| SAVE)?;
        session::write_whole(record, &bytes).map_err(|_| SAVE)?;
    }
    let result = replace(file, &text, &changed);
    if result.is_err()
        && colours.is_some()
        && let Some(old) = &saved
    {
        session::write_whole(record, old).map_err(|_| SAVE)?;
    } else if (saved.is_none() && result.is_err()) || (colours.is_none() && result.is_ok()) {
        fs::remove_file(record).map_err(|_| "could not remove saved choice")?;
    }
    result
}

fn state() -> PathBuf {
    session::state_home().join("winmakase/theme-apps")
}

fn apply(colours: Option<&Colors>, changes: &mut apps_look::Changes) {
    // Unit tests exercise only explicit fixtures, never installed programs.
    if launch::dry_run("app colours") || cfg!(any(test, debug_assertions)) {
        return;
    }
    accent::follow(colours, changes);
    let source = colours.map(|_| session::state_dir().join("current/theme/alacritty.toml"));
    let dir = std::env::var_os("APPDATA")
        .map(|path| PathBuf::from(path).join("alacritty"))
        .unwrap_or_default();
    if let Err(reason) = alacritty::sync(&dir, &state().join("alacritty.json"), source.as_deref()) {
        history::log(&format!("Alacritty colours skipped: {reason}"));
    }
    if let Some(roaming) = std::env::var_os("APPDATA")
        && let Err(reason) = obsidian::follow(Path::new(&roaming), colours)
    {
        history::log(&format!("Obsidian theme skipped: {reason}"));
    }
    if let (Some(roaming), Some(profile)) =
        (std::env::var_os("APPDATA"), std::env::var_os("USERPROFILE"))
        && let Err(reason) = editors::follow(Path::new(&roaming), Path::new(&profile), colours)
    {
        history::log(&format!("Editor theme skipped: {reason}"));
    }
    let source = colours.map(|_| session::state_dir().join("current/theme/claude.json"));
    let dir = claude::config(launch::user_environment()).unwrap_or_default();
    if let Err(reason) = claude::sync(&dir, &state().join("claude.json"), source.as_deref()) {
        history::log(&format!("Claude Code colours skipped: {reason}"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let file = PathBuf::from(local)
            .join(r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json");
        if let Err(reason) = windows_terminal::edit(&file, &state().join("terminal.json"), colours)
        {
            history::log(&format!("Windows Terminal colours skipped: {reason}"));
        }
    }
}

pub fn follow(changes: &mut apps_look::Changes) {
    if session::theme_apps() && apps_look::active() {
        apply(Some(&theme::colours()), changes);
        muxel::start();
    }
}

pub fn settle() -> std::result::Result<(), String> {
    apps_look::together(|changes| {
        let mode = apps_look::settle(changes);
        if session::theme_apps() {
            follow(changes);
        } else {
            apply(None, changes);
            muxel::start();
        }
        mode
    })
}

pub fn give_back(_: &[String]) -> Outcome {
    let mode = apps_look::together(|changes| {
        let mode = apps_look::give_back(changes);
        apply(None, changes);
        mode
    });
    // Uninstall removes the commands next. Clear inline, after Windows.
    muxel::run(|| muxel::Action::Clear);
    mode
}

pub fn muxel_step(_: &[String]) -> Outcome {
    if cfg!(any(test, debug_assertions)) {
        return Ok(0);
    }
    muxel::run(|| muxel::action(session::theme_apps(), apps_look::active()));
    Ok(0)
}

/// Ordinary stops return Windows settings while keeping Terminal colours.
pub fn give_back_mode(_: &[String]) -> Outcome {
    apps_look::together(|changes| {
        if cfg!(any(test, debug_assertions)) || launch::dry_run("Windows accent") {
            return apps_look::give_back(changes);
        }
        winmakase_colours::give_back(&session::state_home(), changes)?;
        if changes.mode {
            crate::out::say("Windows' setting for light and dark apps is as it was");
        }
        Ok(0)
    })
}

// JSONC permits comments and trailing commas. Other extensions that the parser
// accepts by default can turn a broken file into a different valid document.
fn parse(text: &str) -> Result<CstRootNode> {
    let options = ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_loose_object_property_names: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    CstRootNode::parse(text, &options).map_err(|_| INVALID)
}

fn unique(obj: &CstObject) -> Result<()> {
    let mut names = std::collections::HashSet::new();
    for prop in obj.properties() {
        if !names.insert(prop.decoded_name().ok_or(INVALID)?) {
            return Err(INVALID);
        }
    }
    Ok(())
}

// Install once. A later migration or restore belongs to us only while the
// decoded selection still names what we installed. Deleting it counts too.
fn choose(obj: &CstObject, key: &str, installed: Option<&str>, next: Option<Input>) {
    if let Some(expected) = installed {
        let selected = obj
            .get(key)
            .and_then(|p| p.value())
            .and_then(|v| v.as_string_lit())
            .and_then(|s| s.decoded_value().ok());
        if selected.as_deref() != Some(expected) {
            return;
        }
    }
    if let Some(value) = next {
        set(obj, key, value);
    } else if let Some(prop) = obj.get(key) {
        prop.remove();
    }
}

fn set(obj: &CstObject, key: &str, value: Input) {
    if let Some(prop) = obj.get(key) {
        prop.set_value(value);
    } else {
        obj.append(key, value);
    }
}

fn change(text: &str, edit: impl FnOnce(&CstObject) -> Result<()>) -> Result<String> {
    let bom = if text.starts_with('\u{feff}') {
        "\u{feff}"
    } else {
        ""
    };
    let tree = parse(&text[bom.len()..])?;
    let obj = tree.object_value().ok_or(INVALID)?;
    unique(&obj)?;
    edit(&obj)?;
    let changed = tree.to_string();
    parse(&changed)?;
    Ok(format!("{bom}{changed}"))
}

fn check_links(count: u32) -> Result<()> {
    if count > 1 {
        return Err("settings have multiple hard links");
    }
    Ok(())
}

// Deny edits and renames while comparing. Windows requires closing this
// handle before the atomic rename. It has no compare-and-rename operation.
fn replace(file: &Path, original: &str, changed: &str) -> Result<()> {
    if original == changed {
        return Ok(());
    }
    // Rename beside the actual file. Renaming over a symlink would detach
    // the user's settings from their dotfiles, even on the same volume.
    let target = file.canonicalize().map_err(|_| BUSY)?;
    let file = target.as_path();
    let temp = file.with_added_extension(format!("winmakase-{}", std::process::id()));
    let mut staged = fs::File::create_new(&temp).map_err(|_| SAVE)?;
    let result = (|| {
        staged.write_all(changed.as_bytes()).map_err(|_| SAVE)?;
        drop(staged);
        let mut current = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(file)
            .map_err(|_| BUSY)?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: current owns the handle and info lives through the call.
        if unsafe { GetFileInformationByHandle(current.as_raw_handle(), &mut info) } == 0 {
            return Err(BUSY);
        }
        check_links(info.nNumberOfLinks)?;
        let mut now = String::new();
        current.read_to_string(&mut now).map_err(|_| BUSY)?;
        if now != original {
            return Err(BUSY);
        }
        drop(current);
        fs::rename(&temp, file).map_err(|_| SAVE)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
