//! Who may ask Windows for something that touches another program's window, or all of the desktop.
//! Each such call has its place here, by file and function. The test searches the source, of every
//! crate: a call anywhere else fails it, and so does a line here whose call has gone.

use std::collections::BTreeSet;
use std::path::Path;

/// Windows' calls that can do something to a window of somebody else's, or have it for everybody.
/// Asking is not in it: who asks about a window changes nothing.
const CALLS: &str = "
    SetForegroundWindow AllowSetForegroundWindow LockSetForegroundWindow BringWindowToTop
    SwitchToThisWindow SetActiveWindow AttachThreadInput FlashWindow FlashWindowEx
    SetWindowPos DeferWindowPos MoveWindow ShowWindow ShowWindowAsync ShowOwnedPopups
    SetWindowPlacement SetWindowRgn CloseWindow OpenIcon AnimateWindow SetParent
    CascadeWindows TileWindows
    SetWindowLongPtrW SetWindowLongW SetClassLongPtrW SetLayeredWindowAttributes
    DwmSetWindowAttribute SetWindowCompositionAttribute SetPropW RemovePropW EnableWindow
    PostMessageW SendMessageW SendMessageTimeoutW SendMessageCallbackW SendNotifyMessageW
    BroadcastSystemMessageW EndTask TerminateProcess TerminateJobObject
    SetCursorPos ClipCursor BlockInput
    SendInput keybd_event mouse_event RegisterHotKey UnregisterHotKey SetWindowsHookExW
    ActivateKeyboardLayout LoadKeyboardLayoutW
    SetWinEventHook RegisterShellHookWindow
    SHAppBarMessage SystemParametersInfoW ChangeDisplaySettingsExW SetDisplayConfig
";

