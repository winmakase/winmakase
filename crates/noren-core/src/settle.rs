//! When a set of monitors has stopped changing. The time comes in with every look, so a
//! recording of a real desk can be fed to it as well as Windows itself.
//!
//! When only the size, the place or the work area of a monitor is another, as when a bar
//! comes, that is reported at once, and again if there is more. Monitors that come and go are
//! waited for. They have stopped when, for a while, Windows has said nothing about the screen
//! and has shown the same set at every look. How long that while is depends on what differs
//! from the last set that was reported: [`GATHER`], [`REGROUP`] or [`BLINK`]. When all that had
//! gone are there again, nobody is waited for. No monitor at all is a set, too, and as nobody
//! can go any more then, only [`BLINK`] is waited.
//!
//! A monitor that comes back has no strip for a bar until the shell has asked Windows for it
//! again, which has taken 8 to 25 seconds. Until then it is reported with the one it had when it
//! went: see [`Strip`].
//!
//! Monitors that are disabled are left out before anything is decided, as if they were not
//! plugged in. When no other is there, that is no monitor at all.

use crate::geom::Rect;
use crate::input::{Millis, MonitorSeen};

/// The wait when a monitor has come or gone. A KVM takes three away one after another in
/// one to three seconds, so there can be a second and a half between two, and more when
/// they do not go evenly. Too short a wait costs every workspace a trip to another
/// monitor and back. A long one costs only time, while the screens themselves are still
/// waking up.
pub const GATHER: Millis = 2000;

/// The wait when monitors are coming back and one that was there before they went is still
/// missing. A desk's KVM has brought back one, and the other two up to 3.3 s later. Without
/// this their workspaces would visit the first and go home again. Whoever really comes back
/// to fewer monitors waits this long, once.
pub const REGROUP: Millis = 5000;

/// The wait when all that had gone are there again before that was reported. A remote
/// session's display has gone and come back within 61 ms when its window changed its size, four
/// times in the Sandbox, and Windows spoke of it up to 25 ms more. And the wait when no monitor is
/// left, for the same reason: of 27 such gaps of remote sessions one was longer, by 0.1 s. A desk
/// whose KVM takes all three at once was never without for less than 11 s, in 33 times.
pub const BLINK: Millis = 150;

/// What was heard from Windows since the last look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    Nothing,
    /// Some device came or went, or a bar. When the display of a remote session goes, that is all
    /// there is to hear. A KVM's keyboard and mouse come and go for seconds after its
    /// monitors, so it is a reason to look but none to wait.
    Devices,
    /// Something about the screen, but not that a work area is another: that is no reason to
    /// wait either.
    Screen,
}

/// A set that has stopped changing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    pub set: Vec<MonitorSeen>,
    /// When the first sign of the change was seen.
    pub since: Millis,
    pub news: News,
}

/// What began the wait again and again while the monitors changed, as a count of looks. A
/// KVM's change has taken 32 seconds, and nobody could say whether that was Windows or us.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// A monitor had come or gone.
    pub sets: usize,
    /// The same monitors had another size, place or work area.
    pub places: usize,
    /// Windows spoke of the screen, and nothing was different.
    pub words: usize,
    /// The longest time from one to the next. When that is longer than any wait, it was our
    /// own thread that stood still.
    pub quiet_ms: Millis,
}

#[derive(Clone, Copy, Debug)]
struct Changing {
    since: Millis,
    said: News,
    /// The last time Windows said something or showed something new.
    news: Millis,
    /// Whether one had come, the last time it was another set of monitors. None while they
    /// have been the same all the time.
    came: Option<bool>,
}

/// What a monitor's work area was when it went. It is taken to be that again when the monitor
/// is back, until Windows says another than it said then, or until the shell has ended.
/// Without this every window went up under the bar's place and down again, on each monitor.
#[derive(Clone, Debug)]
struct Strip {
    port: [String; 4],
    rect: Rect,
    dpi: u32,
    work: Rect,
    /// At a start, the room between Windows taking its taskbar away and our bar arriving.
    bare: Option<Rect>,
    /// What Windows said when it was back. None while it is away.
    said: Option<Rect>,
}

impl Strip {
    /// The work area on the monitor now. None when it has another size: the bar may too.
    fn on(&mut self, monitor: &MonitorSeen, waits: bool) -> Option<Rect> {
        let (had, now) = (&self.rect, &monitor.rect);
        if had.size() != now.size() || self.dpi != monitor.dpi {
            return None;
        }
        let (x, y) = (now.x - had.x, now.y - had.y);
        let mut seen = monitor.work;
        seen.x -= x;
        seen.y -= y;
        if let Some(bare) = self.bare {
            // The taskbar can go first, or Windows can report both bars together.
            let before = self.said?;
            let both = Rect::new(
                before.x + self.work.x - bare.x,
                before.y + self.work.y - bare.y,
                before.w + self.work.w - bare.w,
                before.h + self.work.h - bare.h,
            );
            if seen == bare {
                self.said = Some(bare);
            } else if seen != before && seen != both {
                return None;
            }
            if seen == self.work && self.said == Some(bare) {
                return None;
            }
        } else {
            if waits {
                self.said = None;
            }
            if *self.said.get_or_insert(seen) != seen {
                return None;
            }
        }
        Some(Rect::new(
            self.work.x + x,
            self.work.y + y,
            self.work.w,
            self.work.h,
        ))
    }
}

