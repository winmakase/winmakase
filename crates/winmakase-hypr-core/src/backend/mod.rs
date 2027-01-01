//! The window manager behind the stand-in. Whatever implements [`Backend`] can be it, and
//! nothing above that changes.

pub mod mock;
pub mod noren;

use crate::model::RawState;
use noren_core::{Gradient, Holder, Typing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "l" | "left" => Some(Self::Left),
            "r" | "right" => Some(Self::Right),
            "u" | "t" | "up" | "top" => Some(Self::Up),
            "d" | "b" | "down" | "bottom" => Some(Self::Down),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

/// Everything the stand-in asks of a window manager. Windows are named by handle,
/// monitors by the id the backend gave them, workspaces by name.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Shows its workspace, too. Under an open special workspace it closes that. A
    /// minimized window comes back.
    FocusWindow(u64),
    /// While a special workspace is open, among the windows of that one.
    FocusDirection(Direction),
    FocusMonitor(String),
    /// Shows a workspace, on the focused monitor when it does not exist yet. A special
    /// one opens over the regular one there; asking for the regular one closes it.
    FocusWorkspace(String),
    /// A minimized window comes back, also when it is on that workspace already.
    MoveToWorkspace {
        window: u64,
        workspace: String,
    },
    /// The same, but the workspace is shown and the keyboard goes along. A window that is
    /// still `unplaced` gets it, or not, when it is admitted.
    FollowTo {
        window: u64,
        workspace: String,
    },
    MoveDirection {
        window: u64,
        direction: Direction,
    },
    MoveWorkspaceToMonitor {
        workspace: String,
        monitor: String,
    },
    /// Has the monitor show it, made there if there is none. The keyboard stays with its
    /// window as long as that is on screen.
    ShowWorkspace {
        workspace: String,
        monitor: String,
    },
    /// Nothing is said to be on `to`, but minimized windows can be. They stay with it.
    RenameWorkspace {
        from: String,
        to: String,
    },
    Close(u64),
    /// Shows a floating window on every workspace of its monitor.
    Pin {
        window: u64,
        on: bool,
    },
    Float {
        window: u64,
        on: bool,
    },
    Fullscreen {
        window: u64,
        maximized: bool,
    },
    LeaveFullscreen(u64),
    /// Has the window that lies there go with the mouse. Physical pixels, here and below.
    PickUp {
        at: (i32, i32),
        button: Option<u64>,
        resize: bool,
    },
    /// He has pressed a key of ours, and with that has left whatever is in front and is no window
    /// here, as Start.
    Leave(u64),
    /// Leaves it there, or where the mouse was last.
    PutDown {
        at: Option<(i32, i32)>,
        button: Option<u64>,
    },
    MoveTo {
        window: u64,
        x: i32,
        y: i32,
    },
    ResizeTo {
        window: u64,
        w: i32,
        h: i32,
    },
    ResizeBy {
        window: u64,
        w: i32,
        h: i32,
    },
    Center(u64),
    ToggleSplit(u64),
    Raise {
        window: u64,
        top: bool,
    },
    /// How solid a window is: 255 is solid.
    Fade {
        window: u64,
        alpha: u8,
    },
    /// The rules have run on a window that was listed as `unplaced`, and whatever they
    /// asked for came before this. Not sent for any other window. The windows that were
    /// open before us get theirs once the config has loaded, agents' windows are on their
    /// workspace and the monitors have their first numbers.
    Admit(u64),
    /// Gaps for one workspace, which need not exist yet. None goes back to the look's.
    WorkspaceGaps {
        workspace: String,
        gaps: Option<Gaps>,
    },
    /// Whether windows on this workspace go on painting while it is hidden, so that a
    /// program can use a browser nobody sees. From Hyprland's rule `render_unfocused`,
    /// which Omarchy has for its agent's workspace.
    KeepPainting {
        workspace: String,
        on: bool,
    },
}

impl Action {
    /// Whether the next chord should wait for it.
    pub fn moves_focus(&self) -> bool {
        matches!(
            self,
            Self::FocusWindow(_)
                | Self::FocusDirection(_)
                | Self::FocusMonitor(_)
                | Self::FocusWorkspace(_)
                | Self::MoveToWorkspace { .. }
                | Self::FollowTo { .. }
        )
    }

