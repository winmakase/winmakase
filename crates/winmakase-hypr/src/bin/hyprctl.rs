//! hyprctl, as Omarchy's scripts call it.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use winmakase_hypr::{paths, pipes};

struct Instance {
    signature: String,
    pid: u32,
    socket: String,
}

/// The running stand-ins, oldest first.
fn instances(runtime: &str) -> Vec<Instance> {
    let directory = PathBuf::from(paths::to_windows(runtime)).join("hypr");
    let mut found: Vec<(std::time::SystemTime, Instance)> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let lock = entry.path().join("hyprland.lock");
            let text = std::fs::read_to_string(&lock).ok()?;
            let mut lines = text.lines();
            let instance = Instance {
                signature: entry.file_name().to_string_lossy().into_owned(),
                pid: lines.next()?.trim().parse().ok()?,
                socket: lines.next().unwrap_or("").trim().to_owned(),
            };
            Some((lock.metadata().ok()?.modified().ok()?, instance))
        })
        .collect();
    found.sort_by_key(|(started, _)| *started);
    found.into_iter().map(|(_, instance)| instance).collect()
}

fn run() -> Result<ExitCode, String> {
    let (mut json, mut batch, mut quiet) = (false, false, false);
    let mut chosen = None;
    let mut words: Vec<String> = Vec::new();
    let mut given = std::env::args().skip(1);
    while let Some(argument) = given.next() {
        match argument.as_str() {
            // Flags are flags wherever they are; what a dispatcher takes is one
            // argument and starts with neither of these.
            "-j" => json = true,
            "-q" | "--quiet" => quiet = true,
            "--batch" => batch = true,
            "-r" => {}
            "-i" | "--instance" => chosen = given.next(),
            _ => words.push(argument),
        }
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| "XDG_RUNTIME_DIR is not set!")?;
    let text = words.join(" ");

    if text == "instances" {
        let found = instances(&runtime);
        if json {
            let list: Vec<serde_json::Value> = found
                .iter()
                .map(|i| {
                    serde_json::json!({
                        "instance": i.signature, "time": 0, "pid": i.pid, "wl_socket": i.socket,
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&list).unwrap_or_default()
            );
        } else {
            for i in found {
                let (name, pid) = (i.signature, i.pid);
                println!(
                    "instance {name}:\n\ttime: 0\n\tpid: {pid}\n\twl socket: {}\n",
                    i.socket
                );
            }
        }
        return Ok(ExitCode::SUCCESS);
    }

    let signature = match chosen {
        Some(chosen) => match chosen.parse::<usize>() {
            Ok(at) => instances(&runtime).into_iter().nth(at).map(|i| i.signature),
            Err(_) => Some(chosen),
        }
        .ok_or("no such instance")?,
        None => std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
            .map_err(|_| "HYPRLAND_INSTANCE_SIGNATURE not set! (is hyprland running?)")?,
    };
    let flags = if json { "j/" } else { "" };
    let request = if batch {
        let parts: Vec<String> = text
            .split(';')
            .map(|part| format!("{flags}{}", part.trim()))
            .collect();
        format!("[[BATCH]]{}", parts.join(";"))
    } else {
        format!("{flags}{text}")
    };
    let names = pipes::names(&runtime, &signature, pipes::REQUESTS);
    let reply = pipes::request(&names, &request)
        .map_err(|error| format!("Couldn't connect to {} ({error})", names[0]))?;
    if !quiet {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(&reply);
        let _ = out.write_all(b"\n");
    }
    // Scripts try the Lua form and fall back to the older one when it fails. As
    // with Hyprland's own, only an error is a failure: not a warning, nor a
    // request or option it does not know.
    let failed = reply.starts_with(b"error:");
    Ok(ExitCode::from(if failed { 7 } else { 0 }))
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        // On stdout, as Hyprland's own does.
        println!("{error}");
        ExitCode::from(3)
    })
}
