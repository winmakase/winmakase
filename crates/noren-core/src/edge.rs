//! The line around each window, and its corners. Windows draws both as it was last told. Nothing
//! here is read back: of the line it never says what that was. Both are said twice, as a program
//! can have told Windows something else since: see [`ONCE_MORE`].

use crate::desktop::Core;
use crate::input::{Focus, Foreground, Millis, WinId};
use std::collections::{BTreeMap, BTreeSet};

/// The edge is written at once and, this long after, once more. Windows Terminal and Electron's
/// programs write a colour of their own whenever they come to the front or go from it, and that
/// after the last event Windows tells of: written on every event, ours held 0 times of 10 there,
/// and written once at 40, 70 or 120 ms each time. ChatGPT's window has round corners of its own as
/// well, set after ours. Nobody waits for this and nothing is read from
/// it.
pub const ONCE_MORE: Millis = 50;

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

/// One thing to tell Windows about the edge of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trim {
    Outline(Outline),
    /// Its corners are not rounded. If not that, they are as Windows has them. That goes by
    /// the theme alone, for one that floats as well.
    Square(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Edge {
    outline: Outline,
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
    pub fn changes(&mut self, now: Millis, core: &Core) -> Vec<(WinId, Trim)> {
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
            if w.seen.frozen || w.theirs || on.is_some_and(|m| core.is_let(m)) {
                continue;
            }
            let said = self.said.entry(win).or_insert(new);
            let wanted = if w.placed && !w.seen.on_top {
                let front = self.front == Some(win);
                Edge {
                    outline: if front { style.active } else { style.inactive },
                    square: style.square,
                }
            } else if said.is_some() {
                Edge::default()
            } else {
                continue;
            };
            let old = said.replace(wanted);
            if self.denied.contains(&win) {
                continue;
            }
            let news = old.map(|old| old.outline) != Some(wanted.outline);
            if (news || turned(win)) && wanted.outline != Outline::Own {
                self.again.insert(win, now + ONCE_MORE);
            }
            all.extend(trims(win, old, wanted));
        }
        for (win, _) in self.again.extract_if(.., |_, at| *at <= now) {
            let said = self.said.get(&win).copied().flatten();
            let ours = said.map(|said| trims(win, Some(Edge::default()), said));
            all.extend(ours.into_iter().flatten());
        }
        all
    }

    /// Windows does not let us. True when that is news.
    pub fn deny(&mut self, win: WinId) -> bool {
        self.again.remove(&win);
        self.denied.insert(win)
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
    outline
        .into_iter()
        .chain(square)
        .map(move |trim| (win, trim))
}
