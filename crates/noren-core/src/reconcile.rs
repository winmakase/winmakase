//! Makes the desktop what the core wants, and is allowed to lose.
//!
//! It keeps, for each window and for its place and its order apart, what it last
//! asked for and how that went. Its rules:
//!
//! 1. A newer intent replaces an older one.
//! 2. Two attempts, then it says what the window did instead.
//! 3. A window that undoes what was already right is put back `STRIKES` times
//!    in quick succession and then let go. One that stays where it is and only takes
//!    the same size back has told us its size the second time, as in rule 2, however
//!    long it took over it. One that comes to the top is put under again every time, and is
//!    never let go for that. After `STRIKES` times in quick succession, or when it stays there
//!    though it was asked twice, there is [`PACE`] between two calls.
//! 4. Nothing is asked of a window the user is dragging.
//! 5. Nothing is asked of a window that is not answering, and nothing held against it.
//!    What it was asked before counts from when it answers again.
//!    A place we have asked for ourselves is never its own doing, however late it is there.
//! 6. A window Windows denies us is let go at once.
//! 7. A window that belongs over others waits for its second attempt until those are
//!    in place. One that does not answer holds nobody up.
//! 8. To give up on a window is to stop calling for it, and no more. It is asked again with
//!    its next round, which begins when the layout has another place for it, its workspace
//!    is shown or hidden, or somebody acts on it. What happens to others is no reason.
//! 9. One that is among the windows it belongs to, and has only another over it that
//!    should be under it, did not refuse. It is lifted again as often as rule 3 says.
//! 10. What our own calls undo of each other is asked for [`UNDONE`] times more, and then
//!     left as Windows has it. The count ends when everything is where it belongs, and so
//!     each thing that comes from outside has one of its own.

use crate::MonitorId;
use crate::desk::{Desk, Place};
use crate::geom::Rect;
use crate::input::{Finding, Focus, Foreground, Layer, Millis, Property, Seen, Sight, WinId};
use crate::profile::{How, Odd, Profile, Span, Stuck, Who};
use crate::surfaces::same_kind;
use crate::wanted::{Slot, Stage, Surface, Wanted};
use std::collections::{BTreeMap, BTreeSet};

/// How long a window has to do as asked before it is asked again, or given up on. It counts
/// from the call, or from when it answered again if that took it long: one that has not heard
/// refuses nothing. In the probes windows were in place within 16 ms. Nothing tells a slow
/// window from one that will not. One that has not stirred is therefore only left alone for
/// now, and is in the log ([`Odd::NotMoved`]).
pub const PATIENCE: Millis = 100;
/// How often a window that undoes something is put right. The number is a choice, and the log
/// has every window that it lets go ([`Odd::LetGo`]). One that comes to the top is not let go
/// but asked no more than once in [`PACE`] from then on ([`Odd::StaysOver`]).
pub const STRIKES: u8 = 3;
/// The time between two calls for a window that comes to the top again and again. It goes
/// under each time, so a longer one leaves it longer over what is to be seen: with a second, one
/// that comes up every 400 ms is there two thirds of the time. A shorter one makes one that
/// answers each call with that flash more often, and three times a second is what people are
/// known to stand (WCAG 2.3.1).
pub const PACE: Millis = 350;
/// How often a window is lifted again that was where it belongs and has been covered by what we
/// did to another. Windows may not keep the order we want, and then each call undoes one before,
/// some 700 times a second (noren-hypr-desktops-1224-231523). None of ours should be such an
/// order, so to get this far is a fault of ours, and is in the log ([`How::Covered`]). Several
/// windows over each other whose calls land in the wrong order need one for each that lands late.
/// If this were too small for them, one would stay covered until somebody acts on it. Our own
/// windows are put back over the shell's wallpaper as often, and no more ([`Odd::Sunk`]).
pub const UNDONE: u8 = 8;
/// A window that behaved this long starts with a clean slate.
pub const CALM: Millis = 1000;

#[derive(Debug, Default)]
pub struct Step {
    pub findings: Vec<Finding>,
    /// What was held against a window, for the log.
    pub odd: Vec<Odd>,
    /// When to look again though nothing happens.
    pub again: Option<Millis>,
    /// Every window was seen where it is wanted, but for those that are `left`.
    pub settled: bool,
    /// Windows that are not where they are wanted and are let be.
    pub left: BTreeSet<WinId>,
    /// Position calls made, how many of them were second attempts, and how long Windows took.
    pub calls: usize,
    pub retried: usize,
    pub took_us: u64,
    /// Windows that need moving and are not answering.
    pub skipped: usize,
    /// The windows that were sent to a place, and which.
    pub placed: Vec<(WinId, Rect)>,
}

impl Step {
    /// Has somebody look again by then.
    fn look(&mut self, at: Option<Millis>) {
        self.again = self.again.into_iter().chain(at).min();
    }
}

/// What was asked of a window in one respect, and how it went.
#[derive(Debug)]
struct Try<T, At> {
    want: Option<T>,
    /// What was seen when the first call went out.
    from: At,
    at: Millis,
    /// When it was last asked for this. The above also moves while it does not answer.
    sent: Millis,
    /// When it was first asked for this.
    since: Millis,
    tries: u8,
    /// It has been seen as wanted.
    right: bool,
    given_up: bool,
    /// Only for now: it has done nothing at all yet.
    slow: bool,
    strikes: u8,
    struck: Millis,
    /// How often it has come to the top by itself, each within [`CALM`] of our last call. More
    /// than [`STRIKES`] is all that counts, and so is one that did not go under when asked twice.
    risen: u8,
    /// How often our own calls have undone it since all was quiet.
    undone: u8,
    /// Made since it last behaved.
    calls: u16,
    /// There is a line that says it is not as wanted, and none yet that it is.
    open: Option<Open>,
}

