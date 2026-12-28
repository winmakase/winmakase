//! The agents panel: adding and forgetting a coding agent, and starting one.
//!
//! Omarchy installs an agent's program with pacman, can keep several accounts for
//! some of them and reads what each has used, much of it in Python. Here the program
//! has to be on the PC already, an agent has the one account its own program signs in
//! to, and the panel shows that it is there, without any numbers.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::io::AsHandle as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::session::HERE;
use crate::{Outcome, i18n, ipc, launch, launch_commands, notify, out, session, theme};

struct Agent {
    /// The panel's name for it, and its program's.
    id: &'static str,
    program: &'static str,
    name: &'static str,
    app: &'static str,
    sign_in: &'static [&'static str],
    /// Nothing for one that only signs out from inside.
    sign_out: &'static [&'static str],
    /// Ends with 0 when somebody is signed in. Nothing for one that can't say.
    signed_in: &'static [&'static str],
    /// The id its maker gives on `page`, in a package that names the maker as its
    /// publisher. Otherwise nothing, and the page has to do: we hand nobody a line
    /// that runs whatever a site serves at that moment.
    winget: &'static str,
    page: &'static str,
}

/// The pages were read on 2026-12-23. The sign-in commands are Omarchy's.
const AGENTS: &[Agent] = &[
    Agent {
        id: "claude",
        program: "claude",
        name: "Claude",
        app: "Claude Code",
        sign_in: &["auth", "login"],
        sign_out: &["auth", "logout"],
        signed_in: &["auth", "status"],
        // Publisher: Anthropic PBC.
        winget: "Anthropic.ClaudeCode",
        page: "https://code.claude.com/docs/en/setup",
    },
    Agent {
        id: "codex",
        program: "codex",
        name: "Codex",
        app: "Codex",
        sign_in: &["login"],
        sign_out: &["logout"],
        signed_in: &[],
        winget: "",
        page: "https://learn.chatgpt.com/docs/codex/cli",
    },
    Agent {
        id: "grok",
        program: "grok",
        name: "Grok",
        app: "Grok Build",
        sign_in: &["login"],
        sign_out: &["logout"],
        signed_in: &[],
        winget: "",
        page: "https://docs.grok.com/build/overview",
    },
    Agent {
        id: "agy",
        program: "agy",
        name: "Gemini",
        app: "Antigravity",
        sign_in: &["login"],
        sign_out: &[],
        signed_in: &[],
        winget: "",
        page: "https://antigravity.google/docs/cli",
    },
    Agent {
        id: "muse",
        program: "muse",
        name: "Muse",
        app: "Muse Code",
        sign_in: &["login"],
        sign_out: &["logout"],
        signed_in: &[],
        winget: "",
        page: "https://dev.meta.ai/docs/muse-code",
    },
    Agent {
        id: "copilot",
        program: "copilot",
        name: "Copilot",
        app: "GitHub Copilot",
        sign_in: &["login"],
        sign_out: &[],
        signed_in: &[],
        // Publisher: GitHub, Inc.
        winget: "GitHub.Copilot",
        page: "https://docs.github.com/en/copilot/get-started/cli-quickstart",
    },
    Agent {
        id: "cursor",
        program: "cursor-agent",
        name: "Cursor",
        app: "Cursor CLI",
        sign_in: &["login"],
        sign_out: &["logout"],
        signed_in: &[],
        winget: "",
        page: "https://cursor.com/cli",
    },
    Agent {
        id: "opencode",
        program: "opencode",
        name: "OpenCode",
        app: "OpenCode",
        sign_in: &["auth", "login", "opencode", "--method", "device"],
        sign_out: &[],
        signed_in: &[],
        winget: "",
        page: OPENCODE,
    },
];

const OPENCODE: &str = "https://opencode.ai/docs/";

/// These have no program and no sign-in, only a key that OpenCode keeps. Omarchy takes
/// the key in its panel and sends it to the provider to try it. We carry no keys.
const KEYS: &[(&str, &str)] = &[
    ("fireworks", "Fireworks"),
    ("openrouter", "OpenRouter"),
    ("deepseek", "DeepSeek"),
    ("minimax", "MiniMax"),
    ("synthetic", "Synthetic"),
    ("zai", "Z.ai"),
];

/// The other programs `omarchy-install-ai-cli` knows, which the panel has no tile for.
const OTHERS: &[&str] = &[
    "crush", "omp", "ori", "kimi", "qwen", "dsh", "mcode", "freebuff", "kilo", "devin", "amp",
];

