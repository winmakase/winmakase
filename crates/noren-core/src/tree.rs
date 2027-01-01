//! The dwindle layout: a tree of splits with a window at each leaf.

use crate::berth::Way;
use crate::geom::Rect;
use crate::input::WinId;

/// How narrow the first or second half of a split may be made by hand.
const SHARE: (f64, f64) = (0.05, 0.95);
/// A window can be a pixel off its tile, as some round their place to that of a parent.
const OFF: u32 = 2;
/// And so much smaller or larger, as a terminal is by a part of a line.
const LOOSE: i32 = 24;
/// What a bar takes from a monitor is more than that, and no more than this.
const BAR: i32 = 120;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Leaf(WinId),
    Split(Box<Split>),
}

#[derive(Clone, Debug, PartialEq)]
struct Split {
    /// Side by side, not one above the other.
    across: bool,
    /// The first one's part of the room.
    share: f64,
    halves: [Node; 2],
}

/// What moves when a tile is resized.
#[derive(Clone, Copy, PartialEq)]
pub enum Pull {
    /// The dividing line, right or down for more than zero.
    Line,
    /// The tile's own edge, outward for more than zero.
    Edge,
    /// Only the split on the side of the corner held by the mouse.
    Corner { left: bool, top: bool },
}

/// A tile that was in a tree before.
#[derive(Clone, Copy, Debug)]
pub struct Old {
    pub win: WinId,
    /// Where in that tree, or from here on in the part that is being grown.
    pub way: Way,
    /// It had room, so it was not minimised.
    pub up: bool,
    /// Where it is, with its corner in its tile's whatever size it has. None when it was not
    /// in its tile.
    pub at: Option<Rect>,
}

/// The area tiles are laid in, and which of them take part: a minimised window
/// keeps its place in the tree and gets no room.
pub struct Room<'a> {
    pub area: Rect,
    pub gap: i32,
    pub shown: &'a dyn Fn(WinId) -> bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    root: Option<Node>,
}

impl Tree {
    /// Splits `beside` in two and puts the new window second, or first. With no such leaf it
    /// splits the whole.
    pub fn insert(&mut self, win: WinId, beside: Option<WinId>, across: bool, first: bool) {
        let beside = beside.filter(|beside| self.contains(*beside));
        let Some(root) = &mut self.root else {
            self.root = Some(Node::Leaf(win));
            return;
        };
        let spot = match beside {
            Some(beside) => root.leaf(beside).expect("just found"),
            None => root,
        };
        let mut halves = [std::mem::replace(spot, Node::Leaf(win)), Node::Leaf(win)];
        if first {
            halves.reverse();
        }
        *spot = Node::Split(Box::new(Split {
            across,
            share: 0.5,
            halves,
        }));
    }

    /// The way to each tile.
    pub fn ways(&self) -> Vec<(WinId, Way)> {
        let mut ways = Vec::new();
        if let Some(root) = &self.root {
            root.ways(Way::TOP, &mut ways);
        }
        ways
    }

    /// The tree that had these tiles, none of whose ways leads to another's. Where the lines
    /// between them were is seen from where they are. What has closed since leaves its room
    /// to its other half.
    pub fn grown(mut tiles: Vec<Old>, room: &Room) -> Self {
        // As they lie in the tree, so that the first of any part has the corner of it.
        tiles.sort_by_cached_key(|tile| tile.way.turns());
        let there: Vec<Rect> = tiles.iter().filter_map(|tile| tile.at).collect();
        let root = Node::grown(tiles, had(&there, room.area), room.gap);
        Self { root }
    }

    /// The tree that these windows, topmost first, are the tiles of, going by nothing but
    /// where they are. What lies over it floats, and what is under it was hidden. Nothing
    /// when there is none, or a single tile, which any window as large as that could be.
    pub fn read(there: &[(WinId, Rect)], room: &Room) -> Vec<Old> {
        let over = |one: &Rect, other: &Rect| {
            let w = one.right().min(other.right()) - one.x.max(other.x);
            let h = one.bottom().min(other.bottom()) - one.y.max(other.y);
            w > LOOSE && h > LOOSE
        };
        for from in 0..there.len() {
            let there = &there[from..];
            let hidden = |at: &usize| there[..*at].iter().any(|(_, on)| over(on, &there[*at].1));
            let many = (1..there.len()).find(hidden).unwrap_or(there.len());
            let rects: Vec<Rect> = there[..many].iter().map(|(_, at)| *at).collect();
            let area = had(&rects, room.area);
            let mut tiles = Vec::new();
            if read(&there[..many], area, room.gap, Way::TOP, &mut tiles).is_some() {
                return if many > 1 { tiles } else { Vec::new() };
            }
        }
        Vec::new()
    }

