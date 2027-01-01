//! From the core's state to the desktop it wants: where each window goes, and one
//! stacking order for all monitors.

use crate::desktop::{Core, Full, Laid, Monitor, Win, is_special};
use crate::geom::Rect;
use crate::input::{WinId, WorkspaceId};
use crate::wanted::{Slot, Stage, Surface, Wanted};
use std::collections::{BTreeMap, BTreeSet};

impl Core {
    pub(crate) fn arrange(&mut self) {
        // Before the first monitor there is nothing to put anywhere, and before the
        // first look nobody knows where.
        let mut wanted = Wanted::default();
        self.rooms.clear();
        if self.monitors.iter().any(|m| m.here) && !self.holds_still() {
            self.rooms = self
                .workspaces
                .iter()
                .flat_map(|ws| self.tiles(ws))
                .collect();
            let laid = self.laid();
            let old = std::mem::replace(&mut self.laid, laid);
            let news = self
                .laid
                .iter()
                .filter(|(win, laid)| old.get(win) != Some(laid));
            for win in news.map(|(win, _)| *win).collect::<Vec<_>>() {
                self.ask_again(win);
            }
            let up = self.windows.values().filter(|w| self.is_ours_to_place(w));
            let tiles = self.tiles_there();
            wanted = Wanted {
                rounds: up.map(|w| (w.seen.win, w.round)).collect(),
                order: self.order(),
                rects: self.rects(),
                // A tile taken up to move floats. Only one being sized stays in the tree.
                sizing: self.in_hand().and_then(|win| tiles.get(&win).copied()),
                tiles,
                stages: self.stages(),
            };
        }
        let old = std::mem::replace(&mut self.wanted, wanted);
        self.expect(&old);
    }

    /// Where it is and how high is for us to say now. When a program has its monitor to itself that
    /// is so for one that came there from another monitor since: it is on its way, by the wish
    /// before. Whatever lay there already stays as it is.
    fn is_ours_to_place(&self, w: &Win) -> bool {
        let Some(on) = self.monitor_of(w.workspace).filter(|_| w.up()) else {
            return false;
        };
        let lies = self.monitor_at(&w.seen.rect).map(|m| m.id);
        let mut before = self.wanted.stages.iter();
        let was_let = before.any(|stage| stage.monitor == on.id && stage.let_out);
        let on_its_way = was_let && self.wanted.rects.contains_key(&w.seen.win);
        !self.is_let(on) || lies != Some(on.id) || on_its_way
    }

    fn rects(&self) -> BTreeMap<WinId, Rect> {
        let mut rects = self.rooms.clone();
        for w in self.windows.values().filter(|w| w.up()) {
            let win = w.seen.win;
            let Some(monitor) = self.monitor_of(w.workspace) else {
                continue;
            };
            let rect = match w.full {
                // Windows has it as large as it can be, which is not the same for all.
                Some(Full::Maximized) if self.has_maximized(w, monitor) => w.seen.rect,
                Some(Full::Maximized) => monitor.seen.work,
                Some(Full::Fullscreen | Full::ByItself { .. }) => monitor.seen.rect,
                None if !w.floating => match rects.get(&win) {
                    Some(tile) => *tile,
                    None => continue,
                },
                None if self.visible(w.workspace) => w.rect,
                // One across two monitors comes onto its own to be hidden.
                None => w.rect.within(&monitor.seen.rect),
            };
            // One that insists on a size has it, and reaches over the tiles beside it.
            let (wide, high) = w.instead_of(rect.size()).unwrap_or(rect.size());
            rects.insert(win, Rect::new(rect.x, rect.y, wide, high));
        }
        rects.retain(|win, _| {
            self.windows
                .get(win)
                .is_some_and(|w| self.is_ours_to_place(w))
        });
        rects
    }

    /// The layout: what is on which workspace, whether that is on screen, which room each has
    /// and which monitor. What windows make of it is not in here, or one that goes its own way would change
    /// it with every step.
    fn laid(&self) -> BTreeMap<WinId, Laid> {
        let up = self.windows.values().filter(|w| w.up());
        let laid = up.map(|w| {
            let (win, ws) = (w.seen.win, w.workspace);
            let room = self.rooms.get(&win).copied();
            let monitor = self.monitor_of(ws).map(|m| m.seen.rect);
            (win, (ws, self.visible(ws), w.full, room, monitor))
        });
        laid.collect()
    }

    fn tiles_there(&self) -> BTreeMap<WinId, WorkspaceId> {
        let tiles = self.windows.values();
        let tiles = tiles.filter(|w| !w.floating && w.full.is_none());
        tiles.map(|w| (w.seen.win, w.workspace)).collect()
    }

    /// Windows itself keeps it maximised, on this monitor.
    fn has_maximized(&self, w: &Win, monitor: &Monitor) -> bool {
        let on = self.monitor_at(&w.seen.rect).map(|m| m.id);
        w.seen.maximized && !w.seen.minimized && on == Some(monitor.id)
    }

