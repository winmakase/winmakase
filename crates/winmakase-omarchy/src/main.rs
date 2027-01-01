//! Omarchy's commands, native on Windows.
//!
//! Omarchy's menu, bar and keys run a few hundred small bash scripts. Starting
//! bash costs about 60 ms on Windows and each program it starts costs that again,
//! so the ones people wait on are answered here instead. One program answers to
//! all of them: it looks at the name it was started under.
//!
//! It is a windowless program on purpose. A console program started by the shell
//! brings a hidden console host with it, and that triples the time to start.
#![windows_subsystem = "windows"]

mod absent;
mod account;
mod agents;
mod app_themes;
mod apps;
mod apps_look;
mod audio;
mod awake;
mod base64;
mod bluetooth;
mod capture;
mod clipboard;
mod defaults;
mod desk;
mod disk_test;
mod dispatch;
mod dropbox;
mod extras;
mod git;
mod guard;
mod history;
mod i18n;
mod input;
mod ipc;
mod keys;
mod launch;
mod launch_commands;
mod layouts;
mod marked;
mod md5;
mod menu;
mod minimize;
mod monitor;
mod network;
mod notify;
mod origin;
mod out;
mod palette;
mod plugins;
mod portal;
mod python;
mod region;
mod restart;
mod session;
mod shell_commands;
mod small_pictures;
mod stats;
mod system;
mod terminal;
mod theme;
mod toggles;
mod trusted;
mod unix;
mod wallpaper;
mod wifi;
mod zones;

/// An exit code, or what to say before exiting with 1.
pub type Outcome = Result<i32, String>;

type Command = fn(&[String]) -> Outcome;

