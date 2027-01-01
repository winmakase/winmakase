//! How our own windows come and go with the monitors without any other window changing
//! sides. The real desk and the fake one both go by this.

use crate::geom::Rect;
use crate::input::MonitorId;
use crate::wanted::Surface;

/// One of each for every monitor: all of the first kind over all of the second, and so on.
pub const KINDS: [fn(MonitorId) -> Surface; 4] = [
    Surface::Anchor,
    Surface::Dimmer,
    Surface::Backdrop,
    Surface::Sheet,
];

impl Surface {
    pub fn monitor(self) -> MonitorId {
        match self {
            Self::Anchor(monitor)
            | Self::SpecialRings(monitor)
            | Self::FloatingRings(monitor)
            | Self::TileRings(monitor)
            | Self::Dimmer(monitor)
            | Self::Backdrop(monitor)
            | Self::Sheet(monitor) => monitor,
        }
    }
}

pub(crate) fn same_kind(a: &Surface, b: &Surface) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// The calls that make and order the surfaces of these monitors, given those there
/// are, top first: which goes right under which. The first of all goes under none.
///
/// A new one joins its own kind, so what is on screen stays over every backdrop and
/// what is hidden stays under every sheet. For that the surfaces of monitors that have
/// gone must still be there, and go only afterwards.
pub fn plan_surfaces(have: &[Surface], monitors: &[MonitorId]) -> Vec<(Surface, Option<Surface>)> {
    plan_layers(have, monitors, false)
}

pub fn plan_layers(
    have: &[Surface],
    monitors: &[MonitorId],
    frames: bool,
) -> Vec<(Surface, Option<Surface>)> {
    let framed: [fn(MonitorId) -> Surface; 7] = [
        Surface::Anchor,
        Surface::SpecialRings,
        Surface::Dimmer,
        Surface::FloatingRings,
        Surface::TileRings,
        Surface::Backdrop,
        Surface::Sheet,
    ];
    let kinds = if frames { &framed[..] } else { &KINDS[..] };
    let (mut now, mut calls) = (have.to_vec(), Vec::new());
    let mut last = None;
    for kind in kinds {
        let wanted: Vec<Surface> = monitors.iter().map(|monitor| kind(*monitor)).collect();
        for surface in &wanted {
            if now.contains(surface) {
                continue;
            }
            let mate = now.iter().rfind(|other| same_kind(other, surface));
            let after = mate.copied().or(last);
            let at = now.iter().position(|other| Some(*other) == after);
            now.insert(at.map_or(0, |at| at + 1), *surface);
            calls.push((*surface, after));
        }
        if !now
            .iter()
            .filter(|other| wanted.contains(other))
            .eq(&wanted)
        {
            calls.extend(wanted.windows(2).map(|pair| (pair[1], Some(pair[0]))));
        }
        last = wanted.last().copied().or(last);
    }
    calls
}

/// What a window is to us when ours look for their place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neighbour {
    /// One that we manage, on screen.
    Tile,
    /// Any other that ours can go under.
    Other,
    /// One that nobody sees, so nobody's wallpaper.
    Unseen,
    /// The shell's, with the wallpaper.
    Wallpaper,
}

/// What the first of ours goes right under, given all others from the top: the lowest window
/// we manage, as long as that is over the shell's wallpaper, or else whatever is right over
/// that. Windows refuses to put ours under a window of an administrator's program, so behind
/// it are the ones to try next: first those further down, as what is to be seen stays over
/// ours then, and last those further up. Empty when there are none. Then ours can only go on
/// top of all, and Windows says yes to that and may do nothing (next-back-packed-1225-021434).
pub fn plan_ground<T: Copy>(windows: impl IntoIterator<Item = (T, Neighbour)>) -> Vec<T> {
    let mut over: Vec<(T, Neighbour)> = windows.into_iter().collect();
    let wallpaper = over
        .iter()
        .position(|(_, what)| *what == Neighbour::Wallpaper);
    over.truncate(wallpaper.unwrap_or(over.len()));
    let tile = over.iter().rposition(|(_, what)| *what == Neighbour::Tile);
    let (up, down) = match (tile, wallpaper) {
        (Some(tile), Some(_)) => over.split_at(tile),
        // Nothing says which of those below is somebody's wallpaper, but that is one to be seen.
        (Some(tile), None) => {
            let below = over[tile + 1..].iter();
            let unseen = below.take_while(|(_, what)| *what == Neighbour::Unseen);
            over[..=tile + unseen.count()].split_at(tile)
        }
        (None, Some(_)) => over.split_at(over.len()),
        (None, None) => return Vec::new(),
    };
    let all = down.iter().chain(up.iter().rev());
    all.map(|(window, _)| *window).collect()
}

