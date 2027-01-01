//! A config like Omarchy's, a pretend window manager, and what goes between them.

use noren_core::Typing;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use winmakase_hypr::backend::mock::{Mock, Trace};
use winmakase_hypr::backend::{Action, Backend, Direction, Look, Refused};
use winmakase_hypr::core::{Core, Front};
use winmakase_hypr::keys::{ALT, CTRL, SHIFT, SUPER};
use winmakase_hypr::layouts;
use winmakase_hypr::model::{Display, RawState, Rect, WindowState};
use winmakase_hypr::origin::{Origins, Process};
use winmakase_hypr::paths;
use winmakase_hypr::windows::Windows;
use winmakase_hypr_core::server::Server;

struct Desktop {
    server: Server,
    trace: Trace,
    directory: PathBuf,
}

/// Two monitors, two windows on workspace 1, and the config given.
fn desktop(name: &str, config: &str) -> Desktop {
    desktop_on(Mock::new(2), name, config)
}

/// A program that an agent has started.
const AGENTS: u32 = 2;

fn desktop_on(mock: Mock, name: &str, config: &str) -> Desktop {
    desktop_showing(mock, name, config, two_displays([0, 0]))
}

/// What Windows says of its monitors.
type Displays = Rc<RefCell<HashMap<String, Display>>>;

/// By how many quarters each is turned.
fn two_displays(turns: [i64; 2]) -> Displays {
    let one = |n: usize| Display {
        device: format!(r"\\.\DISPLAY{n}"),
        make: format!("Maker {n}"),
        transform: turns[n - 1],
        ..Display::default()
    };
    Rc::new(RefCell::new([1, 2].map(|n| (one(n).device, one(n))).into()))
}

