//! The line around each window, and its corners. Windows draws both as it was last told. Nothing
//! here is read back: of the line it never says what that was. Both are said twice, as a program
//! can have told Windows something else since: see [`ONCE_MORE`].

use crate::desktop::{Core, Full, Monitor, Win};
use crate::geom::Rect;
use crate::input::{Focus, Foreground, Millis, MonitorId, WinId};
use crate::wanted::Surface;
use std::collections::{BTreeMap, BTreeSet};

/// The edge is written at once and, this long after, once more. Windows Terminal and Electron's
/// programs write a colour of their own whenever they come to the front or go from it, and that
/// after the last event Windows tells of: written on every event, ours held 0 times of 10 there,
/// and written once at 40, 70 or 120 ms each time. ChatGPT's window has round corners of its own as
/// well, set after ours. Nobody waits for this and nothing is read from
/// it.
pub const ONCE_MORE: Millis = 50;

/// Both stops in Hyprland's ARGB order. A solid stroke has equal stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gradient {
    pub from: u32,
    pub to: u32,
    pub millidegrees: i32,
}

impl Gradient {
    pub fn solid(argb: u32) -> Self {
        Self {
            from: argb,
            to: argb,
            millidegrees: 0,
        }
    }

    pub fn line(self) -> Outline {
        let [_, r, g, b] = self.from.to_be_bytes();
        Outline::Of([r, g, b])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u16,
    pub active: Gradient,
    pub inactive: Gradient,
}

impl Frame {
    /// The full stroke, then just the part beyond Windows' own one logical pixel.
    pub(crate) fn pixels(self, dpi: u32) -> (i32, i32) {
        let scale = |n: u16| ((u64::from(n) * u64::from(dpi) + 48) / 96) as i32;
        let width = scale(self.width);
        (width, (width - scale(1)).max(0))
    }
}

/// One stroke across the old native line and outwards. All lengths are physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    pub win: WinId,
    pub monitor: MonitorId,
    pub surface: Surface,
    pub bounds: Rect,
    pub width: i32,
    pub outside: i32,
    pub front: bool,
    /// The wallpaper behind this tile, even if there is no stroke.
    pub blur: bool,
    pub radius: i32,
    pub colour: Gradient,
}

fn ring(core: &Core, w: &Win, on: &Monitor, front: bool) -> Option<Ring> {
    let frame = core.style.frame?;
    let win = w.seen.win;
    let sizing = core.wanted.sizing == Some(w.workspace) && core.wanted.tiles.contains_key(&win);
    if !w.up()
        || !core.visible(w.workspace)
        || w.full.is_some()
        || w.seen.moving
        || core.in_hand() == Some(win)
        || sizing
    {
        return None;
    }
    let dpi = on.seen.dpi;
    let (width, outside) = if w.seen.rect.covers(&on.seen.work) {
        (0, 0)
    } else {
        frame.pixels(dpi)
    };
    let special = on.special == Some(w.workspace) || core.sticks(win);
    let blur = core.style.blur && !special && !w.floating;
    (width > 0 || blur).then_some(Ring {
        win,
        monitor: on.id,
        blur,
        surface: if special {
            Surface::SpecialRings(on.id)
        } else if w.floating {
            Surface::FloatingRings(on.id)
        } else {
            Surface::TileRings(on.id)
        },
        bounds: w.seen.rect,
        width,
        outside,
        front: front && width > 0,
        radius: if core.style.square {
            0
        } else {
            // Fit the measured 8 at 96 dpi and 13 at 144. 192 dpi is unmeasured.
            (8.5 * f64::from(dpi) / 96.0).round_ties_even() as i32
        },
        colour: if front { frame.active } else { frame.inactive },
    })
}

/// The thin line around a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outline {
    /// The one Windows gives it.
    #[default]
    Own,
    /// None.
    Without,
    /// Red, green and blue.
    Of([u8; 3]),
}

/// The theme's background and foreground, independent of the active outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caption {
    pub background: [u8; 3],
    pub text: [u8; 3],
}

