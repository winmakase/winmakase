//! What Noren did and how long it took, for the profile log every piece shares.
//! That log is the sink's business; this only says what goes in it. A window here
//! is its program's name and a number, never its title.

use crate::desk::{Insisted, Toll};
use crate::geom::Rect;
use crate::input::{Millis, Press, Property, Reason, WinId};
use crate::settle::News;
use crate::surfaces::Wallpaper;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

/// Where the profile goes, from whichever thread has something to say. It also has the
/// only fine clock: Noren has none.
pub trait Sink {
    /// Microseconds, on the clock every piece shares.
    fn micros(&mut self) -> u64;
    fn line(&mut self, now: Millis, press: Option<Press>, span: &Span);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    pub win: WinId,
    pub class: Arc<str>,
}

/// What a window is that was let in, and what about it said so. A user sees only that a window
/// is a tile that should float, and nothing later says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LetIn {
    pub who: Who,
    /// A tile, floating, full, or none of ours.
    pub how: &'static str,
    /// Its owner, its frame, a rule, and so on.
    pub by: &'static str,
    /// It is minimised, so it gets its place later.
    pub down: bool,
    /// Who has the keyboard, when this one has not been given it. No other line says so: three
    /// windows came up on 27 December 2026, and what was typed went to Windows' notification
    /// centre on another monitor.
    pub front: Option<String>,
}

/// A window that is not where it was asked to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stuck {
    pub who: Who,
    pub over: Property,
    pub asked: Rect,
    pub found: Rect,
    pub calls: u16,
}

impl Stuck {
    fn fields(&self) -> [(&'static str, String); 4] {
        [
            ("over", self.over.to_string()),
            ("asked", spot(&self.asked)),
            ("found", spot(&self.found)),
            ("calls", self.calls.to_string()),
        ]
    }
}

/// A place as the log has it.
pub fn spot(Rect { x, y, w, h }: &Rect) -> String {
    format!("{w}x{h}{x:+}{y:+}")
}

/// Several of them in one word.
pub fn spots(places: &[Rect]) -> String {
    let all: Vec<String> = places.iter().map(spot).collect();
    if all.is_empty() {
        return "none".into();
    }
    all.join(",")
}

/// What a start found, once each time: nothing later says why a window that was there first is
/// where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homes {
    /// One of us had left word on so many where they belong.
    pub marked: usize,
    /// The others belong where they stood, so many on the monitor that is there.
    pub read: Vec<(Rect, usize)>,
    /// So many, of all of them, have gone to another one since they were first seen.
    pub late: usize,
    /// The monitors have changed since the start, so a mark counts for more than where a window
    /// is.
    pub unsteady: bool,
}

impl Homes {
    pub fn unmarked(&self) -> usize {
        self.read.iter().map(|(_, many)| many).sum()
    }

    /// Those monitors, each with how many.
    pub fn on(&self) -> String {
        let all = self
            .read
            .iter()
            .map(|(at, many)| format!("{}:{many}", spot(at)));
        let all: Vec<String> = all.collect();
        if all.is_empty() {
            return "none".into();
        }
        all.join(",")
    }
}

pub(crate) type Episode = (Option<How>, Rect, Rect);

