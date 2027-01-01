//! Everything that goes into the core.

use crate::berth::Berth;
use crate::edge::{Frame, Outline};
use crate::geom::{Direction, Gaps, Rect, Shape};
use std::fmt;
use std::sync::Arc;

/// Milliseconds on whatever clock the caller keeps. It must not go backwards.
pub type Millis = u64;

/// A window, by a number the desk gives it and never gives to another. Windows
/// reuses its handles, so only the desk can tell a new window from an old one,
/// and only the desk knows which handle a number stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WinId(pub u32);

/// A physical monitor, by a number the core gives it. The same monitor gets the
/// same number when it comes back, whatever Windows then calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonitorId(pub u32);

/// A workspace. Stays the same when the workspace is renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkspaceId(pub u32);

/// The stand-in's own number for the keypress behind a request. Never the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press(pub u64);

/// Who has the keyboard: a window, a window of ours that stands for a monitor with nothing on
/// it, or a surface of the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Win(WinId),
    Empty(MonitorId),
    /// A surface of the shell that has a mark, and for which of its wishes: see [`Panel`].
    Panel(Wished),
}

/// One wish of a surface of the shell. Its next one is another, and so is that of a surface to
/// which Windows gives the same number later on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wished {
    /// Windows' own number for the window.
    pub handle: u64,
    /// See [`Panel::number`].
    pub number: u64,
}

/// What Windows has in front, which is what the keyboard goes to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Foreground {
    /// Nobody, as for about a millisecond after a good focus call. That says nothing: it
    /// is no refusal, and whoever had it has not lost it to anyone.
    #[default]
    Nobody,
    /// A listed window, or ours for an empty monitor.
    Known(Focus),
    /// Explorer's desktop, which lies under everything of ours. The keyboard is of no use
    /// there, so it is there for the taking.
    Desktop,
    /// A window that is not listed, by its handle: Start, a password prompt, a surface of the
    /// shell that has no mark.
    Other(u64),
}

/// A window's title. It goes through the core to the stand-in and nowhere else:
/// it does not print itself, and the record leaves it out.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Title(Arc<str>);

impl Title {
    pub fn new(text: &str) -> Self {
        Self(text.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Title {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Title(..)")
    }
}

/// One window as the desk sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub win: WinId,
    /// Windows' own number for it, and its program's. They go through the core to the
    /// stand-in as the title does, and nothing in here acts on them.
    pub handle: u64,
    pub process: u32,
    /// The program's name, which is how the profile names a window.
    pub class: Arc<str>,
    pub title: Title,
    pub rect: Rect,
    pub owner: Option<WinId>,
    /// Its owner takes no input while it is open.
    pub modal: bool,
    /// It takes no input itself until this window of its own is answered. Windows says
    /// which one that is.
    pub waits_for: Option<WinId>,
    /// It has no resize border or no maximise box.
    pub fixed: bool,
    /// It has a title bar, or draws one itself. A program takes it off to fill the screen.
    pub framed: bool,
    pub minimized: bool,
    /// Windows has it maximised: by its button, or as it opened.
    pub maximized: bool,
    pub elevated: bool,
    /// It asks not to be activated: it comes up without taking the keyboard from anybody.
    pub no_activate: bool,
    /// The mouse goes through it to what lies under it.
    pub through: bool,
    /// Always on top.
    pub on_top: bool,
    /// The user is dragging or resizing it.
    pub moving: bool,
    /// Its thread is taking messages. While it is not, nothing is sent to it and
    /// nothing is concluded from where it is.
    pub answering: bool,
    /// The user is on another of Windows' own desktops, and this window has stayed behind.
    /// It is as it was when it was last seen. Nothing is asked of it until he is back. One
    /// that was hidden so before it was ever seen is not listed at all.
    pub frozen: bool,
}

impl Seen {
    pub fn new(win: WinId, class: &str, rect: Rect) -> Self {
        Self {
            win,
            handle: 0,
            process: 0,
            class: class.into(),
            title: Title::default(),
            rect,
            owner: None,
            modal: false,
            waits_for: None,
            fixed: false,
            framed: true,
            minimized: false,
            maximized: false,
            elevated: false,
            no_activate: false,
            through: false,
            on_top: false,
            moving: false,
            answering: true,
            frozen: false,
        }
    }
}

/// One entry of the stacking order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Ours(crate::Surface),
    Win(Seen),
    /// The shell's own window with the wallpaper. Everything we place lies over it.
    Wallpaper,
}

/// What a surface of the shell wants of the keyboard. One that wants nothing has no mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// As long as it is open nobody else gets the keyboard.
    Exclusive,
    OnDemand,
    /// On demand, and exclusively until then.
    SteppedDown,
}