    /// Takes a window out. Its other half gets the room.
    pub fn remove(&mut self, win: WinId) {
        self.root = self.root.take().and_then(|root| root.without(win));
    }

    pub fn swap(&mut self, a: WinId, b: WinId) {
        if let Some(root) = &mut self.root {
            root.each(&mut |leaf| {
                if *leaf == a {
                    *leaf = b;
                } else if *leaf == b {
                    *leaf = a;
                }
            });
        }
    }

    /// Turns the split a window is in.
    pub fn toggle(&mut self, win: WinId) {
        if let Some(split) = self.root.as_mut().and_then(|root| root.split_of(win)) {
            split.across = !split.across;
        }
    }

    pub fn contains(&self, win: WinId) -> bool {
        self.root.as_ref().is_some_and(|root| root.has(win))
    }

    pub fn leaves(&self) -> Vec<WinId> {
        let mut leaves = Vec::new();
        if let Some(root) = &self.root {
            root.collect(&mut leaves);
        }
        leaves
    }

    /// Where each tile goes. That follows from the shares alone, whatever size a window
    /// insists on.
    pub fn lay(&self, room: &Room) -> Vec<(WinId, Rect)> {
        let mut tiles = Vec::new();
        if let Some(root) = &self.root {
            root.lay(room.area, room, &mut tiles);
        }
        tiles
    }

    /// Moves the nearest dividing line of that kind so many pixels. What one side of it
    /// gains, the other loses.
    pub fn resize(&mut self, win: WinId, across: bool, by: i32, pull: Pull, room: &Room) {
        if let Some(root) = &mut self.root {
            root.resize(win, across, by, pull, room.area, room);
        }
    }
}

impl Node {
    fn grown(mut tiles: Vec<Old>, area: Rect, gap: i32) -> Option<Self> {
        if tiles.len() < 2 {
            return tiles.pop().map(|tile| Self::Leaf(tile.win));
        }
        let mut across = None;
        let mut halves = [Vec::new(), Vec::new()];
        for mut tile in tiles {
            let ((lies, second), rest) = tile.way.first()?;
            across.get_or_insert(lies);
            tile.way = rest;
            halves[usize::from(second)].push(tile);
        }
        let across = across?;
        let share = share(&halves, across, area, gap);
        let areas = match share {
            Some(share) => parts(across, share, area, gap),
            None => [area; 2],
        };
        let [first, second] = halves;
        let halves = [
            Self::grown(first, areas[0], gap),
            Self::grown(second, areas[1], gap),
        ];
        match halves {
            [Some(first), Some(second)] => Some(Self::Split(Box::new(Split {
                across,
                share: share.unwrap_or(0.5),
                halves: [first, second],
            }))),
            [first, second] => first.or(second),
        }
    }

    fn ways(&self, way: Way, ways: &mut Vec<(WinId, Way)>) {
        match self {
            Self::Leaf(leaf) => ways.push((*leaf, way)),
            Self::Split(split) => {
                for (half, second) in split.halves.iter().zip([false, true]) {
                    half.ways(way.then(split.across, second), ways);
                }
            }
        }
    }

    fn leaf(&mut self, win: WinId) -> Option<&mut Self> {
        if matches!(self, Self::Leaf(leaf) if *leaf == win) {
            return Some(self);
        }
        match self {
            Self::Leaf(_) => None,
            Self::Split(split) => split.halves.iter_mut().find_map(|half| half.leaf(win)),
        }
    }

    fn without(self, win: WinId) -> Option<Self> {
        match self {
            Self::Leaf(leaf) => (leaf != win).then_some(self),
            Self::Split(mut split) => {
                let halves = split.halves.map(|half| half.without(win));
                match halves {
                    [Some(first), Some(second)] => {
                        split.halves = [first, second];
                        Some(Self::Split(split))
                    }
                    [first, second] => first.or(second),
                }
            }
        }
    }