/// What matters by happening at all. Each is one line, whatever it took in time, with
/// enough in it for whoever reads it a week later. A place is a monitor by its make and
/// model and where it is, and `settled_ms` is the time since the monitors last settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Odd {
    /// A floating window is on another monitor, and neither a hand nor a request of ours
    /// has taken it there.
    MovedByItself {
        who: Who,
        from: String,
        to: String,
        settled_ms: Millis,
    },
    /// Windows had minimised it as the monitors changed. It came up in front, and we had
    /// not brought it up.
    CameUpInFront {
        who: Who,
        on: String,
        settled_ms: Millis,
    },
    /// It filled its monitor before it had a place of ours, so it is its program's for good.
    LeftToProgram { who: Who, at: Rect, minimized: bool },
    /// It has been there this long and has no place, as nobody has said that the rules have
    /// run on it. Said once, by the first look after that time.
    NotLetIn { who: Who, after_ms: Millis },
    /// The frame of a Store app that bears no mark of whose it is. It goes by the name of the
    /// program that draws all of them, and no rule can tell it from the others.
    Nameless { who: Who },
    /// A request for the focus came to nothing in the time it has.
    FocusRefused {
        /// None for a workspace with nothing on it.
        who: Option<Who>,
        after_ms: Millis,
        key: Key,
        /// Who is in front instead.
        front: String,
        /// The stand-in's hold came with it, which the order of keys goes by.
        held: bool,
    },
    /// It took messages all along and is where it was, or where we had asked it to be before,
    /// though it was asked twice. The clock alone says so, and it is not asked again until it
    /// does something, is wanted elsewhere or somebody acts on it. Nothing is held against it.
    NotMoved { stuck: Stuck, after_ms: Millis },
    /// It did something else than it was asked, again and again, and is left to itself until
    /// it is wanted elsewhere or somebody acts on it. It keeps its tile.
    LetGo {
        stuck: Stuck,
        how: How,
        /// Who covers it and belongs under it, if that is what ended it.
        by: Option<Who>,
    },
    /// It comes to the top again and again, or stays there, over what is to be seen. It is
    /// asked to go under for as long as it takes, some three times a second from now on.
    StaysOver { stuck: Stuck },
    /// One of those above is as it was wanted after all, and has stayed so. `again` when it
    /// was asked for that once more, and otherwise it came by itself.
    Arrived {
        who: Who,
        over: Property,
        at: Rect,
        after_ms: Millis,
        again: bool,
    },
    /// Windows draws its frame otherwise than before, in the same place, and has told us nothing.
    Untold { who: Who },
    /// So many windows opened out of sight at once that these were left to put themselves
    /// there, and may have been seen on the way. `waiting` others were still at it.
    UnderLate { windows: usize, waiting: usize },
    /// A window was there before us, and what it says of where it belongs is no good. So it
    /// is treated as a new one: all of it, or its tile alone if another has that.
    NotPutBack {
        who: Who,
        why: Spoiled,
        /// The number that is on the window. The workspace is not to be read from it.
        left: u64,
    },
    /// It lies on another monitor than the one before us left it on, which is there. So
    /// somebody has moved it meanwhile, and it is treated as a new one, where it lies.
    MovedMeanwhile { who: Who },
    /// A program has taken the keyboard from a surface of the shell each time that it was given
    /// back, and has it now.
    GivenUp { by: String, times: usize },
    /// While a surface of the shell was to have the keyboard alone, this was in front for so
    /// long and never to be seen. It is taken for something that is about to open, as Start is,
    /// and nothing was asked. Said when it goes.
    BehindUnseen { class: String, stayed_ms: Millis },
    /// Windows would not show the shell's wallpaper on our backdrop, which stays plain
    /// until something changes with the wallpaper or the monitors.
    NoWallpaper {
        /// The shell's window, which has no number of ours.
        handle: isize,
        class: String,
        at: Rect,
        error: i32,
    },
    /// Our own windows are under the shell's wallpaper, however often they were put over it.
    /// While we run nothing is to be seen of that. If we end like this, what is hidden stays
    /// behind the wallpaper.
    Sunk { tries: u8 },
    /// Windows let our own windows go under none of the others that are over the shell's
    /// wallpaper, and this is what it said of the last. So they are on top of all.
    NoGround { tries: usize, error: i32 },
}

/// What a window did instead of what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It was in its place and undid that, more than a few times in quick succession.
    MovedBack,
    /// It was asked twice and is somewhere else.
    NotThere,
    /// Another came to lie over it each time.
    Covered,
}

/// Why a window does not go back to where it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spoiled {
    /// We never leave anything like it.
    Unreadable,
    /// Another window has the same tile, or one that this would be a part of.
    Taken,
}

impl Odd {
    /// What a window that was given up on did. When that is as the last time it is no news.
    pub(crate) fn episode(&self) -> Option<((WinId, Property), Episode)> {
        let (stuck, how) = match self {
            Self::NotMoved { stuck, .. } | Self::StaysOver { stuck } => (stuck, None),
            Self::LetGo { stuck, how, .. } => (stuck, Some(*how)),
            _ => return None,
        };
        Some(((stuck.who.win, stuck.over), (how, stuck.asked, stuck.found)))
    }

