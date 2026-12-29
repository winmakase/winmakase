//! The profile log and what must never be in it. In a program of its own, because the
//! log is on for a whole process.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::channel;
use winmakase_hypr::backend::mock::Mock;
use winmakase_hypr::exec;
use winmakase_hypr::hook;
use winmakase_hypr::server;
use winmakase_hypr::summary;
use winmakase_hypr::windows::Windows;
use winmakase_hypr_core::exec::Environment;
use winmakase_hypr_core::server::{Message, Server};

const SHIFT: u16 = 0xA0;
const CTRL: u16 = 0xA2;
const SUPER: u16 = 0x5B;
const LEFT: u16 = 0x25;

/// A key down and up, with others held around it.
fn tap(held: &[u16], key: u16) -> Vec<(u16, bool)> {
    let downs = held.iter().chain([&key]).map(|code| (*code, true));
    let ups = [&key].into_iter().chain(held.iter().rev());
    downs.chain(ups.map(|code| (*code, false))).collect()
}

/// What typing this text sends. Capitals take Shift.
fn typed(text: &str) -> Vec<(u16, bool)> {
    let key = |c: char| {
        let held: &[u16] = if c.is_ascii_uppercase() {
            &[SHIFT]
        } else {
            &[]
        };
        tap(held, c.to_ascii_uppercase() as u16)
    };
    text.chars().flat_map(key).collect()
}

fn read(folder: &Path) -> String {
    winmakase_profile::finish();
    let files = std::fs::read_dir(folder).unwrap().flatten();
    let mut paths: Vec<_> = files.map(|file| file.path()).collect();
    paths.sort();
    let texts = paths
        .iter()
        .map(|path| std::fs::read_to_string(path).unwrap());
    texts.collect()
}

/// The lines without their times and numbers. A machine that stalls gives any event
/// a line of its own, so such a line is only checked for saying nothing new.
fn shape(text: &str) -> BTreeSet<String> {
    let numbers = regex::Regex::new(r"\d+").unwrap();
    let mut lines = BTreeSet::new();
    for line in text.lines() {
        let line = numbers.replace_all(line, "0").into_owned();
        let what = line.splitn(4, ' ').nth(3).unwrap().to_owned();
        let event = what.split(' ').next().unwrap();
        let whole = [
            "start", "minute", "chord", "unbound", "shortcut", "program", "load", "config",
        ];
        if whole.contains(&event) {
            lines.insert(what);
        } else {
            let known = ["name", "cause", "us", "wait"];
            let mut fields = what.split(' ').skip(1);
            assert!(fields.all(|field| known.contains(&field.split('=').next().unwrap())));
        }
    }
    lines
}