/// Every name this program answers to.
const COMMANDS: &[(&str, Command)] = &[
    ("winmakase-tell-mode", apps_look::tell_mode),
    ("omarchy", dispatch::run),
    ("omarchy-shell", shell_commands::shell),
    ("omarchy-menu", shell_commands::menu),
    ("omarchy-menu-emoji", shell_commands::emojis),
    ("omarchy-menu-emoji-insert", input::emoji),
    ("omarchy-menu-images", theme::images),
    ("omarchy-menu-keybindings", keys::menu),
    ("omarchy-menu-plugin", plugins::menu),
    ("omarchy-plugin-add", plugins::add),
    ("omarchy-plugin-remove", plugins::remove),
    ("omarchy-plugin-update", plugins::update),
    ("omarchy-osd", shell_commands::osd),
    ("omarchy-notification-send", notify::send),
    ("omarchy-notification-dismiss", notify::dismiss),
    ("notify-send", notify::notify_send),
    ("omarchy-audio-output-switch", audio::switch_output),
    ("omarchy-audio-output-volume", audio::output),
    ("omarchy-audio-input-mute", audio::input),
    ("omarchy-bar", desk::bar),
    ("omarchy-dock", desk::dock),
    ("omarchy-toggle", toggles::toggle),
    ("omarchy-toggle-enabled", toggles::enabled),
    ("omarchy-toggle-bar", toggles::bar),
    ("omarchy-toggle-idle", toggles::idle),
    ("omarchy-toggle-notification-silencing", toggles::silence),
    ("omarchy-toggle-screensaver", toggles::screensaver),
    ("omarchy-hyprland-workspace-layout-toggle", toggles::layout),
    ("omarchy-state", toggles::state),
    ("omarchy-theme-set", theme::set),
    ("omarchy-theme-set-templates", theme::set_templates),
    ("omarchy-theme-refresh", theme::refresh),
    ("omarchy-theme-list", theme::list),
    ("omarchy-theme-switcher", theme::switcher),
    ("omarchy-theme-extras", extras::list),
    ("omarchy-theme-install", extras::install),
    ("omarchy-theme-update", extras::update),
    ("omarchy-theme-remove", extras::remove),
    ("omarchy-git-url-check", git::url_check),
    ("omarchy-theme-bg-set", theme::background_set),
    ("omarchy-theme-bg-install", theme::background_install),
    ("omarchy-theme-bg-next", theme::background_next),
    ("omarchy-theme-bg-current", theme::background_current),
    ("omarchy-theme-bg-switcher", theme::background_switcher),
    ("omarchy-system", system::power),
    ("omarchy-system-lock", system::lock),
    ("omarchy-sleep-disabled", system::sleep_disabled),
    (
        "omarchy-hibernation-available",
        system::hibernation_available,
    ),
    ("omarchy-hw-laptop", system::laptop),
    ("omarchy-system-stats", stats::system),
    ("omarchy-battery-status", stats::battery_status),
    ("omarchy-battery-present", stats::battery_present),
    ("omarchy-power-present", stats::power_present),
    ("omarchy-powerprofiles-list", stats::power_modes),
    ("omarchy-powerprofiles-set", stats::set_power_mode),
    ("omarchy-hw-display", stats::own_screen),
    ("omarchy-brightness-display", stats::brightness),
    ("omarchy-hw-touchscreen", system::touchscreen),
    ("omarchy-hw-x86", system::x86),
    ("omarchy-hw-aarch64", system::aarch64),
    ("omarchy-cmd-present", system::command_present),
    ("omarchy-cmd-missing", system::command_missing),
    ("omarchy-region", region::show),
    ("omarchy-region-global", region::global),
    ("omarchy-region-cn", region::cn),
    ("omarchy-language", region::language),
    ("omarchy-i18n", region::lookup),
    ("omarchy-launch-shell", restart::start),
    ("omarchy-restart-shell", restart::restart),
    (
        "omarchy-launch-discord-community",
        launch_commands::community,
    ),
    ("omarchy-launch-app", launch_commands::app),
    ("gtk-launch", launch_commands::gtk_launch),
    ("uwsm-app", launch_commands::uwsm_app),
    ("omarchy-launch-terminal", launch_commands::terminal),
    ("omarchy-launch-tui", launch_commands::tui),
    ("omarchy-launch-browser", launch_commands::browser),
    ("omarchy-launch-webapp", launch_commands::webapp),
    ("omarchy-launch-editor", launch_commands::editor),
    ("omarchy-launch-files", launch_commands::files),
    ("omarchy-launch-files-cwd", launch_commands::files),
    ("omarchy-launch-manual", launch_commands::manual),
    ("omarchy-launch-or-focus", launch_commands::or_focus),
    ("omarchy-launch-or-focus-tui", launch_commands::or_focus_tui),
    (
        "omarchy-launch-or-focus-webapp",
        launch_commands::or_focus_webapp,
    ),
    (
        "omarchy-launch-floating-terminal-with-presentation",
        launch_commands::presentation,
    ),
    ("omarchy-launch-1password", |_| {
        launch_commands::named("1password", "https://my.1password.com/")
    }),
    ("omarchy-launch-signal", |_| {
        launch_commands::start("signal", &[])
    }),
    ("omarchy-launch-spotify", |_| {
        launch_commands::named("spotify", "https://open.spotify.com/")
    }),
    ("omarchy-snapshot", absent::snapshot),
    ("omarchy-default-terminal", defaults::terminal),
    ("omarchy-default-editor", defaults::editor),
    ("omarchy-agent", agents::start),
    ("omarchy-agent-account-add", agents::add),
    ("omarchy-agent-account-remove", agents::remove),
    ("omarchy-install-ai-cli", agents::install_cli),
    ("omarchy-default-agent", agents::default),
    ("omarchy-agent-prompt", agents::prompt),
    ("omarchy-agent-usage-update", absent::agent_usage_update),
    ("omarchy-models", absent::models),
    ("omarchy-launch-versions", absent::launch_versions),
    (
        "omarchy-audio-sink-availability",
        absent::audio_sink_availability,
    ),
    ("omarchy-audio-output-sink", absent::audio_output_sink),
    ("omarchy-capture-color", capture::color),
    ("omarchy-capture-qr", capture::qr),
    ("omarchy-capture-screenrecording", absent::screenrecording),
    ("omarchy-capture-screenshot", absent::screenshot),
    ("omarchy-capture-text", capture::text),
    ("omarchy-clipboard-paste-file", clipboard::paste_file),
    ("omarchy-clipboard-paste-text", clipboard::paste_text),
    ("omarchy-update-available", absent::update_available),
    ("omarchy-version", absent::version),
    ("omarchy-reminder", absent::reminder),
    ("omarchy-menu-share", absent::share),
    ("omarchy-runs-hyprsunset", absent::runs_hyprsunset),
    ("omarchy-toggle-nightlight", absent::night_light),
    ("omarchy-menu-timezone", |_| {
        launch_commands::open(&["ms-settings:dateandtime".to_owned()])
    }),
    ("omarchy-tailscale-bridge", absent::tailscale_bridge),
    ("omarchy-bluetooth", bluetooth::run),
    ("omarchy-dns", network::dns),
    ("omarchy-network-band", network::band),
    ("omarchy-network-captive-portal", portal::run),
    ("omarchy-network-status", network::status),
    ("omarchy-network-speedtest", network::speed_test),
    ("omarchy-disk-speedtest", disk_test::run),
    ("omarchy-network-wifi", wifi::run),
    ("omarchy-system-stats-memory", |_| {
        absent::not_yet("This view of the memory doesn't work on Windows yet.")
    }),
    ("omarchy-network-qr", |_| {
        absent::not_yet(
            "This code doesn't work on Windows yet. Windows shows the password in Settings, under Network & internet and then Wi-Fi.",
        )
    }),
    ("omarchy-monitor-state", monitor::state),
    ("omarchy-hyprland-monitor-scaling", monitor::scaling),
    ("omarchy-hyprland-monitor-resolution", monitor::resolution),
    ("omarchy-hyprland-monitor-rotate", monitor::rotate),
    ("omarchy-hyprland-monitor-layout", monitor::layout),
    ("omarchy-hyprland-monitor-internal-mirror", monitor::mirror),
    ("omarchy-hyprland-window-minimize", minimize::window),
    ("pkexec", absent::as_administrator),
    ("python", python::run),
    ("python3", python::run),
    ("sudo", absent::as_administrator),
    ("timedatectl", zones::timedatectl),
    ("omacalc", |args| launch_commands::start("omacalc", args)),
    ("omawrite", |args| launch_commands::start("omawrite", args)),
    ("dropbox-cli", dropbox::cli),
    ("wl-copy", clipboard::put_in),
    ("wl-paste", clipboard::paste),
    ("xdg-open", launch_commands::open),
    ("xdg-terminal-exec", launch_commands::terminal_exec),
    ("xkbcli", layouts::xkbcli),
];