    /// The name for what happened. The stand-in has a `focus-refused` too, behind GlazeWM.
    pub fn what(&self) -> &'static str {
        match self {
            Self::MovedByItself { .. } => "moved-by-itself",
            Self::CameUpInFront { .. } => "came-up-in-front",
            Self::LeftToProgram { .. } => "left-to-program",
            Self::NotLetIn { .. } => "not-let-in",
            Self::Nameless { .. } => "nameless",
            Self::FocusRefused { held: true, .. } => "hold-ran-out",
            Self::FocusRefused { .. } => "focus-refused",
            Self::NotMoved { .. } => "not-moved",
            Self::LetGo { .. } => "let-go",
            Self::StaysOver { .. } => "stays-over",
            Self::Arrived { .. } => "arrived",
            Self::Untold { .. } => "untold",
            Self::UnderLate { .. } => "under-late",
            Self::NotPutBack { .. } => "not-put-back",
            Self::MovedMeanwhile { .. } => "moved-meanwhile",
            Self::GivenUp { .. } => "given-up",
            Self::BehindUnseen { .. } => "behind-unseen",
            Self::NoWallpaper { .. } => "no-wallpaper",
            Self::Sunk { .. } => "under-wallpaper",
            Self::NoGround { .. } => "no-ground",
        }
    }

    /// The rest of it, for `key=value`.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let mut all = match self {
            Self::MovedByItself { who, .. }
            | Self::CameUpInFront { who, .. }
            | Self::LeftToProgram { who, .. }
            | Self::NotLetIn { who, .. }
            | Self::Nameless { who }
            | Self::Untold { who }
            | Self::NotPutBack { who, .. }
            | Self::MovedMeanwhile { who }
            | Self::Arrived { who, .. }
            | Self::NotMoved {
                stuck: Stuck { who, .. },
                ..
            }
            | Self::LetGo {
                stuck: Stuck { who, .. },
                ..
            }
            | Self::StaysOver {
                stuck: Stuck { who, .. },
            }
            | Self::FocusRefused { who: Some(who), .. } => vec![
                ("win", who.win.0.to_string()),
                ("class", who.class.to_string()),
            ],
            Self::FocusRefused { who: None, .. } => vec![("on", "an empty workspace".into())],
            Self::UnderLate { windows, .. } => {
                vec![("windows", windows.to_string())]
            }
            Self::NoWallpaper { handle, class, .. } => {
                vec![("handle", format!("{handle:#x}")), ("class", class.clone())]
            }
            Self::GivenUp { by, times } => {
                vec![("by", by.clone()), ("times", times.to_string())]
            }
            Self::BehindUnseen { class, stayed_ms } => vec![
                ("class", class.clone()),
                ("stayed_ms", stayed_ms.to_string()),
            ],
            Self::Sunk { tries } => vec![("tries", tries.to_string())],
            Self::NoGround { tries, .. } => vec![("tries", tries.to_string())],
        };
        match self {
            Self::MovedByItself {
                from,
                to,
                settled_ms,
                ..
            } => all.extend([
                ("from", from.clone()),
                ("to", to.clone()),
                ("settled_ms", settled_ms.to_string()),
            ]),
            Self::CameUpInFront { on, settled_ms, .. } => {
                all.extend([("on", on.clone()), ("settled_ms", settled_ms.to_string())]);
            }
            Self::LeftToProgram { at, minimized, .. } => all.extend([
                ("at", spot(at)),
                ("minimized", if *minimized { "yes" } else { "no" }.into()),
            ]),
            Self::NotLetIn { after_ms, .. } => {
                all.push(("after_ms", after_ms.to_string()));
            }
            Self::FocusRefused {
                after_ms,
                key,
                front,
                ..
            } => all.extend([
                ("after_ms", after_ms.to_string()),
                ("key", key.to_string()),
                ("front", front.clone()),
            ]),
            Self::NotMoved { stuck, after_ms } => {
                all.extend(stuck.fields());
                all.push(("after_ms", after_ms.to_string()));
            }
            Self::StaysOver { stuck } => all.extend(stuck.fields()),
            Self::LetGo { stuck, how, by } => {
                let how = match how {
                    How::MovedBack => "moved-back",
                    How::NotThere => "not-there",
                    How::Covered => "covered",
                };
                all.push(("how", how.into()));
                all.extend(stuck.fields());
                if let Some(by) = by {
                    all.push(("by", by.win.0.to_string()));
                    all.push(("by_class", by.class.to_string()));
                }
            }
            Self::Arrived {
                over,
                at,
                after_ms,
                again,
                ..
            } => {
                let how = if *again { "asked-again" } else { "by-itself" };
                all.extend([
                    ("how", how.into()),
                    ("over", over.to_string()),
                    ("at", spot(at)),
                    ("after_ms", after_ms.to_string()),
                ]);
            }
            Self::UnderLate { waiting, .. } => all.push(("waiting", waiting.to_string())),
            Self::NotPutBack { why, left, .. } => {
                let why = match why {
                    Spoiled::Unreadable => "unreadable",
                    Spoiled::Taken => "taken",
                };
                all.extend([("why", why.into()), ("left", format!("{left:#x}"))]);
            }
            Self::NoWallpaper { at, error, .. } => {
                all.extend([("at", spot(at)), ("error", format!("{error:#x}"))]);
            }
            Self::NoGround { error, .. } => all.push(("error", format!("{error:#x}"))),
            Self::Sunk { .. }
            | Self::MovedMeanwhile { .. }
            | Self::GivenUp { .. }
            | Self::Nameless { .. }
            | Self::Untold { .. }
            | Self::BehindUnseen { .. } => {}
        }
        all
    }

    /// Something is wrong when this happens, so it is for the ordinary log as well.
    pub fn is_wrong(&self) -> bool {
        !matches!(
            self,
            Self::MovedByItself { .. }
                | Self::CameUpInFront { .. }
                | Self::LeftToProgram { .. }
                | Self::MovedMeanwhile { .. }
        )
    }
}