/// The hook sees every key on the machine. With the log on, two people who type
/// different things and press the same chords leave the same log.
#[test]
fn nothing_typed_is_in_the_log() {
    let folder = std::env::temp_dir().join(format!("winmakase-profile-{}", std::process::id()));
    let config = folder.join("hyprland.lua");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        &config,
        r#"hl.bind("SUPER + LEFT", hl.dsp.focus({ direction = "l" }), { description = "Focus left" })"#,
    )
    .unwrap();
    let logs = folder.join("logs");
    let build = winmakase_profile::Build {
        version: "1",
        commit: "abc",
        profile: "dev",
    };
    winmakase_profile::start_in(&logs, "hypr", build).unwrap();

    let mut mock = Mock::new(1);
    mock.open(0x1001, "chrome", "Payroll zebra", "1");
    mock.open(0x1002, "Alacritty", "ssh walrus", "1");
    let displays = Box::new(HashMap::new);
    let mut server = Server::new(
        Box::new(mock),
        Rc::new(Windows::default()),
        displays,
        config.clone(),
        true,
    )
    .unwrap();
    server.load();
    server.settle();
    // Has arguments, one of them before the program.
    let start = |line: &str| {
        let child = exec::spawn(line, &Environment::default(), None);
        child.unwrap().wait().unwrap();
    };
    start("cmd.exe /c exit 0 giraffe");
    let loading = read(&logs);

    // Neither ordinary typing nor AltGr is a shortcut. Even Super can be
    // stuck after a missed release. Don't name a whole line typed after it.
    let mut session = |text: &str| {
        let table = server.core.borrow().table.clone();
        let mut keys = tap(&[SUPER], LEFT);
        keys.extend(typed(text));
        keys.push((SUPER, true));
        keys.extend(tap(&[SHIFT], u16::from(b'Q')));
        keys.extend(typed(text));
        keys.push((SUPER, false));
        keys.push((CTRL, true)); // The next Ctrl down is a repeat.
        keys.extend(tap(&[CTRL], b'C'.into()));
        keys.extend(tap(&[CTRL, SHIFT], b'V'.into()));
        keys.extend(tap(&[0xA4], 9));
        keys.extend(tap(&[SUPER], LEFT));
        let before = read(&logs).len();
        let events = hook::rehearse(table, &keys);
        for event in events {
            server.handle(server::message(event).unwrap());
            server.settle();
        }
        read(&logs)[before..].to_owned()
    };
    let one = session("hunter2 IS my Password");
    let other = session("x");
    assert_eq!(shape(&one), shape(&other));
    assert_eq!(one.matches(" unbound ").count(), 1);
    assert!(one.contains(" unbound name=SUPER+SHIFT+code:24 "), "{one}");
    let shortcuts: Vec<_> = one
        .lines()
        .filter(|line| line.contains(" shortcut "))
        .collect();
    assert_eq!(shortcuts.len(), 6, "{one}");
    for (name, ms) in [("CTRL+C", 2), ("CTRL+SHIFT+V", 2), ("ALT+TAB", 1)] {
        let line = shortcuts
            .iter()
            .find(|s| s.contains(&format!(" name={name} ")))
            .unwrap();
        assert!(line.contains(&format!(" held_ms={ms} ")), "{line}");
        assert!(
            line.contains(" result=passed ")
                && line.contains(" held=")
                && line.contains(" windows=")
                && line.contains(" class=")
        );
    }
    assert!(
        shortcuts
            .iter()
            .any(|line| line.contains(" name=SUPER+LEFT ")
                && line.contains(" held_ms=1 ")
                && line.contains(" action=focus ")
                && line.contains(" result=bound "))
    );

    let all = read(&logs);
    assert_eq!(one.matches(" chord name=SUPER+LEFT cause=k").count(), 2);
    assert!(summary::summarise(&all).contains("SUPER+LEFT                   4"));
    // How many keys went by would say how long a password is.
    let typing = " minute event=hook median=";
    assert_eq!(all.matches(typing).count(), 2);
    assert_eq!(all.matches(" minute event=hook ").count(), 4);
    // Each read flushes a minute, so check these separately from the two
    // sessions above. Report every leaking case, even when several fail.
    let mut leaked = Vec::new();
    for (case, keys) in [
        ("plain", typed("some Plain Text")),
        ("shift", tap(&[SHIFT], b'T'.into())),
        ("right Alt", tap(&[0xA5], b'Q'.into())),
        (
            "Alt+0169",
            vec![
                (0xA4, true),
                (0x60, true),
                (0x60, false),
                (0x61, true),
                (0x61, false),
                (0x66, true),
                (0x66, false),
                (0x69, true),
                (0x69, false),
                (0xA4, false),
            ],
        ),
        ("Super+Alt+keypad", tap(&[SUPER, 0xA4], 0x65)),
        ("Ctrl+Alt", tap(&[CTRL, 0xA4], b'E'.into())),
        ("AltGr+Shift", tap(&[CTRL, 0xA5, SHIFT], b'2'.into())),
        ("Super+Ctrl+Alt", tap(&[SUPER, CTRL, 0xA4], b'Q'.into())),
        ("Super+right Alt", tap(&[SUPER, 0xA5], b'Q'.into())),
        (
            "release",
            vec![(CTRL, true), (b'C'.into(), false), (CTRL, false)],
        ),
    ] {
        let before = read(&logs).len();
        hook::rehearse(server.core.borrow().table.clone(), &keys);
        let after = read(&logs);
        let added = &after[before..];
        if added.contains(" held_ms=")
            || added.contains(" shortcut ")
            || added.contains(" unbound ")
            || added.contains(" chord name=")
        {
            leaked.push(case);
        }
    }
    assert!(
        leaked.is_empty(),
        "unexpected shortcut records for {leaked:?}"
    );
    assert!(loading.contains(" program name=cmd.exe us="), "{loading}");
    for never in [
        "zebra",
        "walrus",
        "giraffe",
        "exit",
        "Focus left",
        "hunter",
        "HUNTER",
    ] {
        assert!(!all.contains(never), "{never} is in the log:\n{all}");
    }
    // A workspace changed without a chord, and the log did not say who had asked for that. Now it
    // does, and still not for what.
    let asks = |request: &str, server: &mut Server| {
        let before = read(&logs).len();
        let from = winmakase_hypr::ipc::changes(request).then(|| "giver".to_owned());
        server.handle(Message::Request(request.into(), channel().0, 0, from));
        read(&logs)[before..].to_owned()
    };
    let walrus = "dispatch hl.dsp.focus({ window = 'title:walrus' })";
    for request in [walrus, &format!("[[BATCH]]j/clients;{walrus}")] {
        let said = asks(request, &mut server);
        assert!(
            said.contains(" request name=") && said.contains(" from=giver"),
            "{said}"
        );
        assert!(!said.contains("walrus"), "{said}");
    }
    assert!(!asks("j/clients", &mut server).contains(" from="));
    winmakase_profile::end("asked");
    let all = read(&logs);
    let last = all.lines().next_back().unwrap();
    assert!(last.contains(" hypr end name=asked "), "{last}");

    let _ = std::fs::remove_file(config);
    for file in std::fs::read_dir(&logs).unwrap().flatten() {
        let _ = std::fs::remove_file(file.path());
    }
    let _ = std::fs::remove_dir(&logs);
    let _ = std::fs::remove_dir(&folder);
}