#[derive(Clone, Debug)]
pub struct Settling {
    /// How the monitors begin that are left out.
    disabled: Vec<String>,
    /// What Windows shows, with those.
    shown: Vec<MonitorSeen>,
    reported: Vec<MonitorSeen>,
    /// The set that was reported before monitors last went. When none is away, it is the
    /// last one.
    whole: Vec<MonitorSeen>,
    last: Vec<MonitorSeen>,
    changing: Option<Changing>,
    /// Whether there is a shell, whose bars have the strips.
    shell: bool,
    strips: Vec<Strip>,
}

impl Settling {
    /// Starts with a set that counts as reported.
    pub fn new(set: Vec<MonitorSeen>) -> Self {
        Self {
            disabled: Vec::new(),
            shown: set.clone(),
            last: set.clone(),
            whole: set.clone(),
            reported: set,
            changing: None,
            shell: false,
            strips: Vec::new(),
        }
    }

    /// What to report at the first look. The keeper knows the room without the taskbar
    /// and the room with our bar. Keep what Windows actually said in `shown`.
    pub fn starting(
        &mut self,
        mut room: impl FnMut(&MonitorSeen) -> Option<(Rect, Rect)>,
    ) -> Vec<MonitorSeen> {
        for monitor in &mut self.reported {
            let Some((bare, work)) = room(monitor) else {
                continue;
            };
            if bare == work && work == monitor.work {
                continue;
            }
            self.strips.push(Strip {
                port: port(monitor),
                rect: monitor.rect,
                dpi: monitor.dpi,
                work,
                bare: Some(bare),
                said: Some(monitor.work),
            });
            monitor.work = work;
        }
        self.whole.clone_from(&self.reported);
        self.last.clone_from(&self.reported);
        self.reported.clone()
    }

    /// The keeper has finished starting the shell. At the next look trust the actual
    /// work areas. Strips saved when a monitor went away still belong to it.
    pub fn rooms_ready(&mut self) {
        self.strips.retain(|strip| strip.bare.is_none());
    }

    /// The monitors for the last layout before we end: those reported last, each with the room
    /// it has without us. None when that changes nothing, or while monitors come and go.
    pub fn ending(&self, home: impl Fn(&MonitorSeen) -> Option<Rect>) -> Option<Vec<MonitorSeen>> {
        let mut set = self.reported.clone();
        for monitor in &mut set {
            monitor.work = home(monitor).unwrap_or(monitor.work);
        }
        (self.changing.is_none() && set != self.reported).then_some(set)
    }

    /// Leaves out the monitors that begin with one of these from now on, and no others.
    /// Says the set when that changes it. Nothing is waited for, as this is somebody's wish
    /// and not a monitor on its way, unless monitors are coming and going just now: then
    /// what they come to is reported without these.
    pub fn disable(&mut self, now: Millis, beginnings: &[String]) -> Option<Settled> {
        if self.disabled == beginnings {
            return None;
        }
        self.disabled = beginnings.to_vec();
        self.again(now)
    }

    /// Whether there is a shell now. Without one nobody asks for the strips again. Says the
    /// set when that changes it.
    pub fn shell(&mut self, now: Millis, there: bool) -> Option<Settled> {
        self.shell = there;
        if there {
            return None;
        }
        self.strips.clear();
        self.again(now)
    }

    /// Goes by what Windows showed last. Says the set when it is another than the reported one
    /// and nothing is waited for.
    fn again(&mut self, now: Millis) -> Option<Settled> {
        let shown = self.without_disabled(self.shown.clone());
        self.last = self.with_strips(shown);
        if self.last == self.reported || self.changing.is_some() {
            return None;
        }
        Some(self.report(now, News::default()))
    }

    fn report(&mut self, since: Millis, news: News) -> Settled {
        let before = std::mem::replace(&mut self.reported, self.last.clone());
        if lacks(&self.last, &before) {
            self.whole = before;
        } else if lacks(&before, &self.last) {
            self.whole.clone_from(&self.last);
        }
        Settled {
            set: self.last.clone(),
            since,
            news,
        }
    }

    fn without_disabled(&self, mut set: Vec<MonitorSeen>) -> Vec<MonitorSeen> {
        set.retain(|monitor| !monitor.begins_with(&self.disabled));
        set
    }