fn desktop_showing(mut mock: Mock, name: &str, config: &str, displays: Displays) -> Desktop {
    let directory =
        std::env::temp_dir().join(format!("winmakase-hypr-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("hyprland.lua");
    std::fs::write(&file, config).unwrap();
    mock.open(0x1001, "Alacritty", "~", "1");
    mock.open(0x1002, "chrome", "Omarchy", "1");
    let trace = mock.trace.clone();
    let mut server = Server::new(
        Box::new(mock),
        Rc::new(Windows::default()),
        Box::new(move || displays.borrow().clone()),
        file,
        true,
    )
    .unwrap();
    let agent = |pid, parent, name: &str| Process {
        pid,
        parent,
        order: pid.into(),
        name: name.into(),
    };
    let there = vec![agent(1, 0, "claude.exe"), agent(AGENTS, 1, "demo.exe")];
    server.core.borrow_mut().origins = RefCell::new(Origins::among(there));
    server.load();
    server.settle();
    trace.borrow_mut().clear();
    Desktop {
        server,
        trace,
        directory,
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

impl Desktop {
    fn press(&self, keys: &str) -> Vec<Action> {
        self.press_with(keys, None)
    }

    /// With this window having the keyboard when the key goes down.
    fn press_in(&self, keys: &str, window: u64, instead: bool) -> Vec<Action> {
        let typing = Typing {
            window,
            ..Typing::default()
        };
        let front = Front {
            typing,
            window,
            instead,
            unsure: false,
            at: None,
            button: None,
        };
        self.press_with(keys, Some(front))
    }

    fn press_with(&self, keys: &str, front: Option<Front>) -> Vec<Action> {
        let chord = winmakase_hypr::keys::parse(keys);
        let id = {
            let core = self.server.core.borrow();
            let bind = core.binds.iter().find(|bind| bind.chord.same(&chord));
            bind.expect(keys).id
        };
        self.trace.borrow_mut().clear();
        self.server.key(id, true, front);
        self.trace.borrow().clone()
    }

    fn ask(&self, request: &str) -> Value {
        serde_json::from_str(&self.server.answer(request)).unwrap()
    }

    fn monitors(&self) -> Vec<Value> {
        let monitors = self.ask("j/monitors");
        let all = monitors.as_array().unwrap().iter();
        all.map(|m| m["name"].clone()).collect()
    }

    /// The event socket's lines for what happened since the last call.
    fn events(&self) -> Vec<String> {
        let events = self.server.core.borrow_mut().changes();
        self.server.core.borrow_mut().announced();
        events.into_iter().flat_map(|event| event.lines).collect()
    }
}

const BINDS: &str = r#"
hl.bind("SUPER + LEFT", hl.dsp.focus({ direction = "l" }), { description = "Focus left" })
hl.bind("SUPER + SHIFT + RIGHT", hl.dsp.window.swap({ direction = "r" }))
hl.bind("SUPER + W", hl.dsp.window.close())
hl.bind("SUPER + F", hl.dsp.window.fullscreen({ mode = "fullscreen" }))
hl.bind("SUPER + S", hl.dsp.workspace.toggle_special("scratchpad"))
for i = 1, 10 do
  hl.bind("SUPER + code:" .. (9 + i), function() hl.dispatch(hl.dsp.focus({ workspace = i })) end)
  hl.bind("SUPER + SHIFT + code:" .. (9 + i), function()
    hl.dispatch(hl.dsp.window.move({ workspace = tostring(i) }))
  end)
end
"#;

/// A theme switch loads the config again, and a key pressed meanwhile is handled after it.
#[test]
fn a_key_pressed_while_the_config_loads_does_what_it_says_afterwards() {
    let more = "hl.bind('SUPER + LEFT', hl.dsp.focus({ workspace = 4 }))\n";
    let mut desktop = desktop("meanwhile", &(BINDS.to_owned() + more));
    let ids = |desktop: &Desktop, keys: &str| -> Vec<i64> {
        let chord = winmakase_hypr::keys::parse(keys);
        let core = desktop.server.core.borrow();
        let binds = core.binds.iter().filter(|bind| bind.chord.same(&chord));
        binds.map(|bind| bind.id).collect()
    };
    let (left, closes) = (ids(&desktop, "SUPER + LEFT"), ids(&desktop, "SUPER + W"));
    let file = desktop.directory.join("hyprland.lua");
    let config = BINDS.replace("hl.bind(\"SUPER + W\", hl.dsp.window.close())\n", "") + more;
    std::fs::write(file, config).unwrap();
    desktop.server.load();
    desktop.server.settle();
    let does = |id: i64| {
        desktop.trace.borrow_mut().clear();
        desktop.server.key(id, true, None);
        desktop.trace.borrow().clone()
    };
    assert_eq!(does(left[0]), [Action::FocusDirection(Direction::Left)]);
    assert_eq!(does(left[1]), [Action::FocusWorkspace("4".into())]);
    assert_eq!(does(closes[0]), [], "that one is gone");
}

/// Omarchy's defaults, in short.
const DEFAULTS: &str = r#"
o = {
  window = function(match, rules) rules.match = match; hl.window_rule(rules) end,
  bind = function(keys, description, command)
    if type(command) == "table" and command.omarchy then command = "omarchy-launch-" .. command.omarchy end
    if type(command) == "string" then command = hl.dsp.exec_cmd(command) end
    hl.bind(keys, command, { description = description })
  end,
  cmd_present = function(program) return (there or ""):find(program:match("[^/]+$"), 1, true) ~= nil end,
  preinstalled_bindings_enabled = function() return true end,
}
hl.bind("ALT + TAB", hl.dsp.window.cycle_next())
hl.bind("ALT + SHIFT + TAB", hl.dsp.window.cycle_next({ prev = true }))
"#;
const VOICE: &str = r#"
hl.bind("SUPER + D", hl.dsp.window.close(), { description = "Omavoice" })
hl.bind("SUPER + CTRL + RETURN", hl.dsp.window.close(), { description = "Herdr" })
"#;

/// Where a config finds them, as Omarchy's does.
fn omarchy(name: &str) -> String {
    omarchy_with(name, DEFAULTS)
}

fn omarchy_with(name: &str, module: &str) -> String {
    let config = format!("winmakase-hypr-{}-{name}", std::process::id());
    let defaults = std::env::temp_dir().join(config).join("default/hypr");
    std::fs::create_dir_all(&defaults).unwrap();
    std::fs::write(defaults.join("omarchy.lua"), module).unwrap();
    let keyboard = "return { key = function(keysym) return keysym end }";
    std::fs::write(defaults.join("keyboard.lua"), keyboard).unwrap();
    "require('default.hypr.omarchy')\n".to_owned()
}

#[test]
fn windows_terminals_are_tagged_before_the_default_opacity_rule() {
    let rules = r#"
hl.window_rule({ match = { tag = "terminal" }, opacity = "0.985 0.96", tag = "+transparent-window" })
"#;
    let start = omarchy_with("terminal-opacity", &(DEFAULTS.to_owned() + rules));
    let mut mock = Mock::new(1);
    for (n, class) in ["WindowsTerminal", "mintty", "conhost"]
        .into_iter()
        .enumerate()
    {
        mock.open(0x2001 + n as u64, class, "test", "1");
    }
    let desktop = desktop_on(mock, "terminal-opacity", &start);
    for address in ["0x2001", "0x2002", "0x2003"] {
        for (prop, want) in [("opacity", "0.985"), ("opacity_inactive", "0.96")] {
            assert_eq!(
                desktop
                    .server
                    .answer(&format!("getprop address:{address} {prop}")),
                want,
                "{address}"
            );
        }
    }
}

/// The binds of Tab, which windows.lua leaves to Omarchy or takes away.
fn labels(core: &Core) -> Vec<String> {
    let labels = core.binds.iter().map(|bind| bind.chord.label());
    labels.filter(|label| label.ends_with("TAB")).collect()
}

#[test]
fn alt_tab_belongs_to_whom_the_winmakase_config_says() {
    let mut desktop = desktop("alt-tab", &omarchy("alt-tab"));
    let settings = desktop.directory.join("config.toml");
    desktop.server.settings = Some(settings.clone());
    let mut taken = |text: Option<&str>| {
        match text {
            Some(text) => std::fs::write(&settings, text).unwrap(),
            None => assert!(!settings.exists()),
        }
        desktop.server.load();
        let core = desktop.server.core.borrow();
        assert!(core.errors.is_empty(), "{:?}", core.errors);
        labels(&core).len()
    };
    // Windows' switcher would list what is on every workspace.
    assert_eq!(taken(None), 2);
    assert_eq!(taken(Some("[keys]\nalt_tab = \"windows\"")), 0);
    assert_eq!(taken(Some("[keys]\nalt_tab = \"omarchy\"")), 2);
}

/// Omarchy starts the agent there as this does. What is started shows here as a key's name.
#[test]
fn the_console_opens_with_what_the_winmakase_config_says() {
    let start = omarchy("console");
    let mut desktop = desktop("console", &start);
    let defaults = desktop.directory.join("default/hypr/omarchy.lua");
    let started = r#"
hl.exec_cmd = function(command) hl.bind("SUPER + F12", hl.dsp.window.close(), { description = command }) end
"#;
    std::fs::write(defaults, DEFAULTS.to_owned() + started).unwrap();
    let settings = desktop.directory.join("config.toml");
    let config = desktop.directory.join("hyprland.lua");
    desktop.server.settings = Some(settings.clone());
    let mut starts = |text: &str, own: &str| {
        std::fs::write(&settings, text).unwrap();
        std::fs::write(&config, start.clone() + own).unwrap();
        desktop.server.load();
        let core = desktop.server.core.borrow();
        assert!(core.errors.is_empty(), "{:?}", core.errors);
        let chord = winmakase_hypr::keys::parse("SUPER+F12");
        let bind = core.binds.iter().find(|bind| bind.chord.same(&chord));
        bind.unwrap().options["description"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    // Read off default/hypr/qconsole.lua.
    let console =
        r#"hl.exec_cmd("omarchy-agent --pick", { workspace = "special:qconsole silent" })"#;
    let agent = "[keys]\nconsole = \"agent\"";
    let terminal = "[keys]\nconsole = \"terminal\"";
    assert_eq!(starts("", console), "omarchy-launch-terminal");
    assert_eq!(starts(terminal, console), "omarchy-launch-terminal");
    assert_eq!(starts(agent, console), "omarchy-agent --pick");
    // Whoever else starts the agent gets the agent.
    let elsewhere = r#"hl.exec_cmd("omarchy-agent --pick")"#;
    assert_eq!(starts("", elsewhere), "omarchy-agent --pick");
}

/// Windows shows its own screen for it, and the hook hears the keys all the same. Omarchy has
/// "Close all windows" there. Its binds are here as real Hyprland listed them.
#[test]
fn nobody_answers_ctrl_alt_del() {
    const DELETE: u16 = 0x2E;
    let listed: Vec<Value> = serde_json::from_str(include_str!(
        "../../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/one-monitor/binds.json"
    ))
    .unwrap();
    let written = listed.iter().map(|bind| {
        let mods = [(64, "SUPER"), (4, "CTRL"), (8, "ALT"), (1, "SHIFT")];
        let held = bind["modmask"].as_u64().unwrap();
        let mods = mods.iter().filter(|(bit, _)| held & bit != 0);
        let key = match bind["key"].as_str().unwrap() {
            "" => format!("code:{}", bind["keycode"]),
            key => key.to_owned(),
        };
        let mods: String = mods.map(|(_, name)| format!("{name} + ")).collect();
        format!("hl.bind(\"{mods}{key}\", hl.dsp.window.close())\n")
    });
    let written: String = written.collect();
    let own = |mods: &str| format!("hl.bind(\"{mods}\", hl.dsp.window.close())");
    let (alone, with_super) = (
        own("CTRL + ALT + DELETE"),
        own("SUPER + CTRL + ALT + Delete"),
    );
    // Omarchy has something on both.
    assert!(written.contains(&alone) && written.contains(&with_super));
    let own = format!("{alone}\n{with_super}");

    // What Omarchy has, and what a user writes down.
    for (name, config) in [("defaults", written), ("own", own)] {
        let desktop = desktop(&format!("sas-{name}"), &format!("{BINDS}\n{config}"));
        let core = desktop.server.core.borrow();
        assert!(core.errors.is_empty(), "{:?}", core.errors);
        let table = core.table.read().unwrap();
        assert!(table.matching(0, b'W'.into(), SUPER).count() > 0, "{name}");
        for more in [0, SHIFT, SUPER, SUPER | SHIFT] {
            let held = CTRL | ALT | more;
            assert_eq!(table.matching(0, DELETE, held).count(), 0, "{name} {more}");
        }
        // Nor does the list say so that the shell shows. Super+Ctrl+Delete has no Alt and stays.
        let labels = core.binds.iter().map(|bind| bind.chord.label());
        let mut labels = labels.map(|label| label.to_uppercase());
        let left = labels.find(|label| label.ends_with("DELETE"));
        let ours = (name == "defaults").then(|| "SUPER+CTRL+DELETE".to_owned());
        assert_eq!(left, ours);
        assert_eq!(labels.find(|label| label.ends_with("DELETE")), None);
    }
}

#[test]
fn a_chord_does_what_windows_has_on_it_until_somebody_says_otherwise() {
    let start = omarchy("chords");
    let defaults = std::env::temp_dir().join(format!(
        "winmakase-hypr-{}-chords/default/hypr/omarchy.lua",
        std::process::id()
    ));
    // As Omarchy has it, by the number of the key.
    let wider = r#"o.bind("SUPER + code:21", "Shrink window left", hl.dsp.window.close())"#;
    std::fs::write(defaults, DEFAULTS.to_owned() + VOICE + "\n" + wider).unwrap();
    let mut desktop = desktop("chords", &start);
    let settings = desktop.directory.join("config.toml");
    let config = desktop.directory.join("hyprland.lua");
    desktop.server.settings = Some(settings.clone());
    let mut does = |text: &str, own: &str, keys: &str| {
        std::fs::write(&settings, text).unwrap();
        std::fs::write(&config, start.clone() + own).unwrap();
        desktop.server.load();
        let core = desktop.server.core.borrow();
        assert!(core.errors.is_empty(), "{:?}", core.errors);
        let chord = winmakase_hypr::keys::parse(keys);
        let binds = core.binds.iter().filter(|bind| bind.chord.reads_as(&chord));
        let said = binds.map(|bind| {
            bind.options["description"]
                .as_str()
                .unwrap_or("")
                .to_owned()
        });
        said.collect::<Vec<_>>()
    };
    assert_eq!(does("", "", "SUPER+D"), ["Windows: show the desktop"]);
    let herdr = "SUPER+CTRL+RETURN";
    assert_eq!(does("", "", herdr), ["Windows: Narrator"]);
    let omarchys = "[keys.chords]\n\"Super+Ctrl+Return\" = \"omarchy\"";
    assert_eq!(does(omarchys, "", herdr), ["Herdr"]);
    let mine = "[keys.chords]\n\"Super+D\" = \"omarchy\"\n\"Super+E\" = \"windows\"";
    assert_eq!(does(mine, "", "SUPER+D"), ["Omavoice"]);
    assert_eq!(does(mine, "", "SUPER+E"), ["Windows: Explorer"]);
    assert!(does("", "", "SUPER+N").is_empty());
    assert_eq!(does("", "", "SUPER+Z"), [""]);
    let mine = "[keys.chords]\n\"Super+Z\" = \"windows\"";
    assert_eq!(does(mine, "", "SUPER+Z"), ["Windows: snap layouts"]);
    let mine = "[keys.chords]\n\"Super+N\" = \"windows\"";
    assert_eq!(
        does(mine, "", "SUPER+N"),
        ["Windows: notifications and the calendar"]
    );
    assert_eq!(does("", "", "SUPER+equal"), ["Shrink window left"]);
    let mine = "[keys.chords]\n\"Super+equal\" = \"windows\"";
    assert_eq!(
        does(mine, "", "SUPER+equal"),
        ["Windows: Magnifier, as Win+Plus"]
    );
    let own = r#"hl.unbind("SUPER + equal")"#;
    assert_eq!(does("", own, "SUPER+equal"), [""; 0]);
    let own = r#"hl.bind("SUPER + D", hl.dsp.window.close(), { description = "mine" })"#;
    assert_eq!(does("", own, "SUPER+D"), ["mine"]);
    let own = r#"hl.bind("SUPER + minus", hl.dsp.window.close()) hl.unbind("SUPER + code:20")"#;
    assert_eq!(does("", own, "SUPER+minus"), [""; 0]);
}

/// Omarchy starts programs of Linux' on these. Whoever has one keeps the chord as it was.
#[test]
fn a_chord_whose_program_is_not_there_does_what_windows_has() {
    let start = omarchy("without");
    let defaults = std::env::temp_dir().join(format!(
        "winmakase-hypr-{}-without/default/hypr/omarchy.lua",
        std::process::id()
    ));
    let chords = [
        ("SUPER+ALT+RETURN", "Tmux"),
        ("SUPER+SHIFT+ALT+M", "Music TUI"),
        ("SUPER+SHIFT+D", "Lazydocker"),
        ("SUPER+CTRL+K", "Herdr keybindings"),
    ];
    let binds = chords.map(|(keys, name)| format!("o.bind('{keys}', '{name}', 'x')\n"));
    let mut desktop = desktop("without", &start);
    let mut does = |there: &str| {
        let text = format!("there = '{there}'\n{DEFAULTS}{}", binds.concat());
        std::fs::write(&defaults, text).unwrap();
        desktop.server.load();
        let core = desktop.server.core.borrow();
        assert!(core.errors.is_empty(), "{:?}", core.errors);
        chords.map(|(keys, _)| {
            let chord = winmakase_hypr::keys::parse(keys);
            let bind = core.binds.iter().find(|bind| bind.chord.reads_as(&chord));
            bind.map_or("", |bind| {
                bind.options["description"].as_str().unwrap_or("")
            })
            .to_owned()
        })
    };
    assert_eq!(does(""), ["Terminal in a new tab", "Music", "", ""]);
    let docker = does("Docker Desktop.exe");
    assert_eq!(docker, ["Terminal in a new tab", "Music", "Docker", ""]);
    let linux = does("tmux cliamp lazydocker herdr");
    assert_eq!(linux, chords.map(|(_, name)| name));
}

/// Omarchy's list of keys, on Super+K, shows what each is called. It offered Super+L for the
/// layout, which locks the PC, and a reminder that nobody sets. The binds are as Omarchy has them.
#[test]
fn the_list_of_keys_says_what_each_does_here() {
    let words = |keys: &str, name: &str| format!("o.bind('{keys}', '{name}', 'x')\n");
    let does = |keys: &str, name: &str, does: &str| {
        format!("hl.bind('{keys}', {does}, {{ description = '{name}' }})\n")
    };
    let gone = [
        words("SUPER + L", "Cycle workspace layout"),
        words("XF86Display", "Cycle workspace layout"),
        does(
            "SUPER + ALT + code:10",
            "Switch to group window 1",
            "hl.dsp.group.active({ index = 1 })",
        ),
        does(
            "SUPER + CTRL + LEFT",
            "Move grouped window focus left",
            "hl.dsp.group.prev()",
        ),
        does(
            "SUPER + ALT + UP",
            "Move window to group on top",
            "hl.dsp.window.move({ into_group = 'u' })",
        ),
    ];
    let stay = [
        "hl.bind('SUPER + mouse:273', hl.dsp.window.resize(), { description = 'Resize window', mouse = true })\n".to_owned(),
        does("SUPER + mouse:272", "Move window", "hl.dsp.window.drag()"),
        does(
            "SUPER + SHIFT + UP",
            "Swap window up",
            "hl.dsp.window.swap({ direction = 'u' })",
        ),
        words("SUPER + CTRL + L", "Lock system"),
        words("SUPER + ALT + L", "Cycle workspace layout back"),
        words("SUPER + CTRL + R", "Set reminder"),
        words("SUPER + CTRL + ALT + R", "Show reminders"),
        words("SUPER + SLASH", "Monitor scaling up"),
    ];
    let start = omarchy("list");
    let mut desktop = desktop("list", &start);
    let defaults = desktop.directory.join("default/hypr/omarchy.lua");
    std::fs::write(
        defaults,
        format!("{DEFAULTS}{}{}", gone.concat(), stay.concat()),
    )
    .unwrap();
    desktop.server.load();
    let errors = desktop.server.core.borrow().errors.clone();
    assert!(errors.is_empty(), "{errors:?}");
    let listed = desktop.ask("j/binds");
    let listed = listed.as_array().unwrap().iter();
    let listed = listed.filter(|bind| bind["enabled"] == true);
    let listed: Vec<_> = listed
        .map(|bind| bind["description"].as_str().unwrap())
        .filter(|name| !name.is_empty())
        .collect();
    let count = |name: &str| listed.iter().filter(|listed| **listed == name).count();
    for name in [
        "Move window",
        "Resize window",
        "Swap window up",
        "Lock system",
        "Cycle workspace layout",
    ] {
        assert_eq!(count(name), 1, "{name} in {listed:?}");
    }
    for name in [
        "Set reminder (Windows' Clock)",
        "Show reminders (Windows' Clock)",
        "Clear reminders (Windows' Clock)",
        "Monitor scaling up (Windows' Settings)",
        "Monitor scaling down (Windows' Settings)",
        "Toggle laptop display (Windows' Settings)",
        "Hardware menu (Windows' Settings)",
        "Zoom in (Windows' Magnifier)",
        "Reset zoom (Windows' Magnifier)",
        "Transcode (not on Windows yet)",
        "Share (not on Windows yet)",
        "Terminal in a new tab",
        "Windows: Narrator",
    ] {
        assert_eq!(count(name), 1, "{name} in {listed:?}");
    }
    let untrue = ["Set reminder", "Show reminders", "Monitor scaling up"];
    let untrue = |name: &&str| untrue.contains(name) || name.contains("group");
    assert_eq!(listed.iter().find(|name| untrue(name)), None);
}

/// Our rules come with the program. A file of theirs in the user's folder once stopped an
/// older version from loading it.
#[test]
fn our_rules_run_after_omarchys_defaults_and_before_the_users_own() {
    let own = r#"hl.bind("ALT + TAB", hl.dsp.window.close())"#;
    let mut desktop = desktop("own-key", &(omarchy("own-key") + own));
    let settings = desktop.directory.join("config.toml");
    std::fs::write(&settings, "[keys]\nalt_tab = \"windows\"").unwrap();
    desktop.server.settings = Some(settings);
    desktop.server.load();
    let core = desktop.server.core.borrow();
    assert!(core.errors.is_empty(), "{:?}", core.errors);
    assert_eq!(labels(&core), ["ALT+TAB"]);
}

/// Omarchy binds both names of the key, which Linux has as two.
#[test]
fn shift_and_the_play_key_go_to_the_next_player_once() {
    const PLAY: u16 = 0xB3;
    let start = omarchy("play");
    let both = ["Pause", "Play"].map(|key| {
        format!("o.bind(\"SHIFT + XF86Audio{key}\", \"Switch media source\", \"switch\")\n")
    });
    let config = format!("winmakase-hypr-{}-play", std::process::id());
    let defaults = std::env::temp_dir().join(config);
    let defaults = defaults.join("default/hypr/omarchy.lua");
    std::fs::write(defaults, DEFAULTS.to_owned() + &both.concat()).unwrap();
    let desktop = desktop("play", &start);
    let core = desktop.server.core.borrow();
    assert!(core.errors.is_empty(), "{:?}", core.errors);
    let table = core.table.read().unwrap();
    assert_eq!(table.matching(0, PLAY, SHIFT).count(), 1);
}

#[test]
fn a_config_of_omarchys_that_misses_our_rules_says_so() {
    let elsewhere = desktop("missed", "o = {}");
    assert_eq!(elsewhere.server.core.borrow().errors.len(), 1);
    let not_omarchys = desktop("plain", "");
    assert_eq!(not_omarchys.server.core.borrow().errors.len(), 0);
}

#[test]
fn what_an_agent_opens_goes_to_omarchys_hidden_workspace_for_them() {
    let mut mock = Mock::new(1);
    mock.open(0x2001, "demo", "an agent's", "1");
    mock.state.windows[0].pid = AGENTS;
    let desktop = desktop_on(mock, "agents", &omarchy("agents"));
    desktop.server.core.borrow_mut().set_apart();
    let clients = desktop.ask("j/clients");
    let on = |address: &str| {
        let mut clients = clients.as_array().unwrap().iter();
        let client = clients.find(|c| c["address"] == address).unwrap();
        client["workspace"]["name"].clone()
    };
    assert_eq!(on("0x2001"), "special:agent");
    assert_eq!(on("0x1001"), "1");
}

/// The window manager has put it back after a restart. He may have fetched it from the agents'
/// workspace before, and the monitor's number is no longer the window manager's own idea.
#[test]
fn a_window_from_before_a_restart_stays_on_its_workspace() {
    let on = |kept: bool| {
        let name = if kept { "kept" } else { "not-kept" };
        let mut mock = Mock::new(1);
        mock.open(0x2001, "demo", "an agent's", "4");
        mock.state.monitors[0].displayed = Some("4".into());
        mock.state.windows[0].pid = AGENTS;
        mock.state.windows[0].kept = kept;
        let config =
            omarchy(name) + "o.workspaces = { workspace_id = function(_, slot) return slot end }\n";
        let desktop = desktop_on(mock, name, &config);
        let mut core = desktop.server.core.borrow_mut();
        core.set_apart();
        core.sync();
        let window = core.now.window(0x2001).unwrap();
        (
            core.now.monitors[0].active.clone(),
            window.workspace.clone(),
        )
    };
    let place = |shown: &str, window: &str| (shown.to_owned(), window.to_owned());
    assert_eq!(on(true), place("4", "4"));
    assert_eq!(on(false), place("2", "special:agent"));
}

/// As Omarchy's keyboard-layout widget reads it: two codes with a comma put it on the bar,
/// and its click sends a number. The names are XKB's own.
#[test]
fn windows_keyboard_layouts_are_told_as_hyprlands_are() {
    let desktop = desktop("layouts", "");
    let keyboard = || desktop.ask("j/devices")["keyboards"][0].clone();
    assert_eq!(keyboard()["layout"], "us");
    let now = layouts::of(&["en-US", "de-DE", "en-GB"], 0);
    desktop.server.core.borrow_mut().set_layouts(now);
    let events = || std::mem::take(&mut desktop.server.core.borrow_mut().outbox);
    events();
    assert_eq!(keyboard()["layout"], "us,de,gb");
    assert_eq!(keyboard()["active_keymap"], "English (US)");
    let switch = |to: &str| {
        desktop
            .server
            .answer(&format!("switchxkblayout keyboard {to}"))
    };
    assert_eq!(switch("1"), "ok");
    assert_eq!(events()[0].lines, ["activelayout>>keyboard,German"]);
    assert_eq!(keyboard()["active_layout_index"], 1);
    assert_eq!(switch("prev") + &switch("prev"), "okok");
    assert_eq!(keyboard()["active_keymap"], "English (UK)");
    assert_ne!(switch("3"), "ok");
}

/// "--check" on a real home once gave Omarchy's first ten workspaces to a pretend
/// monitor, for good.
#[test]
fn a_pretend_desktop_writes_nothing_down() {
    let mut desktop = desktop("pretend", "");
    let [new, marker] = ["new", "marker"].map(|name| desktop.directory.join(name));
    std::fs::write(&marker, "").unwrap();
    let config = format!(
        "local new, marker = [[{}]], [[{}]]
        assert(io.open(new, 'w'):write('0', 'a monitor'):close())
        assert(os.rename(marker, new) and os.remove(marker))
        assert(not os.remove(new) and io.open(marker, 'r'):close())",
        new.display(),
        marker.display()
    );
    std::fs::write(desktop.directory.join("hyprland.lua"), config).unwrap();
    desktop.server.core.borrow_mut().pretend = true;
    desktop.server.load();
    let errors = desktop.server.core.borrow().errors.clone();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(marker.exists() && !new.exists());
}

#[test]
fn keys_do_what_omarchy_means_by_them() {
    let desktop = desktop("keys", BINDS);
    assert_eq!(
        desktop.press("SUPER + LEFT"),
        [Action::FocusDirection(Direction::Left)]
    );
    assert_eq!(
        desktop.press("SUPER + SHIFT + RIGHT"),
        [Action::MoveDirection {
            window: 0x1001,
            direction: Direction::Right
        }]
    );
    assert_eq!(
        desktop.press("SUPER + F"),
        [Action::Fullscreen {
            window: 0x1001,
            maximized: false
        }]
    );
    assert_eq!(
        desktop.press("SUPER + F"),
        [Action::LeaveFullscreen(0x1001)]
    );
    assert_eq!(
        desktop.press("SUPER + SHIFT + code:11"),
        [Action::FollowTo {
            window: 0x1001,
            workspace: "2".into()
        }]
    );
}

/// Its timer is always due again when it has run, and the keys wait behind it.
#[test]
fn a_timer_that_takes_longer_than_its_interval_lets_others_have_their_turn() {
    let config = r#"
hl.timer(function()
  local since = os.clock()
  while os.clock() - since < 0.01 do end
end, { timeout = 1, type = "repeat" })
"#;
    let mut desktop = desktop("slow-timer", config);
    std::thread::sleep(Duration::from_millis(2));
    desktop.server.timers();
}

/// The loop has worked out how long it can rest by then.
#[test]
fn a_timer_that_a_handler_starts_is_in_time() {
    let config = r#"
hl.on("window.close", function() hl.timer(function() end, { timeout = 1, type = "oneshot" }) end)
"#;
    let mut desktop = desktop("handlers-timer", config);
    desktop.server.answer("dispatch hl.dsp.window.close()");
    let rest = desktop.server.turn();
    assert!(rest <= Duration::from_millis(1), "{rest:?}");
}

/// The focus goes to 0x1001 first.
#[test]
fn what_a_key_does_second_is_for_the_window_that_the_first_leaves_in_front() {
    let both = r#"hl.bind("SUPER + X", function()
  hl.dispatch(hl.dsp.focus({ direction = "l" }))
  hl.dispatch(hl.dsp.window.close())
end)"#;
    let one = desktop("close-both", both);
    let done = one.press_in("SUPER + X", 0x1002, false);
    assert_eq!(done[1..], [Action::Close(0x1001)]);
}

/// A window that is taken along has to be put down again, so only who hears of the release can
/// take one up. Any other bind for a button of the mouse was run at both, and then twice.
#[test]
fn a_button_of_the_mouse_takes_a_window_along_or_does_nothing() {
    let config = r#"
hl.bind("SUPER + mouse:272", hl.dsp.window.drag(), { mouse = true })
hl.bind("SUPER + mouse:273", hl.dsp.window.resize(), { mouse = true })
hl.bind("SUPER + X", hl.dsp.window.close(), { mouse = true })
hl.bind("SUPER + Y", hl.dsp.global("shell:it"), { mouse = true })
hl.bind("SUPER + Z", hl.dsp.global("shell:it"))
hl.bind("SUPER + W", function() hl.dispatch(hl.dsp.window.drag()) end)
"#;
    let one = desktop("mouse-binds", config);
    let hears = |keys| {
        let key = winmakase_hypr::keys::parse(keys).key.unwrap();
        let core = one.server.core.borrow();
        let table = core.table.read().unwrap();
        let on = table.on(key, winmakase_hypr::keys::SUPER);
        on.map(|entry| entry.both).collect::<Vec<_>>()
    };
    assert_eq!(hears("SUPER + mouse:272"), [true]);
    assert_eq!(hears("SUPER + mouse:273"), [true]);
    for never in ["SUPER + X", "SUPER + Y"] {
        assert!(hears(never).is_empty(), "{never}");
    }
    assert_eq!(hears("SUPER + Z"), [true]);
    assert_eq!(hears("SUPER + W"), [false]);

    let at = Some((300, 200));
    let front = Front {
        typing: Typing::default(),
        window: 0x1002,
        instead: false,
        unsure: false,
        at,
        button: Some(42),
    };
    let up = Action::PickUp {
        at: (300, 200),
        button: Some(42),
        resize: false,
    };
    assert_eq!(one.press_with("SUPER + mouse:272", Some(front)), [up]);
    assert_eq!(one.press_with("SUPER + W", Some(front)), []);
    // A press over Start belongs to the bind too. The panel stays up when
    // there is nothing to move. Only a live dispatch would ask it to leave.
    one.server.core.borrow_mut().dry_run = false;
    let panel = Front {
        window: 0x2000,
        ..front
    };
    for (keys, resize) in [("SUPER + mouse:272", false), ("SUPER + mouse:273", true)] {
        assert_eq!(
            one.press_with(keys, Some(panel)),
            [Action::PickUp {
                at: (300, 200),
                button: Some(42),
                resize,
            }]
        );
    }
}

/// The chord before it asked for another window, and that one never came. What can be undone is
/// done to the one that is in front.
#[test]
fn a_key_that_was_pressed_for_another_window_closes_none() {
    let one = desktop("close-instead", BINDS);
    let press = |keys| one.press_in(keys, 0x1002, true);
    assert_eq!(press("SUPER + W"), []);
    assert_ne!(press("SUPER + SHIFT + code:12"), []);
}

#[test]
fn the_shell_hears_of_a_workspace_before_anything_on_it() {
    let desktop = desktop("events", BINDS);
    desktop.press("SUPER + SHIFT + code:12");
    let events = desktop.events();
    let at = |line: &str| {
        events
            .iter()
            .position(|event| event == line)
            .unwrap_or_else(|| panic!("{line}: {events:?}"))
    };
    assert!(at("createworkspacev2>>3,3") < at("movewindowv2>>1002,3,3"));
    assert!(at("movewindowv2>>1002,3,3") < at("workspacev2>>3,3"));
    assert_eq!(desktop.ask("j/activeworkspace")["id"], 3);
    assert_eq!(desktop.ask("j/activewindow")["address"], "0x1002");
    assert_eq!(desktop.events(), Vec::<String>::new());
}

/// Every option there is, by what real Hyprland says of it: 407 that nobody has set, by some of
/// the other spellings it takes, and one of each kind that somebody has set. Omarchy's settings
/// ask for 76 of them, and one that isn't there counts as not supported.
#[test]
fn an_option_is_told_as_real_hyprland_tells_it() {
    let sheet =
        include_str!("../../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/defaults/options.txt");
    let desktop = desktop("options", "");
    let mut wrong = Vec::new();
    let (mut asked, mut scripts) = (0, 0);
    for step in sheet.split("\n\n") {
        let Some(request) = step.lines().find_map(|line| line.strip_prefix("> ")) else {
            continue;
        };
        let theirs: Vec<&str> = step.lines().filter_map(|l| l.strip_prefix("< ")).collect();
        let theirs = theirs.join("\n");
        let ours = desktop.server.answer(request);
        // What a script gets. Of gaps and gradients and a pair of numbers it gets a table that
        // nothing of Omarchy's reads, and of a colour how it was written.
        let script = |text: &str| {
            text.lines()
                .next()?
                .split_once(":1: ")
                .map(|(_, value)| value.to_owned())
        };
        let number = |text: &str| text.strip_prefix("number ")?.parse::<f64>().ok();
        let same = if let Some(theirs) = script(&theirs) {
            let ours = script(&ours).unwrap_or_default();
            let near = number(&ours).zip(number(&theirs));
            scripts += 1;
            let written = theirs.starts_with('{') || ours == "string rgba(11223344)";
            written || ours == theirs || near.is_some_and(|(a, b)| (a - b).abs() < 1e-6)
        } else if let Ok(theirs) = serde_json::from_str::<Value>(&theirs) {
            serde_json::from_str::<Value>(&ours).is_ok_and(|ours| ours == theirs)
        } else {
            ours.trim_end() == theirs.trim_end()
        };
        asked += 1;
        if !same {
            wrong.push(format!("{request}\n  {ours}\n  {theirs}"));
        }
    }
    let first = wrong.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    assert!(
        wrong.is_empty(),
        "{} of {asked} are wrong:\n{first}",
        wrong.len()
    );
    assert_eq!((asked, scripts), (878, 23));
}

/// Omarchy's tiled full screen tells a program that it fills the screen while it keeps its tile.
/// Windows has no word for that. The key did nothing, and the answer was "ok".
#[test]
fn a_program_can_not_be_told_that_it_fills_more_than_it_does() {
    let desktop = desktop("tiled-fullscreen", "");
    let ask = |internal: i32, client: i32| {
        let state = format!("{{ internal = {internal}, client = {client} }}");
        let answer = desktop
            .server
            .answer(&format!("dispatch hl.dsp.window.fullscreen_state({state})"));
        let fills = desktop.ask("j/activewindow")["fullscreen"].clone();
        (answer.contains("not available on Windows"), fills)
    };
    assert_eq!(ask(0, 2), (true, 0.into()));
    assert_eq!(ask(-1, 2), (true, 0.into()));
    assert_eq!(ask(1, 2), (true, 0.into()));
    assert_eq!(ask(2, 2), (false, 2.into()));
    // As it is, and then no more.
    assert_eq!(ask(-1, -1), (false, 2.into()));
    assert_eq!(ask(0, 0), (false, 0.into()));
}

/// Omarchy's shell holds notifications back over a film, 2, and shows them over a window that is
/// only maximised, 1. The workspace says of both that it has one, as in `full/covers.txt`.
#[test]
fn the_shell_sees_how_fullscreen_a_window_is() {
    let desktop = desktop("fullscreen", "");
    let says = |mode: &str, how: i64, event: &str| {
        let dispatch = format!("dispatch hl.dsp.window.fullscreen({{ mode = '{mode}' }})");
        desktop.server.answer(&dispatch);
        let told = desktop.events();
        assert_eq!(told, [event], "{mode}");
        assert_eq!(desktop.ask("j/activewindow")["fullscreen"], how, "{mode}");
        let over = desktop.ask("j/activeworkspace")["hasfullscreen"].clone();
        assert_eq!(over, how != 0, "{mode}");
    };
    says("maximized", 1, "fullscreen>>1");
    says("fullscreen", 2, "fullscreen>>1");
    says("fullscreen", 0, "fullscreen>>0");
}

#[test]
fn the_previous_workspace_is_there_after_it_emptied() {
    let desktop = desktop("previous", BINDS);
    let go = |to: &str| {
        let to = format!(r#"dispatch hl.dsp.focus({{ workspace = "{to}" }})"#);
        assert_eq!(desktop.server.answer(&to), "ok");
        desktop.ask("j/activeworkspace")["id"].clone()
    };
    go("4");
    desktop.events();
    go("1");
    let events = desktop.events();
    let at = |line: &str| events.iter().position(|event| event == line);
    // Hyprland names the window before the workspace it is on.
    assert!(at("activewindowv2>>1002").is_some(), "{events:?}");
    assert!(
        at("activewindowv2>>1002") < at("workspacev2>>1,1"),
        "{events:?}"
    );
    assert!(at("destroyworkspacev2>>4,4").is_some(), "{events:?}");
    assert_eq!(go("previous_per_monitor"), 4);
    assert_eq!(go("previous_per_monitor"), 1);
    // The other monitor never showed 4.
    let other = desktop
        .server
        .answer(r#"dispatch hl.dsp.focus({ monitor = "r" })"#);
    assert_eq!(other, "ok");
    let none = desktop
        .server
        .answer(r#"dispatch hl.dsp.focus({ workspace = "previous_per_monitor" })"#);
    assert_eq!(none, "error: no previous workspace");
}

#[test]
fn a_window_never_used_is_the_least_recent() {
    let desktop = desktop("recent", "");
    let order = |desktop: &Desktop| {
        let clients = desktop.ask("j/clients");
        let one = |client: &Value| client["focusHistoryID"].as_i64().unwrap();
        clients
            .as_array()
            .unwrap()
            .iter()
            .map(one)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&desktop), [1, 0]);
    desktop.server.answer("dispatch focuswindow address:0x1001");
    assert_eq!(order(&desktop), [0, 1]);
}

/// Omarchy's Super+Backspace, as its script has it.
fn toggle_transparency(desktop: &Desktop, address: &str) {
    let ask = |prop: &str| {
        let request = format!("getprop address:{address} {prop}");
        desktop.server.answer(&request)
    };
    let send = |what: &str| {
        let request = format!(r#"dispatch hl.dsp.window.{what}, window = "address:{address}" }})"#);
        assert_eq!(desktop.server.answer(&request), "ok");
    };
    if ask("opacity") == "1" && ask("opacity_inactive") == "1" {
        send(r#"tag({ tag = "+transparent""#);
        send(r#"set_prop({ prop = "opaque", value = "false""#);
    } else {
        send(r#"set_prop({ prop = "opaque", value = "toggle""#);
    }
}

#[test]
fn windows_are_as_see_through_as_omarchy_has_them() {
    let mut desktop = desktop(
        "fade",
        r#"
hl.window_rule({ match = { class = "Alacritty" }, opacity = "0.98 0.8", tag = "+see" })
hl.window_rule({ match = { tag = "transparent" }, opacity = "0.6 0.4" })
"#,
    );
    let faded = |desktop: &mut Desktop, act: &dyn Fn(&Desktop)| {
        desktop.trace.borrow_mut().clear();
        act(desktop);
        desktop.server.settle();
        let trace = desktop.trace.borrow().clone();
        let fades = trace.iter().filter_map(|action| match action {
            Action::Fade { window, alpha } => Some((*window, *alpha)),
            _ => None,
        });
        let mut fades: Vec<_> = fades.collect();
        fades.sort_unstable();
        fades
    };
    // The terminal got its opacity from the rule when the config loaded.
    let terminal = desktop
        .server
        .answer("getprop address:0x1001 opacity_inactive");
    assert_eq!(terminal, "0.8");
    let chrome = |desktop: &Desktop| toggle_transparency(desktop, "0x1002");
    assert_eq!(faded(&mut desktop, &chrome), [(0x1002, 153)]);
    let terminal = |desktop: &Desktop| {
        desktop.server.answer("dispatch focuswindow address:0x1001");
    };
    assert_eq!(
        faded(&mut desktop, &terminal),
        [(0x1001, 250), (0x1002, 102)]
    );
    assert_eq!(faded(&mut desktop, &chrome), [(0x1002, 255)]);
    assert_eq!(faded(&mut desktop, &chrome), [(0x1002, 102)]);
    // A tile lifted under blur is solid. Disabling blur while it is still
    // floating restores the theme's alpha, without waiting for a focus change.
    let blur = |desktop: &Desktop, on: bool| {
        desktop.server.answer(&format!(
            "eval hl.config({{ decoration = {{ blur = {{ enabled = {on} }} }} }})"
        ));
    };
    let float = |desktop: &Desktop| {
        desktop.server.answer("dispatch hl.dsp.window.float()");
    };
    blur(&desktop, true);
    desktop.server.settle();
    // The default dock requests blur too. That alone must leave the
    // terminal on its ordinary opacity, even while it floats.
    assert_eq!(faded(&mut desktop, &float), []);
    desktop.server.core.borrow_mut().loaded.push((
        desktop.directory.join("toggles/hypr/window-glassy.lua"),
        Some(std::time::SystemTime::UNIX_EPOCH),
    ));
    assert_eq!(faded(&mut desktop, &|d| blur(d, false)), []);
    assert_eq!(faded(&mut desktop, &|d| blur(d, true)), [(0x1001, 255)]);
    assert_eq!(faded(&mut desktop, &|d| blur(d, false)), [(0x1001, 250)]);
    assert_eq!(faded(&mut desktop, &|d| blur(d, true)), [(0x1001, 255)]);
    assert_eq!(faded(&mut desktop, &float), [(0x1001, 250)]);
    // A film is watched solid.
    let fullscreen = |desktop: &Desktop| {
        desktop
            .server
            .answer("dispatch hl.dsp.window.fullscreen({})");
    };
    assert_eq!(faded(&mut desktop, &fullscreen), [(0x1001, 255)]);
    assert_eq!(faded(&mut desktop, &|_| ()), []);
    assert_eq!(faded(&mut desktop, &fullscreen), [(0x1001, 250)]);
    let scratch = |d: &Desktop| {
        assert_eq!(d.server.answer("dispatch hl.dsp.window.move({ workspace = 'special:scratchpad', follow = false, window = 'address:0x1002' })"), "ok");
    };
    assert_eq!(faded(&mut desktop, &scratch), [(0x1002, 255)]);
}

#[test]
fn the_shell_can_tell_a_locked_session() {
    let mut mock = Mock::new(1);
    mock.locked = true;
    let desktop = desktop_on(mock, "locked", "");
    let blocked = desktop.ask("j/monitors")[0]["solitaryBlockedBy"].clone();
    assert_eq!(blocked, json!(["LOCK", "WINDOWED", "CANDIDATE"]));
}

#[test]
fn only_described_binds_say_what_they_run() {
    let desktop = desktop(
        "described",
        r#"
hl.bind("XF86PowerOff", hl.dsp.exec_cmd("power"), { locked = true })
hl.bind("SUPER + A", function() end)
hl.bind("SUPER + B", hl.dsp.exec_cmd("browser"), { description = "Browser" })
"#,
    );
    let list = desktop.server.answer("binds");
    let dispatchers: Vec<&str> = list
        .lines()
        .filter_map(|line| line.trim().strip_prefix("dispatcher: "))
        .collect();
    // What Omarchy's keybindings menu knows a Lua bind by, and so leaves out.
    assert_eq!(dispatchers[0], "HL.Dispatcher(exec_cmd)");
    assert!(dispatchers[1].starts_with("function: 0x"), "{list}");
    assert_eq!(dispatchers[2], "exec");
    assert!(list.contains("arg: browser"), "{list}");
}

#[test]
fn a_special_workspace_covers_and_uncovers() {
    let desktop = desktop("special", BINDS);
    desktop.press("SUPER + S");
    let monitor = desktop.ask("j/monitors")[0].clone();
    assert_eq!(monitor["activeWorkspace"]["id"], 1);
    assert_eq!(monitor["specialWorkspace"]["name"], "special:scratchpad");
    // The shell finds a workspace again by its address, in events as in lists.
    assert_eq!(monitor["specialWorkspace"]["address"], "special:scratchpad");
    let events = desktop.events();
    assert!(events.contains(&r"activespecial>>special:scratchpad,\\.\DISPLAY1".to_owned()));
    assert!(
        events.contains(&"createworkspacev2>>special:scratchpad,special:scratchpad".to_owned()),
        "{events:?}"
    );
    // The workspace underneath did not change, so the bar must not hear it did.
    assert!(
        !events.iter().any(|event| event.starts_with("workspacev2")),
        "{events:?}"
    );

    assert_eq!(
        desktop.press("SUPER + S"),
        [Action::FocusWorkspace("1".into())]
    );
    assert!(
        desktop
            .events()
            .contains(&r"activespecial>>,\\.\DISPLAY1".to_owned())
    );
}

/// Neither changes its place or its size, so no look finds it. Omarchy's panel said 144 Hz for as
/// long as nothing else changed.
#[test]
fn a_monitor_that_was_turned_over_says_so_to_whoever_asks() {
    let displays = two_displays([0, 0]);
    let desktop = desktop_showing(Mock::new(2), "over", "", displays.clone());
    let said = || [0, 1].map(|n| desktop.ask("j/monitors")[n]["transform"].clone());
    assert_eq!(said(), [0, 0]);
    displays.swap(&two_displays([0, 2]));
    assert_eq!(said(), [0, 2]);
    // And it stays so for the next look.
    desktop.events();
    let core = desktop.server.core.borrow();
    assert_eq!(core.now.monitors[1].transform, 2);
}

/// Windows has fewer monitors as soon as they go, and the window manager waits until it has said
/// the last of it. Whoever asked in between had the ones that stay be new ones, and Omarchy's
/// script gave their workspaces other numbers.
#[test]
fn asking_for_the_monitors_while_they_go_makes_none_of_them_a_new_one() {
    let displays = two_displays([0, 0]);
    let desktop = desktop_showing(Mock::new(2), "going", "", displays.clone());
    desktop.events();
    let before = desktop.ask("j/monitors");
    let first = r"\\.\DISPLAY1";
    let stays = displays.borrow_mut().remove(r"\\.\DISPLAY2").unwrap();
    // The one that stays gets the name of the one that went, as it may, or is there no more.
    for now in [HashMap::from([(first.to_owned(), stays)]), HashMap::new()] {
        displays.replace(now);
        let said = desktop.ask("j/monitors");
        assert_eq!(desktop.events(), [""; 0]);
        assert_eq!(said, before);
    }
}

#[test]
fn a_workspace_can_leave_from_under_a_special_one() {
    let desktop = desktop("under", BINDS);
    desktop.press("SUPER + S");
    let send = r#"dispatch hl.dsp.workspace.move({ workspace = "1", monitor = "r" })"#;
    assert_eq!(desktop.server.answer(send), "ok");
    let monitors = desktop.ask("j/monitors");
    assert_eq!(
        monitors[0]["specialWorkspace"]["name"],
        "special:scratchpad"
    );
    assert_eq!(monitors[1]["activeWorkspace"]["name"], "1");
    assert_ne!(monitors[0]["activeWorkspace"]["name"], "1");
    // Putting the special one away stays on its own monitor.
    desktop.press("SUPER + S");
    let monitors = desktop.ask("j/monitors");
    assert_eq!(monitors[0]["focused"], true, "{monitors}");
    assert_eq!(monitors[0]["specialWorkspace"]["name"], "", "{monitors}");
}

/// What a monitor is said to be when it is turned or scaled, by what real Hyprland said of the same
/// two. The panel that is built 1920 wide stays so however it hangs, and Omarchy turns the numbers
/// itself: for the panel with the displays, for its dropdown and for a window it floats.
///
/// Where a scaled monitor is, and so where the one beside it begins, is the only difference:
/// Hyprland counts that in its own units, and here it is as Windows has it. The shell compares it
/// with its screens, which begin where Windows says.
#[test]
fn a_monitor_that_is_turned_is_said_to_be_as_real_hyprland_says_it() {
    let sheet = include_str!("../../../tests/hyprkey/fixtures/0.57.2-11cbc6c5/turned/turned.txt");
    let steps: Vec<&str> = sheet.split("\n\n").collect();
    let reply = |step: &str| -> String {
        let lines = step.lines().filter_map(|line| line.strip_prefix("< "));
        lines.collect::<Vec<_>>().join("\n")
    };
    let is = |step: &&str, what: &str| step.lines().any(|line| line.starts_with(what));
    let mut seen = 0;
    for (at, step) in steps.iter().enumerate() {
        if !is(step, "> j/monitors") {
            continue;
        }
        let theirs: Value = serde_json::from_str(&reply(step)).unwrap();
        let theirs = theirs.as_array().unwrap();
        let (mut mock, mut turns, mut x) = (Mock::new(2), Vec::new(), 0);
        for (monitor, their) in mock.state.monitors.iter_mut().zip(theirs) {
            let turn = their["transform"].as_i64().unwrap();
            let (w, h) = if turn % 2 == 1 {
                (1080, 1920)
            } else {
                (1920, 1080)
            };
            (monitor.rect, monitor.work) = (Rect::new(x, 0, w, h), Rect::new(x, 0, w, h));
            monitor.scale = their["scale"].as_f64().unwrap();
            turns.push(turn);
            x += w;
        }
        let displays = two_displays([turns[0], turns[1]]);
        let desktop = desktop_showing(mock, &format!("turned-{seen}"), "", displays);
        let ours = desktop.ask("j/monitors");
        let scaled = theirs[0]["scale"] != 1;
        for (their, our) in theirs.iter().zip(ours.as_array().unwrap()) {
            for key in ["width", "height", "scale", "transform", "x", "y"] {
                let (their, our) = (their[key].as_f64(), our[key].as_f64());
                assert!(their == our || scaled && key == "x", "{key} in {step}");
            }
        }
        let lua = steps
            .get(at + 1)
            .filter(|step| is(step, "> eval local said"));
        if let Some(lua) = lua.filter(|_| !scaled) {
            let line = lua.lines().find_map(|line| line.strip_prefix("> "));
            let named = |text: String| {
                let text = text.replace(r"\\.\DISPLAY", "KEY-");
                let text = text.split_once("KEY-1").expect("the first one").1;
                text.lines().next().unwrap().trim().to_owned()
            };

            let ours = desktop.server.answer(line.unwrap());
            assert_eq!(named(ours), named(reply(lua)));
        }
        seen += 1;
    }
    assert_eq!(seen, 6);
}

/// By its own minimize button. The dock looks for it where Omarchy puts what it minimizes,
/// and brings it to the workspace in front.
#[test]
fn a_minimized_window_waits_where_omarchys_dock_looks_for_it() {
    let mut mock = Mock::new(2);
    mock.open(0x1003, "Notepad", "notes", "5");
    mock.minimize(0x1003);
    let desktop = desktop_on(mock, "minimized", "");
    let place = || {
        let clients = desktop.ask("j/clients");
        let mut all = clients.as_array().unwrap().iter();
        let window = all.find(|w| w["address"] == "0x1003").unwrap();
        (window["workspace"]["name"].clone(), window["tags"].clone())
    };
    let tags = json!(["omarchy-minimized-from-5"]);
    assert_eq!(place(), (json!("special:minimized"), tags.clone()));
    let numbers = || {
        let workspaces = desktop.ask("j/workspaces");
        let all = workspaces.as_array().unwrap().iter();
        all.map(|ws| ws["name"].clone()).collect::<Vec<Value>>()
    };
    assert!(
        !numbers().contains(&json!("5")),
        "nobody would see it there"
    );

    let bring = r#"dispatch hl.dsp.window.move({ workspace = "1", window = "address:0x1003" })"#;
    assert_eq!(desktop.server.answer(bring), "ok");
    assert_eq!(place(), (json!("1"), tags));
    assert!(!numbers().contains(&json!("special:minimized")));
}

/// Omarchy's command leaves a mark on the window first, which says where it goes when the dock is
/// turned off. The button of a window does not, and it does nothing without a dock, like the command.
#[test]
fn a_window_that_its_button_puts_away_can_come_back() {
    let home = format!("winmakase-hypr-{}-button", std::process::id());
    let settings = std::env::temp_dir().join(home).join("omarchy");
    std::fs::create_dir_all(&settings).unwrap();
    let desktop = desktop("button/hypr", "");
    for (dock, expected) in [("first-app", "special:minimized"), ("off", "1")] {
        let text = json!({ "dock": { "visibility": dock } }).to_string();
        std::fs::write(settings.join("shell.json"), text).unwrap();
        // The dock brings it back, and then its button is pressed: the window manager does that.
        for workspace in ["1", "special:minimized"] {
            let to = format!(
                r#"dispatch hl.dsp.window.move({{ workspace = "{workspace}", follow = false, window = "address:0x1001" }})"#
            );
            assert_eq!(desktop.server.answer(&to), "ok");
        }
        let clients = desktop.ask("j/clients");
        let mut all = clients.as_array().unwrap().iter();
        let window = all.find(|w| w["address"] == "0x1001").unwrap();
        assert_eq!(window["workspace"]["name"], expected);
        assert_eq!(window["tags"], json!(["omarchy-minimized-from-1"]));
    }
}

/// The window manager puts one into the dock that was minimised before it came. Without a dock that
/// would be out of reach.
#[test]
fn a_window_that_was_minimised_before_we_came_can_come_back() {
    for (dock, expected) in [("first-app", "special:minimized"), ("off", "1")] {
        let home = format!("winmakase-hypr-{}-before-{dock}", std::process::id());
        let settings = std::env::temp_dir().join(home).join("omarchy");
        std::fs::create_dir_all(&settings).unwrap();
        let text = json!({ "dock": { "visibility": dock } }).to_string();
        std::fs::write(settings.join("shell.json"), text).unwrap();
        let mut mock = Mock::new(2);
        mock.open(0x2001, "demo", "low", "1");
        let low = &mut mock.state.windows[0];
        (low.unplaced, low.state) = (true, WindowState::Minimized);
        let desktop = desktop_on(mock, &format!("before-{dock}/hypr"), "");
        let clients = desktop.ask("j/clients");
        let mut all = clients.as_array().unwrap().iter();
        let window = all.find(|w| w["address"] == "0x2001").unwrap();
        assert_eq!(window["workspace"]["name"], expected);
        assert_eq!(window["tags"], json!(["omarchy-minimized-from-1"]));
    }
}

#[test]
fn a_workspace_keeps_its_handle_when_its_number_changes() {
    let desktop = desktop(
        "renumber",
        r#"
        function renumber()
          local ws = hl.get_active_workspace()
          hl.dispatch(hl.dsp.workspace.change_id({ workspace = "1", id = 7 }))
          assert(ws.id == 7 and ws.name == "7", "the handle kept " .. tostring(ws.id))
          assert(hl.get_workspace(1) == nil)
          assert(hl.get_monitor("r").active_workspace.id == 2)
        end"#,
    );
    assert_eq!(desktop.server.answer("eval renumber()"), "ok");
    let events = desktop.events();
    assert!(
        events.contains(&"movewindowv2>>1001,7,7".to_owned()),
        "{events:?}"
    );
    assert!(events.contains(&"destroyworkspacev2>>1,1".to_owned()));
}

#[test]
fn a_config_always_finishes_loading() {
    let desktop = desktop(
        "broken",
        r#"
        hl.bind("SUPER + A", hl.dsp.no_op())
        hl.something_new({ a = 1 })
        hl.dsp.window.something_new()
        hl.dispatch(hl.dsp.group.toggle())
        error("a mistake")
        hl.bind("SUPER + B", hl.dsp.no_op())"#,
    );
    let core = desktop.server.core.borrow();
    assert_eq!(core.binds.len(), 1);
    assert_eq!(core.errors.len(), 1);
    assert!(core.errors[0].contains("a mistake"), "{:?}", core.errors);
}

#[test]
fn the_config_sees_a_posix_file_system() {
    let desktop = desktop("files", "");
    let here = paths::to_posix(&desktop.directory.to_string_lossy());
    let reply = desktop.server.answer(&format!(
        r#"eval local dir = "{here}"
        assert(io.open(dir), "a directory opens")
        assert(not io.open(dir .. "/missing"))
        local file = assert(io.open(dir .. "/a.lua", "w"))
        file:write("return 'one'\n")
        file:close()
        local text = assert(io.open(dir .. "/a.lua"))
        assert(#text:read("a") == 13, "no carriage returns")
        text:close()
        assert(dofile(dir .. "/a.lua") == "one")
        assert(require("a") == "one")
        assert(os.rename(dir .. "/hyprland.lua", dir .. "/a.lua"), "rename replaces")
        assert(os.getenv("PATH"):find("^/%a/"), "PATH reads as bash's does")"#
    ));
    assert_eq!(reply, "ok");
}

#[test]
fn the_shells_own_requests_work() {
    let desktop = desktop(
        "requests",
        r#"function on(id, monitor)
          assert(monitor == "\\\\.\\DISPLAY1", monitor)
          return function() hl.dispatch(hl.dsp.focus({ workspace = id })) end
        end"#,
    );
    // As the bar sends it: a device name it did not escape.
    assert_eq!(
        desktop.server.answer(r#"dispatch on(3, "\\.\DISPLAY1")"#),
        "ok"
    );
    assert_eq!(desktop.ask("j/activeworkspace")["id"], 3);
    // As the shell's Hyprland client sends it.
    assert_eq!(
        desktop.server.answer("dispatch focuswindow address:0x1001"),
        "ok"
    );
    assert_eq!(desktop.ask("j/activewindow")["address"], "0x1001");
    let both = desktop
        .server
        .answer("[[BATCH]]j/activeworkspace;j/clients");
    assert_eq!(both.split("\n\n\n").count(), 2);
}

#[test]
fn monitors_go_by_the_shells_names() {
    let mut desktop = desktop(
        "screens",
        r#"
hl.on("monitor.added", function() hl.dispatch(hl.dsp.focus({ workspace = 5 })) end)
hl.on("monitor.removed", function() hl.dispatch(hl.dsp.focus({ workspace = 9 })) end)
"#,
    );
    assert_eq!(desktop.monitors(), [r"\\.\DISPLAY1", r"\\.\DISPLAY2"]);

    let list = r#"winmakase/screens [{"name":"Panel 03","device":"\\\\.\\DISPLAY2","x":1920,"y":0},
        {"name":"Panel 0001","device":"\\\\.\\DISPLAY1","x":0,"y":0}]"#;
    assert_eq!(desktop.server.answer(list), "ok");
    assert_eq!(desktop.monitors(), ["Panel 0001", "Panel 03"]);
    assert_eq!(desktop.ask("j/clients")[0]["monitor"], 0);
    assert_eq!(desktop.ask("j/activeworkspace")["monitor"], "Panel 0001");
    // The shell takes the new monitor, hangs the workspaces on it, and only then
    // lets go of the old one.
    let events = desktop.events();
    let at = |line: &str| events.iter().position(|event| event.starts_with(line));
    let order = [
        at("monitoraddedv2>>0,Panel 0001,"),
        at("moveworkspacev2>>1,1,Panel 0001"),
        at("focusedmon>>Panel 0001,"),
        at(r"monitorremoved>>\\.\DISPLAY1"),
    ];
    assert!(
        order.iter().all(Option::is_some) && order.is_sorted(),
        "{events:?}"
    );
    // Neither the same list again nor an empty one, which comes while Windows
    // has no monitor, changes anything.
    assert_eq!(desktop.server.answer(list), "ok");
    assert_eq!(desktop.server.answer("winmakase/screens []"), "ok");
    assert_eq!(desktop.monitors(), ["Panel 0001", "Panel 03"]);
    assert!(desktop.events().is_empty());

    // Left out of the newest list: its device name again. The config hears of a
    // new name and not of a monitor gone, which would move its workspaces away.
    let one = r#"winmakase/screens [{"name":"Panel 03","device":"\\\\.\\DISPLAY2"}]"#;
    desktop
        .server
        .answer("dispatch hl.dsp.focus({ workspace = 1 })");
    assert_eq!(desktop.server.answer(one), "ok");
    assert_eq!(desktop.monitors(), [r"\\.\DISPLAY1", "Panel 03"]);
    desktop.trace.borrow_mut().clear();
    desktop.server.settle();
    let done = desktop.trace.borrow().clone();
    assert!(
        done.contains(&Action::FocusWorkspace("5".into())),
        "{done:?}"
    );
    assert!(
        !done.contains(&Action::FocusWorkspace("9".into())),
        "{done:?}"
    );

    assert_ne!(desktop.server.answer("winmakase/screens [{}]"), "ok");
    assert_eq!(desktop.monitors(), [r"\\.\DISPLAY1", "Panel 03"]);
}

/// Windows gives a monitor another device name when it comes back.
struct Replugged(Mock, Rc<Cell<bool>>);

impl Backend for Replugged {
    fn state(&mut self) -> Result<RawState, String> {
        let mut state = self.0.state()?;
        if self.1.get() {
            state.monitors[0].device = r"\\.\DISPLAY17".into();
        }
        Ok(state)
    }
    fn in_front(&self) -> Option<u64> {
        self.0.in_front()
    }
    fn typing(&self) -> Typing {
        self.0.typing()
    }
    fn run(&mut self, action: &Action) -> Result<(), Refused> {
        self.0.run(action)
    }
    fn look(&mut self, look: &Look) -> Result<(), Refused> {
        self.0.look(look)
    }
    fn listen(&mut self, _: Box<dyn Fn() + Send>) {}
    fn release(&mut self) {}
    fn way_out(&self) -> fn() {
        || ()
    }
    fn locked(&self) -> bool {
        false
    }
}

#[test]
fn a_monitor_keeps_its_name_while_windows_renames_its_device() {
    let file = std::env::temp_dir().join(format!("winmakase-hypr-{}.lua", std::process::id()));
    std::fs::write(&file, "").unwrap();
    let back = Rc::new(Cell::new(false));
    let backend = Replugged(Mock::new(1), back.clone());
    let mut server = Server::new(
        Box::new(backend),
        Rc::new(Windows::default()),
        Box::new(HashMap::new),
        file.clone(),
        true,
    )
    .unwrap();
    server.load();
    let name = |server: &Server| -> String {
        server.core.borrow_mut().dirty = true;
        let monitors: Value = serde_json::from_str(&server.answer("j/monitors")).unwrap();
        monitors[0]["name"].as_str().unwrap().to_owned()
    };
    server.answer(r#"winmakase/screens [{"name":"Panel 0001","device":"\\\\.\\DISPLAY1"}]"#);
    assert_eq!(name(&server), "Panel 0001");
    back.set(true);
    assert_eq!(name(&server), "Panel 0001");
    // The shell's next list decides again, and here it has a second one of these.
    server.answer(r#"winmakase/screens [{"name":"Panel 0001 (2)","device":"\\\\.\\DISPLAY17"}]"#);
    assert_eq!(name(&server), "Panel 0001 (2)");
    // One without a name of its own goes by whatever Windows calls it now.
    server.answer(r#"winmakase/screens [{"name":"\\\\.\\DISPLAY17","device":"\\\\.\\DISPLAY17"}]"#);
    assert_eq!(name(&server), r"\\.\DISPLAY17");
    back.set(false);
    assert_eq!(name(&server), r"\\.\DISPLAY1");
    let _ = std::fs::remove_file(file);
}

/// A theme brings a file of its own, and a config goes on without one.
#[test]
fn a_file_that_a_config_went_on_without_counts_once_it_is_there() {
    let mut desktop = desktop_on(Mock::new(1), "theme", "pcall(require, 'colours')");
    assert!(!desktop.server.config_changed());
    let theme = "hl.config({ general = { col = { active_border = 'rgb(81a1c1)' } } })";
    std::fs::write(desktop.directory.join("colours.lua"), theme).unwrap();
    assert!(desktop.server.config_changed());
    desktop.server.load();
    assert!(!desktop.server.config_changed());
    let answer = desktop.server.answer("getoption general:col.active_border");
    assert!(answer.contains("81a1c1"), "{answer}");
}
