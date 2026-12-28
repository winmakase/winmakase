//! Plugins: `omarchy-menu-plugin`, `omarchy-plugin-add`, `-update` and `-remove`, and
//! starting without them when the shell doesn't come up.
//!
//! As Omarchy's scripts have it, whose own check a plugin has to pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::git::Fetched;
use crate::origin::{self, Place};
use crate::{
    Outcome, desk, git, history, i18n, ipc, launch, menu, notify, out, restart, session, terminal,
};

/// Omarchy's own parts that somebody has looked at here: they work on Windows, and the
/// desktop does without them. The rest drives Linux hardware, or the menu needs it to
/// choose a theme. The weather and the clipboard have rows of their own, which say what
/// comes with them.
const OFFERED: &[&str] = &[
    "omarchy.active-window",
    "omarchy.agents",
    "omarchy.audio",
    "omarchy.bluetooth",
    "omarchy.clock",
    "omarchy.dock",
    "omarchy.elsewhen",
    "omarchy.emojis",
    "omarchy.indicators",
    "omarchy.keyboard-layout",
    "omarchy.menu",
    "omarchy.microphone",
    "omarchy.monitor",
    "omarchy.network",
    "omarchy.osd",
    "omarchy.power",
    "omarchy.spacer",
    "omarchy.system-update",
    "omarchy.tray",
    "omarchy.workspaces",
];

/// One as the shell lists it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plugin {
    id: String,
    name: String,
    enabled: bool,
    can_disable: bool,
    first_party: bool,
}