/// What the log has to say when a window does after all what it was given up on for.
#[derive(Clone, Copy, Debug)]
struct Open {
    /// When it was asked for that.
    since: Millis,
    /// It has been asked again after it was given up on.
    again: bool,
    /// Since when it has been as wanted.
    came: Option<Millis>,
}

impl<T, At: Default> Default for Try<T, At> {
    fn default() -> Self {
        Self {
            want: None,
            from: At::default(),
            at: 0,
            sent: 0,
            since: 0,
            tries: 0,
            right: false,
            given_up: false,
            slow: false,
            strikes: 0,
            struck: 0,
            risen: 0,
            undone: 0,
            calls: 0,
            open: None,
        }
    }
}

/// What can be told of a window that is not as wanted.
struct Signs {
    answering: bool,
    /// A maximised tile needs a new call even when it had its two chances.
    maximised: bool,
    /// A window can refuse a size or a position, but has no say in the stacking order.
    can_refuse: bool,
    /// Something it has to be over is not in its own place yet.
    blocked: bool,
    /// One of those is being moved now, which puts it over this one.
    overtaken: bool,
    /// The last call has arrived, so there is no use in waiting for it. If it was right before,
    /// it has been covered by another.
    landed: bool,
    /// If it was right before, it moved by its own doing.
    blame: bool,
    /// It is over what it belongs under.
    over: bool,
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Right,
    Skip,
    Send,
    Wait(Millis),
    Blocked,
    /// It has had its two attempts just now.
    Refuses,
    /// So it has, and has not stirred. That may be all there is to it.
    Slow,
    Fights,
    /// Another gets over it again and again, and it is left so from now on.
    Yields,
    /// It comes to the top again and again, or stays there, and is asked again then.
    Later(Millis),
    GivenUp,
}

impl<T: PartialEq, At: Default + PartialEq> Try<T, At> {
    fn judge(&mut self, now: Millis, want: T, is: At, right: bool, signs: &Signs) -> Verdict {
        // Even a late answer to an older call shows that the program is moving again.
        if (self.slow || signs.maximised) && is != self.from {
            (self.slow, self.given_up, self.tries) = (false, false, 0);
        }
        let verdict = self.decide(now, want, right, signs);
        if verdict == Verdict::Send && self.tries == 1 {
            self.from = is;
        }
        verdict
    }

    fn decide(&mut self, now: Millis, want: T, right: bool, signs: &Signs) -> Verdict {
        if right {
            (self.want, self.right) = (Some(want), true);
            (self.tries, self.given_up, self.slow) = (0, false, false);
            return Verdict::Right;
        }
        if !signs.answering {
            self.at = now;
            return Verdict::Skip;
        }
        if self.want.as_ref() != Some(&want) {
            *self = Self {
                want: Some(want),
                open: self.open,
                undone: self.undone,
                ..Self::default()
            };
            return self.send(now);
        }
        if self.given_up {
            return Verdict::GivenUp;
        }
        if signs.over
            && let Some(verdict) = self.over(now, signs)
        {
            return verdict;
        }
        if self.right {
            self.right = false;
            self.tries = 0;
            if signs.blame && self.strike(now) {
                self.given_up = true;
                return Verdict::Fights;
            }
            self.undone += u8::from(signs.landed);
            if self.undone > UNDONE {
                self.given_up = true;
                return Verdict::Yields;
            }
        }
        if signs.overtaken && self.tries == 2 {
            // Its turn comes again when that one is there.
            self.tries = 1;
        }
        let due = self.at + PATIENCE;
        match self.tries {
            0 => self.send(now),
            _ if signs.blocked => Verdict::Blocked,
            1 if signs.landed || now >= due => self.send(now),
            2 if now >= due && signs.landed => {
                // A call another one got before arrived after ours, and put it on top.
                if self.strike(now) {
                    self.given_up = true;
                    return Verdict::Yields;
                }
                self.tries = 1;
                self.send(now)
            }
            2 if now >= due => {
                self.given_up = true;
                self.slow = !signs.can_refuse;
                if self.slow {
                    Verdict::Slow
                } else {
                    Verdict::Refuses
                }
            }
            _ => Verdict::Wait(due),
        }
    }

    /// For one that is over what it belongs under, if it is not to be judged as any other. It
    /// does not matter whether it answers our calls with that or has a clock of its own, and we
    /// could not tell: how soon we see it depends on how busy the PC is.
    fn over(&mut self, now: Millis, signs: &Signs) -> Option<Verdict> {
        if std::mem::take(&mut self.right) {
            self.tries = 0;
            if now > self.sent + CALM {
                (self.risen, self.calls) = (0, 0);
            }
            if !signs.blame {
                // The user went to it, say.
                return Some(self.send(now));
            }
            self.risen = self.risen.saturating_add(1);
        }
        let paced = self.risen > STRIKES;
        let stays = self.tries == 2 && now >= self.at + PATIENCE;
        if !paced && !stays {
            return None;
        }
        self.risen = self.risen.max(STRIKES + 1);
        let due = self.sent + PACE;
        if now < due {
            return Some(Verdict::Later(due));
        }
        self.tries = 1;
        Some(self.send(now))
    }

    fn send(&mut self, now: Millis) -> Verdict {
        (self.at, self.sent) = (now, now);
        self.tries += 1;
        self.calls = self.calls.saturating_add(1);
        if self.tries == 1 {
            self.since = now;
        }
        if let Some(open) = &mut self.open {
            open.again = true;
        }
        Verdict::Send
    }

    /// It is asked for again, if it was given up on.
    fn afresh(&mut self) {
        if self.given_up {
            (self.given_up, self.slow) = (false, false);
            (self.tries, self.strikes, self.calls) = (0, 0, 0);
            self.undone = 0;
        }
    }

