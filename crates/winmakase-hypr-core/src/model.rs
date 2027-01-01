//! The state of the desktop, twice: as a window manager reports it (`Raw*`), and
//! as Hyprland would describe it (`Snapshot`), which is what the config, the
//! sockets and the shell see.

use std::collections::HashMap;

/// A rectangle in physical pixels, in the virtual screen's coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowState {
    #[default]
    Tiled,
    Floating,
    /// Fills the work area, beside the bar.
    Maximized,
    /// Fills the monitor.
    Fullscreen,
    Minimized,
}

#[derive(Clone, Debug, Default)]
pub struct RawMonitor {
    pub id: String,
    /// The GDI device name, such as `\\.\DISPLAY1`. Changes across reconnects.
    pub device: String,
    pub rect: Rect,
    pub work: Rect,
    pub scale: f64,
    /// The regular workspace on screen, also while `special` is open.
    pub displayed: Option<String>,
    /// The special workspace open there. The regular one is still on screen beneath.
    pub special: Option<String>,
}

impl RawMonitor {
    /// The workspace nothing covers.
    pub fn top(&self) -> Option<&String> {
        self.special.as_ref().or(self.displayed.as_ref())
    }
}

#[derive(Clone, Debug, Default)]
pub struct RawWorkspace {
    /// Stays the same when the workspace is renamed.
    pub id: String,
    pub name: String,
    pub monitor: String,
}

#[derive(Clone, Debug, Default)]
pub struct RawWindow {
    pub id: String,
    pub handle: u64,
    pub workspace: String,
    pub rect: Rect,
    pub state: WindowState,
    pub title: String,
    pub process: String,
    pub pid: u32,
    /// It is no tile, also while it fills the screen.
    pub floats: bool,
    pub modal: bool,
    /// New, and kept from its place until the config's rules have run on it. They run in
    /// the same look, and then `Action::Admit` says so.
    pub unplaced: bool,
    /// It was open before the window manager was, which knows its place from the last time
    /// and has put it there. He may have moved it after the config's rules put it somewhere
    /// else, so those don't count for it any more.
    pub kept: bool,
    /// On every workspace of its monitor.
    pub pinned: bool,
    /// The window manager leaves it alone, and this is why, if it says so.
    pub unmanaged: Option<Reason>,
}

/// Why a window manager leaves a window alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// It runs as administrator and we do not.
    Elevated,
    /// It filled its monitor when it came, as a game does. So it is its program's for good.
    Theirs,
    /// It stays above the others whatever is done, so it is on every workspace of its
    /// monitor: what Hyprland calls pinned.
    AlwaysOnTop,
    /// It takes its own size back. It keeps its tile, at that size.
    RefusesSize,
    /// It kept putting itself back.
    Fights,
}

impl std::fmt::Display for Reason {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::Elevated => "it runs as administrator",
            Self::Theirs => "it filled its monitor when it came",
            Self::AlwaysOnTop => "it is always on top",
            Self::RefusesSize => "it refuses the size of a tile",
            Self::Fights => "it keeps putting itself back",
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct RawState {
    pub monitors: Vec<RawMonitor>,
    pub workspaces: Vec<RawWorkspace>,
    pub windows: Vec<RawWindow>,
    pub focused_window: Option<u64>,
    pub focused_monitor: Option<String>,
    /// A surface of the shell has the keyboard, or nobody, and the window that has the focus is
    /// still the active one.
    pub keys_elsewhere: bool,
    /// It is a surface that wants the keyboard for itself alone, also when it is still to get it
    /// back from what Windows has put in front.
    pub keys_kept: bool,
    /// The wishes of the shell's surfaces for the keyboard that nothing came of: the window's
    /// handle and the number that the shell has given the wish.
    pub refused: Vec<(u64, u64)>,
    /// Every window, the one used last first. Those that nobody has used come last.
    pub history: Vec<u64>,
}

/// What Windows knows about a display that a window manager does not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Display {
    pub device: String,
    pub make: String,
    pub model: String,
    pub serial: String,
    /// Across and down, unturned. Zero when it does not say.
    pub size_mm: [u16; 2],
    pub refresh: f64,
    /// Quarter turns, as Hyprland counts them.
    pub transform: i64,
    /// A laptop's own.
    pub built_in: bool,
    /// Its place among the others, in pixels, for one that the window manager does not have.
    pub rect: Rect,
    pub scale: f64,
}