impl Plugin {
    fn offered(&self, verb: Verb) -> bool {
        let known = !self.first_party || OFFERED.contains(&&*self.id);
        known
            && match verb {
                Verb::Enable => !self.enabled,
                Verb::Disable => self.enabled && self.can_disable,
                Verb::Remove => !self.first_party,
            }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Verb {
    Enable,
    Disable,
    Remove,
}

/// What a plugin's folder says about it.
#[derive(Debug, Clone)]
struct Manifest {
    folder: PathBuf,
    id: String,
    name: String,
    kinds: Vec<String>,
    section: Option<String>,
    cloned_from: Option<String>,
    entry_points: Vec<String>,
}

fn manifest(folder: &Path) -> Option<Manifest> {
    let text = fs::read_to_string(folder.join("manifest.json")).ok()?;
    let read: Value = serde_json::from_str(&text).ok()?;
    let word = |value: &Value| value.as_str().map(str::to_owned);
    let id = word(&read["id"])?;
    let kinds = read["kinds"].as_array().into_iter().flatten();
    let files = read["entryPoints"].as_object().into_iter();
    Some(Manifest {
        folder: folder.to_owned(),
        name: word(&read["name"]).unwrap_or_else(|| id.clone()),
        kinds: kinds.filter_map(word).collect(),
        section: word(&read["barWidget"]["defaultSection"]),
        cloned_from: word(&read["omarchy"]["clonedFrom"]),
        entry_points: files.flat_map(Map::values).filter_map(word).collect(),
        id,
    })
}

/// The plugins somebody has added, in the order of their names.
fn added() -> Vec<Manifest> {
    let entries = fs::read_dir(origin::plugins())
        .into_iter()
        .flatten()
        .flatten();
    let shown = entries.filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'));
    let mut plugins: Vec<_> = shown.filter_map(|entry| manifest(&entry.path())).collect();
    plugins.sort_by(|a, b| a.id.cmp(&b.id));
    plugins
}

fn listed() -> Result<Vec<Plugin>, String> {
    let found = ipc::call(&["shell", "listPlugins"]).map_err(|error| error.to_string())?;
    serde_json::from_str(&found).map_err(|error| error.to_string())
}

fn enable(id: &str, place: &Map<String, Value>) -> Result<(), String> {
    let place = Value::Object(place.clone()).to_string();
    match ipc::call(&["shell", "enablePlugin", id, &place]) {
        Ok(answer) if answer == "ok" => Ok(()),
        Ok(answer) if answer == "unknown" => Err(format!("plugin '{id}' is not known")),
        Ok(answer) => Err(answer),
        Err(error) => Err(error.to_string()),
    }
}

/// `omarchy-menu-plugin <enable|disable|remove>`. Copying one of Omarchy's own is left out.
pub fn menu(args: &[String]) -> Outcome {
    let (verb, title, none) = match args.first().map(String::as_str) {
        Some("enable") => (Verb::Enable, "plugin.enableTitle", "plugin.noneToEnable"),
        Some("disable") => (Verb::Disable, "plugin.disableTitle", "plugin.noneToDisable"),
        Some("remove") => (Verb::Remove, "plugin.removeTitle", "plugin.noneToRemove"),
        _ => return Err("Usage: omarchy-menu-plugin <enable|disable|remove>".into()),
    };
    let mut plugins = listed()?;
    plugins.retain(|plugin| plugin.offered(verb));
    let rows: Vec<String> = plugins
        .iter()
        .map(|plugin| format!("󰐱\t{}\t{}", plugin.name, plugin.id))
        .collect();
    if rows.is_empty() {
        let _ = notify::deliver("󰐱", &i18n::text(none, &[]), "", "normal");
        return Ok(0);
    }
    let Some(picked) = menu::pick(&i18n::text(title, &[]), &rows)? else {
        return Ok(0);
    };
    let id = picked.rsplit('\t').next().unwrap_or_default();
    let Some(plugin) = plugins.iter().find(|plugin| plugin.id == id) else {
        return Err(format!("the menu gave back something else: {picked}"));
    };
    let done = match verb {
        Verb::Enable => enable(id, &Map::new()),
        Verb::Disable => match ipc::call(&["shell", "setPluginEnabled", id, "false"]) {
            Ok(answer) if answer == "ok" => Ok(()),
            Ok(answer) => Err(answer),
            Err(error) => Err(error.to_string()),
        },
        // The line goes to a shell.
        Verb::Remove if !is_id(id) => Err(format!("invalid plugin id '{id}'")),
        Verb::Remove => {
            let show = crate::command("omarchy-launch-floating-terminal-with-presentation");
            let words = [format!("omarchy-plugin-remove {id}")];
            return show.map_or(Ok(127), |show| show(&words));
        }
    };
    if let Err(answer) = done {
        notify::failure(&format!("{} stays as it is", plugin.name), &answer);
        return Err(answer);
    }
    menu::refresh();
    Ok(0)
}

const SECTIONS: [&str; 6] = [
    "left",
    "centerBegin",
    "center",
    "centerEnd",
    "tray",
    "right",
];

#[derive(Debug, Default, PartialEq)]
struct Wish {
    address: Option<String>,
    enable: bool,
    sure: bool,
    place: Map<String, Value>,
}

fn wish(args: &[String]) -> Result<Wish, String> {
    let mut wish = Wish::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--enable" => wish.enable = true,
            "--yes" | "-y" => wish.sure = true,
            // Where to put it says that it is to be switched on.
            "--section" | "--index" | "--before" | "--after" => {
                let value = args.next().filter(|value| !value.is_empty());
                let value = value.ok_or_else(|| format!("{arg} requires a value"))?;
                let value = match arg.as_str() {
                    "--section" if !SECTIONS.contains(&&**value) => {
                        return Err(format!("section must be {}", SECTIONS.join(", ")));
                    }
                    "--index" => {
                        let index = value.parse::<u32>();
                        json!(index.map_err(|_| "index must be a non-negative integer")?)
                    }
                    _ => json!(value),
                };
                wish.place.insert(arg[2..].to_owned(), value);
                wish.enable = true;
            }
            option if option.starts_with('-') => {
                return Err(format!("unknown add option: {option}"));
            }
            _ if wish.address.is_some() => return Err(format!("unexpected argument: {arg}")),
            _ => wish.address = Some(arg.clone()),
        }
    }
    if wish.place.contains_key("before") && wish.place.contains_key("after") {
        return Err("use only one of --before or --after".into());
    }
    Ok(wish)
}

/// Have Omarchy's own check look at a plugin. It says itself what is wrong.
fn check(new: &Fetched) -> Result<Manifest, String> {
    let words = [session::posix(&new.folder)];
    if launch::original("omarchy-plugin-validate", &words)? != 0 {
        return Err("validation failed".into());
    }
    // Links are no longer there for Omarchy's check to refuse.
    if let Some(link) = new.links.first() {
        return Err(format!(
            "symlinks are not allowed inside a plugin folder: {link}"
        ));
    }
    let plugin = manifest(&new.folder).ok_or("its manifest.json can't be read")?;
    is_for_windows(&plugin)?;
    Ok(plugin)
}

