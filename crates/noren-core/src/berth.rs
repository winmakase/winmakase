//! Where a window belongs, as it is left on the window itself. One of us that stops, or is
//! killed, leaves it there, and the next puts the window back where the user had it. It goes
//! when the window does. Anybody can read it, so it says nothing about the window.

use crate::desktop::Core;
use crate::input::{MonitorId, MonitorSeen, WinId};
use std::collections::{BTreeMap, BTreeSet};

/// What a window fills beside its tile, because somebody asked for that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    #[default]
    Nothing,
    Maximized,
    Fullscreen,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Berth {
    /// By its name, which is all that means the same to the next one of us.
    pub workspace: String,
    pub spot: Spot,
    /// The monitor it lay on. When it lies on another by the next start, and this one is
    /// there, somebody has moved it, and nothing of this counts. None for one that was
    /// minimised, as it lay nowhere, and from a Noren of before 25 December 2026.
    pub on: Option<Plate>,
}

/// What a monitor is known by, as a number: its make, model and serial, and the port that
/// tells two alike apart. Nobody can read a serial from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plate {
    kind: u32,
    port: u32,
}

impl Plate {
    pub fn of(monitor: &MonitorSeen) -> Self {
        Self {
            kind: digest(&[&monitor.make, &monitor.model, &monitor.serial]),
            port: digest(&[&monitor.path]),
        }
    }

    /// Never 0, which is what Windows gives when there is nothing.
    pub fn bits(self) -> u64 {
        u64::from(self.kind) << 32 | u64::from(self.port)
    }

    pub fn from_bits(bits: u64) -> Option<Self> {
        let (kind, port) = ((bits >> 32) as u32, bits as u32);
        (bits != 0).then_some(Self { kind, port })
    }

    /// Those of these monitors that it can be: the one on the same port, or else any of its
    /// kind, as when the monitors themselves come back.
    pub(crate) fn among(self, monitors: &[(MonitorId, Self)]) -> Vec<MonitorId> {
        let found = |is: fn(Self, Self) -> bool| -> Vec<MonitorId> {
            let those = monitors.iter().filter(|(_, other)| is(self, *other));
            those.map(|(id, _)| *id).collect()
        };
        let same = found(|a, b| a == b);
        match same.is_empty() {
            true => found(|a, b| a.kind == b.kind),
            false => same,
        }
    }
}

/// FNV-1a, so that every build of ours gets the same.
fn digest(parts: &[&str]) -> u32 {
    let bytes = parts.iter().flat_map(|part| part.bytes().chain([0]));
    bytes.fold(0x811c_9dc5, |sum: u32, byte| {
        (sum ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// How it is on its workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The way to its tile. The top, when it has none.
    pub way: Way,
    pub fill: Fill,
    /// It floats, and not only because everything on that workspace does.
    pub floating: bool,
    /// On every workspace of its monitor.
    pub pinned: bool,
}

/// The way to a tile from the top of its tree: at each split, whether that is across and
/// which half to take. A one, and then two bits for each split.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Way(u64);

impl Way {
    pub const TOP: Self = Self(1);
    /// Where a way ends, however much further the tile is. Of those that share such an end
    /// only one goes back to it.
    const SPLITS: u32 = 21;
    const BITS: u32 = 2 * Self::SPLITS + 1;

    fn splits(self) -> u32 {
        self.0.ilog2() / 2
    }

    pub(crate) fn then(self, across: bool, second: bool) -> Self {
        if self.splits() == Self::SPLITS {
            return self;
        }
        Self(self.0 << 2 | u64::from(across) << 1 | u64::from(second))
    }

    /// One is the other, or a part of it. Two tiles never have such ways.
    pub(crate) fn crosses(self, other: Self) -> bool {
        let (near, far) = (self.min(other), self.max(other));
        far.0 >> (2 * (far.splits() - near.splits())) == near.0
    }

    /// Which half to take at each split.
    pub(crate) fn turns(self) -> Vec<bool> {
        let steps = std::iter::successors(self.first(), |(_, rest)| rest.first());
        steps.map(|((_, second), _)| second).collect()
    }

    /// The first split, and the way from there.
    pub(crate) fn first(self) -> Option<((bool, bool), Self)> {
        let after = 2 * self.splits().checked_sub(1)?;
        let step = self.0 >> after;
        let rest = self.0 & ((1 << after) - 1) | 1 << after;
        Some(((step & 2 != 0, step & 1 != 0), Self(rest)))
    }
}

impl Spot {
    /// How many bits hold it.
    pub const BITS: u32 = Way::BITS + 5;

    pub fn bits(self) -> u64 {
        let fill = match self.fill {
            Fill::Nothing => 0,
            Fill::Maximized => 1,
            Fill::Fullscreen => 2,
        };
        // The one between them was for what Windows had minimised, until 27 December 2026.
        let more = u64::from(self.floating) << 2 | u64::from(self.pinned) << 4;
        self.way.0 | (fill | more) << Way::BITS
    }

    /// None for what `bits` never gives.
    pub fn of(bits: u64) -> Option<Self> {
        let (way, more) = (bits & ((1 << Way::BITS) - 1), bits >> Way::BITS);
        let fill = match more & 3 {
            0 => Fill::Nothing,
            1 => Fill::Maximized,
            2 => Fill::Fullscreen,
            _ => return None,
        };
        let sound = way.checked_ilog2()? % 2 == 0 && more < 32;
        sound.then_some(Self {
            way: Way(way),
            fill,
            floating: more & 4 != 0,
            pinned: more & 16 != 0,
        })
    }
}

/// What has been left on which window.
#[derive(Debug, Default)]
pub(crate) struct Berths {
    left: BTreeMap<WinId, Berth>,
    /// Windows that Windows lets us leave nothing on.
    denied: BTreeSet<WinId>,
}

impl Berths {
    /// It was there when we came.
    pub fn found(&mut self, win: WinId, berth: Berth) {
        self.left.insert(win, berth);
    }

    /// Windows does not let us.
    pub fn deny(&mut self, win: WinId) {
        self.denied.insert(win);
    }

    /// What is to be left now. It counts as left, so it has to be.
    pub fn changes(&mut self, core: &Core) -> Vec<(WinId, Berth)> {
        self.left.retain(|win, _| core.windows.contains_key(win));
        self.denied.retain(|win| core.windows.contains_key(win));
        let mut changes = core.berths(|win, workspace, spot, on| {
            // While the monitors change Windows moves them about, and that says nothing of where they
            // belong.
            if core.is_frozen(win) || core.shaken() {
                return None;
            }
            let there = self.left.get(&win);
            let same =
                there.is_some_and(|b| b.workspace == workspace && (b.spot, b.on) == (spot, on));
            let workspace = || workspace.to_owned();
            (!same).then(|| Berth {
                workspace: workspace(),
                spot,
                on,
            })
        });
        self.left.extend(changes.iter().cloned());
        changes.retain(|(win, _)| !self.denied.contains(win));
        changes
    }
}