    /// What a verdict holds against a window, if anything, or that there is nothing more to
    /// hold against it. One that goes back and forth is there for a moment each time, so that
    /// counts when it has stayed for as long as it takes to forget a strike.
    fn held(
        &mut self,
        verdict: &Verdict,
        now: Millis,
        seen: &Seen,
        over: Property,
        asked: Rect,
        by: Option<Who>,
    ) -> Option<Odd> {
        let who = || who(seen);
        if *verdict != Verdict::Right {
            if let Some(open) = &mut self.open {
                open.came = None;
            }
        } else {
            let Open { since, again, came } = self.open.as_mut()?;
            let came = *came.get_or_insert(now);
            let arrived = Odd::Arrived {
                who: who(),
                over,
                at: seen.rect,
                after_ms: came.saturating_sub(*since),
                again: *again,
            };
            let stayed = now >= came + CALM;
            return self.open.take_if(|_| stayed).map(|_| arrived);
        }
        let stuck = Stuck {
            who: who(),
            over,
            asked,
            found: seen.rect,
            calls: self.calls,
        };
        let let_go = |how| {
            let stuck = stuck.clone();
            let by = by.clone();
            Some(Odd::LetGo { stuck, how, by })
        };
        let odd = match verdict {
            Verdict::Slow => Some(Odd::NotMoved {
                stuck: stuck.clone(),
                after_ms: now.saturating_sub(self.since),
            }),
            Verdict::Fights => let_go(How::MovedBack),
            Verdict::Refuses => let_go(How::NotThere),
            Verdict::Yields => let_go(How::Covered),
            // Once, until it has behaved.
            Verdict::Later(_) if self.open.is_none() => Some(Odd::StaysOver {
                stuck: stuck.clone(),
            }),
            _ => None,
        };
        if odd.is_some() {
            self.open.get_or_insert(Open {
                since: self.since,
                again: false,
                came: None,
            });
        }
        odd
    }

    /// Puts that into the step, and has somebody look when it is to have stayed long enough.
    #[allow(clippy::too_many_arguments)]
    fn tell(
        &mut self,
        verdict: &Verdict,
        now: Millis,
        seen: &Seen,
        over: Property,
        asked: Rect,
        by: Option<Who>,
        step: &mut Step,
    ) {
        step.odd
            .extend(self.held(verdict, now, seen, over, asked, by));
        let came = self.open.and_then(|open| open.came);
        step.look(came.map(|came| came + CALM));
    }

    /// Counts one time it undid something. True when that was once too often.
    fn strike(&mut self, now: Millis) -> bool {
        if now > self.struck + CALM {
            (self.strikes, self.calls) = (0, 0);
        }
        self.struck = now;
        self.strikes += 1;
        self.strikes > STRIKES
    }
}

type Order = (Zone, Vec<WinId>);

#[derive(Debug, Default)]
struct Track {
    place: Try<Rect, (Rect, bool)>,
    /// The size it took back when it was in its place.
    back: Option<(i32, i32)>,
    /// What it goes right under, and the windows it has to be over.
    order: Try<Order, (Option<Level>, bool)>,
    /// It had the keyboard the last time it was looked at.
    foreground: bool,
    round: u64,
}

/// Where everything is in the stacking order. Lower is nearer the top.
struct Heights<'a> {
    windows: BTreeMap<WinId, (usize, &'a Seen)>,
    /// Those on another of Windows' own desktops, of which nothing is asked.
    frozen: BTreeSet<WinId>,
    /// The last of our anchors.
    anchor: usize,
    dimmers: BTreeMap<crate::MonitorId, usize>,
    special_rings: Option<(usize, usize)>,
    floating_rings: Option<(usize, usize)>,
    tile_rings: Option<(usize, usize)>,
    /// First and last of each.
    backdrops: Option<(usize, usize)>,
    sheets: Option<(usize, usize)>,
    /// The highest of the shell's.
    wallpaper: Option<usize>,
    /// Those of ours that count, top first.
    ours: Vec<Surface>,
}

impl<'a> Heights<'a> {
    /// Of what is ours only that counts which the order names: none of a monitor that a program has
    /// to itself, where some may be missing and none is moved.
    fn of(sight: &'a Sight, stages: &[Stage]) -> Self {
        let left = |on| {
            stages
                .iter()
                .any(|stage| stage.let_out && stage.monitor == on)
        };
        let mut all = Self {
            windows: BTreeMap::new(),
            frozen: BTreeSet::new(),
            anchor: 0,
            dimmers: BTreeMap::new(),
            special_rings: None,
            floating_rings: None,
            tile_rings: None,
            backdrops: None,
            sheets: None,
            wallpaper: None,
            ours: Vec::new(),
        };
        let span =
            |known: Option<(usize, usize)>, at| Some((known.map_or(at, |(first, _)| first), at));
        for (at, layer) in sight.stack.iter().enumerate() {
            if let Layer::Ours(surface) = layer
                && !left(surface.monitor())
            {
                all.ours.push(*surface);
            }
            match layer {
                Layer::Win(seen) if seen.frozen => {
                    all.frozen.insert(seen.win);
                }
                Layer::Win(seen) => {
                    all.windows.insert(seen.win, (at, seen));
                }
                Layer::Ours(surface) if left(surface.monitor()) => {}
                Layer::Ours(Surface::Anchor(_)) => all.anchor = at,
                Layer::Ours(Surface::SpecialRings(_)) => {
                    all.special_rings = span(all.special_rings, at)
                }
                Layer::Ours(Surface::FloatingRings(_)) => {
                    all.floating_rings = span(all.floating_rings, at)
                }
                Layer::Ours(Surface::TileRings(_)) => all.tile_rings = span(all.tile_rings, at),
                Layer::Ours(Surface::Dimmer(monitor)) => {
                    all.dimmers.insert(*monitor, at);
                }
                Layer::Ours(Surface::Backdrop(_)) => all.backdrops = span(all.backdrops, at),
                Layer::Ours(Surface::Sheet(_)) => all.sheets = span(all.sheets, at),
                Layer::Wallpaper => {
                    all.wallpaper.get_or_insert(at);
                }
            }
        }
        all
    }
}

