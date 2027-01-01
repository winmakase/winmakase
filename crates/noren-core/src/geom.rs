//! Rectangles, directions and gaps.

/// A rectangle in physical pixels, in the virtual screen's coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    pub(crate) fn inset(&self, width: i32) -> Self {
        Gaps {
            edges: [width; 4],
            between: 0,
        }
        .inside(self)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// How far that is from the nearest place inside, by its square.
    pub fn off(&self, x: i32, y: i32) -> i64 {
        let past = |at: i32, from: i32, to: i32| i64::from((from - at).max(at - to).max(0));
        let across = past(x, self.x, self.right());
        let down = past(y, self.y, self.bottom());
        across * across + down * down
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// The line where somebody comes in who has gone out in this direction and round.
    pub fn end(&self, direction: Direction) -> Self {
        let (x, y) = match direction {
            Direction::Right | Direction::Down => (self.x, self.y),
            Direction::Left => (self.right(), self.y),
            Direction::Up => (self.x, self.bottom()),
        };
        match direction {
            Direction::Left | Direction::Right => Self::new(x, y, 0, self.h),
            Direction::Up | Direction::Down => Self::new(x, y, self.w, 0),
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    pub fn covers(&self, other: &Self) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.right() >= other.right()
            && self.bottom() >= other.bottom()
    }

    /// Moved, and shrunk if it must be, to lie inside `area`.
    pub fn within(&self, area: &Self) -> Self {
        let (w, h) = (self.w.min(area.w), self.h.min(area.h));
        Self {
            x: self.x.clamp(area.x, area.right() - w),
            y: self.y.clamp(area.y, area.bottom() - h),
            w,
            h,
        }
    }

    pub fn centered_in(&self, area: &Self) -> Self {
        let (x, y) = area.center();
        Self::new(x - self.w / 2, y - self.h / 2, self.w, self.h)
    }

    /// The same place on another area as it had on `from`, inside it.
    pub fn carried(&self, from: &Self, to: &Self) -> Self {
        let (x, y) = (self.x + to.x - from.x, self.y + to.y - from.y);
        Self::new(x, y, self.w, self.h).within(to)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    /// How far `to` lies in this direction from `from`, edge to edge. None when it
    /// does not. Two that overlap are told apart by their centres.
    pub fn distance(self, from: &Rect, to: &Rect) -> Option<i32> {
        let ((fx, fy), (tx, ty)) = (from.center(), to.center());
        let (gap, ahead) = match self {
            Self::Left => (from.x - to.right(), tx < fx),
            Self::Right => (to.x - from.right(), tx > fx),
            Self::Up => (from.y - to.bottom(), ty < fy),
            Self::Down => (to.y - from.bottom(), ty > fy),
        };
        (gap >= 0 || (ahead && from.overlaps(to))).then_some(gap.max(0))
    }

    /// Whether the two face each other along this direction.
    pub fn faces(self, from: &Rect, to: &Rect) -> bool {
        match self {
            Self::Left | Self::Right => from.y < to.bottom() && to.y < from.bottom(),
            Self::Up | Self::Down => from.x < to.right() && to.x < from.right(),
        }
    }
}

/// The space around tiles, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gaps {
    /// Between two tiles.
    pub between: i32,
    /// Top, right, bottom, left.
    pub edges: [i32; 4],
}

impl Gaps {
    /// In physical pixels on a monitor of this many dots per inch.
    pub fn at(self, dpi: u32) -> Self {
        let scaled = |gap: i32| (f64::from(gap) * f64::from(dpi) / 96.0).round() as i32;
        Self {
            between: scaled(self.between),
            edges: self.edges.map(scaled),
        }
    }

    pub fn inside(&self, area: &Rect) -> Rect {
        let [top, right, bottom, left] = self.edges;
        Rect::new(
            area.x + left,
            area.y + top,
            (area.w - left - right).max(1),
            (area.h - top - bottom).max(1),
        )
    }
}

/// What the only tile of a workspace looks like: so many wide for so many high. All three in
/// thousandths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub wide: u32,
    pub high: u32,
    /// Where each of the two sides would get no more than this much of the room, the tile has
    /// it all.
    pub spare: u32,
}

impl Shape {
    /// As large as it can be, in the middle.
    pub fn inside(&self, room: &Rect) -> Rect {
        let ratio = f64::from(self.wide) / f64::from(self.high);
        let (w, h) = (f64::from(room.w), f64::from(room.h));
        let side = |all: f64, needs: f64| {
            let side = (all - needs) / 2.0;
            let much = side > all * f64::from(self.spare) / 1000.0;
            if much { side } else { 0.0 }
        };
        let (x, y) = (side(w, h * ratio), side(h, w / ratio));
        let ends = |at: i32, all: f64, side: f64| {
            let at = f64::from(at);
            ((at + side).round() as i32, (at + all - side).round() as i32)
        };
        let (left, right) = ends(room.x, w, x);
        let (top, bottom) = ends(room.y, h, y);
        Rect::new(left, top, right - left, bottom - top)
    }
}