impl fmt::Display for Odd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "what={}", self.what())?;
        for (key, value) in self.fields() {
            match value.contains(' ') {
                true => write!(f, " {key}={value:?}")?,
                false => write!(f, " {key}={value}")?,
            }
        }
        Ok(())
    }
}

/// Whether a key of our own was needed to move the focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Key {
    #[default]
    No,
    /// Windows said no to the plain call.
    Refused,
    /// It said yes and moved nothing.
    Unmoved,
}

/// The calls that a request for the focus took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The input that made the request. Never the contents of a command.
    pub trigger: &'static str,
    /// From hearing the pointer move to the first plain call, for a crossing.
    pub pointer_us: Option<u64>,
    /// How long after the request the first plain call was made. Until then it was us.
    pub called_ms: Option<Millis>,
    /// How long nobody was in front meanwhile. Windows has taken the last one away then, and
    /// the next one's program is not done yet.
    pub nobody_ms: Millis,
    /// How long the plain call kept us. None when there was none to make.
    pub call_us: Option<u64>,
    pub key: Key,
    /// How many keys of ours were pressed for it.
    pub keys: usize,
    /// What was in front was told to close.
    pub told: bool,
    /// The call that followed the last of our keys that arrived. None when none has.
    pub insisted: Option<Insisted>,
}

/// The turn that finds the monitors changing, in microseconds. Until it is over nobody hears
/// that they have settled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct First {
    pub turn_us: u64,
    /// Of it, to ask Windows for the monitors.
    pub list_us: u64,
    /// Of it, to look at the windows.
    pub look_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Span {
    /// A request, and what it changed.
    Ask {
        what: &'static str,
        took_us: u64,
        /// Windows with a new place, and with a new level.
        moved: usize,
        restacked: usize,
        /// The monitor that was the active one, for a request that goes by it: a new window opens
        /// there, and a workspace asked for by its number comes there.
        active: Option<Rect>,
        /// What a window that was let in has become.
        let_in: Option<LetIn>,
    },
    /// One batch handed to Windows, one call for each window in it.
    Place {
        calls: usize,
        /// Windows that need moving and are not answering.
        skipped: usize,
        took_us: u64,
    },
    /// A window that was sent somewhere else, from where the last look had it.
    Moved {
        who: Who,
        from: Rect,
        to: Rect,
        /// The request that wants it there; "monitors" or "look" when it is what those showed,
        /// as another window that is gone; or "again" when it is wanted where it was.
        why: &'static str,
    },
    /// The user took a window along with the mouse, and this is said once it is over. Its places in
    /// between, a hundred a second and more, have no lines of their own.
    Carried {
        who: Who,
        took_us: u64,
        places: usize,
        /// The longest from the mouse being elsewhere to the call that took the window there.
        late_us: u64,
        /// The same over all its places.
        mean_us: u64,
    },
    /// The mouse has come onto another monitor with a window in hand, up to where the window was
    /// told its place there. The whole desk is looked at for that, and what else moves is placed.
    Crossed {
        took_us: u64,
        look_us: u64,
        place_us: u64,
    },
    /// From a request until every window was seen where it was wanted.
    Settled {
        after_ms: Millis,
        retried: usize,
        /// Windows that were let be where they are, and are not in place.
        left: usize,
    },
    /// From a request until Windows agreed, or until it was given up.
    Focus {
        /// None for a workspace with nothing on it.
        who: Option<Who>,
        after_ms: Millis,
        agreed: bool,
        asked: Asked,
    },
    /// Windows does not let us touch it.
    GaveUp {
        who: Who,
        why: Reason,
        /// Where it was to be, and where it was.
        asked: Option<Rect>,
        found: Option<Rect>,
    },
    /// It has a size of its own instead of its tile's. Said the first time for each window.
    OwnSize {
        who: Who,
        asked: (i32, i32),
        got: (i32, i32),
    },
    /// Windows does not let us say how its edge is drawn, for this reason of its own.
    NoOutline {
        who: Who,
        error: i32,
    },
    /// Windows on which it was left where they belong, one short call for each. No program
    /// hears of it.
    Kept {
        windows: usize,
        took_us: u64,
    },
    /// See [`Homes`].
    Homes(Homes),
    /// Windows does not let us, for this reason.
    NotKept {
        who: Who,
        error: i32,
    },
    /// A hidden window showed itself, for this long.
    Intruder {
        who: Who,
        above_ms: Millis,
    },
    /// From the first change until the set settled, and until our windows fit it. Of the
    /// latter, how long it took to look, and to do what followed from that. And what our own
    /// windows took of it.
    Monitors {
        count: usize,
        settled_ms: Millis,
        news: News,
        rebuilt_ms: Millis,
        look_us: u64,
        act_us: u64,
        /// All 0 when nobody had to be waited for.
        first: First,
        toll: Toll,
    },
    /// At the first look that has our own windows, and each time it is another.
    Wallpaper(Wallpaper),
    /// Chromium was told to look again, for this many windows.
    Reveal {
        windows: usize,
    },
    /// Windows had put another window in front while a surface of the shell has the keyboard for
    /// itself alone, and it was given back. Many of them are a program that fights.
    GivenBack,
    /// At the end: position calls that nothing led to, which should be none, and how often a
    /// window was given up on that had done the same the time before.
    Sum {
        calls: usize,
        as_before: usize,
    },
    Odd(Odd),
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "win={} class={:?}", self.win.0, self.class)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::No => "no",
            Self::Refused => "refused",
            Self::Unmoved => "unmoved",
        })
    }
}