/// What Omarchy's check lets through and Windows takes for something else.
fn is_for_windows(plugin: &Manifest) -> Result<(), String> {
    let id = &plugin.id;
    // To Windows, folders whose names differ in this are the same one.
    if id.to_lowercase().starts_with("omarchy.") {
        return Err(format!(
            "plugin id '{id}' uses the reserved omarchy.* namespace"
        ));
    }
    let is_here = |part: &str| matches!(part, "" | ".");
    let is_path = |path: &str| {
        path.split('/')
            .all(|part| is_here(part) || git::is_name(part))
    };
    match std::iter::once(id)
        .chain(&plugin.entry_points)
        .find(|path| !is_path(path))
    {
        Some(path) => Err(format!("Windows can't have a file called '{path}'")),
        None => Ok(()),
    }
}

/// Fetch a plugin and put it among the others, switched off.
fn put(address: &str) -> Result<Manifest, String> {
    let new = git::fetch(address, &origin::plugins())?;
    let done = check(&new)
        .map_err(|error| format!("refusing to add: {error}"))
        .and_then(|plugin| {
            let id = &plugin.id;
            let place = Place::plugin(id);
            if fs::symlink_metadata(&place.folder).is_ok() {
                return Err(format!(
                    "plugin '{id}' is already installed; update it with: omarchy plugin update {id}"
                ));
            }
            if let Some(other) = added().into_iter().find(|other| other.id == *id) {
                let other = other.folder.display();
                return Err(format!("plugin id '{id}' is already used by {other}"));
            }
            place.put(&new)?.done();
            out::say(format!(
                "Added {id} into {}\nIt is from {} as of {}",
                place.folder.display(),
                new.address,
                new.commit.get(..12).unwrap_or(&new.commit)
            ));
            Ok(Manifest {
                folder: place.folder,
                ..plugin
            })
        });
    if done.is_err() {
        git::discard(&new.folder);
    }
    done
}

/// Where on the bar, unless that is settled or nobody is there to say.
fn ask_section(plugin: &Manifest) -> Option<String> {
    let is = |kind: &str| plugin.kinds.iter().any(|other| other == kind);
    if !is("bar-widget") || is("bar") || !terminal::is_here() {
        return None;
    }
    // A manifest's center means beside the clock, which is centerEnd.
    let named = plugin
        .section
        .as_deref()
        .filter(|section| *section != "center");
    let usual = named.unwrap_or("centerEnd");
    let question = i18n::text("plugin.barSection", &[&plugin.id]);
    out::say(format!("{question}\n  {}", SECTIONS.join("  ")));
    loop {
        match terminal::ask(&format!("[{usual}] ")) {
            None => return Some(usual.to_owned()),
            Some(section) if SECTIONS.contains(&&*section) => return Some(section),
            Some(_) => {}
        }
    }
}