fn agent(id: &str) -> Option<&'static Agent> {
    let id = if id == "gemini" { "agy" } else { id };
    AGENTS
        .iter()
        .find(|agent| agent.id == id || agent.program == id)
}

/// Everywhere a program can be that is on the PC: the user's `PATH` as it is now,
/// which may be newer than the session's, and where npm, winget and the agents' own
/// installers put theirs.
fn folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::env::split_paths(&launch::user_path()).collect();
    for (variable, folder) in [
        ("LOCALAPPDATA", "Microsoft/WinGet/Links"),
        ("APPDATA", "npm"),
        ("USERPROFILE", ".local/bin"),
        ("LOCALAPPDATA", "agy/bin"),
    ] {
        if let Some(base) = std::env::var_os(variable) {
            folders.push(Path::new(&base).join(folder));
        }
    }
    folders
}

/// npm puts a script for bash beside the one for Windows, so both need their ending.
fn find_in(folders: &[PathBuf], program: &str) -> Option<PathBuf> {
    folders.iter().find_map(|folder| {
        ["exe", "cmd"]
            .map(|ending| folder.join(format!("{program}.{ending}")))
            .into_iter()
            .find(|file| fs::symlink_metadata(file).is_ok_and(|found| !found.is_dir()))
    })
}

pub fn find(program: &str) -> Option<PathBuf> {
    find_in(&folders(), program)
}

/// The session's `PATH`, which stays in front, and then every folder above.
fn full_path() -> OsString {
    let session = std::env::var_os("PATH").unwrap_or_default();
    let mut all: Vec<PathBuf> = std::env::split_paths(&session).collect();
    for folder in folders() {
        if !all.contains(&folder) {
            all.push(folder);
        }
    }
    std::env::join_paths(all).unwrap_or(session)
}

/// Run an agent's program and say how it ended, where the agent itself will look for its
/// sign-in: in the user's own environment. What it prints goes to the panel, which looks
/// for a code and a link in it, and what is pasted there comes back. `quiet` is for
/// questions: their answer can hold an address.
fn run(program: &Path, args: &[&str], quiet: bool) -> io::Result<i32> {
    let mut command = winmakase_start::quiet(program);
    launch::in_the_users(&mut command).args(args);
    if quiet {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    } else {
        command.stderr(io::stdout().as_handle().try_clone_to_owned()?);
    }
    launch::with_us(&mut command)
}

fn record_file(id: &str) -> PathBuf {
    session::state_home().join(format!("omarchy/agents/usage/{id}.json"))
}

/// What puts an agent on the panel. The panel draws a meter for each limit and a sum for
/// each kind of number it finds, so there are none in here.
fn record(agent: &Agent) -> serde_json::Value {
    serde_json::json!({
        "id": agent.id,
        "name": agent.name,
        "ready": true,
        "tierLabel": "Signed in",
        "limits": [],
        "hasLocalStats": false,
        "hasPromptStats": false,
    })
}

fn card(id: &str, headline: &str, body: &str, more: &[&str]) {
    let logos = "shell/plugins/agents/assets";
    let light = format!("{logos}/{id}-light.svg");
    let there = session::omarchy_dir().is_some_and(|dir| dir.join(&light).is_file());
    let logo = if there && theme::is_light() {
        light
    } else {
        format!("{logos}/{id}.svg")
    };
    let logo = format!("{}/{logo}", session::omarchy_path().unwrap_or_default());
    let words = ["-g", "󰚩", "--image", &logo, headline, body];
    let words: Vec<String> = words
        .iter()
        .chain(more)
        .map(|word| (*word).to_owned())
        .collect();
    // Whoever asked has the answer on the panel or in the terminal as well.
    let _ = notify::send(&words);
}

/// What the panel and whoever types the command get to read.
struct Talk {
    events: bool,
}

impl Talk {
    fn status(&self, text: &str) {
        out::say(if self.events {
            format!("@@omarchy status {text}")
        } else {
            text.to_owned()
        });
    }

    fn done(&self, text: &str) -> Outcome {
        out::say(if self.events {
            format!("@@omarchy done {text}")
        } else {
            text.to_owned()
        });
        Ok(0)
    }

    fn failed(&self, text: &str) -> Outcome {
        if !self.events {
            return Err(text.to_owned());
        }
        out::say(format!("@@omarchy error {text}"));
        Ok(1)
    }
}