/// Where such a call belongs: file and function, the calls that are in it, and why there.
const PLACES: &str = "
    # Noren: where windows are, and who has the keyboard.
    noren-win/src/desk.rs bring: SetForegroundWindow: gives the keyboard
    noren-win/src/desk.rs new: RegisterHotKey UnregisterHotKey: the key for that
    noren-win/src/desk.rs send: SendInput: presses it
    noren-win/src/desk.rs focus: ShowWindowAsync: one that is minimised comes up
    noren-win/src/desk.rs place: ShowWindowAsync: the same
    noren-win/src/desk.rs put: SetWindowPos: puts a window in its place
    noren-win/src/desk.rs put_under: SetWindowPos: and in its order
    noren-win/src/desk.rs let_go: SetWindowPlacement: gives it back to Windows
    noren-win/src/desk.rs close: PostMessageW: asks a window or the refusing Windows panel to close
    noren-win/src/sys.rs put_pointer: SetCursorPos: the pointer goes along with the keyboard
    noren-win/src/desk.rs ask: SendMessageCallbackW: asks whether it answers
    noren-win/src/edge.rs write: DwmSetWindowAttribute: its line, corners and caption colours
    noren-win/src/edge.rs high_contrast: SystemParametersInfoW: leave high contrast captions to Windows
    noren-win/src/ours/rings.rs clip: SetWindowRgn: our rims and the wallpaper under faded tiles only
    noren-win/src/ours/rings.rs make: SetLayeredWindowAttributes: pass clicks through our rim to the resize border
    noren-win/src/glass.rs set: SetWindowLongPtrW SetLayeredWindowAttributes: how solid it is
    noren-win/src/glass.rs set: SetPropW RemovePropW: the word that says so
    noren-win/src/glass.rs solid: SetLayeredWindowAttributes RemovePropW: takes that back
    noren-win/src/berth.rs keep: SetPropW RemovePropW: the word on it
    noren-win/src/berth.rs forget: RemovePropW: takes that off
    noren-win/src/hooks.rs new: SetWinEventHook: hears what happens to windows

    # The stand-in: the keys.
    winmakase-hypr/src/hook.rs change_hook: SetWindowsHookExW: every key, and the mouse with Super
    winmakase-hypr/src/hook.rs start: SetWinEventHook: and when a screen of Windows' own has them
    winmakase-hypr/src/hook.rs watch: SetWinEventHook: or an administrator's window
    winmakase-hypr/src/hook.rs register_claim: RegisterHotKey: has a chord count as input
    winmakase-hypr/src/native.rs outranks_us: SetWindowPos: asks for nothing, to see if we may
    winmakase-hypr/src/hook.rs press: SendInput: types the chord that a bind asks for
    winmakase-hypr/src/consoles.rs watch: SetWinEventHook: hears of a terminal's new tab

    # What the user asks for, and no other program can say.
    winmakase-hypr/src/permission.rs activate: SetForegroundWindow SwitchToThisWindow: the user invoked the card for this pending Windows question
    winmakase-hypr/src/native.rs let_others_take_focus: AllowSetForegroundWindow: what he starts
    winmakase-omarchy/src/launch.rs allow_foreground: AllowSetForegroundWindow: what he starts
    winmakase-hypr/src/layouts.rs switch_to: PostMessageW: the keyboard's language
    winmakase-omarchy/src/absent.rs record: RegisterHotKey UnregisterHotKey: asks if they are taken
    winmakase-omarchy/src/clipboard.rs owner_answers: SendMessageTimeoutW: asks who has the clipboard
    winmakase-omarchy/src/app_themes/accent.rs normal_contrast: SystemParametersInfoW: leave high contrast controls to Windows
    winmakase-omarchy/src/system.rs sleep: SendNotifyMessageW: turns the monitors off
    winmakase-omarchy/src/restart.rs stop: TerminateProcess: a shell that does not answer
    winmakase-hypr/src/native.rs end_process: TerminateProcess: window.kill
    winmakase-stats/src/actions.rs apply_one: PostMessageW TerminateProcess: the panel's End

    # The keeper has to be able to do this when the others are dead.
    winmakase-session/src/taskbar.rs explorer: SHAppBarMessage: the taskbar's room
    winmakase-session/src/taskbar.rs show: SetWindowPos: the taskbar
    winmakase-session/src/taskbar.rs keep_away: SetWinEventHook: hears when it comes back
    winmakase-session/src/taskbar.rs close_boxes: PostMessageW: closes a box that nobody sees
    winmakase-session/src/snap.rs is_on: SystemParametersInfoW: asks whether Windows snaps
    winmakase-session/src/snap.rs set: SystemParametersInfoW: has it not do so while we run
    winmakase-session/src/desk.rs explorer_answers: SendMessageTimeoutW SetWindowPos: asks Explorer
    winmakase-session/src/desk.rs replies: SendMessageTimeoutW: asks a program of ours
    winmakase-session/src/desk.rs announce: SendMessageTimeoutW: tells all of a new setting
    winmakase-session/src/process.rs end: TerminateProcess: a program of ours that hangs
    winmakase-session/src/stop.rs finish: TerminateProcess: the keeper's own bar, even when Noren has ended
    winmakase-session/src/stop.rs end_helpers: TerminateJobObject: and its private helper job
    winmakase-session/src/watch.rs heard: RegisterHotKey: the way out

    # The theme has Windows' own programs light or dark, and Windows' page tells everybody too.
    winmakase-omarchy/src/apps_look.rs tell_mode: SendMessageTimeoutW: the helper tells programs when only light or dark changes
    winmakase-omarchy/src/apps_look.rs together: SendNotifyMessageW: refreshes Settings after the accent changes

    # Its own windows, each of them.
    noren-win/src/ours.rs create: SetWindowLongPtrW SetPropW: a backdrop
    noren-win/src/ours.rs make: SetWindowLongPtrW SetLayeredWindowAttributes: a backdrop
    noren-win/src/ours.rs on_message: RemovePropW: a backdrop
    noren-win/src/ours.rs position: SetWindowPos: a backdrop
    noren-win/src/ours.rs tell_the_ear: PostMessageW: a word to our own window on the desk's thread
    winmakase-session/src/message.rs close: PostMessageW: the keeper's box
    winmakase-session/src/message.rs handle: PostMessageW: the box
    winmakase-session/src/message.rs stay: SetWindowPos SendMessageW FlashWindowEx: the box
    winmakase-omarchy/src/clipboard.rs watch: PostMessageW: a word to its own, for what is copied already
    winmakase-omarchy/src/marked.rs mark: RegisterHotKey ShowWindow: what is marked on the screen
    winmakase-omarchy/src/marked.rs point: PostMessageW: the same