/// A surface of the shell that wants the keyboard, such as a menu or a popup, by the mark the
/// shell has put on its window. With the mark and on screen it is open, whether it has been drawn
/// yet or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panel {
    /// Windows' own number for the window.
    pub handle: u64,
    pub wish: Wish,
    /// Another and a higher one with each wish that something is to be done about. 0 for one
    /// that was there and begins to want it on demand: it may be given the keyboard, and takes
    /// nothing. No clock is ever asked how old one is.
    pub number: u64,
    pub rect: Rect,
}

impl Panel {
    pub fn wished(&self) -> Wished {
        let Self { handle, number, .. } = *self;
        Wished { handle, number }
    }

    /// The wish is in the lowest two bits of the mark, and the number above them.
    pub fn marked(handle: u64, mark: u64, rect: Rect) -> Option<Self> {
        let wish = match mark & 3 {
            1 => Wish::Exclusive,
            2 => Wish::OnDemand,
            3 => Wish::SteppedDown,
            _ => return None,
        };
        Some(Self {
            handle,
            wish,
            number: mark >> 2,
            rect,
        })
    }
}

/// What Windows shows at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sight {
    /// Every window we may manage and every surface of ours, top first. A window
    /// that is being closed must be gone from here by the time the foreground has
    /// passed to another.
    pub stack: Vec<Layer>,
    /// Those that were in the stack once and are hidden now. A window that has closed is not
    /// among them.
    pub hidden: Vec<WinId>,
    /// Read back from Windows and never taken from an event.
    pub foreground: Foreground,
    /// The window that this belongs to, when it is a popup.
    pub popup_of: Option<WinId>,
    /// For one in front that is not listed: whether it can be seen, or a menu of its program.
    pub in_sight: bool,
    /// The surfaces of the shell that want the keyboard, top first.
    pub panels: Vec<Panel>,
    pub under: Option<Under>,
}

/// Where the pointer is, and what lies there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Under {
    pub at: (i32, i32),
    /// A window that is listed, or a surface of the shell that wants the keyboard. None when it
    /// is anything else, or the empty desk.
    pub on: Option<Focus>,
    /// It is something else that lies there, such as a toast or the bar, and not the empty desk.
    pub other: bool,
}

/// A monitor as Windows describes it now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonitorSeen {
    pub make: String,
    pub model: String,
    pub serial: String,
    /// The device path of the monitor that is on, which names the port it is on. Tells two
    /// alike apart.
    pub path: String,
    /// Such as `\\.\DISPLAY1`. Changes when the monitor comes back.
    pub device: String,
    pub rect: Rect,
    /// What the bar leaves.
    pub work: Rect,
    /// 96 at 100%.
    pub dpi: u32,
}

