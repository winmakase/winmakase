//! The seam to Windows.

use crate::berth::Berth;
use crate::edge::Trim;
use crate::geom::Rect;
use crate::input::{Focus, Millis, Sight, Under, WinId};
use crate::profile::Odd;
use crate::surfaces::Wallpaper;
use crate::wanted::{Stage, Surface};

/// One window's move. None leaves that part as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub win: WinId,
    pub rect: Option<Rect>,
    /// Goes right beneath this. Always a surface of ours: where another program's
    /// window is when the call lands is anyone's guess.
    pub after: Option<Surface>,
}

/// How the call went that was made when our own key had arrived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Insisted {
    /// How long the key was on its way, in microseconds.
    pub waited_us: u64,
    /// How long the call then kept us.
    pub took_us: u64,
    /// Windows said yes.
    pub agreed: bool,
}

/// What our own windows took when the monitors changed, in microseconds. For the profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Toll {
    /// To lay one of them over all monitors while they changed.
    pub cover_us: u64,
    /// For the pictures of the wallpaper, of the time in which they were made to fit.
    pub pictures_us: u64,
}

/// What Noren needs of Windows. No call waits on another program.
pub trait Desk {
    fn seen(&mut self) -> Sight;
    /// The class of a window that is none of ours to manage. For the log only.
    fn class_of(handle: u64) -> String
    where
        Self: Sized;
    /// Moves and restacks, each window by its own asynchronous call, in this
    /// order. One that is minimised and gets a place comes up first. But one that was
    /// minimised or maximised since the last look is left as it is, as whoever asks for the
    /// place does not know of it yet. Results arrive through `seen`. Returns the windows
    /// Windows denies us.
    fn place(&mut self, moves: &[Place]) -> Vec<WinId>;
    /// Whether this window has moved for the last place it was given while the user takes it along, and
    /// so has the next at once. One that hangs has not.
    fn takes(&self, win: WinId) -> bool;
    /// Gives the keyboard to a window, bringing it back first if it is minimised. False
    /// when Windows refuses. Whether it worked is read back through `seen`.
    fn focus(&mut self, on: Focus) -> bool;
    /// Windows refused, so a key of our own is pressed. When it arrives Windows lets us, and
    /// whoever hears of that says so: [`Noren::key`](crate::Noren::key). Without a key there
    /// is another way, and then the call is made again at once and this says how it went.
    fn insist(&mut self, on: Focus) -> Option<Insisted>;
    /// Makes the call again, now that a key of ours has arrived.
    fn again(&mut self, on: Focus) -> Insisted;
    /// Somebody else is in front than at the last look.
    fn front_changed(&self) -> bool;
    /// Asks a Windows shell panel to close only if it is still in front.
    /// False for every other window, including unlisted windows of applications.
    fn dismiss(&mut self, window: u64) -> bool;
    fn close(&mut self, win: WinId);
    /// Puts the mouse there, unless a program keeps it where it is.
    fn point(&mut self, x: i32, y: i32);
    /// Has Windows draw the edge of a window in this way, until it is told otherwise. Err
    /// with Windows' number for the reason when it does not let us.
    fn trim(&mut self, win: WinId, trim: Trim) -> Result<(), i32>;
    fn high_contrast(&self) -> bool {
        false
    }
    /// A desk without a renderer keeps the native outline and the old tile sizes.
    fn draws_frames(&self) -> bool {
        false
    }
    /// The entire set for this turn, including an empty set when the last one goes.
    fn rings(&mut self, _rings: &[crate::Ring], _blur: bool) {}
    /// True only when our own opacity change has taken effect.
    fn faded(&mut self, _win: WinId) -> bool {
        false
    }
    /// Leaves word on a window where it belongs, which stays there when we have gone. Err
    /// with Windows' number for the reason when it does not let us.
    fn keep(&mut self, win: WinId, berth: &Berth) -> Result<(), i32>;
    /// The word another of us has left there. Err with what is there instead when that makes
    /// no sense.
    fn kept(&mut self, win: WinId) -> Option<Result<Berth, u64>>;
    /// Makes our own windows fit these monitors, stacked as `Surface` lists them:
    /// all the anchors, then all the dimmers, and so on. No window of another program
    /// changes sides meanwhile: see `plan_surfaces`.
    fn surfaces(&mut self, stages: &[Stage]);
    /// Finish the initial stack once the existing windows have been admitted.
    /// Put this row of our own surfaces below the window, top first.
    fn divide(&mut self, after: WinId, row: &[Surface]);
    /// Tells Chromium to look again whether it is covered.
    fn announce(&mut self);
    /// Whether this has the keyboard at this moment. One question, where a look takes a
    /// millisecond and more.
    fn is_in_front(&mut self, on: Focus) -> bool;
    /// What [`Sight::under`] says, at this moment. The same of another place than the mouse is at,
    /// if one is given. None when Windows does not say.
    fn under(&mut self, at: Option<(i32, i32)>) -> Option<Under>;
    /// What went another way than it should have in the calls since this was last asked.
    fn odd(&mut self) -> Vec<Odd> {
        Vec::new()
    }
    /// What our own windows show of the shell's wallpaper. None as long as there are none.
    fn wallpaper(&self) -> Option<Wallpaper> {
        None
    }
    /// What that took since this was last asked.
    fn toll(&mut self) -> Toll {
        Toll::default()
    }
    /// The time now, in a turn that began at `turn`: placing windows takes a while.
    fn now(&self, turn: Millis) -> Millis;
}

/// A call on a desk, as [`crate::fake::FakeDesk`] keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Place {
        moves: Vec<Place>,
        denied: Vec<WinId>,
    },
    Focus(Focus),
    Insist(Focus),
    Dismiss,
    Close(WinId),
    Surfaces(Vec<Stage>),
    Announce,
}