    fn each(&mut self, change: &mut dyn FnMut(&mut WinId)) {
        match self {
            Self::Leaf(leaf) => change(leaf),
            Self::Split(split) => split.halves.iter_mut().for_each(|half| half.each(change)),
        }
    }

    fn has(&self, win: WinId) -> bool {
        match self {
            Self::Leaf(leaf) => *leaf == win,
            Self::Split(split) => split.halves.iter().any(|half| half.has(win)),
        }
    }

    fn split_of(&mut self, win: WinId) -> Option<&mut Split> {
        let Self::Split(split) = self else {
            return None;
        };
        if split.halves.contains(&Self::Leaf(win)) {
            return Some(split);
        }
        split.halves.iter_mut().find_map(|half| half.split_of(win))
    }

    fn collect(&self, leaves: &mut Vec<WinId>) {
        match self {
            Self::Leaf(leaf) => leaves.push(*leaf),
            Self::Split(split) => split.halves.iter().for_each(|half| half.collect(leaves)),
        }
    }

    /// Something in this part is on screen.
    fn shows(&self, room: &Room) -> bool {
        match self {
            Self::Leaf(leaf) => (room.shown)(*leaf),
            Self::Split(split) => split.show(room).contains(&true),
        }
    }

    fn lay(&self, area: Rect, room: &Room, tiles: &mut Vec<(WinId, Rect)>) {
        match self {
            Self::Leaf(leaf) => {
                if (room.shown)(*leaf) {
                    tiles.push((*leaf, area));
                }
            }
            Self::Split(split) => {
                let areas = split.areas(area, room);
                for (half, area) in split.halves.iter().zip(areas) {
                    half.lay(area, room, tiles);
                }
            }
        }
    }

    fn resize(
        &mut self,
        win: WinId,
        across: bool,
        by: i32,
        pull: Pull,
        area: Rect,
        room: &Room,
    ) -> bool {
        let Self::Split(split) = self else {
            return false;
        };
        let Some(at) = split.halves.iter().position(|half| half.has(win)) else {
            return false;
        };
        let areas = split.areas(area, room);
        if split.halves[at].resize(win, across, by, pull, areas[at], room) {
            return true;
        }
        if split.across != across || split.show(room).contains(&false) {
            return false;
        }
        if let Pull::Corner { left, top } = pull
            && (at == 1) != if across { left } else { top }
        {
            return false;
        }
        let by = if pull == Pull::Edge && at == 1 {
            -by
        } else {
            by
        };
        let length = |area: &Rect| if across { area.w } else { area.h };
        let (first, second) = (length(&areas[0]), length(&areas[1]));
        let share = f64::from(first + by) / f64::from(first + second);
        split.share = share.clamp(SHARE.0, SHARE.1);
        true
    }
}

impl Split {
    /// Which halves have something to show.
    fn show(&self, room: &Room) -> [bool; 2] {
        [0, 1].map(|half: usize| self.halves[half].shows(room))
    }

    /// The room each half gets. All of it, when the other has nothing to show.
    fn areas(&self, area: Rect, room: &Room) -> [Rect; 2] {
        if self.show(room).contains(&false) {
            return [area; 2];
        }
        parts(self.across, self.share, area, room.gap)
    }
}

/// The area that tiles had which are here, when a bar has come or gone since. It is told by
/// its size, for where a tile is missing there is a larger hole.
fn had(tiles: &[Rect], area: Rect) -> Rect {
    let edge = |was: Option<i32>, is: i32| {
        let bar = |was: &i32| (LOOSE..=BAR).contains(&(was - is).abs());
        was.filter(bar).unwrap_or(is)
    };
    let x = edge(tiles.iter().map(|at| at.x).min(), area.x);
    let y = edge(tiles.iter().map(|at| at.y).min(), area.y);
    // A window can stick out there, so that says nothing.
    let inside = |was: Option<i32>, is: i32| edge(was, is).min(is);
    let right = inside(tiles.iter().map(Rect::right).max(), area.right());
    let bottom = inside(tiles.iter().map(Rect::bottom).max(), area.bottom());
    Rect::new(x, y, right - x, bottom - y)
}