    /// For the profile log.
    pub fn name(&self) -> &'static str {
        match self {
            Self::FocusWindow(_) => "focus-window",
            Self::FocusDirection(_) => "focus-direction",
            Self::FocusMonitor(_) => "focus-monitor",
            Self::FocusWorkspace(_) => "focus-workspace",
            Self::MoveToWorkspace { .. } => "move-to-workspace",
            Self::FollowTo { .. } => "follow-to",
            Self::MoveDirection { .. } => "move-direction",
            Self::MoveWorkspaceToMonitor { .. } => "move-workspace-to-monitor",
            Self::ShowWorkspace { .. } => "show-workspace",
            Self::RenameWorkspace { .. } => "rename-workspace",
            Self::Close(_) => "close",
            Self::Float { .. } => "float",
            Self::Pin { .. } => "pin",
            Self::PickUp { .. } => "pick-up",
            Self::PutDown { .. } => "put-down",
            Self::Leave(_) => "leave",
            Self::Fullscreen { .. } => "fullscreen",
            Self::LeaveFullscreen(_) => "leave-fullscreen",
            Self::MoveTo { .. } => "move-to",
            Self::ResizeTo { .. } => "resize-to",
            Self::ResizeBy { .. } => "resize-by",
            Self::Center(_) => "center",
            Self::ToggleSplit(_) => "toggle-split",
            Self::Raise { .. } => "raise",
            Self::Fade { .. } => "fade",
            Self::Admit(_) => "admit",
            Self::WorkspaceGaps { .. } => "workspace-gaps",
            Self::KeepPainting { .. } => "keep-painting",
        }
    }
}

/// The space around tiles, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gaps {
    /// Between two tiles.
    pub between: i64,
    /// Top, right, bottom, left.
    pub edges: [i64; 4],
}

/// The part of Omarchy's look a window manager can draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub gaps: Gaps,
    /// Of a tile that has its workspace to itself: width, height, and the part of the room
    /// that has to be left over on each of two sides, or it has all of it.
    pub lone: Option<[f64; 3]>,
    pub frame: bool,
    pub blur: bool,
    pub caption: Option<noren_core::Caption>,
    pub border_size: u16,
    pub active_border: Gradient,
    pub inactive_border: Gradient,
    pub square: bool,
    /// The mouse brings the focus along, except while a window that isn't listed has
    /// the keyboard: that is an open menu, which on Hyprland keeps it wherever the mouse
    /// goes. While a special workspace is open, only its windows get it this way.
    pub follow_mouse: bool,
    /// The mouse goes along to a window that a key gives the keyboard.
    pub jumps: bool,
    /// And when a key shows another workspace.
    pub jumps_on_switch: bool,
    /// A window that gets the keyboard beneath one that fills the screen fills it in its place.
    pub takes_over: bool,
    /// Workspaces nobody sees, where what the agents open belongs.
    pub apart: Vec<String>,
    /// Monitors the config switches off, by how their make, model and serial begin. A
    /// window manager that can leaves them out as if they were not there. When none is
    /// left there are no monitors, and nothing is moved until one is back. That is what a
    /// config says of the screen a KVM pretends to be while it shows another computer.
    pub disabled: Vec<String>,
}

impl Default for Look {
    /// Hyprland's own defaults, until Omarchy's config says otherwise.
    fn default() -> Self {
        Self {
            gaps: Gaps {
                between: 10,
                edges: [20; 4],
            },
            lone: None,
            frame: true,
            blur: false,
            caption: None,
            border_size: 1,
            active_border: Gradient::solid(0xffffffff),
            inactive_border: Gradient::solid(0xff444444),
            square: true,
            follow_mouse: true,
            jumps: true,
            jumps_on_switch: false,
            takes_over: false,
            apart: Vec::new(),
            disabled: Vec::new(),
        }
    }
}

/// How a window manager says that it floats what is on a workspace of `Look::apart`.
pub const FLOATS: &str = "tiles on an agent's workspace: its windows float there";