fn how_to_get(agent: &Agent) -> String {
    if agent.winget.is_empty() {
        format!(
            "How to get it: {}",
            agent.page.trim_start_matches("https://")
        )
    } else {
        format!("In a terminal: winget install {}", agent.winget)
    }
}

fn not_installed(agent: &Agent) -> String {
    let headline = format!("{} is not installed", agent.app);
    let how = how_to_get(agent);
    let body = format!("{how}\nA click opens its maker's page.");
    card(
        agent.id,
        &headline,
        &body,
        &["--sticky", "--exec", "xdg-open", agent.page],
    );
    format!("{headline}. {how}")
}

/// `omarchy-install-ai-cli [--check|--package] <agent>`: nothing is installed from here.
/// It says whether the program is on the PC, and if not, how to get it.
pub fn install_cli(args: &[String]) -> Outcome {
    let usage = "Usage: omarchy-install-ai-cli [--check|--package] <agent>";
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (mode, program) = match args[..] {
        [mode @ ("--check" | "--package"), program] => (mode, program),
        [program] => ("", program),
        _ => return Err(usage.into()),
    };
    let known = agent(program).filter(|agent| agent.program == program);
    if known.is_none() && !OTHERS.contains(&program) {
        return Err(usage.into());
    }
    if mode == "--package" {
        let package = known.map_or("", |agent| agent.winget);
        out::say(if package.is_empty() { program } else { package });
        return Ok(0);
    }
    match find(program) {
        Some(_) => Ok(0),
        None if mode == "--check" => Ok(1),
        None => Err(missing(program)),
    }
}

fn missing(program: &str) -> String {
    agent(program).map_or_else(
        || format!("{program} is not installed. Get it from its maker and try again"),
        not_installed,
    )
}

/// The program of an agent, by any of the names that Omarchy takes for it.
fn program_of(name: &str) -> Option<&'static str> {
    let name = match name {
        "oh-my-pi" => "omp",
        "open-code" => "opencode",
        "openrouter" => "ori",
        "claude-code" => "claude",
        "antigravity" | "antigravity-cli" | "gemini" | "gemini-cli" => "agy",
        "github-copilot" => "copilot",
        "muse-code" | "musecode" => "muse",
        "cursor" => "cursor-agent",
        "kimi-code" => "kimi",
        "qwen-code" => "qwen",
        "deepseek" | "deepseek-harness" => "dsh",
        "minimax" | "minimax-code" => "mcode",
        "kilocode" | "kilo-code" => "kilo",
        "devin-cli" => "devin",
        "ampcode" => "amp",
        _ => name,
    };
    let programs = AGENTS.iter().map(|agent| agent.program);
    let mut programs = programs.chain(OTHERS.iter().copied());
    programs.find(|program| *program == name).or_else(|| {
        ["pi", "openclaw", "hermes"]
            .into_iter()
            .find(|program| *program == name)
    })
}

/// `omarchy-default-agent [--installed|--select|--install] [agent]`: which agent is the
/// default, whether one is on the PC, and choosing one. Omarchy installs what is missing.
pub fn default(args: &[String]) -> Outcome {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (mode, name) = match args[..] {
        [] => {
            if let Some(program) = chosen() {
                out::say(program);
            }
            return Ok(0);
        }
        [mode @ ("--installed" | "--select" | "--install"), name, ..] => (mode, name),
        [name, ..] => ("", name),
    };
    if name == "local" {
        return Err("Omarchy's local models only run on Linux".into());
    }
    let Some(program) = program_of(name) else {
        let programs = AGENTS.iter().map(|agent| agent.program);
        let programs: Vec<&str> = programs.chain(OTHERS.iter().copied()).collect();
        return Err(format!(
            "Usage: omarchy-default-agent <{}>",
            programs.join("|")
        ));
    };
    let there = find(program).is_some();
    if mode == "--installed" {
        return Ok(i32::from(!there));
    }
    if !there {
        return Err(missing(program));
    }
    session::write_whole(&default_file(), format!("{program}\n").as_bytes())?;
    if mode == "--select" {
        Ok(0)
    } else {
        start(&[])
    }
}

/// `omarchy-agent-prompt [--inline] <prompt...>`
pub fn prompt(args: &[String]) -> Outcome {
    let (mut options, words) = match args {
        [first, words @ ..] if first == "--inline" => (vec![first.clone()], words),
        _ => (Vec::new(), args),
    };
    let prompt = words.join(" ");
    if prompt.is_empty() {
        return Err("Usage: omarchy agent prompt [--inline] <prompt...>".into());
    }
    options.extend(["--prompt".into(), prompt]);
    start(&options)
}