impl Display {
    /// Make, model and serial: what Omarchy remembers a monitor by. The device
    /// name must stay out of it, as it changes when the monitor comes back.
    pub fn description(&self) -> String {
        let parts: Vec<&str> = [&*self.make, &*self.model, &*self.serial]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect();
        if parts.is_empty() {
            "Unknown display".to_owned()
        } else {
            parts.join(" ")
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub make: String,
    pub model: String,
    pub serial: String,
    pub size_mm: [u16; 2],
    pub rect: Rect,
    pub scale: f64,
    pub refresh: f64,
    pub transform: i64,
    /// Left, top, right, bottom, in logical pixels.
    pub reserved: [i64; 4],
    /// The regular workspace this monitor shows, or would under a special one.
    pub active: String,
    pub special: Option<String>,
    pub device: String,
    /// This one and no other, whatever it is plugged into and whatever the window manager
    /// calls it: `description`, with a number behind it for a second that says the same.
    /// The window manager's id when it says nothing.
    pub key: String,
    pub backend_id: String,
}

impl Monitor {
    /// The width and height of its panel as that is built, in its own pixels and however it is
    /// turned. This is what Hyprland says of it. `rect` is the place it takes, turned.
    pub fn panel(&self) -> (i32, i32) {
        match self.transform % 2 {
            0 => (self.rect.w, self.rect.h),
            _ => (self.rect.h, self.rect.w),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Workspace {
    pub key: String,
    pub id: i64,
    pub name: String,
    pub monitor: String,
    pub windows: usize,
    pub visible: bool,
    pub special: bool,
    pub fullscreen: bool,
}

impl Workspace {
    /// What Hyprland and the shell tell workspaces apart by: its number, or its
    /// name when it has none.
    pub fn address(&self) -> String {
        if self.id > 0 {
            self.id.to_string()
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub address: u64,
    pub backend_id: String,
    pub workspace: String,
    pub monitor: String,
    /// Physical.
    pub rect: Rect,
    /// Logical, as Hyprland's coordinates and Qt's are.
    pub at: (i64, i64),
    pub size: (i64, i64),
    pub floating: bool,
    /// 0 none, 1 maximized, 2 fullscreen.
    pub fullscreen: i64,
    /// By Windows. Omarchy minimizes by moving to `MINIMIZED`.
    pub minimized: bool,
    pub class: String,
    /// An additional name for window rules. Never replaces the user's class.
    pub rule_alias: Option<&'static str>,
    pub title: String,
    pub pid: u32,
    pub modal: bool,
    /// Both as in `RawWindow`.
    pub unplaced: bool,
    pub kept: bool,
    pub pinned: bool,
    pub unmanaged: Option<Reason>,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub monitors: Vec<Monitor>,
    pub workspaces: Vec<Workspace>,
    pub windows: Vec<Window>,
    pub focused_window: Option<u64>,
    pub focused_monitor: Option<String>,
    pub keys_elsewhere: bool,
    pub keys_kept: bool,
    /// As in `RawState`.
    pub refused: Vec<(u64, u64)>,
    /// As in `RawState`.
    pub history: Vec<u64>,
}

impl Snapshot {
    pub fn monitor(&self, name: &str) -> Option<&Monitor> {
        self.monitors.iter().find(|monitor| monitor.name == name)
    }
    pub fn workspace(&self, name: &str) -> Option<&Workspace> {
        self.workspaces
            .iter()
            .find(|workspace| workspace.name == name)
    }
    pub fn workspace_by_key(&self, key: &str) -> Option<&Workspace> {
        self.workspaces
            .iter()
            .find(|workspace| workspace.key == key)
    }
    pub fn window(&self, address: u64) -> Option<&Window> {
        self.windows.iter().find(|window| window.address == address)
    }
    pub fn focused_monitor(&self) -> Option<&Monitor> {
        self.focused_monitor
            .as_deref()
            .and_then(|name| self.monitor(name))
            .or_else(|| self.monitors.first())
    }
    /// The workspace keys act on: a special one while it is open.
    pub fn active_workspace(&self) -> Option<&Workspace> {
        let monitor = self.focused_monitor()?;
        self.workspace(&monitor.active)
    }
}

/// Where Omarchy keeps minimized windows, and where its dock looks for them.
pub const MINIMIZED: &str = "special:minimized";

pub fn is_special(name: &str) -> bool {
    name == "special" || name.starts_with("special:")
}

/// Hyprland numbers workspaces: its own number for a numbered one, a negative
/// one for special and named ones, which must not change while they live.
#[derive(Debug, Default)]
pub struct WorkspaceIds {
    given: HashMap<String, i64>,
    specials: i64,
    named: i64,
}

impl WorkspaceIds {
    pub fn id(&mut self, name: &str) -> i64 {
        if let Ok(id) = name.parse::<i64>()
            && id > 0
        {
            return id;
        }
        if let Some(id) = self.given.get(name) {
            return *id;
        }
        let id = if name == "special" {
            -99
        } else if is_special(name) {
            self.specials += 1;
            -99 + self.specials
        } else {
            self.named += 1;
            -1336 - self.named
        };
        self.given.insert(name.to_owned(), id);
        id
    }
}

/// The name an application goes by on Linux, where Omarchy's window rules were
/// written. Most match as they are; these do not.
pub fn class_for(process: &str) -> String {
    let name = process.strip_suffix(".exe").unwrap_or(process);
    match name.to_ascii_lowercase().as_str() {
        "alacritty" => "Alacritty",
        "wezterm-gui" => "wezterm",
        "msedge" => "microsoft-edge",
        "brave" => "brave-browser",
        "vivaldi" => "Vivaldi-stable",
        "code" => "code",
        "obsidian" => "obsidian",
        "spotify" => "spotify",
        "signal" => "signal",
        "steam" | "steamwebhelper" => "steam",
        "telegram" => "org.telegram.desktop",
        "1password" => "1password",
        "quickshell" => "org.quickshell",
        "localsend_app" => "localsend",
        "retroarch" => "com.libretro.RetroArch",
        "resolve" => "resolve",
        _ => name,
    }
    .to_owned()
}

/// Windows lists a classic console under the program running inside it. Explorer
/// owns more than folder windows, so its process name alone is not enough.
pub fn rule_alias(process: &str, native: &str) -> Option<&'static str> {
    match native {
        "ConsoleWindowClass" => Some("conhost"),
        "CabinetWClass" if process.eq_ignore_ascii_case("explorer") => Some("org.gnome.Nautilus"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_without_a_name_is_not_remembered_by_its_device() {
        let display = Display {
            device: r"\\.\DISPLAY17".into(),
            ..Display::default()
        };
        assert!(!display.description().contains("DISPLAY17"));
    }

    #[test]
    fn special_ids_stay_put_and_stay_apart() {
        let mut ids = WorkspaceIds::default();
        let scratch = ids.id("special:scratchpad");
        let console = ids.id("special:qconsole");
        assert_ne!(scratch, console);
        assert!(scratch < 0 && console < 0);
        assert_eq!(ids.id("special:scratchpad"), scratch);
        assert_eq!(ids.id("12"), 12);
    }
}