    /// Remembers the strips of the reported monitors that are not in this set.
    fn keep_strips(&mut self, set: &[MonitorSeen]) {
        for monitor in &self.reported {
            let port = port(monitor);
            if set.iter().any(|m| self::port(m) == port) {
                continue;
            }
            if self
                .strips
                .iter()
                .any(|s| s.port == port && s.bare.is_some())
            {
                continue;
            }
            self.strips.retain(|strip| strip.port != port);
            if self.shell && monitor.work != monitor.rect {
                self.strips.push(Strip {
                    port,
                    rect: monitor.rect,
                    dpi: monitor.dpi,
                    work: monitor.work,
                    bare: None,
                    said: None,
                });
            }
        }
    }

    /// Gives those that are back the strip they had.
    fn with_strips(&mut self, mut set: Vec<MonitorSeen>) -> Vec<MonitorSeen> {
        let waits = self.changing.is_some_and(|c| c.came.is_some());
        self.strips.retain_mut(|strip| {
            let Some(monitor) = set.iter_mut().find(|m| port(m) == strip.port) else {
                return true;
            };
            let work = strip.on(monitor, waits);
            monitor.work = work.unwrap_or(monitor.work);
            work.is_some()
        });
        set
    }

    /// Takes in what Windows shows now. True when this look is the first that finds a monitor
    /// come or gone, and what they come to is waited for. Nobody has to look again unasked:
    /// in the recordings Windows spoke within 25 ms after each change that a look had found
    /// first.
    pub fn look(&mut self, now: Millis, set: Vec<MonitorSeen>, heard: Heard) -> bool {
        self.shown.clone_from(&set);
        self.keep_strips(&set);
        let set = self.without_disabled(set);
        let set = self.with_strips(set);
        let differs = set != self.last;
        let begins = self.changing.is_none();
        if begins && !differs {
            return false;
        }
        let changing = self.changing.get_or_insert(Changing {
            since: now,
            said: News::default(),
            news: now,
            came: None,
        });
        let came = lacks(&self.last, &set);
        let other = came || lacks(&set, &self.last);
        let waits = other && changing.came.is_none();
        if other {
            changing.came = Some(came);
        }
        if differs || heard == Heard::Screen {
            let said = &mut changing.said;
            said.sets += usize::from(other);
            said.places += usize::from(differs && !other);
            said.words += usize::from(!differs);
            said.quiet_ms = said.quiet_ms.max(now.saturating_sub(changing.news));
        }
        // A bar that has its room again says nothing about where the monitors are.
        if heard == Heard::Screen || !self.last.iter().map(placed).eq(set.iter().map(placed)) {
            changing.news = now;
        }
        self.last = set;
        waits
    }

    /// The set, once, when it has stopped changing. Also when it is again what it was,
    /// if Windows may have moved windows in between.
    pub fn settled(&mut self, now: Millis) -> Option<Settled> {
        self.due().filter(|&due| now >= due)?;
        let changing = self.changing.take()?;
        Some(self.report(changing.since, changing.said))
    }

    /// When to look and to ask again though nothing is heard.
    pub fn due(&self) -> Option<Millis> {
        self.changing.map(|c| c.news + self.wait(&c))
    }

    fn wait(&self, changing: &Changing) -> Millis {
        let Some(came) = changing.came else {
            return 0;
        };
        let (now, whole) = (&self.last, self.without_disabled(self.whole.clone()));
        let comes = lacks(&self.reported, now);
        let same = !comes && !lacks(now, &self.reported);
        if same || now.is_empty() {
            return BLINK;
        }
        if kinds(now) == kinds(&whole) {
            // There is nobody left to wait for.
            return 0;
        }
        // Not when a new one is there, as after a move to another desk.
        let part = lacks(now, &whole) && !lacks(&whole, now);
        if part && (comes || came) {
            REGROUP
        } else {
            GATHER
        }
    }
}

/// Whether the second has a monitor that the first has not.
fn lacks(set: &[MonitorSeen], other: &[MonitorSeen]) -> bool {
    let there = |monitor: &MonitorSeen| set.iter().any(|m| port(m) == port(monitor));
    !other.iter().all(there)
}

/// Which monitors these are, whatever they are plugged into: after a KVM that can be another port.
fn kinds(set: &[MonitorSeen]) -> Vec<[&String; 3]> {
    let kinds = set.iter().map(|m| [&m.make, &m.model, &m.serial]);
    let mut kinds: Vec<_> = kinds.collect();
    kinds.sort_unstable();
    kinds
}

/// All that is known of a monitor but its work area.
fn placed(monitor: &MonitorSeen) -> MonitorSeen {
    MonitorSeen {
        work: monitor.rect,
        ..monitor.clone()
    }
}

/// Which monitor it is and where it is plugged in.
fn port(monitor: &MonitorSeen) -> [String; 4] {
    let MonitorSeen {
        make,
        model,
        serial,
        path,
        ..
    } = monitor;
    [make, model, serial, path].map(Clone::clone)
}