impl MonitorSeen {
    /// Whether its make, model and serial, joined by single spaces and without the empty
    /// ones, begin with one of these.
    pub fn begins_with(&self, beginnings: &[String]) -> bool {
        let parts = [&*self.make, &*self.model, &*self.serial];
        let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        let whole = parts.join(" ");
        beginnings.iter().any(|begins| whole.starts_with(begins))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub gaps: Gaps,
    /// Of a tile that has its workspace to itself.
    pub lone: Option<Shape>,
    /// Moving the mouse onto a window gives it focus, except while something that is not
    /// listed has the keyboard: an open menu keeps it wherever the mouse goes.
    pub follow_mouse: bool,
    /// The mouse goes along to a window that a key or a program's request gives the keyboard.
    pub jumps: bool,
    /// And when another workspace is shown.
    pub jumps_on_switch: bool,
    /// A tile that gets the keyboard beneath a window that fills the screen fills it in its place.
    /// Else that one is only small again.
    pub takes_over: bool,
    /// How the make, model and serial begin of the monitors that are left out as if they
    /// were not plugged in. [`Settling`](crate::Settling) does that, so the core hears of
    /// them only when a look switches off some that are there, and lets go of them at once.
    pub disabled: Vec<String>,
    /// Workspaces where every window floats at the size it came with. Tiles would get
    /// smaller with each new one until no program takes the size.
    pub floating: Vec<String>,
    /// The line around the window in front, and around the others.
    pub active: Outline,
    pub inactive: Outline,
    /// None uses just the native one-pixel line.
    pub frame: Option<Frame>,
    /// The configured backdrop under translucent tiles.
    pub blur: bool,
    pub caption: Option<crate::Caption>,
    /// Tiles have square corners.
    pub square: bool,
}

/// The stand-in's `Action`, with windows and monitors by number, and what the
/// stand-in tells besides. `Fade` is not here: the stand-in does that itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    FocusWindow(WinId),
    FocusDirection(Direction),
    FocusMonitor(MonitorId),
    /// Shows a workspace, on the focused monitor when it does not exist yet.
    FocusWorkspace(String),
    MoveToWorkspace {
        window: WinId,
        workspace: String,
    },
    /// The same, but the workspace is shown and the keyboard goes along. To a new window it
    /// goes when it is admitted, as to any other new one.
    FollowTo {
        window: WinId,
        workspace: String,
    },
    /// Trades places with the tile on that side, which can be on the next monitor.
    MoveDirection {
        window: WinId,
        direction: Direction,
    },
    MoveWorkspaceToMonitor {
        workspace: String,
        monitor: MonitorId,
    },
    /// Has this monitor show it, made there if there is none. The keyboard stays with its
    /// window as long as that is on screen.
    ShowWorkspace {
        workspace: String,
        monitor: MonitorId,
    },
    RenameWorkspace {
        from: String,
        to: String,
    },
    Close(WinId),
    Float {
        window: WinId,
        on: bool,
    },
    /// The user has pressed there to take up the window that lies there. It floats, and goes where
    /// the mouse goes until it is put down, with the spot that was pressed under the mouse. One that
    /// was full is small first and has its middle there.
    PickUp {
        at: (i32, i32),
        /// A press followed by the mouse hook, if there is one.
        button: Option<u64>,
    },
    /// Size the window under the pointer until PutDown, leaving a tile in its tree.
    StartResize {
        at: (i32, i32),
        button: Option<u64>,
    },
    /// Has let go of it there, or wherever the mouse was last. One that was a tile is one again,
    /// in half of the tile there.
    PutDown {
        at: Option<(i32, i32)>,
        button: Option<u64>,
    },
    /// A Super chord was pressed in this window. The user is leaving it.
    Leave(u64),
    /// Shows a floating window on every workspace of its monitor.
    Pin {
        window: WinId,
        on: bool,
    },
    Fullscreen {
        window: WinId,
        maximized: bool,
    },
    LeaveFullscreen(WinId),
    MoveTo {
        window: WinId,
        x: i32,
        y: i32,
    },
    ResizeTo {
        window: WinId,
        w: i32,
        h: i32,
    },
    /// Grows a floating window around its middle. For a tile it moves the line of the first
    /// split on that axis, going up from the window, as Hyprland does: right and down for
    /// more than zero. So a tile to the right of the line or below it gets smaller.
    ResizeBy {
        window: WinId,
        w: i32,
        h: i32,
    },
    Center(WinId),
    ToggleSplit(WinId),
    Raise {
        window: WinId,
        top: bool,
    },
    /// The rules have run on this new window: place it.
    Admit(WinId),
    Style(Style),
    /// Gaps of one workspace, which need not exist yet. None goes back to the style's.
    WorkspaceGaps {
        workspace: String,
        gaps: Option<Gaps>,
    },
    /// Whether browsers on this workspace go on painting while it is hidden.
    KeepPainting {
        workspace: String,
        on: bool,
    },
}

impl Ask {
    /// For the profile.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::FocusWindow(..) => "FocusWindow",
            Self::FocusDirection(..) => "FocusDirection",
            Self::FocusMonitor(..) => "FocusMonitor",
            Self::FocusWorkspace(..) => "FocusWorkspace",
            Self::MoveToWorkspace { .. } => "MoveToWorkspace",
            Self::FollowTo { .. } => "FollowTo",
            Self::MoveDirection { .. } => "MoveDirection",
            Self::MoveWorkspaceToMonitor { .. } => "MoveWorkspaceToMonitor",
            Self::ShowWorkspace { .. } => "ShowWorkspace",
            Self::RenameWorkspace { .. } => "RenameWorkspace",
            Self::Close(..) => "Close",
            Self::Float { .. } => "Float",
            Self::PickUp { .. } => "PickUp",
            Self::StartResize { .. } => "StartResize",
            Self::PutDown { .. } => "PutDown",
            Self::Leave(_) => "Leave",
            Self::Pin { .. } => "Pin",
            Self::Fullscreen { .. } => "Fullscreen",
            Self::LeaveFullscreen(..) => "LeaveFullscreen",
            Self::MoveTo { .. } => "MoveTo",
            Self::ResizeTo { .. } => "ResizeTo",
            Self::ResizeBy { .. } => "ResizeBy",
            Self::Center(..) => "Center",
            Self::ToggleSplit(..) => "ToggleSplit",
            Self::Raise { .. } => "Raise",
            Self::Admit(..) => "Admit",
            Self::Style(..) => "Style",
            Self::WorkspaceGaps { .. } => "WorkspaceGaps",
            Self::KeepPainting { .. } => "KeepPainting",
        }
    }
}