/// The first agent becomes the default, so that the panel's prompts have one to run.
/// A choice somebody made stays.
fn default_if_unset(agent: &Agent) -> Result<(), String> {
    if chosen().is_some() {
        return Ok(());
    }
    session::write_whole(&default_file(), format!("{}\n", agent.program).as_bytes())
}

fn default_file() -> PathBuf {
    session::config_dir().join("defaults/agent")
}

/// The program of the agent that is the default, if somebody chose one.
fn chosen() -> Option<String> {
    let text = fs::read_to_string(default_file()).ok()?;
    let program = text.lines().next()?.trim();
    (!program.is_empty()).then(|| program.to_owned())
}

fn show(id: &str, shown: &str) {
    ipc::call_quietly(&["omarchy.agents", "showAgent", id, shown]);
}

/// `omarchy-agent-account-add [--check] [--events] [--reauth <account>] <agent> [label]`
pub fn add(args: &[String]) -> Outcome {
    let usage =
        "Usage: omarchy-agent-account-add [--check] [--events] [--reauth <account>] <agent>";
    let mut talk = Talk { events: false };
    let mut again = false;
    let mut words = args.iter().map(String::as_str);
    let id = loop {
        match words.next() {
            // Each of them has one account at most, so the panel asks for no name.
            Some("--check") => {
                for id in AGENTS.iter().map(|agent| agent.id) {
                    out::say(format!("{id} first"));
                }
                for (id, _) in KEYS {
                    out::say(format!("{id} first"));
                }
                return Ok(0);
            }
            Some("--events") => talk.events = true,
            Some("--reauth") => {
                words.next().ok_or(usage)?;
                again = true;
            }
            Some(id) => break id,
            None => return Err(usage.into()),
        }
    };
    if let Some((id, name)) = KEYS.iter().find(|(key, _)| *key == id) {
        let headline = format!("Add the {name} key in OpenCode itself");
        let how = "In OpenCode, type /connect";
        card(
            id,
            &headline,
            &format!("{how}\nA click opens OpenCode's page."),
            &["--sticky", "--exec", "xdg-open", OPENCODE],
        );
        return talk.failed(&format!("{headline}. {how}"));
    }
    let agent = agent(id).ok_or(usage)?;
    let Some(program) = find(agent.program) else {
        return talk.failed(&not_installed(agent));
    };
    let signed_in = || {
        !agent.signed_in.is_empty()
            && run(&program, agent.signed_in, true).is_ok_and(|code| code == 0)
    };
    let here = record_file(agent.id).exists();
    let already = !again && signed_in();
    if already && here {
        show(agent.id, "true");
        return talk.failed(&format!(
            "{} is already here, and has one account. To use another, remove it first",
            agent.name
        ));
    }
    if !already {
        talk.status(&i18n::text("agents.signInBrowser", &[agent.name]));
        let ended = run(&program, agent.sign_in, false);
        if !matches!(ended, Ok(0)) || (!agent.signed_in.is_empty() && !signed_in()) {
            let text = i18n::text("agents.signInFailed", &[agent.name]);
            let headline = i18n::text("agents.addFailed", &[agent.name]);
            card(agent.id, &headline, &text, &["-u", "critical"]);
            return talk.failed(&text);
        }
    }
    if !here {
        let record = record(agent).to_string();
        session::write_whole(&record_file(agent.id), record.as_bytes())?;
    }
    default_if_unset(agent)?;
    show(agent.id, "true");
    let body = if here {
        format!("{} has one account here, and this is it now.", agent.name)
    } else {
        i18n::text("agents.readyToCodeBody", &[])
    };
    card(
        agent.id,
        &i18n::text("agents.readyToCode", &[agent.app]),
        &body,
        &[
            "--sticky",
            "--exec",
            "omarchy-agent",
            "--agent",
            agent.program,
            &format!("--app-id=org.omarchy.{}", agent.program),
        ],
    );
    talk.done(&i18n::text("agents.signedIn", &[agent.name]))
}