";

/// Where such a call is and does not belong, and what takes it out. This list only gets shorter.
const NOT_YET: &str = "
    # When a request to type names the window it is for.
    winmakase-omarchy/src/input.rs send: SendInput: emoji and paste
";

/// Each line of a list as the search finds it.
fn listed(list: &'static str) -> impl Iterator<Item = (String, &'static str)> {
    let lines = list.lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines.flat_map(|line| {
        let mut parts = line.splitn(3, ": ");
        let (place, calls) = (parts.next().unwrap(), parts.next().unwrap());
        assert!(parts.next().is_some(), "it does not say why: {line}");
        calls.split(' ').map(|call| (place.to_owned(), call))
    })
}

/// The calls in a file, each with the function that it is in.
fn calls(text: &str) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    let (mut function, mut imports, mut tests) = (String::new(), false, false);
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let next = lines.peek().copied().unwrap_or_default();
        tests |= line == "#[cfg(test)]" && next.contains("mod ") && next.ends_with('{');
        if tests {
            tests = line != "}";
            continue;
        }
        let line = line.split("//").next().unwrap_or_default();
        let start = line.trim_start();
        imports |= start.starts_with("use ") || start.starts_with("pub use ");
        if imports {
            imports = !line.trim_end().ends_with(';');
            continue;
        }
        let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_');
        while let Some(word) = words.next() {
            if word == "fn" {
                function = words.next().unwrap_or_default().to_owned();
            }
            let word = if word == "fn" { &function } else { word };
            if let Some(call) = CALLS.split_whitespace().find(|call| *call == word) {
                found.push((function.clone(), call));
            }
        }
    }
    found
}

fn read(folder: &Path, root: &Path, found: &mut BTreeSet<(String, &'static str)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.strip_prefix(root).unwrap().to_string_lossy();
        let name = name.replace('\\', "/");
        // noren-try is for a test machine, and is in no kit.
        if path.is_dir() && !name.ends_with("noren-win/src/bin") {
            read(&path, root, found);
        } else if name.ends_with(".rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let calls = calls(&text).into_iter();
            found.extend(calls.map(|(function, call)| (format!("{name} {function}"), call)));
        }
    }
}

#[test]
fn whatever_touches_somebody_elses_window_is_in_its_one_place() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(root).unwrap() {
        read(&entry.unwrap().path().join("src"), root, &mut found);
    }
    let listed: BTreeSet<_> = listed(PLACES).chain(listed(NOT_YET)).collect();
    let new: Vec<_> = found.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "ask Noren for it, or say why it is its place: {new:#?}"
    );
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(gone.is_empty(), "gone, so take it off the list: {gone:#?}");
}

#[test]
fn the_search_finds_a_call_however_it_is_written() {
    let text = "
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MoveWindow, SetWindowPos,
};
// SetWindowPos
fn one() {
    // SAFETY: ClipCursor
    let done = unsafe { SetWindowPos(window, 0) };
    let later = MoveWindow;
}
unsafe extern \"system\" {
    fn SwitchToThisWindow(window: HWND);
}
#[cfg(test)]
mod tests {
    fn two() {
        ShowWindow(window);
    }
}
impl Other {
    pub fn three(&self) { sys::SendInput(1) }
}
";
    let found = calls(text);
    let found: Vec<(&str, &str)> = found.iter().map(|(f, c)| (f.as_str(), *c)).collect();
    let expected = [
        ("one", "SetWindowPos"),
        ("one", "MoveWindow"),
        ("SwitchToThisWindow", "SwitchToThisWindow"),
        ("three", "SendInput"),
    ];
    assert_eq!(found, expected);
}