/// One thing to tell Windows about the edge of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trim {
    Outline(Outline),
    Caption(Option<Caption>),
    /// Its corners are not rounded. If not that, they are as Windows has them. That goes by
    /// the theme alone, for one that floats as well.
    Square(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Edge {
    outline: Outline,
    caption: Option<Caption>,
    square: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Edges {
    /// What was last said of each listed window. None for one that was there before us, as
    /// one of us that was killed may have said something.
    said: BTreeMap<WinId, Option<Edge>>,
    begun: bool,
    /// Windows that Windows lets us say nothing about.
    denied: BTreeSet<WinId>,
    /// Who was last seen in front. A menu, the shell or nobody is there for a moment only,
    /// and changes nothing.
    front: Option<WinId>,
    /// Who was in front at the last look, and None when it was no window.
    had: Option<WinId>,
    /// The lines to be written once more, and when.
    again: BTreeMap<WinId, Millis>,
}

impl Edges {
    /// When there is something to be said though nothing happens.
    pub fn next(&self) -> Option<Millis> {
        self.again.values().min().copied()
    }

    /// What is to be said now. It counts as said, so it has to be.
    pub fn changes(
        &mut self,
        now: Millis,
        core: &Core,
        high_contrast: bool,
    ) -> (Vec<(WinId, Trim)>, Vec<Ring>) {
        let mut rings = Vec::new();
        let has = match core.foreground() {
            Foreground::Known(Focus::Win(win)) => Some(win),
            _ => None,
        };
        // Also when a menu comes or goes, which changes no line: its program writes all the same.
        let had = std::mem::replace(&mut self.had, has);
        let turned = |win| had != has && [had, has].contains(&Some(win));
        match core.foreground() {
            Foreground::Known(Focus::Win(win)) => self.front = Some(win),
            Foreground::Known(Focus::Empty(_)) => self.front = None,
            Foreground::Known(Focus::Panel(_))
            | Foreground::Nobody
            | Foreground::Desktop
            | Foreground::Other(_) => {}
        }
        let new = std::mem::replace(&mut self.begun, true).then(Edge::default);
        self.said.retain(|win, _| core.windows.contains_key(win));
        self.denied.retain(|win| core.windows.contains_key(win));
        let (style, mut all) = (&core.style, Vec::new());
        for (&win, w) in &core.windows {
            let on = core.monitor_of(w.workspace).filter(|_| w.managed());
            if w.seen.frozen
                || w.theirs
                || on.is_some_and(|m| core.is_let(m))
                || self.denied.contains(&win)
            {
                continue;
            }
            let said = self.said.entry(win).or_insert(new);
            let wanted = if w.placed && !w.seen.on_top {
                let front = self.front == Some(win);
                let stroke = on.and_then(|m| ring(core, w, m, front));
                rings.extend(stroke);
                let fullscreen =
                    w.managed() && matches!(w.full, Some(Full::Fullscreen | Full::ByItself { .. }));
                let outline = if fullscreen {
                    // Without a colour, Windows shows the wallpaper through the last pixel.
                    Outline::Of([0; 3])
                } else if stroke.is_some_and(|ring| ring.width > 0) {
                    Outline::Without
                } else if front {
                    style.active
                } else {
                    style.inactive
                };
                Edge {
                    outline,
                    caption: style.caption.filter(|_| !high_contrast && w.managed()),
                    square: style.square,
                }
            } else if said.is_some() {
                Edge::default()
            } else {
                continue;
            };
            let old = said.replace(wanted);
            let news = old.map(|old| old.outline) != Some(wanted.outline);
            if (news || turned(win)) && wanted.outline != Outline::Own {
                self.again.insert(win, now + ONCE_MORE);
            }
            all.extend(trims(win, old, wanted));
        }
        for (win, _) in self.again.extract_if(.., |_, at| *at <= now) {
            let said = self.said.get(&win).copied().flatten();
            // The second write belongs only to the line and corners.
            let ours = said.map(|said| {
                trims(
                    win,
                    Some(Edge {
                        caption: said.caption,
                        ..Edge::default()
                    }),
                    said,
                )
            });
            all.extend(ours.into_iter().flatten());
        }
        (all, rings)
    }

    /// Windows does not let us. True when that is news.
    pub fn deny(&mut self, win: WinId) -> bool {
        self.again.remove(&win);
        self.denied.insert(win)
    }

    pub(crate) fn allowed(&self, ring: &Ring) -> bool {
        !self.denied.contains(&ring.win)
    }

    /// What gives every window back its own.
    pub fn back(&mut self) -> Vec<(WinId, Trim)> {
        let said = std::mem::take(&mut self.said).into_iter();
        let said = said.filter(|(win, _)| !self.denied.contains(win));
        said.filter_map(|(win, said)| Some(trims(win, Some(said?), Edge::default())))
            .flatten()
            .collect()
    }
}

fn trims(win: WinId, old: Option<Edge>, new: Edge) -> impl Iterator<Item = (WinId, Trim)> {
    let outline = old.map(|old| old.outline) != Some(new.outline);
    let square = old.map(|old| old.square) != Some(new.square);
    let outline = outline.then_some(Trim::Outline(new.outline));
    let square = square.then_some(Trim::Square(new.square));
    let caption =
        (old.and_then(|edge| edge.caption) != new.caption).then_some(Trim::Caption(new.caption));
    outline
        .into_iter()
        .chain(square)
        .chain(caption)
        .map(move |trim| (win, trim))
}