/// The event's name and its `key=value` fields.
impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ask {
                what,
                took_us,
                moved,
                restacked,
                active,
                let_in,
            } => {
                write!(
                    f,
                    "ask what={what} took_us={took_us} moved={moved} restacked={restacked}"
                )?;
                if let Some(rect) = active {
                    write!(f, " active={}", spot(rect))?;
                }
                let Some(new) = let_in else { return Ok(()) };
                write!(f, " win={} class={}", new.who.win.0, new.who.class)?;
                write!(f, " as={} by={} down={}", new.how, new.by, new.down)?;
                match &new.front {
                    Some(front) => write!(f, " front={front:?}"),
                    None => Ok(()),
                }
            }
            Self::Place {
                calls,
                skipped,
                took_us,
            } => {
                write!(f, "place calls={calls} skipped={skipped} took_us={took_us}")
            }
            Self::Moved { who, from, to, why } => {
                write!(
                    f,
                    "moved {who} from={} to={} why={why}",
                    spot(from),
                    spot(to)
                )
            }
            Self::Carried {
                who,
                took_us,
                places,
                late_us,
                mean_us,
            } => write!(
                f,
                "carried {who} places={places} late_us={late_us} mean_us={mean_us} took_us={took_us}"
            ),
            Self::Crossed {
                took_us,
                look_us,
                place_us,
            } => write!(
                f,
                "crossed took_us={took_us} look_us={look_us} place_us={place_us}"
            ),
            Self::Settled {
                after_ms,
                retried,
                left,
            } => write!(
                f,
                "settled after_ms={after_ms} retried={retried} left={left}"
            ),
            Self::Focus {
                who,
                after_ms,
                agreed,
                asked,
            } => {
                f.write_str("focus")?;
                if let Some(who) = who {
                    write!(f, " {who}")?;
                }
                write!(f, " after_ms={after_ms}")?;
                write!(f, " trigger={}", asked.trigger)?;
                if let Some(us) = asked.pointer_us {
                    write!(f, " pointer_us={us}")?;
                }
                if !agreed {
                    f.write_str(" expired=true")?;
                }
                if let Some(call) = asked.call_us {
                    write!(f, " call_us={call}")?;
                }
                write!(f, " key={}", asked.key)?;
                if asked.keys > 0 {
                    write!(f, " keys={}", asked.keys)?;
                }
                if asked.told {
                    f.write_str(" told=true")?;
                }
                if let Some(insisted) = asked.insisted {
                    let Insisted {
                        waited_us,
                        took_us,
                        agreed,
                    } = insisted;
                    write!(f, " key_us={waited_us} again_us={took_us} agreed={agreed}")?;
                }
                Ok(())
            }
            Self::GaveUp {
                who,
                why,
                asked,
                found,
            } => {
                write!(f, "gave-up {who} why={why:?}")?;
                let places = [("asked", asked), ("found", found)];
                let mut places = places.into_iter();
                places.try_for_each(|(key, rect)| match rect {
                    Some(rect) => write!(f, " {key}={}", spot(rect)),
                    None => Ok(()),
                })
            }
            Self::NoOutline { who, error } => write!(f, "no-outline {who} error={error:#010x}"),
            Self::OwnSize { who, asked, got } => {
                let ((w, h), (wide, high)) = (asked, got);
                write!(f, "own-size {who} asked={w}x{h} found={wide}x{high}")
            }
            Self::Kept { windows, took_us } => {
                write!(f, "kept windows={windows} took_us={took_us}")
            }
            Self::Homes(homes) => {
                let Homes {
                    marked,
                    late,
                    unsteady,
                    ..
                } = homes;
                let (unmarked, on) = (homes.unmarked(), homes.on());
                write!(
                    f,
                    "homes marked={marked} unmarked={unmarked} on={on} late={late} unsteady={unsteady}"
                )
            }
            Self::NotKept { who, error } => write!(f, "not-kept {who} error={error:#010x}"),
            Self::Intruder { who, above_ms } => write!(f, "intruder {who} above_ms={above_ms}"),
            Self::Monitors {
                count,
                settled_ms,
                news,
                rebuilt_ms,
                look_us,
                act_us,
                first,
                toll,
            } => {
                let First {
                    turn_us,
                    list_us,
                    look_us: first_look_us,
                } = first;
                let Toll {
                    cover_us,
                    pictures_us,
                } = toll;
                let News {
                    sets,
                    places,
                    words,
                    quiet_ms,
                } = news;
                write!(
                    f,
                    "monitors count={count} settled_ms={settled_ms} sets={sets} places={places} \
                     words={words} quiet_ms={quiet_ms} rebuilt_ms={rebuilt_ms} \
                     look_us={look_us} act_us={act_us} pictures_us={pictures_us} cover_us={cover_us} \
                     first_us={turn_us} first_list_us={list_us} first_look_us={first_look_us}"
                )
            }
            Self::Wallpaper(paper) => {
                let (shown, plain) = (spots(&paper.shown), spots(&paper.plain));
                let marked = paper.marked;
                write!(f, "wallpaper marked={marked} shown={shown} plain={plain}")
            }
            Self::Reveal { windows } => write!(f, "reveal windows={windows}"),
            Self::GivenBack => f.write_str("given-back"),
            Self::Sum { calls, as_before } => {
                write!(f, "sum calls={calls} as_before={as_before}")
            }
            Self::Odd(odd) => write!(f, "odd {odd}"),
        }
    }
}

