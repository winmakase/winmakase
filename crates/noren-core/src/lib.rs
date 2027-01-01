//! Noren's core and reconciler, with no Windows in them.
//!
//! - [`Core`] takes in what is asked and what is seen, and says how the desktop
//!   should look: a rectangle and a place in the stacking order for each window.
//! - [`Reconciler`] compares that with what a [`Desk`] sees and makes the calls
//!   that close the gap, and knows when to stop.
//! - [`Noren`] runs the two together on one thread, with the profile.
//! - [`Settling`] says when a set of monitors has stopped changing.
//! - [`fake::FakeDesk`] is a desk in memory whose apps misbehave on request.
//!
//! Nothing here reads a clock: the time comes in with every call.

mod berth;
mod desk;
mod desktop;
mod edge;
pub mod fake;
mod geom;
mod input;
mod order;
mod profile;
mod reconcile;
mod runner;
mod settle;
mod surfaces;
mod tree;
mod typing;
mod wanted;

pub use berth::{Berth, Fill, Plate, Spot, Way};
pub use desk::{Call, Desk, Insisted, Place, Toll};
pub use desktop::{Core, FOCUS_WINDOW};
pub use edge::{Caption, Frame, Gradient, ONCE_MORE, Outline, Ring, Trim};
pub use geom::{Direction, Gaps, Rect, Shape};
pub use input::{
    Ask, Finding, Focus, Foreground, Input, Layer, Millis, MonitorId, MonitorSeen, Nonsense, Panel,
    Press, Property, Reason, Seen, Sight, Style, Title, Under, WinId, Wish, Wished, WorkspaceId,
};
pub use profile::{
    Asked, First, How, Key, LetIn, Odd, Profile, Sink, Span, Spoiled, Stuck, Who, spot, spots,
};
pub use reconcile::{CALM, PATIENCE, Reconciler, STRIKES, Step, UNDONE};
pub use runner::{AGAIN, Held, Hold, Mind, Next, Noren, Thought, UNMOVED};
pub use settle::{BLINK, GATHER, Heard, News, REGROUP, Settled, Settling};
pub use surfaces::{
    KINDS, Neighbour, Picture, Pictures, Wallpaper, are_covered, plan_ground, plan_layers,
    plan_pictures, plan_surfaces,
};
pub use typing::{Board, Holder, Typing};
pub use wanted::{
    Command, MonitorView, Slot, Stage, Surface, View, Wanted, WindowState, WindowView,
    WorkspaceView,
};