/// What `winmakase-omarchy <name>` can do that Omarchy has no command for.
const OWN: &[(&str, Command)] = &[
    ("build-menu", prepare),
    ("clipboard-history", history::command),
    ("dropbox-status", dropbox::status),
    ("edit-config", launch_commands::edit_config),
    ("give-back", app_themes::give_back),
    ("give-back-mode", app_themes::give_back_mode),
    ("has-git", git::known),
    ("input-language", layouts::follow),
    ("install", install),
    ("instead", absent::instead),
    ("lay-out-git", lay_out_git),
    ("omastats-process-actions", winmakase_stats::actions::run),
    ("omastats-sampler", winmakase_stats::omastats::run),
    ("plugin-extras", plugins::extras),
    ("plugins-aside", plugins::aside),
    ("record", absent::record),
    ("silenced", toggles::silenced),
    ("small-pictures", theme::make_small_pictures),
    ("stay-awake", awake::keep),
    ("terminal-tab", launch_commands::terminal_tab),
    ("theme-muxel", app_themes::muxel_step),
    ("theme-trust", trusted::command),
    ("weather", desk::weather),
];

fn find(list: &[(&str, Command)], name: &str) -> Option<Command> {
    let (_, run) = list.iter().find(|(known, _)| *known == name)?;
    Some(*run)
}

pub fn command(name: &str) -> Option<Command> {
    find(COMMANDS, name)
}

pub fn own_command(name: &str) -> Option<Command> {
    find(OWN, name)
}

