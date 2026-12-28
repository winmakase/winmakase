//! What the shell's Dropbox panel asks. Omarchy's `status.py` looks where Dropbox for Linux
//! keeps its things, and asks `dropbox-cli`, which Dropbox for Windows doesn't have.
//!
//! Dropbox itself documents one file with where the folder is and which plan it has. Whether
//! it is at work on something, it tells nobody on Windows.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};
use winmakase_stats::process;

use crate::{Outcome, launch, out};

/// Omarchy's own table.
const QUOTAS: [(&str, u64); 5] = [
    ("basic", 2_000_000_000),
    ("plus", 2_000_000_000_000),
    ("pro", 3_000_000_000_000),
    ("professional", 3_000_000_000_000),
    ("essentials", 3_000_000_000_000),
];

/// The places in the user's own folders, and then in the PC's.
fn beside(names: &[&str], rest: &str) -> Vec<PathBuf> {
    let dirs = names.iter().filter_map(std::env::var_os);
    dirs.map(|dir| Path::new(&dir).join(rest)).collect()
}

fn program() -> Option<PathBuf> {
    let places = ["LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles"];
    let mut found = beside(&places, r"Dropbox\Client\Dropbox.exe").into_iter();
    found.find(|file| file.is_file())
}

fn runs() -> bool {
    let all = process::all_now();
    let own = all.iter().find(|one| one.id == std::process::id());
    let session = own.map(|one| one.session);
    all.iter()
        .any(|one| one.name.eq_ignore_ascii_case("Dropbox") && Some(one.session) == session)
}

/// The folder and the plan, from the first of these files that has an account. A private one
/// goes before a company's, as in Omarchy.
fn account(files: &[PathBuf]) -> Option<(PathBuf, String)> {
    let read = |file: &PathBuf| serde_json::from_slice::<Value>(&fs::read(file).ok()?).ok();
    let known: Value = files.iter().find_map(read)?;
    let one = ["personal", "business"]
        .iter()
        .map(|kind| &known[kind])
        .find(|one| one.is_object())?;
    let plan = one["subscription_type"].as_str().unwrap_or_default();
    Some((one["path"].as_str()?.into(), plan.to_owned()))
}

/// How much is in the folder, and the files that changed last. Only what the folders say is
/// read, so nothing that lies online only is fetched.
fn look(root: &Path, limit: usize) -> (u64, Vec<Value>) {
    let mut total = 0;
    let mut newest = BinaryHeap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            // Dropbox' own, what it is just fetching, and how Windows shows a folder.
            if name == "desktop.ini"
                || folder == root && (name == ".dropbox" || name == ".dropbox.cache")
            {
                continue;
            }
            let Ok(about) = entry.metadata() else {
                continue;
            };
            if about.is_dir() {
                folders.push(entry.path());
            } else if about.is_file() {
                total += about.len();
                let changed = about.modified().ok();
                let changed = changed.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
                let changed = changed.map_or(0, |since| since.as_secs());
                newest.push(Reverse((changed, entry.path(), about.len())));
                if newest.len() > limit {
                    newest.pop();
                }
            }
        }
    }
    let told = newest.into_sorted_vec().into_iter().map(|Reverse(file)| {
        let (changed, path, size) = file;
        let inside = path.parent().and_then(|dir| dir.strip_prefix(root).ok());
        let folder =
            inside.map_or_else(String::new, |dir| dir.to_string_lossy().replace('\\', "/"));
        json!({
            "name": path.file_name().unwrap_or_default().to_string_lossy(),
            "path": path.to_string_lossy(),
            "folder": if folder.is_empty() { "/" } else { &folder },
            "modifiedTs": changed,
            "sizeBytes": size,
        })
    });
    (total, told.collect())
}