impl Heights<'_> {
    /// Until admission we know the surface order but not which windows float.
    /// When those already sit above the tiles, finish placing our own rows
    /// between the two groups instead of sending each tile under the divider.
    fn divide(&self, zones: &[(Zone, Vec<WinId>)], desk: &mut dyn Desk) -> bool {
        let Some((_, last)) = self.floating_rings else {
            return false;
        };
        let height = |win: &WinId| self.windows.get(win).map(|&(at, _)| (at, *win));
        let mut floats = None;
        let mut tiles = None;
        // Core::order emits each surface kind as one row across all monitors.
        // Only the last surface in a row can have windows after it, so there
        // is at most one Regular group and one Tiles group on the whole desk.
        for (zone, windows) in zones {
            match zone {
                Zone::Regular(_) => floats = windows.iter().filter_map(height).max(),
                Zone::Tiles(_) => tiles = windows.iter().filter_map(height).min(),
                Zone::Special(_) => return false,
                _ => {}
            }
        }
        let (Some((bottom, win)), Some((top, _))) = (floats, tiles) else {
            return false;
        };
        if bottom >= top || last < top {
            return false;
        }
        // Keep all fixed rows in their original order. The tile strokes,
        // backdrop and sheet stay below the tiles.
        let end = self.ours.iter().position(|s| {
            matches!(
                s,
                Surface::TileRings(_) | Surface::Backdrop(_) | Surface::Sheet(_)
            )
        });
        let Some(end) = end else { return false };
        desk.divide(win, &self.ours[..end]);
        true
    }

    /// Some of ours lie under the shell's wallpaper, and so does all that is hidden.
    fn sunk(&self) -> bool {
        let sheets = self.sheets.zip(self.wallpaper);
        sheets.is_some_and(|((_, last), wallpaper)| wallpaper < last)
    }

    fn listed(&self, win: &WinId) -> bool {
        self.windows.contains_key(win) || self.frozen.contains(win)
    }

    /// The lowest of its kind that is there.
    fn lowest(&self, kind: Zone) -> Option<Zone> {
        let mut ours = self.ours.iter();
        ours.rfind(|other| same_kind(other, &kind.surface()))
            .copied()
            .and_then(Zone::under)
    }

    /// What a visible window goes right under.
    fn surface(&self, after: Zone) -> Option<usize> {
        match after {
            Zone::Regular(_) => self.dimmers.values().copied().max(),
            Zone::Special(_) => Some(self.anchor),
            Zone::Tiles(_) => self.floating_rings.map(|s| s.1),
            _ => None,
        }
    }
}

/// Only five surfaces can start a group of windows. The other two sit
/// immediately above another fixed surface and can never be placement targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
    Special(MonitorId),
    Regular(MonitorId),
    Tiles(MonitorId),
    Painting(MonitorId),
    Resting(MonitorId),
}

impl Zone {
    fn under(surface: Surface) -> Option<Self> {
        Some(match surface {
            Surface::Anchor(m) => Self::Special(m),
            Surface::Dimmer(m) => Self::Regular(m),
            Surface::FloatingRings(m) => Self::Tiles(m),
            Surface::Backdrop(m) => Self::Painting(m),
            Surface::Sheet(m) => Self::Resting(m),
            Surface::SpecialRings(_) | Surface::TileRings(_) => return None,
        })
    }

    fn surface(self) -> Surface {
        match self {
            Self::Special(m) => Surface::Anchor(m),
            Self::Regular(m) => Surface::Dimmer(m),
            Self::Tiles(m) => Surface::FloatingRings(m),
            Self::Painting(m) => Surface::Backdrop(m),
            Self::Resting(m) => Surface::Sheet(m),
        }
    }
}

/// Where a window is and where it belongs.
struct Spot {
    at: usize,
    after: Zone,
    rect: Rect,
    /// It is over a window that belongs over it.
    buries: bool,
    /// An occupied band above this one may have strokes right underneath it.
    below_rings: bool,
    foreground: bool,
}

/// A window already judged, for those that have to be over it.
struct Under {
    win: WinId,
    rect: Rect,
    at: usize,
    /// It is being moved now, by itself or along with its owner.
    sent: bool,
    /// It is not in its own place yet. One that hangs holds nobody up.
    unsettled: bool,
    /// It hangs above our surfaces, where nothing we place can get over it.
    stuck: bool,
}

/// What was asked of a window from the place and the level it was last seen in on.
#[derive(Debug, Default)]
struct Asked {
    places: Vec<Rect>,
    levels: Vec<Level>,
}

/// How far down a window goes, whichever monitor it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Shown,
    UnderBackdrop,
    UnderSheet,
}

impl Level {
    fn of(after: Zone) -> Self {
        match after {
            Zone::Resting(_) => Self::UnderSheet,
            Zone::Painting(_) => Self::UnderBackdrop,
            _ => Self::Shown,
        }
    }
}

#[derive(Debug, Default)]
pub struct Reconciler {
    tracks: BTreeMap<WinId, Track>,
    /// Where each was asked to go, oldest first, from the place it was last seen in on. The
    /// calls arrive in this order, and however late that is, monitors can have changed
    /// meanwhile. So this is kept when everything else about a window is forgotten.
    asked: BTreeMap<WinId, Asked>,
    stages: Vec<Stage>,
    /// Admission of the windows that were already on the desk happens as a batch.
    adopted: bool,
    /// Windows on their way up from under the sheet, and whether they are there.
    rising: BTreeMap<WinId, bool>,
    /// Hidden windows that showed themselves, and since when.
    intruders: BTreeMap<WinId, Millis>,
    /// Everything was where it belongs at the last step, but for windows that do not answer.
    quiet: bool,
    /// How often ours were put back over the shell's wallpaper since they last were over it.
    /// Windows does that at once, so more than once is somebody else's doing.
    raised: u8,
}

