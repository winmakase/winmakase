//! What Windows itself does with the Windows key, which is Super here. Omarchy's binds come
//! before these, and what nothing is bound to stays with Windows.

use crate::core::Bind;
use crate::keys::{self, Chord};
use crate::settings::{Settings, Whose};
use std::fmt::Write;

/// From Microsoft's list for Windows 11, and the Game Bar's own. A 1 stands for the number row.
const WINDOWS: &[(&str, &str)] = &[
    ("A", "quick settings"),
    ("B", "the taskbar's corner"),
    ("C", "Copilot, or search"),
    ("D", "show the desktop"),
    ("E", "Explorer"),
    ("F", "Feedback Hub"),
    ("G", "the Game Bar"),
    ("H", "voice typing"),
    ("I", "Settings"),
    ("J", "Recall"),
    ("K", "cast the screen"),
    ("M", "minimize everything"),
    ("N", "notifications and the calendar"),
    ("O", "lock the screen's orientation"),
    ("P", "which screens to use"),
    ("Q", "search"),
    ("R", "the Run box"),
    ("S", "search"),
    ("T", "go through the taskbar"),
    ("U", "accessibility settings"),
    ("V", "clipboard history"),
    ("W", "Widgets"),
    ("X", "the menu behind Start"),
    ("Y", "Mixed Reality"),
    ("Z", "snap layouts"),
    ("1", "the taskbar's first app"),
    ("Left", "snap the window to the left"),
    ("Right", "snap the window to the right"),
    ("Up", "maximize the window"),
    ("Down", "minimize the window"),
    ("Tab", "Task View"),
    ("Space", "next keyboard layout"),
    ("Escape", "close Magnifier"),
    ("Home", "minimize the other windows"),
    ("Print", "save a screenshot"),
    ("Pause", "about this PC"),
    ("Comma", "peek at the desktop"),
    ("Period", "emoji"),
    ("Semicolon", "emoji"),
    (
        "Slash",
        "convert what was typed again (Japanese and others)",
    ),
    ("Equal", "Magnifier, as Win+Plus"),
    ("Minus", "Magnifier"),
    ("Shift+A", "go to a tip of Windows'"),
    ("Shift+M", "bring minimized windows back"),
    ("Shift+R", "record a part of the screen"),
    ("Shift+S", "a screenshot of a part of the screen"),
    ("Shift+T", "copy text from the screen"),
    ("Shift+V", "go through the notifications"),
    ("Shift+1", "one more of the taskbar's first app"),
    ("Shift+Left", "move the window to the monitor on the left"),
    ("Shift+Right", "move the window to the monitor on the right"),
    ("Shift+Up", "stretch the window up and down"),
    ("Shift+Down", "undo stretching it"),
    ("Shift+Space", "previous keyboard layout"),
    ("Shift+Return", "full screen for a Store app"),
    (COPILOT, "Copilot"),
    ("Ctrl+C", "colour filters"),
    ("Ctrl+D", "a new virtual desktop"),
    ("Ctrl+F", "find PCs on the network"),
    ("Ctrl+Q", "Quick Assist"),
    ("Ctrl+V", "sound outputs"),
    ("Ctrl+1", "the last window of the taskbar's first app"),
    ("Ctrl+Left", "the virtual desktop on the left"),
    ("Ctrl+Right", "the virtual desktop on the right"),
    ("Ctrl+F4", "close the virtual desktop"),
    ("Ctrl+Space", "the keyboard layout before"),
    ("Ctrl+Return", "Narrator"),
    ("Ctrl+Shift+B", "wake a black screen"),
    ("Ctrl+Shift+1", "the taskbar's first app as administrator"),
    ("Alt+B", "HDR"),
    ("Alt+D", "the date and time"),
    ("Alt+G", "record what just happened (Game Bar)"),
    ("Alt+K", "mute the microphone"),
    ("Alt+R", "record the screen (Game Bar)"),
    ("Alt+1", "the menu of the taskbar's first app"),
    ("Alt+Up", "snap the window to the top"),
    ("Alt+Down", "snap the window to the bottom"),
    ("Alt+Print", "a screenshot (Game Bar)"),
];

/// Where Omarchy's own needs something that Windows has not got yet, and Windows' is worth having
/// beside our tiling. As soon as Omarchy's works here, its line goes.
const NOT_YET: &[&str] = &["D", "G", "Alt+G", "Alt+K", "Ctrl+Return"];

const LOCK: &str = "L";
const COPILOT: &str = "Shift+code:201";

fn chord(keys: &str) -> Chord {
    keys::parse(&format!("SUPER+{keys}"))
}