/// `winmakase-omarchy lay-out-git`: what the Git of this version lacks, some hundred small
/// files. It touches this version's own folder and nothing else, so that setup has it done while
/// another version still runs. `build-menu` looks after it at every start.
fn lay_out_git(_: &[String]) -> Outcome {
    zones::lay_out()?;
    unix::lay_out()?;
    Ok(0)
}

/// `winmakase-omarchy build-menu`: what has to be there before the shell starts,
/// which is the menu's Windows rows, what the session's Git lacks, what was chosen about
/// copies, where the wallpaper is, and that programs look as the theme does.
fn prepare(args: &[String]) -> Outcome {
    // None is a reason to go without a menu.
    for laid_out in [
        history::settle(),
        zones::lay_out(),
        unix::lay_out(),
        theme::settle_background(),
        app_themes::settle(),
    ] {
        if let Err(error) = laid_out {
            eprintln!("{error}");
        }
    }
    theme::ahead();
    menu::command(args)
}

/// `winmakase-omarchy install <dir> [bash's usr/bin]`: put this program in `dir` under
/// every name it answers to. The names are links to one file. Beside bash it is python3,
/// for the scripts whose first line is `#!/usr/bin/python3`: bash looks there and nowhere
/// else.
fn install(args: &[String]) -> Outcome {
    let dir = args
        .first()
        .ok_or("Usage: winmakase-omarchy install <dir> [bash's usr/bin]")?;
    let dir = session::to_windows(dir);
    let fail = |error: std::io::Error| format!("{}: {error}", dir.display());
    std::fs::create_dir_all(&dir).map_err(fail)?;
    let this = std::env::current_exe().map_err(fail)?;
    let program = dir.join("winmakase-omarchy.exe");
    if this.canonicalize().ok() != program.canonicalize().ok() {
        std::fs::copy(&this, &program).map_err(fail)?;
    }
    let named = COMMANDS
        .iter()
        .map(|(name, _)| dir.join(format!("{name}.exe")));
    let beside_bash = args
        .get(1)
        .map(|bin| session::to_windows(bin).join("python3.exe"));
    for target in named.chain(beside_bash) {
        if target.exists() {
            std::fs::remove_file(&target).map_err(fail)?;
        }
        std::fs::hard_link(&program, &target)
            .or_else(|_| std::fs::copy(&program, &target).map(drop))
            .map_err(fail)?;
    }
    out::say(format!("{} commands in {}", COMMANDS.len(), dir.display()));
    Ok(0)
}

fn main() {
    terminal::connect();
    let mut args = std::env::args();
    let started_as = args.next().unwrap_or_default();
    let mut args: Vec<String> = args.collect();
    let mut name = std::path::Path::new(&started_as)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut own = None;
    if name == "winmakase-omarchy" {
        if args.is_empty() {
            for (name, _) in COMMANDS {
                out::say(name);
            }
            return;
        }
        name = args.remove(0);
        own = own_command(&name);
    }
    let code = match own.or_else(|| command(&name)) {
        Some(run) => run(&args).unwrap_or_else(|error| {
            eprintln!("{error}");
            1
        }),
        None => {
            eprintln!("winmakase-omarchy: no command called {name}");
            127
        }
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{COMMANDS, command};

    /// Omarchy's script reads /proc, and without it says that there is no memory.
    #[test]
    fn the_view_of_the_memory_refuses() {
        let run = command("omarchy-system-stats-memory").expect("it runs Omarchy's script");
        let refusal = run(&[]).unwrap_err();
        assert!(refusal.contains("doesn't work on Windows yet"), "{refusal}");
    }

    #[test]
    fn the_commands_file_tells_the_truth_about_native() {
        let file: toml::Table = include_str!("../commands.toml").parse().unwrap();
        let listed: BTreeSet<&str> = file["native"]
            .as_table()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let answered: BTreeSet<&str> = COMMANDS.iter().map(|(name, _)| *name).collect();
        assert_eq!(listed, answered);
        for other in ["bash", "hyprctl", "linux"] {
            for name in file[other].as_table().unwrap().keys() {
                assert!(
                    !answered.contains(name.as_str()),
                    "{name} is also under {other}"
                );
            }
        }
    }
}