/// Why something asked for was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// This window manager has no such thing, and this is what it lacks. Asking again is
    /// no use.
    Cannot(&'static str),
    /// It makes no sense, or went wrong this time. Can quote what it was given.
    Failed(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Cannot(what) => write!(f, "the window manager has no {what}"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

impl From<&str> for Refused {
    fn from(why: &str) -> Self {
        Self::Failed(why.to_owned())
    }
}

/// A window manager, as the stand-in's loop sees it. All of it is called on that one
/// thread. `tests/seam/fake.rs` is a small one with a thread of its own, to copy from.
///
/// # Moving the focus from another thread
///
/// A chord behind another one is about the window which that one leaves in front. So the hook
/// keeps it in line until the focus is there. Letters are not kept: they go to whoever has it. A `run` that hands
/// the work on returns long before that, and so has to say that it is still on its way:
///
/// 1. In `run`, for every action, take a `Hold` from the stand-in's `hook::hold` and send
///    it along with the request. Close moves the
///    focus too. When it turns out that the focus stays where it is, drop it at once.
/// 2. On the other thread call `SetForegroundWindow` at once, with the `Hold` still
///    there. Windows allows it from any thread of ours: for the chord the hook pressed a
///    hotkey, which counts as the last input.
/// 3. Drop the `Hold` when `GetForegroundWindow` says the new window, or when another request
///    with a `Hold` of its own took its place. On the way it says that nobody is
///    in front, for some 2 ms, or as long as 400 when the old window does not answer:
///    that is no refusal. One is a call that returns 0, or the old window still in front
///    after 20 ms.
///    Did the window never come, end it with `never_came`.
/// 4. Only if Windows refuses, press a hotkey of your own with
///    `hook::SPARE_MARK` and call again when that arrives. It never
///    waits in line itself.
///
/// When no chord is being handled there is no `Hold`: nothing waits for what a program wants
/// in front. Windows may well refuse then, which is what the spare key is for. Such a request
/// must not end the `Hold` of a chord whose place it takes, but take it over.
///
/// Nothing may drop one early because of the time that has passed: how busy the computer is
/// would then decide which window the next chord closes. A bound for a focus that never comes lies just
/// below the hook's own second, and says so in the log. The hook doesn't rely on that. A second
/// after the next chord came in line it waits no longer, whatever became of the `Hold`.
pub trait Backend {
    /// A bound chord, including one which sends no action to the desktop.
    fn chord(&self) {}

    /// The desktop as it is, with what was just asked already in it: the loop looks
    /// straight after an action to see what that did. A window stays listed from when it
    /// opens until it closes, and so does the workspace it is on.
    fn state(&mut self) -> Result<RawState, String>;
    /// Does it, or has it done. What asked for it is `winmakase_profile::cause()` for as
    /// long as this runs: `k17` for the 17th chord, another letter for what no key asked
    /// for, and None when nothing is being profiled. A backend that hands the work to
    /// another thread takes that along, and calls `set_cause` there.
    fn run(&mut self, action: &Action) -> Result<(), Refused>;
    /// The window that has the keyboard, for what cannot be undone. The active window is another
    /// question, and `state` has it: that stays the same when the shell's menu has the keyboard,
    /// and nothing in front of it is meant then.
    ///
    /// While a change of the focus asked for before is still under way, it is the window that
    /// will have it: a script moves the focus and closes the window that has it then, and so
    /// does a bind that runs both. A chord brings who had it when the key went down.
    fn in_front(&self) -> Option<u64>;
    /// Who has the keyboard now. Windows is asked who is in front, and nothing that an event may
    /// not have told yet will do.
    fn typing(&self) -> Typing;
    /// The live foreground handle and who types for it. None if the desk took too long.
    fn looked(&self) -> Option<(u64, Typing)> {
        let typing = self.typing();
        Some((typing.window, typing))
    }
    /// The same as it was last told, and who had it before the shell's surfaces. `pulse` comes
    /// for each change of it.
    fn holder(&self) -> Holder {
        Holder {
            typing: self.typing(),
            ..Holder::default()
        }
    }
    /// Applies the config's look. `Cannot` names a part that is done another way, or not,
    /// and the rest is done.
    fn look(&mut self, look: &Look) -> Result<(), Refused>;
    /// Called once, after the first `state`. From then on `pulse` is to be called, on any
    /// thread, whenever the desktop changed and nobody here asked for it; a burst of
    /// them costs one look. Never from `state`, or the looking never ends. The loop looks
    /// once more after this call, so what happened before it is not missed.
    fn listen(&mut self, pulse: Box<dyn Fn() + Send>);
    /// Why it can do nothing more, for good. The stand-in lets go and ends then, as keys that
    /// are taken and do nothing are worse than plain Windows. It asks each time it is woken, so
    /// `pulse` is to be called for this as well.
    fn broken(&self) -> Option<String> {
        None
    }
    /// Lets go of every window, so that none is left hidden or see-through. Also when it is
    /// broken.
    fn release(&mut self);
    /// What the panic chord does instead of `release`. It runs on a thread of its own,
    /// as the loop may be stuck and this object with it. The process ends right after, or
    /// after 4 s if this does not come back.
    fn way_out(&self) -> fn();
    /// Whether the session is locked.
    fn locked(&self) -> bool;
}
