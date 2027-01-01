//! Everything that comes out of the core.

use crate::geom::Rect;
use crate::input::{Focus, Millis, MonitorId, Reason, Title, WinId, Wished, WorkspaceId};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A window of our own. The desk makes them, in the order `Wanted` lists them,
/// and they keep that relative order, including when first set among existing windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// Never shown. Special windows go right after the last of them.
    Anchor(MonitorId),
    /// Pinned windows and the special workspace share a stroke surface.
    SpecialRings(MonitorId),
    /// Darkens what is under a special workspace. The other visible windows go
    /// right after the last of them, whether or not any is showing.
    Dimmer(MonitorId),
    FloatingRings(MonitorId),
    TileRings(MonitorId),
    Backdrop(MonitorId),
    /// What lies under it does not paint.
    Sheet(MonitorId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Win(WinId),
    Ours(Surface),
}

/// What our surfaces on one monitor look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    pub monitor: MonitorId,
    pub rect: Rect,
    /// The dimmer shows.
    pub dim: bool,
    pub frames: bool,
    /// A program has this monitor to itself. What is ours there stays as it is, and what is not
    /// there is not made.
    pub let_out: bool,
}

/// The whole desktop, as it should be. A window missing from `rects` or from
/// `order` is left alone in that respect.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// Top first.
    pub order: Vec<Slot>,
    pub rects: BTreeMap<WinId, Rect>,
    /// None of these is to be maximised for Windows. One that floats may be, and one that fills its
    /// monitor.
    pub tiles: BTreeMap<WinId, WorkspaceId>,
    /// The workspace whose splits the user is moving by hand.
    pub sizing: Option<WorkspaceId>,
    pub stages: Vec<Stage>,
    /// Another number for a window each time somebody acts on it or the layout has another
    /// place for it. If it was given up on it is asked again then.
    pub rounds: BTreeMap<WinId, u64>,
}

/// Things that happen once and expire. Never part of `Wanted`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// `number` tells the requests apart.
    Focus {
        number: u64,
        on: Focus,
        until: Millis,
    },
    Close(WinId),
    /// The mouse goes here.
    Point {
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Tiled,
    Floating,
    /// Fills the work area, beside the bar.
    Maximized,
    /// Fills the monitor.
    Fullscreen,
    Minimized,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorView {
    pub id: MonitorId,
    pub device: String,
    pub rect: Rect,
    pub work: Rect,
    pub dpi: u32,
    /// The regular workspace on screen, or beneath the special one.
    pub displayed: String,
    pub special: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceView {
    pub id: WorkspaceId,
    pub name: String,
    pub monitor: MonitorId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowView {
    pub win: WinId,
    /// Both as in `Seen`.
    pub handle: u64,
    pub process: u32,
    pub class: Arc<str>,
    pub title: Title,
    pub workspace: String,
    pub rect: Rect,
    pub state: WindowState,
    /// It is no tile, also while it fills the screen. Not said of one we do not manage.
    pub floats: bool,
    pub modal: bool,
    /// On every workspace of its monitor, because somebody asked for that.
    pub pinned: bool,
    /// False until the rules have run on it, or time is up.
    pub placed: bool,
    /// It was open before us, and is where another of us had it.
    pub kept: bool,
    pub unmanaged: Option<Reason>,
}

/// The desktop as the stand-in is to describe it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub monitors: Vec<MonitorView>,
    pub workspaces: Vec<WorkspaceView>,
    /// Oldest first.
    pub windows: Vec<WindowView>,
    pub focused_window: Option<WinId>,
    pub focused_monitor: Option<MonitorId>,
    /// A surface of the shell has the keyboard, or nobody, and the window that has the focus is
    /// still the active one.
    pub keys_elsewhere: bool,
    /// It is a surface that wants the keyboard for itself alone. It may still have to get it back
    /// from what Windows has put in front.
    pub keys_kept: bool,
    /// The wishes of the shell's surfaces for the keyboard that nothing came of, for as long as
    /// they stand: Windows refused it, or somebody took it again and again. The shell is told.
    pub refused: Vec<Wished>,
    /// Every window, the one used last first. Those that nobody has used come last, the higher
    /// on the screen the sooner.
    pub history: Vec<WinId>,
}
