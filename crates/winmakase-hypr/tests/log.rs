//! The ordinary log and what must not be in it. In a program of its own, because a
//! process has one log.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::channel;
use winmakase_hypr::backend::mock::Mock;
use winmakase_hypr::log;
use winmakase_hypr::native;
use winmakase_hypr::windows::Windows;
use winmakase_hypr_core::server::{Message, Server};

const CONFIG: &str = r#"
io.popen("cmd.exe /c echo lemur"):read("a")
print("badger")
hl.layer_rule({ namespace = "ocelot" })
hl.window_rule({ match = { title = "kiwi(" }, float = true })
hl.on("window.title", function(window) print(window.title) end)
hl.on("window.active", function(window) error("no use for " .. window.title) end)
hl.bind("SUPER + T", hl.dsp.exec_cmd("notes.exe --to giraffe"), { description = "Notes" })
hl.bind("SUPER + K", hl.dsp.send_shortcut({ mods = "CTRL", key = "V", window = "title:quokka" }))
hl.bind("SUPER + B", function() hl.dispatch("pangolin") end)
hl.bind("SUPER + E", function()
  error("tapir")
end)
error("heron")
"#;

const REQUESTS: [&str; 11] = [
    "dispatch exec A=1 notes.exe marmot",
    "dispatch exec C:/tools/paint.exe osprey",
    "dispatch focuswindow title:lynx",
    "dispatch hl.dsp.window.close({ window = 'title:wombat' })",
    "dispatch hl.dsp.window.set_prop({ prop = 'puffin', value = 'gannet' })",
    "dispatch hl.dsp.bison()",
    "[[BATCH]]dispatch exec notes.exe dingo;j/clients",
    "eval error('ferret')",
    "keyword general:gaps_in stoat",
    "unheard_of jackal",
    r#"winmakase/screens [{"name":"magpie","device":"\\\\.\\DISPLAY1"}]"#,
];

/// Everything above that is a title, an argument or a text of the config's.
const OUTSIDE: [&str; 23] = [
    "zebra", "lemur", "badger", "ocelot", "kiwi", "giraffe", "quokka", "pangolin", "tapir",
    "heron", "marmot", "osprey", "lynx", "wombat", "puffin", "gannet", "bison", "dingo", "ferret",
    "stoat", "jackal", "magpie", "mongoose",
];

/// Loads the config, presses its chords, asks the requests, and gives back the log.
fn session(trace: bool) -> String {
    // Longer than Lua's source description even with a short temporary path.
    // The last part of the folder must still appear only in the trace.
    let folder = std::env::temp_dir().join(format!(
        "winmakase-log-in-a-long-configuration-directory-{}-mongoose",
        std::process::id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let (config, file) = (folder.join("hyprland.lua"), folder.join("hyprland.log"));
    std::fs::write(&config, CONFIG).unwrap();
    log::open(Some(&file), false, trace, native::hurry);

    let mut mock = Mock::new(1);
    mock.open(0x1001, "chrome", "Payroll zebra", "1");
    let displays = Box::new(HashMap::new);
    let mut server = Server::new(
        Box::new(mock),
        Rc::new(Windows::default()),
        displays,
        config,
        true,
    )
    .unwrap();
    server.load();
    server.settle();
    let binds: Vec<i64> = server.core.borrow().binds.iter().map(|b| b.id).collect();
    for id in binds {
        server.handle(Message::Key {
            id,
            down: true,
            ticket: 0,
            cause: None,
            press: None,
            front: None,
        });
        server.settle();
    }
    for request in REQUESTS {
        let (reply, _answer) = channel();
        server.handle(Message::Request(request.into(), reply, 0, None));
        server.settle();
    }
    log::finish();
    let log = std::fs::read_to_string(&file).unwrap();
    log::open(None, false, false, native::hurry);
    let _ = std::fs::remove_dir_all(&folder);
    log
}

/// The log is always on and nobody asked for it, so whoever reads it may learn which
/// programs ran and not what they were given. The same with the trace shows that all of
/// it did pass by.
#[test]
fn titles_and_arguments_need_the_trace() {
    let all = session(true);
    for word in OUTSIDE {
        assert!(all.contains(word), "{word} never got there:\n{all}");
    }
    let first = all.lines().next().unwrap();
    assert!(first.contains("window titles, command lines"), "{first}");

    let log = session(false);
    for word in OUTSIDE {
        assert!(!log.contains(word), "{word} is in the log:\n{log}");
    }
    for said in [
        "would run notes.exe\n",
        "would run bash\n",
        "would run paint.exe\n",
        "us dispatch -> ok\n",
        "us eval -> not ok\n",
        "key SUPER+T took ",
        "ERROR bind: failed at hyprland.lua:12\n",
        "ERROR on window.active: failed at hyprland.lua:7\n",
        "ERROR config, see hyprctl configerrors: failed at hyprland.lua:14\n",
    ] {
        assert!(log.contains(said), "no {said:?}:\n{log}");
    }
}
