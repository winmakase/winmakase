//! muxel keeps the user's Settings choice. The local override points at our file.
use super::*;
use std::ffi::OsStr;
use std::process::Stdio;

const NAME: &str = "Winmakase";

fn render(c: &Colors) -> Result<Vec<u8>> {
    let mode = match c.get("mode").map(String::as_str) {
        Some(mode @ ("light" | "dark")) => mode,
        _ => return Err("invalid theme mode"),
    };
    let bg = rgb(c, "background")?;
    let fg = rgb(c, "foreground")?;
    let accent = rgb(c, "accent")?;
    let selection = rgb(c, "selection")?;
    let mut colors = serde_json::json!({
        "background": bg, "foreground": fg, "caret": rgb(c, "cursor")?,
        "title_bar.background": bg, "panel.background": bg,
        "muted.background": bg, "muted.foreground": rgb(c, "muted")?,
        "selection.background": selection, "border": selection,
        "accent.background": selection, "accent.foreground": fg,
        "primary.background": accent, "primary.foreground": bg,
        "link.foreground": accent, "ring": accent,
    });
    for hue in ["red", "green", "yellow", "blue", "magenta", "cyan"] {
        colors[format!("base.{hue}")] = rgb(c, hue)?.into();
        colors[format!("base.{hue}.light")] = rgb(c, &format!("bright_{hue}"))?.into();
    }
    let set = serde_json::json!({"themes":[{"name":NAME, "mode":mode, "colors":colors}]});
    serde_json::to_vec(&set).map_err(|_| SAVE)
}

fn program() -> Option<PathBuf> {
    launch::find_command("muxel.exe")
        .filter(|p| p.is_absolute() && p.file_name() == Some(OsStr::new("muxel.exe")))
}

pub(super) fn start() {
    if cfg!(any(test, debug_assertions)) || launch::dry_run("muxel colours") {
        return;
    }
    // ctl can wait 100 seconds for a frozen host. Never hold startup or a switch.
    if program().is_some() && launch::ourselves(&["theme-muxel"]).is_err() {
        history::log("muxel colours skipped: could not start theme command");
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Follow,
    Clear,
    Skip,
}

pub(super) fn action(enabled: bool, active: bool) -> Action {
    // The flag was inherited at launch. A different session may now own
    // the setting, so a command with an out-of-date flag must stand aside.
    match (enabled, active) {
        (true, true) => Action::Follow,
        (false, false) => Action::Clear,
        _ => Action::Skip,
    }
}

pub(super) fn run(request: fn() -> Action) {
    if !cfg!(any(test, debug_assertions))
        && !launch::dry_run("muxel colours")
        && let Some(program) = program()
        && let Err(reason) = apply(&program, request)
    {
        history::log(&format!("muxel colours skipped: {reason}"));
    }
}

fn apply(program: &Path, request: fn() -> Action) -> Result<()> {
    let file = state().join("muxel.json");
    let quiet = || {
        let mut command = winmakase_start::quiet(program);
        command
            .current_dir(program.parent().expect("absolute executable"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    };
    sync(
        &file,
        request,
        theme::colours,
        || {
            // The reply includes private details. Never forward it.
            let (child, _job) = launch::tied(quiet().args(["ctl", "theme"]).stdout(Stdio::piped()))
                .map_err(|_| REFUSED)?;
            let output = child.wait_with_output().map_err(|_| REFUSED)?;
            Ok((output.status.code().unwrap_or(1), output.stdout))
        },
        |args| matches!(launch::with_us(quiet().args(args)), Ok(0)),
    )
}

pub(super) fn sync(
    file: &Path,
    request: impl Fn() -> Action,
    palette: impl FnOnce() -> Colors,
    query: impl FnOnce() -> Result<(i32, Vec<u8>)>,
    run: impl FnOnce(&[&OsStr]) -> bool,
) -> Result<()> {
    // This lock belongs to muxel alone. The desk never waits for ctl.
    fs::create_dir_all(file.parent().ok_or(INVALID)?).map_err(|_| SAVE)?;
    let turn = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(file.with_extension("lock"))
        .map_err(|_| BUSY)?;
    turn.lock().map_err(|_| BUSY)?;
    let intent = request();
    if intent == Action::Skip || (intent == Action::Clear && !file.exists()) {
        return Ok(());
    }
    let (code, reply) = query()?;
    let colours = match request() {
        Action::Follow => Some(palette()),
        Action::Clear => None,
        Action::Skip => return Ok(()),
    };
    checked_change(file, colours.as_ref(), (code, &reply), run)
}

const REFUSED: &str = "theme command unavailable or refused";

pub(super) fn checked_change(
    file: &Path,
    colours: Option<&Colors>,
    (code, reply): (i32, &[u8]),
    run: impl FnOnce(&[&OsStr]) -> bool,
) -> Result<()> {
    // Older releases reject the command at argument parsing.
    if code == 2 {
        return Ok(());
    }
    let report: serde_json::Value = serde_json::from_slice(reply).map_err(|_| REFUSED)?;
    if code != 0 {
        return if report["code"] == "unsupported_request" {
            Ok(())
        } else {
            Err(REFUSED)
        };
    }
    let choice = report.get("following").ok_or(REFUSED)?;
    let ours = choice["source"] == "file"
        && choice["name"] == NAME
        && choice["path"].as_str().map(Path::new) == Some(file);
    let settings = choice.is_null() && report["source"] == "settings";
    if !ours && !settings && !matches!(choice["source"].as_str(), Some("file" | "bundled")) {
        return Err(REFUSED);
    }
    // Our file persists after a manual Settings choice. Leave it as a marker
    // until switch-off, when we can retire it without clearing anyone's choice.
    if ours || (settings && !file.try_exists().map_err(|_| BUSY)?) {
        change_theme(file, colours, run)
    } else if colours.is_none() {
        change_theme(file, None, |_| true)
    } else {
        Ok(())
    }
}

pub(super) fn change_theme(
    file: &Path,
    colours: Option<&Colors>,
    run: impl FnOnce(&[&OsStr]) -> bool,
) -> Result<()> {
    let old = match fs::read(file) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(BUSY),
    };
    let Some(c) = colours else {
        let Some(previous) = old else {
            return Ok(());
        };
        if !run(&["ctl".as_ref(), "theme".as_ref(), "--clear".as_ref()]) {
            return Err(REFUSED);
        }
        if fs::read(file).is_ok_and(|bytes| bytes == previous) {
            fs::remove_file(file).map_err(|_| SAVE)?;
        }
        return Ok(());
    };
    let next = render(c)?;
    session::write_whole(file, &next).map_err(|_| SAVE)?;
    if run(&[
        "ctl".as_ref(),
        "theme".as_ref(),
        "--file".as_ref(),
        file.as_os_str(),
        NAME.as_ref(),
    ]) {
        return Ok(());
    }
    // A refused palette must not become active on muxel's next startup.
    if fs::read(file).is_ok_and(|bytes| bytes == next) {
        match old {
            Some(bytes) => session::write_whole(file, &bytes).map_err(|_| SAVE)?,
            None => fs::remove_file(file).map_err(|_| SAVE)?,
        }
    }
    Err(REFUSED)
}