impl Reconciler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Windows has moved windows, so they are looked at as if for the first time, and nothing
    /// that happened is held against anyone. Ours are laid out again after monitors have
    /// come and gone, as one of them covers for the others meanwhile. That takes 5 to 11 ms
    /// before any window is placed, so when only a bar has come they are left alone.
    pub fn start_afresh(&mut self, came_or_went: bool) {
        if came_or_went {
            self.stages.clear();
        }
        self.tracks.clear();
    }

    /// What there is to do while the monitors change: a hidden window that Windows brings
    /// up goes back under. Where windows are is Windows' business until it has done.
    pub fn hold(
        &mut self,
        now: Millis,
        wanted: &Wanted,
        sight: &Sight,
        desk: &mut dyn Desk,
        profile: &Profile,
    ) -> Step {
        let mut step = Step::default();
        let heights = Heights::of(sight, &wanted.stages);
        let (mut moves, mut skipped) = (Vec::new(), BTreeSet::new());
        for (after, windows) in zones(&wanted.order) {
            // Those of a monitor that came and went again at once were never made.
            let Some(after) = heights.lowest(after).filter(|_| is_hidden(after)) else {
                continue;
            };
            for win in windows {
                let Some((at, seen)) = heights.windows.get(&win).copied() else {
                    continue;
                };
                let spot = Spot {
                    at,
                    after,
                    rect: seen.rect,
                    buries: false,
                    below_rings: false,
                    foreground: sight.foreground == Foreground::Known(Focus::Win(win)),
                };
                let stages = &wanted.stages;
                let sent = !seen.minimized
                    && self.order(
                        now,
                        seen,
                        &spot,
                        &[],
                        stages,
                        &heights,
                        &mut step,
                        &mut skipped,
                        profile,
                    );
                if sent {
                    moves.push(Place {
                        win,
                        rect: None,
                        after: Some(after.surface()),
                    });
                }
            }
        }
        send(&moves, &skipped, &mut step, desk, profile);
        step.settled = false;
        for finding in step.findings.drain(..) {
            // What Windows denies us is asked once more when it is through, and then that is
            // learnt.
            if let Finding::Denied(win) = finding
                && let Some(track) = self.tracks.get_mut(&win)
            {
                track.order.given_up = true;
            }
        }
        step.odd.clear();
        step
    }

    /// What is no longer asked of a window starts afresh when it is again. That may be so
    /// between two steps, after findings.
    pub fn forget(&mut self, wanted: &Wanted) {
        let ordered: BTreeSet<WinId> = {
            let slots = wanted.order.iter().filter_map(|slot| match slot {
                Slot::Win(win) => Some(*win),
                Slot::Ours(_) => None,
            });
            slots.collect()
        };
        for (win, track) in &mut self.tracks {
            if !wanted.rects.contains_key(win) {
                track.place = Try::default();
            }
            if !ordered.contains(win) {
                track.order = Try::default();
            }
        }
    }

    /// The next place of the window that the user takes along, when that is all there is to do.
    /// Nobody looks where it is first: it goes where the mouse goes, wherever it is. True when
    /// Windows let us.
    pub fn along(&mut self, now: Millis, win: WinId, rect: Rect, desk: &mut dyn Desk) -> bool {
        self.asked.entry(win).or_default().places.push(rect);
        let track = self.tracks.entry(win).or_default();
        track.back = None;
        track.place = Try {
            want: Some(rect),
            open: track.place.open,
            ..Try::default()
        };
        track.place.send(now);
        let place = Place {
            win,
            rect: Some(rect),
            after: None,
        };
        desk.place(&[place]).is_empty()
    }

    /// Compares and makes the calls that are due. The answer to them comes with a
    /// later sight.
    pub fn step(
        &mut self,
        now: Millis,
        wanted: &Wanted,
        sight: &Sight,
        desk: &mut dyn Desk,
        profile: &Profile,
    ) -> Step {
        let mut step = Step {
            settled: true,
            ..Step::default()
        };
        let quiet = std::mem::take(&mut self.quiet);
        for (win, track) in &mut self.tracks {
            let round = wanted.rounds.get(win).copied().unwrap_or(track.round);
            if std::mem::replace(&mut track.round, round) != round {
                track.place.afresh();
                track.order.afresh();
            }
            if quiet {
                track.order.undone = 0;
            }
        }
        if self.stages != wanted.stages {
            let ground = |stages: &[Stage]| {
                let ground = stages
                    .iter()
                    .map(|s| (s.monitor, s.rect, s.let_out, s.frames));
                ground.collect::<Vec<_>>()
            };
            let moved = ground(&self.stages) != ground(&wanted.stages);
            desk.surfaces(&wanted.stages);
            self.stages.clone_from(&wanted.stages);
            if moved {
                // Our windows are new, and this sight is from before them.
                self.tracks.clear();
                (step.settled, step.again) = (false, Some(now));
                return step;
            }
        }

        let heights = Heights::of(sight, &wanted.stages);
        let sunk = heights.sunk();
        if sunk && self.raised < UNDONE {
            desk.surfaces(&wanted.stages);
            // A window that is under the wallpaper too has not refused to come up, and has all
            // its tries again. The next look finds it there.
            for track in self.tracks.values_mut() {
                track.order = Try::default();
            }
            step.settled = false;
            step.look(Some(now));
        } else if sunk && self.raised == UNDONE {
            step.odd.push(Odd::Sunk { tries: UNDONE });
        }
        self.raised = if sunk {
            self.raised.saturating_add(1)
        } else {
            0
        };
        self.forget(wanted);
        self.tracks.retain(|win, _| heights.listed(win));
        self.asked.retain(|win, _| heights.listed(win));
        // One that goes its own way covers what is where it is, and not its tile.
        let own_way = |(win, track): (&WinId, &Track)| {
            let place = &track.place;
            (place.given_up && !place.slow).then_some(*win)
        };
        let own_way: BTreeSet<WinId> = self.tracks.iter().filter_map(own_way).collect();
        let lies = |seen: &Seen| {
            let wanted = wanted.rects.get(&seen.win);
            let wanted = wanted.filter(|_| !own_way.contains(&seen.win));
            wanted.copied().unwrap_or(seen.rect)
        };
        let mut moves = Vec::new();
        let mut skipped = BTreeSet::new();
        let mut judged = BTreeSet::new();
        let mut above = BTreeSet::new();
        let mut lifted = BTreeSet::new();
        let zones = zones(&wanted.order);
        if !self.adopted && !zones.is_empty() {
            self.adopted = true;
            if wanted
                .stages
                .iter()
                .all(|s| s.frames && !s.let_out && !s.dim)
                && heights.divide(&zones, desk)
            {
                // Read back the new order. If Windows refused, the ordinary
                // placement rules apply on that sight, with no second attempt.
                (step.settled, step.again) = (false, Some(now));
                return step;
            }
        }
        let special = zones
            .iter()
            .find(|(after, _)| matches!(after, Zone::Special(_)));
        let special = special.map_or(&[][..], |(_, windows)| windows);
        let floating = zones
            .iter()
            .any(|(after, wins)| matches!(after, Zone::Regular(_)) && !wins.is_empty());
        for (after, windows) in zones.iter().rev() {
            let after = *after;
            // A special window can reach over the windows of another monitor.
            let over = if matches!(after, Zone::Regular(_)) {
                special
            } else {
                &[]
            };
            // What each has to be over, met first.
            let mut under: Vec<Under> = Vec::new();
            for (above_it, win) in windows.iter().copied().enumerate().rev() {
                let Some((at, seen)) = heights.windows.get(&win).copied() else {
                    continue;
                };
                judged.insert(win);
                if !matches!(after, Zone::Resting(_)) {
                    above.insert(win);
                }
                if seen.minimized && is_hidden(after) {
                    // It is out of sight as it is. It comes up when it is to be seen.
                    continue;
                }
                if seen.moving {
                    self.tracks.remove(&win);
                    continue;
                }
                let place = self.place(now, seen, wanted, &mut step, &mut skipped);
                let rect = lies(seen);
                // Those that are hidden can be in any order. There can be hundreds of them,
                // so none is compared with the others.
                let hidden = is_hidden(after);
                let mut others = over.iter().chain(&windows[..above_it]);
                let buries = !hidden
                    && others.any(|other| {
                        heights.windows.get(other).is_some_and(|(height, seen)| {
                            *height > at && lies(seen).overlaps(&rect)
                        })
                    });
                let spot = Spot {
                    at,
                    after,
                    rect,
                    buries,
                    // A hidden surface must not force a restack at every activation or restart.
                    below_rings: !special.is_empty()
                        || (matches!(after, Zone::Tiles(_)) && floating),
                    foreground: sight.foreground == Foreground::Known(Focus::Win(win)),
                };
                let stages = &wanted.stages;
                let heights = &heights;
                let sent = self.order(
                    now,
                    seen,
                    &spot,
                    &under,
                    stages,
                    heights,
                    &mut step,
                    &mut skipped,
                    profile,
                );
                if place.is_some() || sent {
                    moves.push(Place {
                        win,
                        rect: place,
                        after: sent.then_some(after.surface()),
                    });
                }
                // Windows moves a dialog along with its owner.
                if sent || seen.owner.is_some_and(|owner| lifted.contains(&owner)) {
                    lifted.insert(win);
                }
                if !hidden {
                    let right = self.tracks.entry(win).or_default().order.right;
                    under.push(Under {
                        win,
                        rect,
                        at,
                        sent: lifted.contains(&win),
                        unsettled: seen.answering && !right,
                        stuck: !seen.answering
                            && heights.surface(after).is_some_and(|top| at < top),
                    });
                }
            }
        }
        // Those whose order is not ours to keep still have a place.
        for win in wanted.rects.keys() {
            if let Some((_, seen)) = heights.windows.get(win)
                && !judged.contains(win)
                && !seen.moving
                && let Some(rect) = self.place(now, seen, wanted, &mut step, &mut skipped)
            {
                moves.push(Place {
                    win: *win,
                    rect: Some(rect),
                    after: None,
                });
            }
        }

        self.quiet = step.settled;
        step.settled &= skipped.is_empty();
        send(&moves, &skipped, &mut step, desk, profile);
        self.reveal(now, &above, &heights, desk, profile);
        self.intruders
            .retain(|win, _| judged.contains(win) && !above.contains(win));
        step
    }

    /// The rectangle to ask for now, if any.
    fn place(
        &mut self,
        now: Millis,
        seen: &Seen,
        wanted: &Wanted,
        step: &mut Step,
        skipped: &mut BTreeSet<WinId>,
    ) -> Option<Rect> {
        let rect = *wanted.rects.get(&seen.win)?;
        let places = &mut self.asked.entry(seen.win).or_default().places;
        let there = |old: &Rect| *old == seen.rect;
        let ours = !seen.minimized && sent_there(places, there) && seen.rect != rect;
        let track = self.tracks.entry(seen.win).or_default();
        let Track { place, back, .. } = track;
        let (asked, got) = (rect.size(), seen.rect.size());
        let limit = Finding::Limit {
            win: seen.win,
            asked,
            got,
        };
        if place.want != Some(rect) {
            *back = None;
        }
        let stays = (seen.rect.x, seen.rect.y) == (rect.x, rect.y) && !seen.minimized;
        // Maximised it has the size Windows gives it, and not its own.
        let own = stays && got != asked && !seen.maximized;
        let taken = place.right && place.want == Some(rect) && own;
        if taken && seen.answering && back.replace(got) == Some(got) {
            step.findings.push(limit);
            return None;
        }
        // One that Windows minimised comes back by being placed, and a tile that it calls maximised is
        // that no more. Its program may have done it when our place was on its way.
        let tile = wanted.tiles.get(&seen.win);
        let stuck = seen.maximized && tile.is_some();
        let right = seen.rect == rect && !seen.minimized && !stuck;
        let is = (seen.rect, seen.minimized);
        // One split can move several windows. Keep the last request until this tile
        // moves, even if the mouse has gone back to the starting line. On release
        // judge the final place as usual.
        if tile.is_some()
            && tile == wanted.sizing.as_ref()
            && place.tries != 0
            && !place.given_up
            && is == place.from
            && place.want != Some(seen.rect)
        {
            step.settled = false;
            return None;
        }
        let signs = Signs {
            answering: seen.answering,
            maximised: stuck,
            can_refuse: stays || !ours && is != place.from,
            blocked: false,
            overtaken: false,
            landed: false,
            blame: !ours,
            over: false,
        };
        let verdict = place.judge(now, rect, is, right, &signs);
        if verdict == Verdict::Send && places.last() != Some(&rect) {
            places.push(rect);
        }
        // A size of its own is nothing odd.
        if verdict == Verdict::Refuses && got != asked {
            step.findings.push(limit);
            return None;
        }
        place.tell(&verdict, now, seen, Property::Place, rect, None, step);
        let tries = place.tries;
        note(
            verdict,
            tries,
            now,
            seen.win,
            Property::Place,
            step,
            skipped,
        )
        .then_some(rect)
    }

    /// Whether to put the window right under its surface now.
    #[allow(clippy::too_many_arguments)]
    fn order(
        &mut self,
        now: Millis,
        seen: &Seen,
        spot: &Spot,
        under: &[Under],
        stages: &[Stage],
        heights: &Heights,
        step: &mut Step,
        skipped: &mut BTreeSet<WinId>,
        profile: &Profile,
    ) -> bool {
        let (win, at) = (seen.win, spot.at);
        let (Some(backdrops), Some(sheets)) = (heights.backdrops, heights.sheets) else {
            return false;
        };
        let height = |stage: &Stage| heights.dimmers.get(&stage.monitor).copied();
        let dimmed = || stages.iter().filter(|stage| stage.dim);
        // Windows puts what it activates over everything of ours, where nothing we
        // place can get over it. That matters only if something should be.
        let last_dimmer = heights.dimmers.values().copied().max().unwrap_or(0);
        let too_high = |surface: usize| spot.buries && at < surface;
        let hidden = is_hidden(spot.after);
        let frames = stages.iter().any(|s| s.frames);
        let in_zone = match spot.after {
            // Were it under the shell's wallpaper it would stay out of sight when we end.
            Zone::Resting(_) => {
                let floor = heights.wallpaper.filter(|floor| *floor > sheets.1);
                at > sheets.1 && floor.is_none_or(|floor| at < floor)
            }
            Zone::Painting(_) => at > backdrops.1 && at < sheets.0,
            Zone::Regular(_) => {
                let mut over = dimmed().filter(|stage| stage.rect.overlaps(&spot.rect));
                at < backdrops.0
                    && (!frames
                        || heights.floating_rings.is_some_and(|s| at < s.0)
                            && (!spot.below_rings || at > last_dimmer))
                    && !too_high(last_dimmer)
                    && over.all(|stage| height(stage).is_none_or(|dim| at > dim))
            }
            Zone::Special(_) => {
                // Also with nothing dimmed, as a pinned window is over whatever is under that.
                let on = |stage: &&Stage| stage.dim || stage.rect.overlaps(&spot.rect);
                let mut over = stages.iter().filter(on);
                at < backdrops.0
                    && (!frames || heights.special_rings.is_some_and(|s| at < s.0))
                    && !too_high(heights.anchor)
                    && over.all(|stage| height(stage).is_none_or(|dim| at < dim))
            }
            Zone::Tiles(_) => {
                (!spot.below_rings || heights.floating_rings.is_some_and(|s| at > s.1))
                    && !too_high(heights.floating_rings.map_or(last_dimmer, |s| s.1))
                    && dimmed()
                        .filter(|s| s.rect.overlaps(&spot.rect))
                        .all(|stage| height(stage).is_none_or(|dim| at > dim))
                    && heights.tile_rings.is_some_and(|s| at < s.0)
            }
        };
        // Two that do not touch can be in any order.
        let touches = |other: &&Under| other.rect.overlaps(&spot.rect);
        let under: Vec<&Under> = under.iter().filter(touches).collect();
        let beneath = |other: &&Under| (other.at > at || other.stuck) && !other.sent;
        let right = in_zone && under.iter().all(beneath);
        let track = self.tracks.entry(win).or_default();
        let had = std::mem::replace(&mut track.foreground, spot.foreground);
        let levels = &mut self.asked.entry(win).or_default().levels;
        let level = Level::of(spot.after);
        // A change in absolute height may just be another window opening above this one.
        let here = if at < backdrops.0 {
            Some(Level::Shown)
        } else if at > sheets.1 {
            Some(Level::UnderSheet)
        } else if at > backdrops.1 && at < sheets.0 {
            Some(Level::UnderBackdrop)
        } else {
            None
        };
        let ours = sent_there(levels, |old| Some(*old) == here);
        let signs = Signs {
            answering: seen.answering,
            maximised: false,
            can_refuse: false,
            blocked: under.iter().any(|other| other.sent || other.unsettled),
            overtaken: under.iter().any(|other| other.sent),
            landed: in_zone,
            // What the user or Windows activated did not raise itself, and what is
            // out of place because of another did nothing at all. A hidden one that
            // keeps the keyboard is not activated again and again.
            blame: !in_zone && !ours && (!spot.foreground || hidden && had),
            over: match spot.after {
                Zone::Resting(_) => at <= sheets.1,
                Zone::Painting(_) => at <= backdrops.1,
                Zone::Regular(_) | Zone::Tiles(_) => !in_zone && at < backdrops.0,
                Zone::Special(_) => too_high(heights.anchor),
            },
        };
        let key = (spot.after, under.iter().map(|other| other.win).collect());
        let covers = under.iter().find(|other| !beneath(other));
        let covers = covers.and_then(|other| heights.windows.get(&other.win));

        let track = &mut track.order;
        let was_right = track.right && track.want.as_ref() == Some(&key);
        if was_right && hidden && at < backdrops.0 {
            self.intruders.insert(win, now);
        } else if in_zone && let Some(since) = self.intruders.remove(&win) {
            profile.say(now, || Span::Intruder {
                who: Who {
                    win,
                    class: seen.class.clone(),
                },
                above_ms: now.saturating_sub(since),
            });
        }
        let verdict = track.judge(now, key, (here, in_zone), right, &signs);
        if verdict == Verdict::Send && levels.last() != Some(&level) {
            levels.push(level);
        }
        let by = covers.filter(|_| verdict == Verdict::Yields);
        let by = by.map(|(_, seen)| who(seen));
        track.tell(&verdict, now, seen, Property::Order, spot.rect, by, step);
        let tries = track.tries;
        note(verdict, tries, now, win, Property::Order, step, skipped)
    }

    /// Tells Chromium to look again, once, when all that were on their way up from
    /// under the sheet are there.
    fn reveal(
        &mut self,
        now: Millis,
        above: &BTreeSet<WinId>,
        heights: &Heights,
        desk: &mut dyn Desk,
        profile: &Profile,
    ) {
        let Some((sheet, _)) = heights.sheets else {
            return;
        };
        let at = |win: &WinId| {
            let window = heights.windows.get(win).copied();
            window.filter(|(_, seen)| seen.answering)
        };
        for win in above {
            if at(win).is_some_and(|(at, _)| at > sheet) {
                self.rising.entry(*win).or_insert(false);
            }
        }
        self.rising.retain(|win, up| {
            *up = at(win).is_some_and(|(at, _)| at < sheet);
            above.contains(win) && at(win).is_some()
        });
        if !self.rising.is_empty() && self.rising.values().all(|up| *up) {
            let windows = self.rising.len();
            self.rising.clear();
            desk.announce();
            profile.say(now, || Span::Reveal { windows });
        }
    }
}