impl Ask {
    /// The window it is about.
    pub fn window(&self) -> Option<WinId> {
        match self {
            Self::FocusWindow(window)
            | Self::MoveToWorkspace { window, .. }
            | Self::FollowTo { window, .. }
            | Self::MoveDirection { window, .. }
            | Self::Close(window)
            | Self::Float { window, .. }
            | Self::Pin { window, .. }
            | Self::Fullscreen { window, .. }
            | Self::LeaveFullscreen(window)
            | Self::MoveTo { window, .. }
            | Self::ResizeTo { window, .. }
            | Self::ResizeBy { window, .. }
            | Self::Center(window)
            | Self::ToggleSplit(window)
            | Self::Raise { window, .. }
            | Self::Admit(window) => Some(*window),
            _ => None,
        }
    }
}

/// The two things the reconciler can stop enforcing on a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Property {
    Place,
    Order,
}

impl fmt::Display for Property {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Place => "place",
            Self::Order => "order",
        })
    }
}

/// What the reconciler learned about a window by asking it for something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    /// Asked twice for one size, it came back at another.
    Limit {
        win: WinId,
        asked: (i32, i32),
        got: (i32, i32),
    },
    /// It keeps undoing this.
    Fights { win: WinId, over: Property },
    /// Windows does not let us touch it.
    Denied(WinId),
}

impl Finding {
    pub fn window(&self) -> WinId {
        match self {
            Self::Limit { win, .. } | Self::Fights { win, .. } | Self::Denied(win) => *win,
        }
    }

    pub fn reason(&self) -> Reason {
        match self {
            Self::Limit { .. } => Reason::RefusesSize,
            Self::Fights { .. } => Reason::Fights,
            Self::Denied(_) => Reason::Elevated,
        }
    }
}

/// Why Noren leaves something about a window alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Elevated,
    /// It filled its monitor before it had a place of ours, so it is its program's.
    Theirs,
    AlwaysOnTop,
    /// It insists on a size its tile has no room for. It keeps the tile, and reaches over
    /// those beside it.
    RefusesSize,
    /// It kept moving or raising itself against us.
    Fights,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Ask(Ask),
    Seen {
        sight: Sight,
        /// Somebody has asked for something since this look began, or has said who is in front. So
        /// it is no answer to that and nobody's choice, and only who has gone is known. The next
        /// look says who is in front.
        old: bool,
    },
    /// What another of us has left on the windows of the first look.
    Berths(Vec<(WinId, Berth)>),
    /// Monitors are coming or going. Until `Monitors` says what they have become, Windows
    /// moves and minimises windows and hands the keyboard about, and none of that is
    /// anybody's wish.
    Changing,
    /// The whole settled set of monitors. Empty while there are none.
    Monitors(Vec<MonitorSeen>),
    /// The mouse has moved.
    Pointer(Under),
    /// One of its buttons has gone down.
    Pressed(Under),
    Found(Finding),
    /// This window is in front, and no look has shown it yet.
    Front(WinId),
    /// So is this one, or none, but only a look can tell what that means.
    Behind(Option<WinId>),
    /// Somebody else is in front than who was seen there, and nobody we know.
    Stranger,
    /// Windows has said no to the request with this number, which still stands.
    Refused(u64),
}

impl Input {
    /// For the log, where it says why a window was moved.
    pub(crate) fn why(&self) -> &'static str {
        match self {
            Self::Ask(ask) => ask.name(),
            Self::Berths(_) => "put-back",
            Self::Changing | Self::Monitors(_) => "monitors",
            Self::Pointer(_) | Self::Pressed(_) | Self::Front(_) => "front",
            Self::Behind(_) | Self::Stranger | Self::Refused(_) => "front",
            Self::Seen { .. } | Self::Found(_) => "look",
        }
    }
}

/// A request that makes no sense. Nothing has changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nonsense {
    NoWindow(WinId),
    NoMonitor(MonitorId),
    NoMonitors,
    NoWorkspace(String),
    NameTaken(String),
    /// Only a name says whether a workspace is special, so it cannot turn into one.
    OtherKind(String),
}

impl fmt::Display for Nonsense {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindow(win) => write!(f, "no window {}", win.0),
            Self::NoMonitor(monitor) => write!(f, "no monitor {}", monitor.0),
            Self::NoMonitors => f.write_str("no monitors"),
            Self::NoWorkspace(name) => write!(f, "no workspace {name}"),
            Self::NameTaken(name) => write!(f, "workspace {name} exists"),
            Self::OtherKind(name) => {
                write!(f, "{name}: a workspace is special or not for good")
            }
        }
    }
}

impl std::error::Error for Nonsense {}