/// The tiles in this area, if these windows fill it as tiles do. Where two lines go all the
/// way through it is the one that a new window would have made, which looks the same.
fn read(
    there: &[(WinId, Rect)],
    area: Rect,
    gap: i32,
    way: Way,
    tiles: &mut Vec<Old>,
) -> Option<()> {
    if let [(win, at)] = there {
        let corner = at.x.abs_diff(area.x) <= OFF && at.y.abs_diff(area.y) <= OFF;
        let ends = [at.right() - area.right(), at.bottom() - area.bottom()];
        let fills = corner && ends.iter().all(|off| off.abs() <= LOOSE);
        return fills.then(|| {
            tiles.push(Old {
                win: *win,
                way,
                up: true,
                at: Some(*at),
            });
        });
    }
    let longer = area.w > area.h;
    for across in [longer, !longer] {
        let from = |at: &Rect| if across { at.x } else { at.y };
        let to = |at: &Rect| from(at) + if across { at.w } else { at.h };
        let middle = |line: &i32| (2 * line - gap - from(&area) - to(&area)).abs();
        let through = |line: &i32| {
            let before = |(_, at): &&(WinId, Rect)| from(at) + OFF as i32 <= *line;
            let mut first = there.iter().filter(before).peekable();
            first.peek().is_some() && first.all(|(_, at)| to(at) <= line + LOOSE)
        };
        let lines = there.iter().map(|(_, at)| from(at));
        let Some(line) = lines.filter(through).min_by_key(middle) else {
            continue;
        };
        let (first, second): (Vec<_>, Vec<_>) = there
            .iter()
            .partition(|(_, at)| from(at) + OFF as i32 <= line);
        let share = f64::from(line - from(&area) - gap) / f64::from(length(across, area, gap));
        let areas = parts(across, share, area, gap);
        for (half, (there, area)) in [first, second].iter().zip(areas).enumerate() {
            let on = way.then(across, half == 1);
            // Deeper than a way can say.
            if on == way {
                return None;
            }
            read(there, area, gap, on, tiles)?;
        }
        return Some(());
    }
    None
}

/// How long the two halves of a split are together.
fn length(across: bool, area: Rect, gap: i32) -> i32 {
    let whole = if across { area.w } else { area.h };
    (whole - gap).max(2)
}

/// The room each half gets.
fn parts(across: bool, share: f64, area: Rect, gap: i32) -> [Rect; 2] {
    let length = length(across, area, gap);
    let part = (f64::from(length) * share).round() as i32;
    let part = part.clamp(1, length - 1);
    let (rest, next) = (length - part, part + gap);
    if across {
        [
            Rect { w: part, ..area },
            Rect {
                x: area.x + next,
                w: rest,
                ..area
            },
        ]
    } else {
        [
            Rect { h: part, ..area },
            Rect {
                y: area.y + next,
                h: rest,
                ..area
            },
        ]
    }
}

/// The share the first half had, going by where the tiles are, and a half where that is not
/// to be seen. None when one of them had nothing to show, and so no room.
fn share(halves: &[Vec<Old>; 2], across: bool, area: Rect, gap: i32) -> Option<f64> {
    let first = |half: &Vec<Old>| half.iter().find(|tile| tile.up).map(|tile| tile.at);
    let corners = [first(&halves[0])?, first(&halves[1])?];
    let along = |rect: Rect| if across { rect.x } else { rect.y };
    let part = match corners {
        [_, Some(second)] => along(second) - along(area) - gap,
        // A window can be larger than its tile, but that is the exception.
        [Some(first), None] if halves[0].len() == 1 && across => first.w,
        [Some(first), None] if halves[0].len() == 1 => first.h,
        _ => return Some(0.5),
    };
    let share = f64::from(part) / f64::from(length(across, area, gap));
    let told = parts(across, share, area, gap);
    let near = |(at, part): (&Option<Rect>, &Rect)| {
        at.is_none_or(|at| at.x.abs_diff(part.x) <= OFF && at.y.abs_diff(part.y) <= OFF)
    };
    let as_told = corners.iter().zip(&told).all(near);
    let even = parts(across, 0.5, area, gap) == told;
    let sound = as_told && !even && (SHARE.0..=SHARE.1).contains(&share);
    Some(if sound { share } else { 0.5 })
}