fn who(seen: &Seen) -> Who {
    Who {
        win: seen.win,
        class: seen.class.clone(),
    }
}

/// Whether one of these calls has put the window where it is. Those before that one have
/// arrived too and are taken out.
fn sent_there<T>(asked: &mut Vec<T>, there: impl Fn(&T) -> bool) -> bool {
    let at = asked.iter().position(there);
    asked.drain(..at.unwrap_or(0));
    at.is_some()
}

/// What goes right after this surface is not to be seen.
fn is_hidden(after: Zone) -> bool {
    matches!(after, Zone::Painting(_) | Zone::Resting(_))
}

/// Makes the calls of one step, if there are any.
fn send(
    moves: &[Place],
    skipped: &BTreeSet<WinId>,
    step: &mut Step,
    desk: &mut dyn Desk,
    profile: &Profile,
) {
    if moves.is_empty() {
        return;
    }
    let start = profile.micros();
    let denied = desk.place(moves);
    step.took_us = profile.micros().saturating_sub(start);
    (step.calls, step.skipped) = (moves.len(), skipped.len());
    let placed = moves
        .iter()
        .filter_map(|place| Some((place.win, place.rect?)));
    step.placed = placed.collect();
    let denied = denied.into_iter().map(Finding::Denied);
    step.findings.extend(denied);
}