/// The sink, if there is one, and the keypress its lines follow from. A clone writes to
/// the same sink.
#[derive(Clone, Default)]
pub struct Profile {
    sink: Option<Arc<Mutex<Box<dyn Sink + Send>>>>,
    pub press: Option<Press>,
}

impl Profile {
    pub fn new(sink: Box<dyn Sink + Send>) -> Self {
        Self {
            sink: Some(Arc::new(Mutex::new(sink))),
            press: None,
        }
    }

    fn sink(&self) -> Option<MutexGuard<'_, Box<dyn Sink + Send>>> {
        let sink = self.sink.as_ref()?;
        Some(sink.lock().unwrap_or_else(|broken| broken.into_inner()))
    }

    /// Without a sink this is the one check there is, and no line is made up.
    pub fn on(&self) -> bool {
        self.sink.is_some()
    }

    /// 0 when nobody is listening.
    pub fn micros(&self) -> u64 {
        self.sink().map_or(0, |mut sink| sink.micros())
    }

    pub fn say(&self, now: Millis, span: impl FnOnce() -> Span) {
        self.say_for(now, self.press, span);
    }

    pub fn say_for(&self, now: Millis, press: Option<Press>, span: impl FnOnce() -> Span) {
        if let Some(mut sink) = self.sink() {
            sink.line(now, press, &span());
        }
    }
}