/// The shell looks for new plugins on its own time.
fn await_listed(id: &str) -> Result<(), String> {
    let until = Instant::now() + Duration::from_secs(10);
    while !listed()?.iter().any(|plugin| plugin.id == id) {
        if Instant::now() > until {
            history::log(&format!(
                "plugins: the shell hasn't found '{id}' within 10 s"
            ));
            return Err(format!("plugin '{id}' is not known"));
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn by<T>(command: &str, done: Result<T, String>) -> Result<T, String> {
    done.map_err(|error| format!("{command}: {error}"))
}

fn wants_help(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "-h" || arg == "--help")
}

/// `omarchy-plugin-add [git-url] [--enable] [placement] [--yes]`
pub fn add(args: &[String]) -> Outcome {
    let command = "omarchy-plugin-add";
    if wants_help(args) {
        return launch::original(command, args);
    }
    by(command, add_one(args)).map(|()| 0)
}

fn add_one(args: &[String]) -> Result<(), String> {
    let wish = wish(args)?;
    git::is_here()?;
    let address = match wish.address {
        Some(address) => address,
        None if terminal::is_here() => {
            let question = i18n::text("plugin.gitUrlPrompt", &[]);
            terminal::ask(&question).ok_or("a git URL is required")?
        }
        None => {
            return Err("a git URL is required (e.g. omarchy plugin add https://github.com/acme/omarchy-weather.git)".into());
        }
    };
    git::check(&address)?;
    if !wish.sure {
        eprintln!(
            "\n⚠️  Plugins run as arbitrary, unsandboxed code inside your long-lived\n  omarchy-shell process. Only add repos you trust, and review the code\n  before you enable it.\n\n      URL: {address}\n"
        );
        if !terminal::confirm(&i18n::text("plugin.confirmAdd", &[]), false)? {
            return Err("aborted".into());
        }
    }
    let plugin = put(&address)?;
    let id = &plugin.id;
    menu::refresh();
    // Only then is it in the menu and can be switched on.
    let found = ipc::call(&["shell", "rescanPlugins"])
        .map_err(|error| error.to_string())
        .and_then(|_| await_listed(id));
    let question = i18n::text("plugin.confirmEnable", &[id]);
    let asks = !wish.enable && !wish.sure && found.is_ok() && terminal::is_here();
    if !wish.enable && !(asks && terminal::confirm(&question, false)?) {
        out::say(format!("Enable it later with: omarchy plugin enable {id}"));
        return found;
    }
    found?;
    let mut place = wish.place;
    if place.is_empty()
        && !wish.sure
        && let Some(section) = ask_section(&plugin)
    {
        place.insert("section".into(), json!(section));
    }
    enable(id, &place)?;
    menu::refresh();
    Ok(())
}

/// The name of a plugin and whether not to ask, from a command's arguments.
fn one(args: &[String], verb: &str) -> Result<(Option<String>, bool), String> {
    let (mut id, mut sure) = (None, false);
    for arg in args {
        match arg.as_str() {
            "--yes" | "-y" => sure = true,
            option if option.starts_with('-') => {
                return Err(format!("unknown {verb} option: {option}"));
            }
            _ if id.is_some() => return Err(format!("unexpected argument: {arg}")),
            _ => id = Some(arg.clone()),
        }
    }
    match &id {
        Some(id) if !is_id(id) => Err(format!("invalid plugin id '{id}'")),
        _ => Ok((id, sure)),
    }
}

fn is_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// The folders of plugins, whose names are their ids for Omarchy.
fn names(plugins: &[Manifest]) -> Vec<String> {
    let names = plugins
        .iter()
        .filter_map(|plugin| plugin.folder.file_name());
    names
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

/// `omarchy-plugin-update [id] [--yes]`
pub fn update(args: &[String]) -> Outcome {
    let command = "omarchy-plugin-update";
    if wants_help(args) {
        return launch::original(command, args);
    }
    let (id, sure) = by(command, one(args, "update"))?;
    let mut ids = names(&added());
    ids.retain(|id| Place::plugin(id).is_strangers());
    if let Some(id) = id {
        let place = Place::plugin(&id);
        if !place.folder.is_dir() {
            return by(command, Err(format!("plugin '{id}' is not installed")));
        }
        if !place.is_strangers() {
            let why = "did not come from a repository, so there is nothing to pull from";
            return by(command, Err(format!("plugin '{id}' {why}")));
        }
        ids = vec![id];
    }
    if ids.is_empty() {
        out::say("No git-managed plugins installed.");
    }
    let (mut running, mut updated, mut failed) = (Vec::new(), false, false);
    let there_is_a_shell = ipc::shell_process().is_some();
    for id in &ids {
        let on = there_is_a_shell && is_on(id);
        match update_one(id, on, sure) {
            Ok(true) if on => running.push(id),
            Ok(done) => updated |= done,
            Err(error) => {
                eprintln!("{command}: {error}");
                failed = true;
            }
        }
    }
    if !running.is_empty() {
        // The shell keeps the code it runs. Omarchy has it forget that with a function of
        // its Quickshell that ours doesn't have.
        let back = restart::and_wait();
        for id in running {
            if back && is_on(id) {
                out::say(format!("Updated {id}; the shell was restarted to load it."));
            } else {
                eprintln!("{command}: updated '{id}', but the shell did not come up with it");
                failed = true;
            }
        }
    } else if updated {
        ipc::call_quietly(&["shell", "reloadPlugins"]);
    }
    Ok(i32::from(failed))
}

/// By the settings, as the shell itself has it. The shell isn't asked: one that has just
/// started can be too busy to answer for seconds, and that says nothing about a plugin.
fn is_on(id: &str) -> bool {
    match (manifest(&Place::plugin(id).folder), desk::settings()) {
        (Some(plugin), Ok(Value::Object(mut settings))) => switch_off(&mut settings, &plugin),
        _ => false,
    }
}

/// Whether there is something new in its folder now. Of one that is on, the caller says so.
fn update_one(id: &str, on: bool, sure: bool) -> Result<bool, String> {
    let place = Place::plugin(id);
    let Some(new) = place.newer()? else {
        out::say(format!("{id} is up to date."));
        return Ok(false);
    };
    let done = check(&new)
        .and_then(|plugin| {
            // It would come in under the name of another one that is on.
            let same = plugin.id == id;
            let differs = || format!("it calls itself '{}'", plugin.id);
            same.then_some(()).ok_or_else(differs)
        })
        .map_err(|error| format!("the new '{id}' is left out: {error}"))
        .and_then(|()| Ok(sure || is_agreed_to(id, on, &place, &new)?))
        .and_then(|agreed| {
            if agreed {
                place.put(&new)?.done();
            }
            Ok(agreed)
        });
    match done {
        Ok(true) if !on => out::say(format!("Updated {id}.")),
        Ok(false) => out::say(format!("Skipped {id}.")),
        _ => {}
    }
    if !matches!(done, Ok(true)) {
        git::discard(&new.folder);
        return done;
    }
    done
}

/// Show what is new in a plugin. Agreeing to it is agreeing to run it, if it is on.
fn is_agreed_to(id: &str, on: bool, place: &Place, new: &Fetched) -> Result<bool, String> {
    out::say(format!("Changes for {id}, from {}:", new.address));
    git::compare(&place.folder, &new.folder)?;
    let on = if on {
        " It is on, so the shell restarts and runs the new code."
    } else {
        ""
    };
    terminal::confirm(&format!("\nUpdate {id}?{on}"), false)
}

/// `omarchy-plugin-remove [id] [--yes]`
pub fn remove(args: &[String]) -> Outcome {
    let command = "omarchy-plugin-remove";
    if wants_help(args) {
        return launch::original(command, args);
    }
    by(command, remove_one(args)).map(|()| 0)
}

fn remove_one(args: &[String]) -> Result<(), String> {
    let (id, sure) = one(args, "remove")?;
    let id = match id {
        Some(id) => id,
        None => {
            let ids = names(&added());
            if ids.is_empty() {
                return Err("no plugins installed".into());
            }
            menu::pick(&i18n::text("plugin.removeWhich", &[]), &ids)?.ok_or("cancelled")?
        }
    };
    let place = Place::plugin(&id);
    if fs::symlink_metadata(&place.folder).is_err() {
        return Err(format!("plugin '{id}' is not installed"));
    }
    let question = if let Some(target) = session::read_link(&place.folder) {
        let target = target.display().to_string();
        i18n::text("plugin.confirmUnlink", &[&id, &target])
    } else if place.is_strangers() {
        i18n::text("plugin.confirmDelete", &[&id])
    } else {
        i18n::text("plugin.confirmRemove", &[&id])
    };
    if !terminal::confirm(&question, sure)? {
        return Err("aborted".into());
    }
    let plugin = manifest(&place.folder);
    let was_on = is_on(&id) && ipc::shell_process().is_some();
    if was_on {
        ipc::call_quietly(&["shell", "setPluginEnabled", &id, "false"]);
    }
    match place.remove()? {
        Some(kept) => out::say(format!("Removed {id}. Backup at: {}", kept.display())),
        None => out::say(format!("Removed {id}.")),
    }
    ipc::call_quietly(&["shell", "rescanPlugins"]);
    menu::refresh();
    if let Some(source) = plugin
        .and_then(|plugin| plugin.cloned_from)
        .filter(|_| was_on)
    {
        out::say(format!("Restored {source}."));
    } else if was_on {
        out::say("Plugin was enabled and was unloaded from omarchy-shell.");
    }
    Ok(())
}

/// `winmakase-omarchy plugin-extras`: fails when there are none, for the menu.
pub fn extras(_: &[String]) -> Outcome {
    let plugins = added();
    for plugin in &plugins {
        out::say(&plugin.id);
    }
    Ok(i32::from(plugins.is_empty()))
}

/// Take a plugin out of the settings as the shell does when it is switched off, and say
/// whether it was in there. The built-in part it stood in for comes back.
fn switch_off(settings: &mut Map<String, Value>, plugin: &Manifest) -> bool {
    let is = |entry: &Value, id: &str| entry.as_str().or(entry["id"].as_str()) == Some(id);
    let (id, source) = (&*plugin.id, plugin.cloned_from.as_deref());
    let mut was_on = false;
    if let Some(Value::Object(bar)) = settings.get_mut("bar") {
        if bar.get("id").and_then(Value::as_str) == Some(id) {
            was_on = true;
            match source.filter(|source| *source != "omarchy.bar") {
                Some(source) => bar.insert("id".into(), json!(source)),
                None => bar.remove("id"),
            };
        }
        let layout = bar.get_mut("layout").and_then(Value::as_object_mut);
        let mut sections: Vec<&mut Vec<Value>> = layout
            .into_iter()
            .flat_map(|layout| layout.values_mut().filter_map(Value::as_array_mut))
            .collect();
        let has = |section: &[Value], id: &str| section.iter().any(|entry| is(entry, id));
        let source = source.filter(|source| !sections.iter().any(|section| has(section, source)));
        for section in &mut sections {
            was_on |= has(section, id);
            match source {
                Some(source) => {
                    section
                        .iter_mut()
                        .filter(|entry| is(entry, id))
                        .for_each(|entry| match entry {
                            Value::Object(entry) => drop(entry.insert("id".into(), json!(source))),
                            entry => *entry = json!(source),
                        })
                }
                None => section.retain(|entry| !is(entry, id)),
            }
        }
    }
    if let Some(Value::Array(plugins)) = settings.get_mut("plugins") {
        was_on |= plugins.iter().any(|entry| is(entry, id));
        plugins.retain(|entry| !is(entry, id));
    }
    if let Some(Value::Array(restores)) = settings.get_mut("cloneSourceRestores")
        && restores.iter().any(|entry| is(entry, id))
    {
        restores.retain(|entry| !is(entry, id));
        if restores.is_empty() {
            settings.remove("cloneSourceRestores");
        }
        if let Some(source) = source {
            desk::list(settings, source, true);
        }
    }
    was_on
}

/// Whether a plugin that somebody has added is on, by the settings: the shell may not answer.
pub fn some_are_on() -> Result<bool, String> {
    let Value::Object(mut settings) = desk::settings()? else {
        return Ok(false);
    };
    Ok(added()
        .iter()
        .any(|plugin| switch_off(&mut settings, plugin)))
}

/// `winmakase-omarchy plugins-aside`: for whoever starts the shell and sees it fail. It
/// switches off every plugin somebody has added, prints their names, and has the shell
/// say so once it is up. When none was on it fails and does nothing.
pub fn aside(args: &[String]) -> Outcome {
    if let [say, names] = args
        && say == "say"
    {
        return show_aside(names);
    }
    let plugins = added();
    let mut off = Vec::new();
    let mut switch = |settings: &mut Map<String, Value>| {
        off = plugins
            .iter()
            .filter(|plugin| switch_off(settings, plugin))
            .collect();
    };
    if let Value::Object(mut settings) = desk::settings()? {
        switch(&mut settings);
    }
    if off.is_empty() {
        return Ok(1);
    }
    let names: Vec<&str> = off.iter().map(|plugin| &*plugin.name).collect();
    let names = names.join(", ");
    let kept = desk::keep_copy("with-plugins")?;
    desk::change_all(|settings| {
        for plugin in &plugins {
            switch_off(settings, plugin);
        }
    })?;
    history::log(&format!(
        "plugins: these are off now: {names}. The settings with them are in {}",
        kept.display()
    ));
    out::say(&names);
    let _ = launch::ourselves(&["plugins-aside", "say", &names]);
    Ok(0)
}

fn show_aside(names: &str) -> Outcome {
    let words = [
        "-g",
        "󰐱",
        "--sticky",
        "Your plugins are off",
        &format!("{names}. Turn them on one at a time in the menu, under Setup > Plugins."),
    ];
    let words = words.map(str::to_owned);
    notify::send_when_it_can(&words, Duration::from_secs(180)).map(|()| 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_change_is_offered() {
        // As the shell's listPlugins answers, cut down to one of each kind.
        let list = r#"[
            {"id":"omarchy.bar","name":"Bar","kinds":["bar"],"enabled":true,"active":true,"canDisable":false,"firstParty":true,"clonedFrom":""},
            {"id":"omarchy.dock","name":"Dock","kinds":["service"],"enabled":true,"active":false,"canDisable":true,"firstParty":true,"clonedFrom":""},
            {"id":"omarchy.microphone","name":"Microphone","kinds":["bar-widget"],"enabled":false,"active":false,"canDisable":true,"firstParty":true,"clonedFrom":""},
            {"id":"omarchy.polkit","name":"Polkit Agent","kinds":["service"],"enabled":true,"active":false,"canDisable":true,"firstParty":true,"clonedFrom":""},
            {"id":"acme.tides","name":"Tides","kinds":["bar-widget"],"enabled":false,"active":false,"canDisable":true,"firstParty":false,"clonedFrom":""}
        ]"#;
        let plugins: Vec<Plugin> = serde_json::from_str(list).unwrap();
        let offered = |verb| {
            let some = plugins.iter().filter(move |plugin| plugin.offered(verb));
            some.map(|plugin| &*plugin.id).collect::<Vec<_>>()
        };
        assert_eq!(offered(Verb::Enable), ["omarchy.microphone", "acme.tides"]);
        assert_eq!(offered(Verb::Disable), ["omarchy.dock"]);
        assert_eq!(offered(Verb::Remove), ["acme.tides"]);
    }

    fn plugin(id: &str, cloned_from: Option<&str>) -> Manifest {
        Manifest {
            folder: PathBuf::new(),
            id: id.into(),
            name: id.into(),
            kinds: vec![],
            section: None,
            cloned_from: cloned_from.map(str::to_owned),
            entry_points: vec![],
        }
    }

    #[test]
    fn what_windows_reads_otherwise_is_refused() {
        let with = |id: &str, entry: &str| {
            let entry_points = vec![entry.to_owned()];
            is_for_windows(&Manifest {
                entry_points,
                ..plugin(id, None)
            })
        };
        for entry in ["Main.qml", "./Main.qml", "ui//Main.qml"] {
            assert!(with("acme.tides", entry).is_ok(), "{entry}");
        }
        for (id, entry) in [
            ("Omarchy.bar", "Main.qml"),
            ("acme.", "Main.qml"),
            ("nul.tides", "Main.qml"),
            ("acme.tides", "Main.qml:other"),
            ("acme.tides", "ui./Main.qml"),
            ("acme.tides", r"C:\Main.qml"),
        ] {
            assert!(with(id, entry).is_err(), "{id} {entry}");
        }
    }

    #[test]
    fn without_a_plugin_the_settings_are_what_the_shell_would_make_them() {
        // What the shell writes when these are switched on: a widget, a service, a clock and
        // a lock screen in place of Omarchy's, and a bar.
        let on = json!({
            "bar": {
                "id": "acme.bar",
                "layout": {
                    "left": [{"id": "omarchy.menu"}, {"id": "acme.tides", "unit": "ft"}],
                    "center": [{"id": "me.clock", "format": "HH:mm"}],
                    "right": ["omarchy.tray"]
                }
            },
            "plugins": [{"id": "acme.sync"}, {"id": "me.lock"}],
            "disabledPlugins": ["omarchy.dock", "omarchy.lock"],
            "cloneSourceRestores": ["me.lock"]
        });
        let Value::Object(mut settings) = on else {
            unreachable!()
        };
        for (id, source) in [
            ("acme.bar", None),
            ("acme.tides", None),
            ("acme.sync", None),
            ("me.clock", Some("omarchy.clock")),
            ("me.lock", Some("omarchy.lock")),
        ] {
            assert!(switch_off(&mut settings, &plugin(id, source)), "{id}");
        }
        let off = json!({
            "bar": {
                "layout": {
                    "left": [{"id": "omarchy.menu"}],
                    "center": [{"id": "omarchy.clock", "format": "HH:mm"}],
                    "right": ["omarchy.tray"]
                }
            },
            "plugins": [],
            "disabledPlugins": ["omarchy.dock"]
        });
        assert_eq!(Value::Object(settings.clone()), off);
        assert!(!switch_off(&mut settings, &plugin("acme.other", None)));
        assert_eq!(Value::Object(settings), off);
    }

    #[test]
    fn a_place_is_checked_before_anything_is_fetched() {
        let read = |words: &str| wish(&words.split(' ').map(str::to_owned).collect::<Vec<_>>());
        let good = read("https://x/y --section tray --index 2 --yes").unwrap();
        assert_eq!(
            Value::Object(good.place),
            json!({"section": "tray", "index": 2})
        );
        assert!(good.enable && good.sure);
        assert!(!read("https://x/y").unwrap().enable);
        for bad in [
            "https://x/y --section middle",
            "https://x/y --index -1",
            "https://x/y --before",
            "https://x/y --before a --after b",
            "https://x/y https://x/z",
            "https://x/y --force",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