    fn stages(&self) -> Vec<Stage> {
        let here = self.monitors.iter().filter(|m| m.here);
        here.map(|m| Stage {
            monitor: m.id,
            rect: m.seen.rect,
            dim: m.special.is_some(),
            frames: self.style.frame.is_some(),
            let_out: self.is_let(m),
        })
        .collect()
    }

    fn order(&self) -> Vec<Slot> {
        let here = self.monitors.iter().filter(|m| m.here);
        let (let_out, free): (Vec<_>, Vec<_>) = here.partition(|m| self.is_let(m));
        let ours = |surface: fn(_) -> Surface| {
            let surfaces = free.iter().map(move |m| Slot::Ours(surface(m.id)));
            surfaces.collect::<Vec<_>>()
        };
        let specials = |on: &[&Monitor]| on.iter().filter_map(|m| m.special).collect::<Vec<_>>();
        let regular = |on: &[&Monitor]| on.iter().map(|m| m.shown).collect::<Vec<_>>();
        let (mut painting, mut resting) = (Vec::new(), Vec::new());
        let all = self.windows.values();
        for w in all.filter(|w| self.is_ours_to_place(w) && !w.loose_order) {
            if !self.visible(w.workspace) {
                let name = self.find(w.workspace).map(|ws| &ws.name);
                let paints = name.is_some_and(|name| self.painting.contains(name));
                let hidden = if paints { &mut painting } else { &mut resting };
                hidden.push(Slot::Win(w.seen.win));
            }
        }
        let mut order = ours(Surface::Anchor);
        // What is pinned is over everything, also over what fills a monitor.
        order.extend(self.layer(&regular(&free), true, &[]));
        order.extend(self.layer(&specials(&free), false, &[]));
        let frames = self.style.frame.is_some();
        if frames {
            order.extend(ours(Surface::SpecialRings));
        }
        order.extend(ours(Surface::Dimmer));
        // Where a program has the monitor to itself nothing of ours may be there to tell the layers
        // by, and none of them is over the program's own.
        order.extend(self.layer(&regular(&let_out), true, &[]));
        order.extend(self.layer(&specials(&let_out), false, &[]));
        order.extend(self.layer(&regular(&let_out), false, &[]));
        let divider = if frames {
            ours(Surface::FloatingRings)
        } else {
            Vec::new()
        };
        order.extend(self.layer(&regular(&free), false, &divider));
        if frames {
            order.extend(ours(Surface::TileRings));
        }
        order.extend(ours(Surface::Backdrop));
        order.extend(painting);
        order.extend(ours(Surface::Sheet));
        order.extend(resting);
        order
    }

    /// The windows of workspaces on screen, top first: the floating and fullscreen
    /// ones of all of them, then the tiles, so that a floating window that reaches
    /// onto the next monitor is over the tiles there. Of two tiles the one used last is
    /// on top, as one that is too big for its room reaches over the next. A dialog is
    /// over its owner.
    fn layer(&self, spaces: &[WorkspaceId], pinned: bool, divider: &[Slot]) -> Vec<Slot> {
        let in_it = |win: &WinId| {
            let window = self.windows.get(win);
            let here = window.is_some_and(|w| {
                self.is_ours_to_place(w) && !w.loose_order && spaces.contains(&w.workspace)
            });
            here && self.sticks(*win) == pinned
        };
        let trees = self.workspaces.iter().filter(|ws| spaces.contains(&ws.id));
        let mut tiles: Vec<WinId> = trees.flat_map(|ws| ws.tree.leaves()).collect();
        tiles.sort_by_cached_key(|win| self.used(*win));
        let mut all: Vec<_> = self.stack.iter().copied().filter(in_it).collect();
        let floating = all.len();
        all.extend(tiles.into_iter().filter(in_it));
        let listed: BTreeSet<WinId> = all.iter().copied().collect();
        let mut owned: BTreeMap<WinId, Vec<WinId>> = BTreeMap::new();
        for win in &all {
            // Its owner may be minimised, and Windows still keeps it over the owner's.
            let up = |win: &WinId| self.windows.get(win)?.seen.owner;
            let mut owners = std::iter::successors(up(win), up).take(self.windows.len());
            if let Some(owner) = owners.find(|owner| listed.contains(owner)) {
                owned.entry(owner).or_default().push(*win);
            }
        }
        let (mut done, mut slots) = (BTreeSet::new(), Vec::new());
        // A dialog tiled by hand still has to sit above its floating owner.
        // Use the stack boundary before emit brings those dialogs forward.
        for &win in &all[..floating] {
            emit(win, &owned, &mut done, &mut slots);
        }
        slots.extend_from_slice(divider);
        for &win in &all[floating..] {
            emit(win, &owned, &mut done, &mut slots);
        }
        slots
    }

    /// Whether a workspace of this name is one of those that open over the others.
    pub fn is_special(name: &str) -> bool {
        is_special(name)
    }
}

fn emit(
    win: WinId,
    owned: &BTreeMap<WinId, Vec<WinId>>,
    done: &mut BTreeSet<WinId>,
    slots: &mut Vec<Slot>,
) {
    if done.insert(win) {
        for dialog in owned.get(&win).into_iter().flatten() {
            emit(*dialog, owned, done, slots);
        }
        slots.push(Slot::Win(win));
    }
}