/// Writes a verdict into the step. True when the call is to be made.
fn note(
    verdict: Verdict,
    tries: u8,
    now: Millis,
    win: WinId,
    over: Property,
    step: &mut Step,
    skipped: &mut BTreeSet<WinId>,
) -> bool {
    match verdict {
        Verdict::Right => {}
        Verdict::Slow | Verdict::Yields | Verdict::GivenUp => {
            step.left.insert(win);
        }
        Verdict::Skip => {
            skipped.insert(win);
        }
        Verdict::Send => {
            step.settled = false;
            step.look(Some(now + PATIENCE));
            step.retried += usize::from(tries > 1);
            return true;
        }
        Verdict::Wait(due) => {
            step.settled = false;
            step.look(Some(due));
        }
        Verdict::Later(due) => {
            step.left.insert(win);
            step.look(Some(due));
        }
        Verdict::Blocked => step.settled = false,
        Verdict::Refuses | Verdict::Fights => {
            step.settled = false;
            step.findings.push(Finding::Fights { win, over });
        }
    }
    false
}

/// The windows of the order, top first, by the surface they come after.
fn zones(order: &[Slot]) -> Vec<(Zone, Vec<WinId>)> {
    let mut zones: Vec<(Zone, Vec<WinId>)> = Vec::new();
    let mut after = None;
    for slot in order {
        match slot {
            Slot::Ours(surface) => after = Zone::under(*surface),
            Slot::Win(win) => {
                let Some(after) = after else { continue };
                match zones.last_mut().filter(|(surface, _)| *surface == after) {
                    Some((_, windows)) => windows.push(*win),
                    None => zones.push((after, vec![*win])),
                }
            }
        }
    }
    zones
}