/// A live picture of somebody else's window on one of ours, both by their handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub on: isize,
    pub of: isize,
    /// Where it goes, from the corner of the window it is on.
    pub at: Rect,
}

/// Whether each of these monitors has one of our backdrops over all of it.
pub fn are_covered(monitors: &[Rect], backdrops: &[Rect]) -> bool {
    let has_one = |monitor: &Rect| backdrops.iter().any(|backdrop| backdrop.covers(monitor));
    monitors.iter().all(has_one)
}

/// The shell's wallpapers on those windows of ours that lie over them, each with the
/// ground it covers: that of its monitor, or of all of them while they change.
///
/// `panels` are the windows the shell has marked, top first. The wallpaper is as large as
/// its monitor. Of two the lower one is it, and the other is a plugin's.
pub fn plan_pictures(
    grounds: &[(isize, Rect)],
    monitors: &[Rect],
    panels: &[(isize, Rect)],
) -> Vec<Picture> {
    let mut all = Vec::new();
    for (on, ground) in grounds {
        let inside = |monitor: &&Rect| {
            (monitor.x >= ground.x && monitor.right() <= ground.right())
                && (monitor.y >= ground.y && monitor.bottom() <= ground.bottom())
        };
        for monitor in monitors.iter().filter(inside) {
            if let Some((of, _)) = panels.iter().rfind(|(_, rect)| rect == monitor) {
                let (x, y) = (monitor.x - ground.x, monitor.y - ground.y);
                all.push(Picture {
                    on: *on,
                    of: *of,
                    at: Rect::new(x, y, monitor.w, monitor.h),
                });
            }
        }
    }
    all
}

/// The pictures there are, each with what keeps it there until it is dropped.
#[derive(Debug)]
pub struct Pictures<T>(Vec<(Picture, T)>);

impl<T> Default for Pictures<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

/// What there is of the shell's wallpaper. Without it an empty workspace is a plain colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallpaper {
    /// So many windows have the shell's mark, shown or not.
    pub marked: usize,
    /// The monitors that have a picture, and those that have none.
    pub shown: Vec<Rect>,
    pub plain: Vec<Rect>,
}

impl<T> Pictures<T> {
    /// What there is with so many marked windows, when each monitor has its own ground.
    pub fn told(&self, marked: usize, grounds: &[(isize, Rect)]) -> Wallpaper {
        let has = |(on, _): &&(isize, Rect)| self.0.iter().any(|(there, _)| there.on == *on);
        let (shown, plain): (Vec<_>, Vec<_>) = grounds.iter().partition(has);
        let places = |of: Vec<(isize, Rect)>| of.into_iter().map(|(_, rect)| rect).collect();
        Wallpaper {
            marked,
            shown: places(shown),
            plain: places(plain),
        }
    }

    /// Makes those that are missing, and only then lets the others go, or there would be
    /// nothing to see in between. One that cannot be made is tried again the next time.
    pub fn show(&mut self, wanted: &[Picture], mut make: impl FnMut(&Picture) -> Option<T>) {
        for picture in wanted {
            if !self.0.iter().any(|(there, _)| there == picture)
                && let Some(kept) = make(picture)
            {
                self.0.push((*picture, kept));
            }
        }
        self.0.retain(|(picture, _)| wanted.contains(picture));
    }
}