fn told(installed: bool, running: bool, files: &[PathBuf], args: &[String]) -> Value {
    let (path, plan) = account(files).unwrap_or_default();
    let linked = path.is_dir();
    let only_status = args.iter().any(|arg| arg == "--status-only");
    let limit = args.first().and_then(|arg| arg.parse().ok()).unwrap_or(25);
    let (used, newest) = if linked && !only_status {
        look(&path, usize::clamp(limit, 1, 100))
    } else {
        (0, Vec::new())
    };
    let named = |(name, _): &&(&str, u64)| plan.eq_ignore_ascii_case(name);
    let quota = QUOTAS.iter().find(named).map_or(0, |(_, bytes)| *bytes);
    json!({
        "ok": true,
        "statusOnly": only_status,
        "installed": installed || running || linked,
        "running": running,
        "authenticated": linked,
        "statusText": match (running, installed || linked) {
            (true, _) => "Running",
            (false, true) => "Stopped",
            (false, false) => "Not installed",
        },
        "accountPath": path.to_string_lossy(),
        "plan": plan,
        "usedBytes": used,
        "quotaBytes": quota,
        "usagePercent": if quota > 0 { used as f64 / quota as f64 * 100.0 } else { 0.0 },
        "quotaKnown": quota > 0,
        "files": newest,
    })
}

/// In the place of the panel's `status.py [files] [--status-only]`.
pub fn status(args: &[String]) -> Outcome {
    let files = beside(&["APPDATA", "LOCALAPPDATA"], r"Dropbox\info.json");
    out::say(told(program().is_some(), runs(), &files, args).to_string());
    Ok(0)
}

/// `dropbox-cli <start|stop|running>`, what the panel and `omarchy-runs-dropbox` call of it.
pub fn cli(args: &[String]) -> Outcome {
    match args.first().map(String::as_str) {
        Some("start") => {
            let program = program().ok_or("Dropbox is not on this PC")?;
            launch::app(&program.to_string_lossy(), &[], None)
                .map_err(|error| format!("Dropbox doesn't start: {error}"))?;
            Ok(0)
        }
        Some("stop") => Err(
            "Dropbox lets nobody else pause it. Its own icon in the bar has a menu for that."
                .into(),
        ),
        // The real one ends with 1 when it runs. Omarchy's script takes that for a no.
        Some("running") => Ok(i32::from(!runs())),
        _ => Err("Usage: dropbox-cli <start|stop|running>".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git;

    #[test]
    fn a_folder_is_told_as_the_panel_reads_it() {
        let dir = git::made_up::folder("dropbox");
        let root = dir.join("Dropbox (Personal)");
        for (file, bytes) in [
            ("old.txt", 10),
            (r"Work\Plans\new.txt", 200),
            (r".dropbox.cache\half.bin", 4000),
            (r"Work\desktop.ini", 5000),
        ] {
            let file = root.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, vec![0; bytes]).unwrap();
        }
        let old = fs::File::options().write(true).open(root.join("old.txt"));
        let long_ago = UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        old.unwrap().set_modified(long_ago).unwrap();
        // As Dropbox' own page describes it: help.dropbox.com/installs/locate-dropbox-folder
        let info = dir.join("info.json");
        let text = json!({ "personal": {
            "path": root, "host": 1, "is_team": false, "subscription_type": "Basic",
        }});
        fs::write(&info, text.to_string()).unwrap();
        let places = [dir.join("not there.json"), info];

        let all = told(true, true, &places, &["25".to_owned()]);
        assert_eq!(all["authenticated"], true);
        assert_eq!(all["usedBytes"], 210);
        assert_eq!(all["quotaBytes"], 2_000_000_000_u64);
        let files = all["files"].as_array().unwrap();
        let names: Vec<&Value> = files.iter().map(|file| &file["name"]).collect();
        assert_eq!(names, ["new.txt", "old.txt"]);
        assert_eq!(files[0]["folder"], "Work/Plans");
        assert_eq!(files[1]["folder"], "/");
        assert_eq!(files[1]["modifiedTs"], 1_000_000_000);

        let one = told(true, true, &places, &["1".to_owned()]);
        assert_eq!(one["files"].as_array().unwrap().len(), 1);
        assert_eq!(one["files"][0]["name"], "new.txt");
        let args = ["25".to_owned(), "--status-only".to_owned()];
        assert_eq!(told(true, true, &places, &args)["files"], json!([]));
        git::discard(&dir);
    }

    #[test]
    fn without_dropbox_the_panel_says_so() {
        let none = told(false, false, &[], &[]);
        assert_eq!(none["installed"], false);
        assert_eq!(none["statusText"], "Not installed");
        assert_eq!(told(true, false, &[], &[])["statusText"], "Stopped");
    }
}