fn shown(keys: &str) -> String {
    match keys {
        COPILOT => "The Copilot key".into(),
        _ => format!("Win+{keys}"),
    }
}

/// Windows shows its own screen for Ctrl+Alt+Del whatever we do, and the hook hears the keys all
/// the same. Omarchy closes every window there, and people press it when the PC hangs. So nobody
/// can have it, nor with more keys held: Windows is not told of our Super. Win+L is the other
/// one. It locks the PC, and the list of keys must not offer it for anything else.
pub fn is_kept(asked: &Chord) -> bool {
    let kept = keys::parse("CTRL + ALT + DELETE");
    asked.reads_as(&chord(LOCK)) || asked.key == kept.key && asked.mods & kept.mods == kept.mods
}

/// What comes instead of Windows' own: the first of the binds that keep the key.
fn taken<'a>(binds: &'a [Bind], chord: &Chord) -> Option<&'a Bind> {
    let keeps = |bind: &&Bind| bind.chord.reads_as(chord) && !bind.is("non_consuming");
    binds.iter().find(keeps)
}

/// The chords that do what Windows has on them, and what that is, if we know: those that the
/// user's config says, and [`NOT_YET`] unless it says otherwise.
pub fn given(settings: &Settings) -> Vec<(Chord, Option<&'static str>)> {
    let said = |chord: &Chord| settings.chords.iter().find(|(of, _)| of.reads_as(chord));
    let ours = NOT_YET.iter().map(|keys| chord(keys));
    let ours = ours.filter(|chord| said(chord).is_none());
    let theirs = settings.chords.iter();
    let theirs = theirs.filter(|(_, whose)| *whose == Whose::Windows);
    let all = ours.chain(theirs.map(|(chord, _)| chord.clone()));
    all.map(|chord| (chord.clone(), windows_has(&chord)))
        .collect()
}

fn windows_has(asked: &Chord) -> Option<&'static str> {
    let label = asked.label();
    let (keys, digit) = label.rsplit_once('+')?;
    let number = digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit();
    let row = if number {
        keys::parse(&format!("{keys}+1"))
    } else {
        asked.clone()
    };
    let mut windows = WINDOWS.iter();
    let found = windows.find(|(keys, _)| chord(keys).reads_as(&row));
    found.map(|(_, what)| *what)
}

/// How a bind is called that has Windows do its own.
const GIVEN: &str = "Windows: ";

pub fn description(what: Option<&str>) -> String {
    format!("{GIVEN}{}", what.unwrap_or("what it has there"))
}

/// Of one chord with Super, if Windows has something on it.
pub fn of(binds: &[Bind], settings: &Settings, asked: &Chord) -> Option<String> {
    if asked.reads_as(&chord(LOCK)) {
        return Some("Win+L locks the PC, and nobody can change that".into());
    }
    let what = windows_has(asked)?;
    Some(match taken(binds, asked) {
        Some(bind) => match why_given(bind, settings) {
            Some(why) => format!("this is Windows' own ({what}), {why}"),
            None => format!("this comes before Windows' own ({what})"),
        },
        None => format!("this stays Windows' own ({what})"),
    })
}

fn why_given(bind: &Bind, settings: &Settings) -> Option<&'static str> {
    let description = bind.options["description"].as_str()?;
    description.starts_with(GIVEN).then(|| {
        let mut said = settings.chords.iter();
        match said.any(|(chord, _)| chord.reads_as(&bind.chord)) {
            true => "as your config.toml says",
            false => "as Omarchy's does not work here yet",
        }
    })
}

/// All of them, in three lists.
pub fn all(binds: &[Bind], settings: &Settings) -> String {
    let (mut ours, mut given, mut theirs) = (String::new(), String::new(), String::new());
    for (keys, what) in WINDOWS {
        let name = shown(keys);
        let _ = match taken(binds, &chord(keys)) {
            Some(bind) => match why_given(bind, settings) {
                Some(why) => writeln!(given, "  {name:17} {what}, {why}"),
                None => {
                    let does = bind.options["description"].as_str();
                    let does = does.unwrap_or("nothing, or what you have bound");
                    writeln!(ours, "  {name:17} {does}. In Windows: {what}")
                }
            },
            None => writeln!(theirs, "  {name:17} {what}"),
        };
    }
    format!(
        "These are Omarchy's, or yours. A 1 stands for every number.\n{ours}\n\
         These do what Windows does. [keys.chords] in config.toml changes that:\n{given}\n\
         These stay as Windows has them:\n  {:17} lock the PC\n{theirs}",
        "Win+L"
    )
}