/// `omarchy-agent-account-remove [--yes] [--agent] <agent> [account]`
pub fn remove(args: &[String]) -> Outcome {
    let usage = "Usage: omarchy-agent-account-remove --yes <agent>";
    let sure = args.iter().any(|arg| arg == "--yes");
    let id = args
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .ok_or(usage)?;
    if let Some((id, name)) = KEYS.iter().find(|(key, _)| key == id) {
        show(id, "false");
        out::say(format!("{name} is hidden. Its key is still in OpenCode."));
        return Ok(0);
    }
    let agent = agent(id).ok_or(usage)?;
    if !sure {
        return Err(format!(
            "This signs {} out on this PC. Add --yes to do it",
            agent.app
        ));
    }
    let mut said = format!("Forgot {}.", agent.name);
    if let Some(program) = find(agent.program) {
        if agent.sign_out.is_empty() {
            said = format!(
                "{} is off the panel. To sign out, start {} and type /logout.",
                agent.name, agent.program
            );
        } else if !matches!(run(&program, agent.sign_out, true), Ok(0)) {
            return Err(format!("{} did not sign out", agent.app));
        }
    }
    let _ = fs::remove_file(record_file(agent.id));
    show(agent.id, "false");
    out::say(said);
    Ok(0)
}

/// The name is there until the agent gives the window one of its own. An agent that fails
/// or ends at once has said why, and that goes with the window.
const IN_TERMINAL: &str = r#"printf '\e]2;%s\a' "$0"; "$@"; code=$?; if (( code != 130 && (code || SECONDS < 3) )); then omarchy-show-done $code; fi"#;

/// Offer the agents there are. The script opens that in the first monitor's bar. Whoever
/// pressed the key looks at the one in use.
fn choose() -> Outcome {
    let answer = ipc::call(&["shell", "summon", "omarchy.agents"]);
    if answer.map_err(|error| error.to_string())? != "ok" {
        notify::failure(
            "No agent to start",
            "The agents panel is where one is added, and it is not on the bar.",
        );
        return Ok(1);
    }
    Ok(0)
}

/// Where the key's agent works: here, and in `Work` for the user's own folder, as the script
/// has it. No agent remembers that it may work in the whole of that, so each would ask.
fn work_folder() -> Option<PathBuf> {
    let here = std::env::current_dir().ok()?;
    let work = here.join("Work");
    let at_home = std::env::home_dir().is_some_and(|home| home == here);
    Some(if at_home && work.is_dir() { work } else { here })
}

/// `omarchy-agent`: Omarchy's own script, which looks for the agent on the `PATH`. The
/// session's is from when the shell started, and the agent may be newer than that.
///
/// The script takes its time before it opens a terminal. So when it is going to, the
/// terminal comes first and the script runs in it. It then gives the agent to
/// `omarchy-launch-tui`, which has the user's environment for it. With `--inline` it would
/// start the agent itself, in the session's.
pub fn start(args: &[String]) -> Outcome {
    // SAFETY: this process has no other thread yet.
    unsafe { std::env::set_var("PATH", full_path()) };
    let has = |option: &str| args.iter().any(|arg| arg == option);
    let after = |option: &str| args.iter().skip_while(move |arg| *arg != option).nth(1);
    let local = has("--local-model");
    let program = after("--agent").cloned();
    let program = program.or_else(|| has("--provider").then(|| "opencode".into()));
    let program = program.or_else(|| chosen().filter(|_| !local));
    if program.is_none() && !local && has("--pick") && !has("--prompt") {
        return choose();
    }
    let there = program.filter(|program| find(program).is_some());
    match (there, session::omarchy_path()) {
        (Some(program), Some(omarchy)) if !has("--check") && std::env::var_os(HERE).is_none() => {
            // SAFETY: as above.
            unsafe { std::env::set_var(HERE, "1") };
            if let Some(at) = args.iter().position(|arg| arg == "--inline") {
                let mut args = args.to_vec();
                args.remove(at);
                return launch::original("omarchy-agent", &args);
            }
            let title = agent(&program).map_or(program.as_str(), |agent| agent.app);
            let words = ["bash", "-c", IN_TERMINAL, title];
            let mut words: Vec<String> = words.map(str::to_owned).into();
            words.push(format!("{omarchy}/bin/omarchy-agent"));
            words.extend_from_slice(args);
            launch_commands::in_terminal(title, &words, work_folder())
        }
        _ => launch::original("omarchy-agent", args),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npms_script_for_bash_is_not_taken_for_the_program() {
        let folder = std::env::temp_dir().join(format!("winmakase-agents-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for file in ["claude", "claude.cmd", "claude.ps1"] {
            fs::write(folder.join(file), "").unwrap();
        }
        let found = find_in(std::slice::from_ref(&folder), "claude");
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, Some(folder.join("claude.cmd")));
    }
}
