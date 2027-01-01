//! The core: the desktop as it should be, from what was asked and what was seen.

use crate::berth::{Berth, Fill, Plate, Spot, Way};
use crate::geom::{Direction, Rect};
use crate::input::{
    Ask, Finding, Focus, Foreground, Input, Layer, Millis, MonitorId, MonitorSeen, Nonsense, Panel,
    Property, Reason, Seen, Sight, Style, Under, WinId, Wish, Wished, WorkspaceId,
};
use crate::profile::{Homes, LetIn, Odd, Spoiled, Who};
use crate::tree::{Old, Pull, Room, Tree};
use crate::typing::{Holder, Typing};
use crate::wanted::{Command, MonitorView, View, Wanted, WindowState, WindowView, WorkspaceView};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// A window waits for the word that lets it in, however long that takes. One that is still
/// without it after this long has been forgotten by somebody, or the start is slow, and the
/// next look says so: [`Odd::NotLetIn`]. Nobody waits for this.
const FORGOTTEN: Millis = 5000;
/// How long Windows has to agree to a focus request. In the probes the slowest change took
/// 100 ms, but on a busy machine nobody can say. When this runs out something is wrong, and
/// that is said. The stand-in has the next chord wait until the focus is there, a second at
/// most, so this is a little less: from the key to our request it was 99 ms at the worst of
/// 164 chords.
pub const FOCUS_WINDOW: Millis = 900;
/// How many of the places that the mouse was put at are known. In a tenth of a second nobody asks
/// for more windows than this.
const PLACES: usize = 8;
/// The time that one program takes the keyboard from a surface for good, and it is not given back.
const TIMES: usize = 3;
/// A window this much over its tile overlaps nothing that matters. Terminals round
/// their size to whole characters.
const SLACK: i32 = 24;
/// So much of a window is its corner.
const CORNER: i32 = 32;
/// How high a title bar is at most, at 96 dpi: Windows' own tall one, and more than any of eleven
/// kinds of window had (tmp-title-1227-115107). Nobody can be asked: Windows has 30 for each and no
/// buttons for a store app, and the terminal calls all of itself one. Better too high than too
/// low, for a button that is not seen as one does nothing.
const TITLE: i32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Full {
    /// The work area.
    Maximized,
    Fullscreen,
    /// The app went fullscreen without being asked, and leaves the same way. It may have
    /// been maximised before, and is again then.
    ByItself {
        maximized: bool,
    },
}

/// A window in the layout: its workspace, whether that is on screen, what it fills, which
/// room its tile has and which monitor it is on.
pub(crate) type Laid = (WorkspaceId, bool, Option<Full>, Option<Rect>, Option<Rect>);

#[derive(Clone, Debug)]
pub(crate) struct Win {
    pub seen: Seen,
    /// Means nothing while the window is unmanaged.
    pub workspace: WorkspaceId,
    pub floating: bool,
    /// It floats, and goes along to whatever workspace its monitor shows.
    pub pinned: bool,
    pub full: Option<Full>,
    /// Where it goes when it floats.
    pub rect: Rect,
    /// `rect` as it was on a monitor that has gone or has another size now, and where that was.
    away: Option<(Rect, Rect)>,
    pub placed: bool,
    /// It was open before Noren was.
    early: bool,
    /// It has only been off the screen, see [`Core::tucked`]: whether it had the keyboard then.
    back: Option<bool>,
    /// It filled its monitor before it had a place of ours: a game, most of the time. So it is its
    /// program's for good, whatever size it takes later, and has no place of ours at all.
    pub theirs: bool,
    /// The rules have run on it. One that was there early can still have to wait.
    let_in: bool,
    /// Another of us has left word on it where it belongs, and it went by that.
    pub kept: bool,
    /// The way to the tile it had there, until it is placed.
    way: Option<(WorkspaceId, Way)>,
    /// The workspace it was given because it stood on that monitor. None when somebody knew
    /// better.
    stood: Option<WorkspaceId>,
    /// When it was first seen, and where. That is for the log.
    since: Millis,
    first: Rect,
    /// The log has it that nobody lets it in.
    left_out: bool,
    /// It floats only because of the workspace it is on.
    aside: bool,
    /// It floats only while Windows moves it for the user, and is a tile again when that is over.
    lifted: bool,
    /// It was asked to close. When one that nobody sees comes to the front for that, nobody
    /// chose it.
    closing: bool,
    denied: bool,
    /// It went down again each time we brought it up. So it stays down until it comes up by itself
    /// or somebody wants it.
    stays_down: bool,
    mark: Option<Reason>,
    /// It would not go where it belongs among the others, so for now it is in no order.
    pub loose_order: bool,
    /// Another number each time it is to be asked again.
    pub round: u64,
    /// The last size it would not take, and the one it took instead.
    took: Option<((i32, i32), (i32, i32))>,
    /// Its place has been asked for, and it has neither been seen there nor refused. So
    /// where it is says nothing yet.
    out: bool,
    /// Where it was to go before that and never was seen. Such a call can still arrive.
    missed: Vec<Rect>,
}

impl Win {
    pub fn managed(&self) -> bool {
        !(self.seen.elevated || self.seen.on_top || self.denied || self.theirs)
    }

    /// It is its program's, and covers all of this monitor now. So is one that had a place of ours
    /// and lies over all others by itself now: League comes as a small window, then fills the
    /// monitor, and then makes itself always on top.
    fn has(&self, monitor: &Monitor) -> bool {
        let theirs = self.theirs || (self.seen.on_top && is_bare(&self.seen));
        let there = theirs && !self.seen.minimized && !self.seen.frozen;
        there && self.seen.rect.covers(&monitor.seen.rect)
    }

    /// Minimised, and it is left so. One that we place comes up again, whoever minimised it, and so
    /// does one that another of us has placed.
    fn down(&self) -> bool {
        let ours = (self.placed || self.kept) && self.managed();
        self.seen.minimized && (!ours || self.stays_down)
    }

    /// Placed, managed and not minimised.
    pub fn up(&self) -> bool {
        self.placed && self.managed() && !self.down()
    }

    fn tiled(&self) -> bool {
        self.placed && self.managed() && !self.floating
    }

    /// The user has it float, or not any more.
    fn float(&mut self, on: bool) {
        self.floating = on;
        self.pinned &= on;
        (self.aside, self.lifted) = (false, false);
        // Asking for a tile is asking to try its size again.
        (self.took, self.mark) = (None, None);
    }

    /// Goes along with what its monitor shows. Not while it fills that by itself, as a video
    /// does, or it would be over every other workspace too.
    fn sticks(&self) -> bool {
        let there = self.managed() && !self.down();
        self.pinned && there && self.full.is_none()
    }

    /// It has answered what was asked of its place, if not with that place.
    fn settled(&mut self) {
        self.out = false;
        self.missed.clear();
    }

    /// The size it takes when it is asked for this one, which it is known to refuse.
    pub fn instead_of(&self, size: (i32, i32)) -> Option<(i32, i32)> {
        let took = self.took.filter(|(asked, _)| *asked == size);
        took.map(|(_, got)| got)
    }

    fn reason(&self) -> Option<Reason> {
        if self.seen.elevated || self.denied {
            Some(Reason::Elevated)
        } else if self.theirs {
            Some(Reason::Theirs)
        } else if self.seen.on_top {
            Some(Reason::AlwaysOnTop)
        } else {
            self.mark
        }
    }
}

/// A monitor that is not there, for a workspace that belongs on it. Whoever comes after us has to
/// know it too, so it is what the marks on its windows say. It can have another name meanwhile:
/// Omarchy's code gives it a number of the monitor that it is a guest on.
#[derive(Clone, Debug)]
struct Home {
    on: Plate,
    name: String,
    /// Not known of one that has not been there since we started.
    monitor: Option<MonitorId>,
}

#[derive(Clone, Debug)]
pub(crate) struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub monitor: MonitorId,
    /// Where it goes back to, when its own monitor is not there.
    home: Option<Home>,
    /// The window that was last given the focus while it was here. Counts for a pinned one,
    /// which has mostly been used on other workspaces.
    last: Option<WinId>,
    pub tree: Tree,
}

#[derive(Clone, Debug)]
pub(crate) struct Monitor {
    pub id: MonitorId,
    pub seen: MonitorSeen,
    pub here: bool,
    pub shown: WorkspaceId,
    /// The one of its own that it showed last, before a guest from a monitor that has gone.
    own: Option<WorkspaceId>,
    pub special: Option<WorkspaceId>,
}

impl Monitor {
    pub fn top(&self) -> WorkspaceId {
        self.special.unwrap_or(self.shown)
    }

    /// For the profile: two alike are told apart by where they are.
    fn spot(&self) -> String {
        let MonitorSeen {
            make, model, rect, ..
        } = &self.seen;
        format!("{make} {model} at {},{}", rect.x, rect.y)
    }
}

/// A focus request Windows has not agreed to yet.
#[derive(Clone, Copy, Debug)]
struct Asked {
    number: u64,
    on: Focus,
    until: Millis,
    /// Made because Windows was about to choose for itself, so its choice may
    /// still arrive after ours and is then overruled once.
    overrule: bool,
    /// Was in front already when this was asked for, though no look had shown it. So
    /// nobody has picked it since.
    behind: Option<WinId>,
    /// Windows has said no at least once.
    refused: bool,
}

/// Where Omarchy keeps what is minimised, for its dock.
const PUT_AWAY: &str = "special:minimized";

pub(crate) fn is_special(name: &str) -> bool {
    name == "special" || name.starts_with("special:")
}

/// Whose word it is that somebody has the keyboard, see [`Core::give`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// The user has named it, or Windows has put it in front.
    Choice,
    /// We have.
    Rule,
    /// Whoever had it has it no longer, and somebody has to be next.
    Loss,
}

/// Who has the keyboard, or is to have it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Keys {
    /// The window that has the focus, or the empty desk when there is none.
    #[default]
    Active,
    /// A surface of the shell, by Windows' number for it. The active window is beneath.
    Panel(u64),
    /// Nobody, whichever window has the focus.
    Nobody,
}

/// A chord can leave the unlisted foreground it was pressed in, once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Away {
    #[default]
    Here,
    Elsewhere,
    Leaving,
    Told,
}

/// The panel can outlast the focus request. It can also restore the same
/// hidden window twice, on either side of the requested window getting focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelReturn {
    First,
    Again(WinId),
}

#[derive(Clone, Debug, Default)]
pub struct Core {
    pub(crate) windows: BTreeMap<WinId, Win>,
    pub(crate) workspaces: Vec<Workspace>,
    /// Every monitor there ever was. Those that are gone keep their number.
    pub(crate) monitors: Vec<Monitor>,
    here: Option<MonitorId>,
    focus: Option<WinId>,
    /// When there is no active window: the workspace on which there came to be none.
    without: Option<WorkspaceId>,
    /// Most recently focused first.
    history: Vec<WinId>,
    /// Windows that float or are fullscreen, top first.
    pub(crate) stack: Vec<WinId>,
    /// All windows as Windows has them, top first.
    seen: Vec<WinId>,
    foreground: Foreground,
    /// See [`Sight::popup_of`].
    popup_of: Option<WinId>,
    /// Somebody else has come to the front since that look.
    stranger: bool,
    /// The last that was in front. Nobody does not count: that is so for a moment on the
    /// way from one to the next.
    last: Foreground,
    /// The last look said nothing of who is in front. See [`Input::Seen`].
    old: bool,
    /// That one closed, or the monitors changed, and nobody has been in front since. So
    /// nobody chose what comes next.
    unchosen: bool,
    /// Windows that were on another of Windows' own desktops can be seen again, and nobody has
    /// been in front since. Not the same as `unchosen`: a window in front now can be the one
    /// the user picked in the taskbar to get here.
    returned: bool,
    asked: Option<Asked>,
    /// How many there have been.
    asks: u64,
    /// See [`Input::Behind`]. For the next request.
    behind: Option<WinId>,
    /// Requests a newer one replaced. Windows may still act on them.
    replaced: Vec<Asked>,
    /// The surfaces of the shell that want the keyboard, as they were last seen.
    panels: Vec<Panel>,
    /// Which one of all of them it was, by Windows' number for it: the first, the second. Its
    /// wishes have numbers of the shell's, and some have none. Of those that want all of the
    /// keyboard the one that came last goes first.
    came: BTreeMap<u64, u64>,
    /// How many there have been.
    surfaces: u64,
    keys: Keys,
    /// The active window when a surface took the keyboard. See [`Holder`](crate::Holder).
    before: Option<WinId>,
    /// Somebody had a window come to the top since then.
    raised: bool,
    /// Windows' own is in front, Start or what asks for an administrator. That goes away by
    /// itself, and until then nothing of ours takes its place but by the user's word. A key of ours
    /// ends this: [`Ask::Leave`].
    away: Away,
    panel_return: Option<PanelReturn>,
    /// The window in front that is not listed, and whether it has been in sight since it came.
    unlisted: Option<(u64, bool)>,
    /// The wishes that nothing came of. These stop nobody.
    refused: BTreeSet<Wished>,
    /// From whom the keyboard was taken and by which program, each time.
    taken: Vec<(Focus, Arc<str>)>,
    /// A window in front that takes no input, and whose dialog was asked for instead.
    led: Option<WinId>,
    pub(crate) style: Style,
    pub(crate) gaps: BTreeMap<String, crate::Gaps>,
    pub(crate) painting: BTreeSet<String>,
    /// Where the mouse was when it last moved, and what lies there since.
    pointer: Option<Under>,
    /// Only pointer reports count. A look can see a move before its report,
    /// and Start keeps `pointer` at the place it had before the menu. When nobody knew where it
    /// was, as after a monitor change, it is where the look found it, whatever we had put before.
    last_report: Option<(i32, i32)>,
    /// What lies under it, also while that changes nothing, as with Start open.
    lies: Option<Under>,
    /// The window whose title bar a button of the mouse last went down on. What it does then is
    /// what its user does.
    pressed: Option<WinId>,
    /// Where the user has pressed to take up what lies there, until we know what that is.
    reach: Option<Reach>,
    carried: Option<Carried>,
    /// Where it is to go, when Windows has agreed to give this the keyboard.
    jump: Option<Focus>,
    /// Where we have put it since a hand moved it, the newest last.
    put: VecDeque<(i32, i32)>,
    pub(crate) wanted: Wanted,
    /// The room each tile has in the layout. A window that insists on another size than
    /// that is not as `wanted` has it.
    pub(crate) rooms: BTreeMap<WinId, Rect>,
    /// The layout as it was last arranged.
    pub(crate) laid: BTreeMap<WinId, Laid>,
    /// The first look at the windows has been taken.
    started: bool,
    /// The config's look has come. Until then nothing of ours is on screen, as a monitor
    /// may turn out to be switched off.
    begun: bool,
    /// The keyboard has been seen to since. See [`Core::take_up`].
    taken_up: bool,
    /// The monitors have changed since our start and before anything had its place. Windows puts
    /// the windows back by and by after that, so where one stands is nobody's choice.
    unsteady: bool,
    /// See [`crate::Span::Homes`].
    homes: Option<Homes>,
    /// To be said.
    odd: Vec<Odd>,
    /// See [`crate::Span::GivenBack`].
    gave_back: bool,
    /// When the monitors last settled.
    settled_at: Millis,
    /// Windows that have come up after Windows had minimised them, until the next change
    /// of who is in front. See [`Core::follow`].
    came_up: BTreeSet<WinId>,
    /// Dialogs that are hidden and not closed. Windows takes them off the screen with their window
    /// when that is minimised. They come back with it, and nobody has opened them then.
    tucked: BTreeMap<WinId, Tucked>,
    /// The monitors are changing, or there are none.
    shaken: bool,
    /// There are none. What they last showed stays as it was until there is one again.
    dark: bool,
    /// They have settled, and the windows have not been looked at since.
    jolted: bool,
    next_workspace: u32,
}

#[derive(Clone, Copy, Debug)]
struct Reach {
    at: (i32, i32),
    button: Option<u64>,
    resize: bool,
}

/// A window that the user has taken up with the mouse and has not put down.
#[derive(Clone, Copy, Debug)]
struct Carried {
    win: WinId,
    button: Option<u64>,
    /// For sizing, the original rectangle. The corner stays the one picked at the press.
    resize: Option<Rect>,
    /// How big it is and where in it the mouse is, on a monitor with this many dots an inch.
    size: (i32, i32),
    grip: (i32, i32),
    dpi: u32,
    /// It was a tile, and is one again when it is put down.
    tile: bool,
}

impl Carried {
    /// Where it is with the mouse there, on a monitor with so many dots.
    fn at(&self, (x, y): (i32, i32), dpi: u32) -> Rect {
        let scaled = |n: i32| (i64::from(n) * i64::from(dpi) / i64::from(self.dpi.max(1))) as i32;
        Rect {
            x: x - scaled(self.grip.0),
            y: y - scaled(self.grip.1),
            w: scaled(self.size.0),
            h: scaled(self.size.1),
        }
    }
}

/// A dialog that is hidden, by Windows or by its own program. Nothing tells which it was, and
/// how many looks there are until it is back depends on how busy the machine is.
#[derive(Clone, Copy, Debug)]
struct Tucked {
    owner: WinId,
    /// Its window has been minimised since.
    minimized: bool,
    /// Of the two it was the one that had the keyboard last.
    had: bool,
}

impl Core {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one thing in. The commands are to be carried out once, in order,
    /// after the windows have been placed. Only a request can be an error.
    pub fn apply(&mut self, now: Millis, input: Input) -> Result<Vec<Command>, Nonsense> {
        let mut out = Vec::new();
        let done = match input {
            Input::Ask(ask) => {
                self.panel_return = None;
                let (asks, behind) = (self.asks, self.behind.take());
                let done = self.ask(now, ask, &mut out);
                if let Some(asked) = self.asked.as_mut().filter(|a| a.number > asks) {
                    asked.behind = behind;
                }
                done
            }
            Input::Seen { sight, old } => {
                self.look(now, sight, old, &mut out);
                Ok(())
            }
            Input::Berths(left) => {
                self.put_back(left);
                Ok(())
            }
            Input::Changing => {
                self.shaken = true;
                Ok(())
            }
            Input::Monitors(set) => {
                self.unsteady |= self.changes(&set) && !self.windows.values().any(|w| w.placed);
                self.set_monitors(now, set, &mut out);
                Ok(())
            }
            Input::Pointer(under) => {
                self.point(now, under, &mut out);
                Ok(())
            }
            Input::Pressed(under) => {
                self.panel_return = None;
                // A menu says nothing: the window that it belongs to does what is chosen there. Nor
                // does the press that takes a window up, whichever we hear of first.
                let takes_up = self.reach.is_some() || self.carried.is_some();
                if !under.other && !takes_up {
                    self.pressed = self.title_under(under);
                }
                Ok(())
            }
            Input::Found(finding) => {
                self.learn(finding);
                Ok(())
            }
            Input::Front(win) => {
                self.face(now, win, &mut out);
                Ok(())
            }
            Input::Behind(win) => {
                self.behind = win;
                self.stranger |= win.is_some();
                Ok(())
            }
            Input::Stranger => {
                self.stranger = true;
                Ok(())
            }
            Input::Refused(number) => {
                let asked = self.asked.as_mut().filter(|asked| asked.number == number);
                asked.into_iter().for_each(|asked| asked.refused = true);
                Ok(())
            }
        };
        self.take_up(now, &mut out);
        self.take_pinned();
        self.drop_empty();
        self.arrange();
        done.map(|()| out)
    }

    pub fn wanted(&self) -> &Wanted {
        &self.wanted
    }

    /// When the core next has something to do though nothing happens.
    pub fn next_due(&self) -> Option<Millis> {
        self.asked.map(|asked| asked.until)
    }

    /// The windows have been looked at.
    pub(crate) fn has_started(&self) -> bool {
        self.started
    }

    /// Nothing is known yet of what is wanted, and nothing has been placed.
    pub(crate) fn holds_still(&self) -> bool {
        !self.begun && self.windows.values().all(|w| !w.placed)
    }

    /// What there is to say since this was last asked.
    pub(crate) fn odd(&mut self) -> Vec<Odd> {
        std::mem::take(&mut self.odd)
    }

    /// Whether that has happened since this was last asked.
    pub(crate) fn gave_back(&mut self) -> bool {
        std::mem::take(&mut self.gave_back)
    }

    /// What the start found, once, when that is known.
    pub(crate) fn homes(&mut self) -> Option<Homes> {
        self.homes.take()
    }

    fn who(&self, win: WinId) -> Who {
        let class = self.class(win);
        Who { win, class }
    }

    /// The focus request that is still open.
    pub fn awaiting(&self) -> Option<Focus> {
        self.asked.map(|asked| asked.on)
    }

    pub(crate) fn behind(&self) -> Option<WinId> {
        self.behind
    }

    /// The user is in something that is no window here.
    pub fn is_elsewhere(&self, window: u64) -> bool {
        self.away == Away::Elsewhere && self.foreground == Foreground::Other(window)
    }

    /// Such a thing is still in front, and he has left it.
    pub(crate) fn leaving(&self) -> Option<u64> {
        match self.foreground {
            Foreground::Other(window) if self.away == Away::Leaving => Some(window),
            _ => None,
        }
    }

    pub(crate) fn dismissed(&mut self, told: bool) {
        self.away = if told { Away::Told } else { Away::Elsewhere };
        self.panel_return = told.then_some(PanelReturn::First);
    }

    pub(crate) fn waiting_for_panel(&self) -> bool {
        self.away == Away::Told
    }

    pub(crate) fn chord(&mut self) {
        self.panel_return = None;
    }

    /// Somebody has come to the front, and there was no look since.
    pub(crate) fn is_unclear(&self) -> bool {
        self.behind.is_some() || self.stranger
    }

    /// Its number.
    pub(crate) fn request(&self) -> Option<u64> {
        self.asked.map(|asked| asked.number)
    }

    /// What it asks for, as long as it may still come about. The step that ends it can be a
    /// little late.
    pub fn coming(&self, now: Millis) -> Option<Focus> {
        let asked = self.asked.filter(|asked| now < asked.until);
        asked.map(|asked| asked.on)
    }

    /// Who gets what is typed. It is on its way to somebody else when Windows has another one in
    /// front than who is to have it.
    pub fn typing(&self) -> Typing {
        let front = match self.foreground {
            Foreground::Nobody => self.last,
            front => front,
        };
        let on = match front {
            Foreground::Known(on) => Some(on),
            Foreground::Other(_) => self.popup_of.map(Focus::Win),
            Foreground::Nobody | Foreground::Desktop => None,
        };
        let on = on.filter(|on| !self.stranger && self.holder() == Some(*on));
        let window = match on {
            Some(Focus::Win(win)) => self.windows.get(&win).filter(|w| {
                // One that has just left the screen can keep the keyboard for a moment. One that is
                // not ours to hide is on screen whatever workspace is shown.
                !w.seen.minimized && (!w.managed() || self.visible(w.workspace))
            }),
            _ => None,
        };
        let surface = match on {
            Some(Focus::Panel(wished)) => Some(wished.handle),
            _ => None,
        };
        let refused = |asked: Asked| asked.refused && matches!(asked.on, Focus::Panel(_));
        Typing {
            window: window.map(|w| w.seen.handle).or(surface).unwrap_or(0),
            alone: surface.is_some() && self.keeps_the_keys(),
            refused: self.asked.is_some_and(refused),
            count: 0,
        }
    }

    /// Whether that is a surface of the shell, and who was the active one before it.
    pub(crate) fn beneath(&self, typing: Typing) -> Holder {
        Holder {
            typing,
            surface: self.panels.iter().any(|p| p.handle == typing.window),
            before: self.before.and_then(|win| self.handle(win)).unwrap_or(0),
        }
    }

    /// What had the foreground when last seen.
    pub fn foreground(&self) -> Foreground {
        self.foreground
    }

    /// The monitors are changing or gone, so there is nothing to put right.
    pub fn shaken(&self) -> bool {
        self.shaken
    }

    /// Every listed window, as it was last seen.
    pub fn listed(&self) -> impl Iterator<Item = &Seen> {
        self.windows.values().map(|w| &w.seen)
    }

    /// Whose empty desk was clicked at this point, if none of our windows has the keyboard. With
    /// one that has, a click beside it changes nothing, as on Hyprland. Without, it is the user's
    /// way out of an administrator's window, over which we hear no chord, and of a menu.
    pub fn clicked(&self, x: i32, y: i32) -> Option<MonitorId> {
        let reach = |win: &WinId| !self.is_out_of_reach(*win);
        let held = match &self.foreground {
            Foreground::Known(Focus::Win(win)) => reach(win),
            Foreground::Known(Focus::Empty(_) | Focus::Panel(_)) => true,
            Foreground::Nobody | Foreground::Desktop | Foreground::Other(_) => false,
        };
        let mut there = self.monitors.iter().filter(|m| m.here && !held);
        there.find(|m| m.seen.rect.contains(x, y)).map(|m| m.id)
    }

    /// An administrator's window. Windows lets us take the keyboard from it no more, and we
    /// hear no chord while it has it. So that is for the user to give, never for us.
    fn is_out_of_reach(&self, win: WinId) -> bool {
        self.windows.get(&win).is_some_and(|w| w.seen.elevated)
    }

    /// It asks not to be activated, and the user has not given it the keyboard. So nobody else
    /// does either: a click on it, Alt+Tab and a chord that names it are his word.
    fn is_shy(&self, win: WinId) -> bool {
        let asks = self.windows.get(&win).is_some_and(|w| w.seen.no_activate);
        asks && self.focus != Some(win)
    }

    /// How the monitors begin that are to be left out. For [`Settling::disable`](crate::Settling::disable).
    pub fn disabled(&self) -> &[String] {
        &self.style.disabled
    }

    /// What this window is now, and what about it says so, for the log.
    pub fn let_in(&self, win: WinId) -> Option<LetIn> {
        let w = self.windows.get(&win)?;
        let (how, by) = match w.reason() {
            Some(Reason::Elevated) => ("not-ours", "administrator"),
            Some(Reason::AlwaysOnTop) => ("not-ours", "always-on-top"),
            Some(Reason::Fights | Reason::RefusesSize) => ("not-ours", "fights"),
            Some(Reason::Theirs) => ("not-ours", "fills-the-screen"),
            None if w.full.is_some() => ("full", "size"),
            None if !w.floating => ("tile", "default"),
            None if w.aside => ("float", "workspace"),
            None if w.seen.owner.is_some() => ("float", "owner"),
            None if w.seen.modal => ("float", "dialog"),
            None if w.seen.fixed => ("float", "frame"),
            None => ("float", "rule"),
        };
        Some(LetIn {
            who: self.who(win),
            how,
            by,
            down: w.seen.minimized,
            front: None,
        })
    }

    /// Why something about a window is left alone, if it is.
    pub fn reason(&self, win: WinId) -> Option<Reason> {
        let w = self.windows.get(&win)?;
        let refuses = || {
            let room = self.room_of(win)?.size();
            let got = w.instead_of(room)?;
            let over = got.0 > room.0 + SLACK || got.1 > room.1 + SLACK;
            over.then_some(Reason::RefusesSize)
        };
        match w.reason() {
            Some(Reason::AlwaysOnTop) if self.has_one(w) => Some(Reason::Theirs),
            reason => reason.or_else(refuses),
        }
    }

    /// The number Windows has for it.
    pub fn handle(&self, win: WinId) -> Option<u64> {
        self.windows.get(&win).map(|w| w.seen.handle)
    }

    pub fn class(&self, win: WinId) -> Arc<str> {
        let window = self.windows.get(&win);
        window.map_or_else(|| "".into(), |w| w.seen.class.clone())
    }

    /// Where it was asked to be, and where it is.
    pub fn whereabouts(&self, win: WinId) -> (Option<Rect>, Option<Rect>) {
        let window = self.windows.get(&win);
        let asked = self.wanted.rects.get(&win).copied();
        (asked, window.map(|w| w.seen.rect))
    }

    /// The active monitor.
    pub fn here(&self) -> Option<MonitorId> {
        self.here
    }

    pub fn place_of(&self, monitor: MonitorId) -> Option<Rect> {
        self.monitor(monitor).map(|m| m.seen.rect)
    }

    pub fn view(&self) -> View {
        let name = |id| self.find(id).map_or("", |ws| &ws.name).to_owned();
        // Nobody hears of them before the first look. It has them show other workspaces, and whoever
        // hears of them gives those their numbers.
        let told = self.started && !self.dark;
        let here = self.monitors.iter().filter(|m| m.here && told);
        let monitors = here.map(|m| MonitorView {
            id: m.id,
            device: m.seen.device.clone(),
            rect: m.seen.rect,
            work: m.seen.work,
            dpi: m.seen.dpi,
            displayed: name(m.shown),
            special: m.special.map(name),
        });
        let workspaces = self.workspaces.iter().map(|ws| WorkspaceView {
            id: ws.id,
            name: ws.name.clone(),
            monitor: ws.monitor,
        });
        let windows = self.windows.values().map(|w| {
            let win = w.seen.win;
            // One we do not manage is on every workspace of its monitor.
            let workspace = if w.managed() {
                w.workspace
            } else {
                self.monitor_at(&w.seen.rect)
                    .map_or(w.workspace, |m| m.shown)
            };
            let state = if w.down() {
                WindowState::Minimized
            } else if let Some(full) = w.full {
                match full {
                    Full::Maximized => WindowState::Maximized,
                    Full::Fullscreen | Full::ByItself { .. } => WindowState::Fullscreen,
                }
            } else if self.has_one(w) {
                WindowState::Fullscreen
            } else if w.floating || !w.managed() {
                WindowState::Floating
            } else {
                WindowState::Tiled
            };
            let resting = if w.placed || !w.floating {
                w.seen.rect
            } else {
                w.rect
            };
            WindowView {
                win,
                handle: w.seen.handle,
                process: w.seen.process,
                class: w.seen.class.clone(),
                title: w.seen.title.clone(),
                workspace: name(workspace),
                rect: self.asked_to(w).unwrap_or(resting),
                state,
                floats: w.managed() && w.floating,
                modal: w.seen.modal,
                pinned: w.pinned,
                placed: w.placed,
                kept: w.kept,
                unmanaged: self.reason(win),
            }
        });
        let mut history: Vec<WinId> = Vec::new();
        for win in self
            .history
            .iter()
            .chain(&self.stack)
            .chain(self.windows.keys())
        {
            if self.windows.contains_key(win) && !history.contains(win) {
                history.push(*win);
            }
        }
        View {
            history,
            monitors: monitors.collect(),
            workspaces: workspaces.collect(),
            windows: windows.collect(),
            focused_window: self.focus.filter(|win| !self.is_frozen(*win)),
            focused_monitor: self.here,
            keys_elsewhere: self.keys != Keys::Active,
            keys_kept: self.keeps_the_keys(),
            refused: self.refused.iter().copied().collect(),
        }
    }

    // Finding things -------------------------------------------------------

    pub(crate) fn find(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|ws| ws.id == id)
    }

    fn named(&self, name: &str) -> Option<&Workspace> {
        self.workspaces.iter().find(|ws| ws.name == name)
    }

    fn tree(&mut self, id: WorkspaceId) -> Option<&mut Tree> {
        let mut all = self.workspaces.iter_mut();
        all.find(|ws| ws.id == id).map(|ws| &mut ws.tree)
    }

    pub(crate) fn monitor(&self, id: MonitorId) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.id == id)
    }

    fn monitor_mut(&mut self, id: MonitorId) -> Option<&mut Monitor> {
        self.monitors.iter_mut().find(|m| m.id == id)
    }

    pub(crate) fn monitor_of(&self, ws: WorkspaceId) -> Option<&Monitor> {
        self.find(ws).and_then(|ws| self.monitor(ws.monitor))
    }

    /// Whether it has any monitor to itself.
    fn has_one(&self, w: &Win) -> bool {
        self.monitors.iter().any(|m| m.here && w.has(m))
    }

    /// The program's own window that covers this monitor. While there is one, nothing of ours is
    /// moved, raised, drawn or made there: a game that has the room change under it makes itself
    /// small, and has lost the keyboard then.
    fn tenant(&self, on: &Monitor) -> Option<&Win> {
        let mut all = self.seen.iter().filter_map(|win| self.windows.get(win));
        all.find(|w| w.has(on))
    }

    /// The program that has the monitor of this window to itself. One that was sent there lies
    /// beneath it, and nobody is to type into a window that he does not see. One that the user names
    /// comes up over it.
    fn game_over(&self, win: WinId) -> Option<WinId> {
        let w = self.windows.get(&win).filter(|w| w.managed())?;
        let tenant = self.tenant(self.monitor_of(w.workspace)?)?;
        Some(tenant.seen.win)
    }

    pub(crate) fn is_let(&self, on: &Monitor) -> bool {
        self.tenant(on).is_some()
    }

    /// Whether a program has any monitor to itself.
    pub fn lets_one(&self) -> bool {
        self.monitors.iter().any(|m| m.here && self.is_let(m))
    }

    /// The monitor a rectangle is on: where its centre is, or the nearest.
    pub(crate) fn monitor_at(&self, rect: &Rect) -> Option<&Monitor> {
        let (x, y) = rect.center();
        let away = |m: &&Monitor| {
            let r = m.seen.rect;
            let dx = i64::from((r.x - x).max(x - r.right() + 1).max(0));
            let dy = i64::from((r.y - y).max(y - r.bottom() + 1).max(0));
            dx * dx + dy * dy
        };
        self.monitors.iter().filter(|m| m.here).min_by_key(away)
    }

    /// The workspace is on screen, beneath a special one or not.
    pub(crate) fn visible(&self, ws: WorkspaceId) -> bool {
        self.monitor_of(ws)
            .is_some_and(|m| m.here && (m.shown == ws || m.special == Some(ws)))
    }

    /// It is on screen with nothing over it.
    fn is_top(&self, ws: WorkspaceId) -> bool {
        self.monitor_of(ws).is_some_and(|m| m.here && m.top() == ws)
    }

    fn is_open_special(&self, ws: WorkspaceId) -> bool {
        self.monitor_of(ws).is_some_and(|m| m.special == Some(ws))
    }

    /// The top workspace of the monitor in use.
    fn top_here(&self) -> Option<WorkspaceId> {
        self.here.and_then(|m| self.monitor(m)).map(Monitor::top)
    }

    fn is_up(&self, win: WinId) -> bool {
        self.windows.get(&win).is_some_and(Win::up)
    }

    pub(crate) fn is_frozen(&self, win: WinId) -> bool {
        self.windows.get(&win).is_some_and(|w| w.seen.frozen)
    }

    fn can_focus(&self, win: WinId, ws: WorkspaceId) -> bool {
        let window = self.windows.get(&win);
        let window = window.filter(|w| !w.seen.frozen);
        window.is_some_and(|w| w.up() && w.workspace == ws)
    }

    /// The open dialog that keeps a window from taking input, or the window.
    fn with_dialog(&self, mut win: WinId) -> WinId {
        let mut passed = BTreeSet::new();
        while passed.insert(win) {
            let dialog = self.windows.get(&win).and_then(|w| w.seen.waits_for);
            let dialog = dialog.and_then(|dialog| self.windows.get(&dialog));
            let dialog = dialog.filter(|w| w.placed);
            win = dialog.map_or(win, |w| w.seen.win);
        }
        win
    }

    /// The same, or None when the dialog is out of sight, on another workspace than the
    /// window. Then nothing typed would go anywhere the user can see.
    fn dialog_in_sight(&self, win: WinId) -> Option<WinId> {
        let w = self.windows.get(&self.with_dialog(win))?;
        let hidden = w.seen.win != win && w.managed() && !self.is_top(w.workspace);
        (!hidden).then_some(w.seen.win)
    }

    /// What gets focus on a workspace: what had it last, or anything there. A pinned window that
    /// has it keeps it. Another one has only come along, unless it was the last one there.
    fn best(&self, ws: WorkspaceId) -> Option<Focus> {
        let space = self.find(ws)?;
        if let Some(w) = self.monitor_of(ws).and_then(|m| self.tenant(m)) {
            // Whatever else is there, nobody sees it. No rule sends this one anywhere, so it need
            // not have been let in.
            return Some(Focus::Win(w.seen.win));
        }
        let tiles = space.tree.leaves();
        let all = self.history.iter().chain(&self.stack).chain(&tiles);
        let on = |at| move |win: &&WinId| self.can_focus(**win, at) && !self.is_shy(**win);
        let rank = |win: &&WinId| match Some(**win) {
            _ if !self.windows[win].pinned => 1,
            win if win == self.focus => 0,
            win if win == space.last => 1,
            _ => 2,
        };
        let mut all: Vec<&WinId> = all.filter(on(ws)).collect();
        all.sort_by_key(rank);
        if let Some(monitor) = self.monitor_of(ws).filter(|m| m.special == Some(ws)) {
            // With nothing in it the one in sight over it has the keyboard.
            let shown = self.history.iter().filter(on(monitor.shown));
            all.extend(shown.filter(|win| self.windows[win].pinned));
        }
        Some(
            match all.into_iter().find_map(|win| self.dialog_in_sight(*win)) {
                Some(win) => Focus::Win(win),
                None => Focus::Empty(space.monitor),
            },
        )
    }

    /// A window with its owner and every dialog of either.
    fn family(&self, win: WinId) -> Vec<WinId> {
        let mut family = vec![win];
        let mut at = 0;
        while let Some(member) = family.get(at).copied() {
            let owner = self.windows.get(&member).and_then(|w| w.seen.owner);
            let owned = self.windows.values();
            let owned = owned.filter(|w| w.seen.owner == Some(member));
            for relative in owned.map(|w| w.seen.win).chain(owner) {
                let known = self.windows.get(&relative).is_some_and(Win::managed);
                if known && !family.contains(&relative) {
                    family.push(relative);
                }
            }
            at += 1;
        }
        family
    }

    /// How recently a window was used: 0 for the last one.
    pub(crate) fn used(&self, win: WinId) -> usize {
        let at = self.history.iter().position(|other| *other == win);
        at.unwrap_or(usize::MAX)
    }

    /// The room a tile has in the layout, whatever size its window insists on. None for a
    /// window that is no tile now.
    fn room_of(&self, win: WinId) -> Option<Rect> {
        let tile = |w: &&Win| w.tiled() && w.full.is_none();
        self.windows.get(&win).filter(tile)?;
        self.rooms.get(&win).copied()
    }

    /// Where a window is, or is about to be.
    fn rect_of(&self, win: WinId) -> Option<Rect> {
        let w = self.windows.get(&win)?;
        Some(self.asked_to(w).unwrap_or(w.seen.rect))
    }

    /// Where it is or will be in a moment. None for one that does not go there.
    fn asked_to(&self, w: &Win) -> Option<Rect> {
        let goes = w.mark != Some(Reason::Fights);
        let wanted = self.wanted.rects.get(&w.seen.win);
        wanted.copied().filter(|_| goes)
    }

    /// If it was given up on it is asked again. One that goes its own way costs a few calls
    /// each time, and one that could not at the time gets there. So that is only when
    /// somebody acts on this window or the layout has another place for it.
    pub(crate) fn ask_again(&mut self, win: WinId) {
        if let Some(w) = self.windows.get_mut(&win) {
            w.round += 1;
            (w.loose_order, w.stays_down) = (false, false);
            w.mark = w.mark.filter(|mark| *mark != Reason::Fights);
        }
    }

    /// Where a window is among the others when somebody goes from one to the next. One
    /// that reaches over its neighbour is still beside it.
    fn spot_of(&self, win: WinId) -> Option<Rect> {
        self.room_of(win).or_else(|| self.rect_of(win))
    }

    /// The nearest window on that side, the most recently focused when several are
    /// as near.
    fn neighbour(
        &self,
        from: &Rect,
        direction: Direction,
        fits: impl Fn(&Win) -> bool,
    ) -> Option<WinId> {
        let near = self.windows.values().filter(|w| !w.seen.frozen);
        let near = near.filter(|w| w.up() && fits(w));
        let near = near.filter_map(|w| {
            let rect = self.spot_of(w.seen.win)?;
            let distance = direction.distance(from, &rect)?;
            direction
                .faces(from, &rect)
                .then_some((distance, self.used(w.seen.win), w.seen.win))
        });
        near.min().map(|(_, _, win)| win)
    }

    /// Where the focus goes in a direction: from a tile to a tile and from a floating window to a
    /// floating one, or else to the next monitor. With no monitor there it goes round, to the
    /// window at the other end.
    fn toward(&self, direction: Direction) -> Option<Focus> {
        let here = self.monitor(self.here?)?;
        let focused = self.focus.and_then(|win| self.windows.get(&win));
        let focused = focused.filter(|w| !w.managed() || self.is_top(w.workspace));
        let from = focused.and_then(|w| self.spot_of(w.seen.win));
        let from = from.unwrap_or(here.seen.rect);
        let kind = focused.map(Win::tiled);
        let reach = |w: &Win| {
            Some(w.seen.win) != self.focus
                && kind.is_none_or(|kind| w.full.is_some() || w.tiled() == kind)
                && match here.special {
                    // An open special workspace keeps the focus to itself.
                    Some(special) => w.workspace == special,
                    None => self.is_top(w.workspace),
                }
        };
        if let Some(win) = self.neighbour(&from, direction, reach) {
            return self.dialog_in_sight(win).map(Focus::Win);
        }
        if here.special.is_some() {
            return None;
        }
        let beyond = self.monitors.iter().filter(|m| m.here && m.id != here.id);
        let beyond = beyond.filter_map(|m| {
            let distance = direction.distance(&here.seen.rect, &m.seen.rect)?;
            let faces = direction.faces(&here.seen.rect, &m.seen.rect);
            Some((!faces, distance, m.id, m.top()))
        });
        if let Some((_, _, _, top)) = beyond.min() {
            return self.best(top);
        }
        kind?;
        let end = here.seen.rect.end(direction);
        let there = |w: &Win| reach(w) && w.workspace == here.top();
        let win = self.neighbour(&end, direction, there)?;
        self.dialog_in_sight(win).map(Focus::Win)
    }

    // Keeping things straight ----------------------------------------------

    /// Puts a window in the tree or the stack it belongs in, and out of the others.
    fn sort(&mut self, win: WinId) {
        let Some(w) = self.windows.get(&win) else {
            return;
        };
        let (tiled, ws) = (w.tiled(), w.workspace);
        let stacked = w.managed() && (w.floating || w.full.is_some());
        let in_tree = self.find(ws).is_some_and(|ws| ws.tree.contains(win));
        if tiled && !in_tree {
            self.insert(win, ws);
        } else if !tiled
            && in_tree
            && let Some(tree) = self.tree(ws)
        {
            tree.remove(win);
        }
        if !stacked {
            self.stack.retain(|other| *other != win);
        } else if !self.stack.contains(&win) {
            self.stack.insert(0, win);
        }
    }

    /// As on Hyprland it splits the tile that is the active window, and where that is none, or the
    /// active window is the one that comes, the tile nearest to the mouse. Until anybody knows where
    /// the mouse is, that is the one focused last.
    fn insert(&mut self, win: WinId, ws: WorkspaceId) {
        let Some(space) = self.find(ws) else { return };
        let tiles = self.shares(space);
        let slot = |win: &WinId| tiles.iter().find(|(tile, _)| tile == win);
        let active = self.focus.as_ref().filter(|active| **active != win);
        let near = || self.nearest_tile(space, self.pointer?.at);
        let beside = active.and_then(slot).copied().or_else(near);
        let beside = beside.or_else(|| self.history.iter().find_map(slot).copied());
        self.split(win, ws, beside.or(tiles.last().copied()), false);
    }

    /// One that the user puts down splits the tile nearest to the mouse, and has the half in which
    /// the mouse is.
    fn insert_at(&mut self, win: WinId, ws: WorkspaceId, (x, y): (i32, i32)) {
        let Some(space) = self.find(ws) else { return };
        let near = self.tile_around(space, (x, y));
        let near = near.or_else(|| self.nearest_tile(space, (x, y)));
        let first = near.is_some_and(|(_, rect)| {
            let middle = rect.center();
            match rect.w > rect.h {
                true => x < middle.0,
                false => y < middle.1,
            }
        });
        self.split(win, ws, near, first);
    }

    /// The tile that this lies in, or in the half of a gap that is next to it. Right in the middle of
    /// a gap it is the second of the two. Hyprland has it so for the mouse button, and the first of
    /// them for a window that opens.
    fn tile_around(&self, space: &Workspace, (x, y): (i32, i32)) -> Option<(WinId, Rect)> {
        let half = self.area(space).1 / 2;
        let mut tiles = self.shares(space).into_iter();
        tiles.find(|(_, rect)| {
            let (w, h) = (rect.w + 2 * half, rect.h + 2 * half);
            Rect::new(rect.x - half, rect.y - half, w, h).contains(x, y)
        })
    }

    /// Right in the middle of a gap it is the first of the two.
    fn nearest_tile(&self, space: &Workspace, (x, y): (i32, i32)) -> Option<(WinId, Rect)> {
        let tiles = self.shares(space).into_iter();
        tiles.min_by_key(|(_, rect)| rect.off(x, y))
    }

    /// Splits this tile along its longer side, or all there is. The new window is second, or first.
    fn split(&mut self, win: WinId, ws: WorkspaceId, beside: Option<(WinId, Rect)>, first: bool) {
        let Some(space) = self.find(ws) else { return };
        let (beside, rect) = match beside {
            Some((beside, rect)) => (Some(beside), rect),
            None => (None, self.area(space).0),
        };
        if let Some(tree) = self.tree(ws) {
            tree.insert(win, beside, rect.w > rect.h, first);
        }
    }

    /// The area a workspace's tiles share, and the gap between two of them.
    pub(crate) fn area(&self, ws: &Workspace) -> (Rect, i32) {
        let (area, between, outside) = self.framed_area(ws);
        (area.inset(outside), between + 2 * outside)
    }

    fn framed_area(&self, ws: &Workspace) -> (Rect, i32, i32) {
        let Some(monitor) = self.monitor(ws.monitor) else {
            return Default::default();
        };
        let gaps = self.gaps.get(&ws.name).unwrap_or(&self.style.gaps);
        let dpi = monitor.seen.dpi;
        let gaps = gaps.at(dpi);
        let outside = self.style.frame.map_or(0, |frame| frame.pixels(dpi).1);
        (gaps.inside(&monitor.seen.work), gaps.between, outside)
    }

    pub(crate) fn with_room<T>(&self, ws: &Workspace, act: impl FnOnce(&Room) -> T) -> T {
        let (area, gap) = self.area(ws);
        let window = |win: WinId| self.windows.get(&win);
        act(&Room {
            area,
            gap,
            shown: &|win| window(win).is_some_and(|w| !w.down()),
        })
    }

    /// What of the room is whose.
    fn shares(&self, ws: &Workspace) -> Vec<(WinId, Rect)> {
        self.with_room(ws, |room| ws.tree.lay(room))
    }

    /// Where the tiles are: all over their shares, but for one alone that is to have a shape.
    pub(crate) fn tiles(&self, ws: &Workspace) -> Vec<(WinId, Rect)> {
        let mut tiles = self.shares(ws);
        if let ([(_, alone)], Some(shape)) = (&mut tiles[..], self.style.lone) {
            // The aspect ratio describes the outside of the frame.
            let (area, _, outside) = self.framed_area(ws);
            *alone = shape.inside(&area).inset(outside);
        }
        tiles
    }

    /// The workspace of that name, made on the monitor in use if there is none.
    fn ensure(&mut self, name: &str) -> Result<WorkspaceId, Nonsense> {
        if let Some(ws) = self.named(name) {
            return Ok(ws.id);
        }
        let monitor = self.here.ok_or(Nonsense::NoMonitors)?;
        Ok(self.make(name.to_owned(), monitor))
    }

    fn make(&mut self, name: String, monitor: MonitorId) -> WorkspaceId {
        self.claim(&name);
        self.next_workspace += 1;
        let id = WorkspaceId(self.next_workspace);
        self.workspaces.push(Workspace {
            id,
            name,
            monitor,
            home: None,
            last: None,
            tree: Tree::default(),
        });
        id
    }

    /// Has nobody else go back to this name. A guest that had it at home keeps the one it has
    /// now, or two would be one after the next start.
    fn claim(&mut self, name: &str) {
        for ws in &mut self.workspaces {
            if let Some(home) = &mut ws.home
                && home.name == name
            {
                home.name.clone_from(&ws.name);
            }
        }
    }

    /// Nobody has this name, here or at home.
    fn is_free(&self, name: &str) -> bool {
        let at_home = |ws: &Workspace| ws.home.as_ref().is_some_and(|home| home.name == name);
        !self
            .workspaces
            .iter()
            .any(|ws| ws.name == name || at_home(ws))
    }

    /// Puts a workspace on screen, on its own monitor. A regular one closes the
    /// special one over it.
    fn show(&mut self, ws: WorkspaceId) {
        let Some(space) = self.find(ws) else { return };
        let special = is_special(&space.name);
        let monitor = space.monitor;
        let own = |ws: &WorkspaceId| self.find(*ws).is_some_and(|ws| ws.home.is_none());
        let before = self.monitor(monitor).map(|m| m.shown).filter(own);
        if let Some(monitor) = self.monitor_mut(monitor) {
            if special {
                monitor.special = Some(ws);
            } else {
                (monitor.shown, monitor.special) = (ws, None);
                monitor.own = before.or(monitor.own);
            }
        }
        self.take_pinned();
    }

    /// It is pinned, or a dialog of one that is.
    pub(crate) fn sticks(&self, win: WinId) -> bool {
        let up = |win: &WinId| self.windows.get(win)?.seen.owner;
        let mut family = std::iter::successors(Some(win), up).take(self.windows.len());
        family.any(|win| self.windows.get(&win).is_some_and(Win::sticks))
    }

    /// Takes each pinned window to the workspace that its monitor shows. A special one only
    /// opens over that.
    fn take_pinned(&mut self) {
        let pinned: Vec<WinId> = {
            let all = self.windows.values().filter(|w| w.sticks());
            all.map(|w| w.seen.win).collect()
        };
        for win in pinned {
            let monitor = self.monitor_of(self.windows[&win].workspace);
            if let Some(shown) = monitor.map(|m| m.shown) {
                self.send(&self.family(win), shown);
            }
        }
    }

    /// A special workspace closes when its last window leaves.
    fn left(&mut self, ws: WorkspaceId) {
        let mut all = self.windows.values();
        if all.any(|w| w.managed() && w.workspace == ws) {
            return;
        }
        for monitor in &mut self.monitors {
            monitor.special = monitor.special.filter(|special| *special != ws);
        }
    }

    /// Workspaces with nothing on them live only while they are on screen.
    fn drop_empty(&mut self) {
        let used: BTreeSet<WorkspaceId> = {
            let windows = self.windows.values().filter(|w| w.managed());
            let monitors = self.monitors.iter().filter(|m| m.here);
            let shown = monitors.flat_map(|m| [Some(m.shown), m.special]);
            windows
                .map(|w| w.workspace)
                .chain(shown.flatten())
                .collect()
        };
        self.workspaces.retain(|ws| used.contains(&ws.id));
    }

    /// Moves windows to a workspace. A floating one keeps its place on the monitor.
    fn send(&mut self, windows: &[WinId], to: WorkspaceId) {
        for win in windows {
            let Some(from) = self.windows.get(win).map(|w| w.workspace) else {
                continue;
            };
            if from == to {
                continue;
            }
            let between = self.monitor_of(from).zip(self.monitor_of(to));
            let between = between.map(|(from, to)| (from.seen.clone(), to.seen.clone()));
            if let Some(tree) = self.tree(from) {
                tree.remove(*win);
            }
            if let Some(w) = self.windows.get_mut(win) {
                w.workspace = to;
                if let Some((from, to)) = between.filter(|(from, to)| from.rect != to.rect) {
                    w.rect = taken(&w.rect, &from, &to);
                    w.away = None;
                }
            }
            self.set_aside(*win);
            self.sort(*win);
            self.left(from);
        }
    }

    /// Has two tiles trade places. From one monitor to the next what belongs to them goes
    /// along.
    fn trade(&mut self, one: WinId, other: WinId) {
        let [here, there] = [one, other].map(|win| self.windows[&win].workspace);
        for ws in BTreeSet::from([here, there]) {
            if let Some(tree) = self.tree(ws) {
                tree.swap(one, other);
            }
        }
        // Several can be as near on the way back. It leads to this one, so that a step
        // and the opposite one leave everything as it was.
        let [mover, moved] = [one, other].map(|win| self.used(win));
        if mover < moved {
            self.history.retain(|win| *win != other);
            self.history.insert(mover + 1, other);
        }
        if here == there {
            return;
        }
        let between = self.monitor_of(here).zip(self.monitor_of(there));
        let between = between.map(|(here, there)| (here.seen.clone(), there.seen.clone()));
        let Some((from, to)) = &between else {
            return;
        };
        let [ours, theirs] = [one, other].map(|win| self.family(win));
        for (win, ws, from, to) in [(one, there, from, to), (other, here, to, from)] {
            if let Some(w) = self.windows.get_mut(&win) {
                (w.workspace, w.rect, w.away) = (ws, taken(&w.rect, from, to), None);
            }
        }
        if !ours.contains(&other) {
            self.send(&ours, there);
            self.send(&theirs, here);
        }
        if let Some(w) = self.focus.and_then(|win| self.windows.get(&win))
            && self.is_top(w.workspace)
        {
            self.here = self.monitor_of(w.workspace).map(|m| m.id);
        }
    }

    /// Has a window float, or not any more, because of the workspace it has come to.
    fn set_aside(&mut self, win: WinId) {
        let Some(w) = self.windows.get(&win) else {
            return;
        };
        let ws = self.find(w.workspace);
        let floats = ws.is_some_and(|ws| self.style.floating.contains(&ws.name));
        let w = self.windows.get_mut(&win).expect("just found");
        if floats && !w.floating {
            (w.floating, w.aside) = (true, true);
        } else if !floats && w.aside {
            (w.floating, w.aside) = (false, false);
        }
    }

    // Focus ----------------------------------------------------------------

    /// Says who has the keyboard now, or is to have it. Nobody else does. By a rule of ours only
    /// one gets it that may have it, and else it stays where it is.
    fn give(&mut self, keys: Keys, by: By) -> bool {
        let on = self.whom(keys);
        let may = by != By::Rule || on.is_some_and(|on| self.may_have(on));
        if may {
            if let Keys::Panel(_) = keys {
                self.before = self.focus;
            }
            self.keys = keys;
        }
        // Windows had refused it, and has put it in front after all.
        if may && let Some(Focus::Panel(wished)) = on {
            self.refused.remove(&wished);
        }
        may
    }

    /// Windows has given this window the keyboard.
    fn has(&mut self, win: WinId) {
        self.give(Keys::Active, By::Choice);
        self.hold(win);
    }

    /// Takes a window for the focused one, without asking Windows.
    fn hold(&mut self, win: WinId) {
        let Some(w) = self.windows.get_mut(&win) else {
            return;
        };
        w.closing = false;
        let (ws, tiled, managed) = (w.workspace, w.tiled() && w.full.is_none(), w.managed());
        let (rect, owner) = (w.seen.rect, w.seen.owner);
        if self.focus.replace(win) != Some(win)
            && managed
            && let Some(space) = self.workspaces.iter_mut().find(|space| space.id == ws)
        {
            space.last = Some(win);
        }
        // When a dialog closes, the window it belongs to is next.
        self.history
            .retain(|other| *other != win && Some(*other) != owner);
        self.history.splice(0..0, [win].into_iter().chain(owner));
        let monitor = if managed {
            self.monitor_of(ws)
        } else {
            self.monitor_at(&rect)
        };
        self.here = monitor.filter(|m| m.here).map(|m| m.id).or(self.here);
        if self.stack.contains(&win) {
            self.stack.retain(|other| *other != win);
            self.stack.insert(0, win);
        }
        // A tile cannot be used under a window that covers it.
        if tiled {
            let full = self.uncover(ws, None);
            if self.style.takes_over
                && full.is_some()
                && let Some(w) = self.windows.get_mut(&win)
            {
                w.full = full;
                self.sort(win);
            }
        }
    }

    /// Ends fullscreen for the other windows of a workspace. Returns what they filled.
    fn uncover(&mut self, ws: WorkspaceId, except: Option<WinId>) -> Option<Full> {
        let all = self.windows.values_mut();
        let full = all.filter(|w| w.workspace == ws && Some(w.seen.win) != except);
        let mut filled = None;
        let mut ended = Vec::new();
        for w in full {
            if let Some(full) = w.full.take() {
                filled = match full {
                    Full::Maximized => filled.or(Some(Full::Maximized)),
                    Full::Fullscreen | Full::ByItself { .. } => Some(Full::Fullscreen),
                };
                ended.push(w.seen.win);
            }
        }
        for win in ended {
            self.sort(win);
        }
        filled
    }

    /// Takes something for the focused one and asks Windows to agree. For a window that
    /// takes no input that is its dialog.
    ///
    /// While a surface of the shell has the keyboard for itself alone, nobody else gets it,
    /// whoever asks, and the active window stays what it is as long as it is on screen.
    fn go(&mut self, now: Millis, mut on: Focus, overrule: bool, out: &mut Vec<Command>) {
        if let Focus::Win(win) = &mut on {
            *win = self.dialog_in_sight(*win).unwrap_or(*win);
        }
        if self.exclusive().is_some() {
            let active = self.focus.and_then(|win| self.windows.get(&win));
            let away = match active {
                Some(w) => w.managed() && !self.is_top(w.workspace),
                None => self.without.is_some_and(|ws| !self.is_top(ws)),
            };
            match on {
                // Another workspace is there now, and the active window is never one that
                // nobody sees.
                Focus::Win(win) if away => self.hold(win),
                Focus::Empty(monitor) => {
                    self.here = Some(monitor);
                    if away {
                        self.nobody();
                    }
                }
                Focus::Win(_) | Focus::Panel(_) => {}
            }
            self.give_back(now, out);
            return;
        }
        self.give(Keys::Active, By::Choice);
        match on {
            Focus::Win(win) => self.hold(win),
            Focus::Empty(monitor) => {
                self.here = Some(monitor);
                self.nobody();
            }
            Focus::Panel(wished) => {
                self.give(Keys::Panel(wished.handle), By::Choice);
            }
        }
        self.call(now, on, overrule, out);
    }

    /// The same for something that a key or a request has named, and the mouse goes along. As on
    /// Hyprland it stays where it is when the active window fills the screen over that one.
    fn go_along(&mut self, now: Millis, on: Focus, out: &mut Vec<Command>) {
        let window = |win| self.windows.get(&win);
        let beneath = match (on, self.focus) {
            (Focus::Win(win), Some(active)) if win != active => {
                window(win).zip(window(active)).is_some_and(|(w, active)| {
                    active.full.is_some() && active.workspace == w.workspace
                })
            }
            _ => false,
        };
        self.go(now, on, false, out);
        let asked = self.asked.map(|asked| asked.on);
        let along = asked.filter(|on| !matches!(on, Focus::Panel(_)));
        self.jump = along.or(Some(on)).filter(|_| !beneath);
    }

    /// Where the user has reached for a window. Somebody has to say what lies there.
    pub(crate) fn reaches(&self) -> Option<(i32, i32)> {
        self.reach.map(|reach| reach.at)
    }

    /// Only the hook that saw this press knows where it has gone.
    pub fn button(&self) -> Option<u64> {
        self.carried.and_then(|carried| carried.button)
    }

    /// The user has a window by the mouse.
    pub fn carries(&self) -> bool {
        self.carried.is_some()
    }

    /// The window that the user has by the mouse.
    pub fn in_hand(&self) -> Option<WinId> {
        self.carried.map(|carried| carried.win)
    }

    /// The window that a press there takes up: one that we place, and that is to be seen. Never a
    /// game, nor a window that is not ours to move, nor anything of the shell's. Between two tiles
    /// it is the nearer one, as on Hyprland.
    fn to_pick_up(&self, under: Under) -> Option<WinId> {
        let win = match under.on {
            Some(Focus::Win(win)) => win,
            None if !under.other => self.across_the_gap(under.at)?,
            _ => return None,
        };
        let w = self.windows.get(&win)?;
        let there = w.up() && !w.seen.frozen && self.visible(w.workspace);
        there.then_some(win)
    }

    /// The tile that ends less than half a gap from there.
    fn across_the_gap(&self, (x, y): (i32, i32)) -> Option<WinId> {
        let mut here = self.monitors.iter().filter(|m| m.here);
        let space = self.find(here.find(|m| m.seen.rect.contains(x, y))?.top())?;
        self.tile_around(space, (x, y)).map(|(win, _)| win)
    }

    /// The user takes up what lies there. As on Hyprland it has the keyboard then, and a tile floats
    /// at once and leaves its room to the others. Hyprland's changes its size and comes with its middle
    /// under the mouse. Ours keeps its size, so that its program has nothing to draw, and the place of
    /// the click with it. Only one that is full is small first, and then it is the middle.
    fn pick_up(&mut self, now: Millis, under: Under, reach: Reach, out: &mut Vec<Command>) {
        let Reach { resize, button, .. } = reach;
        let Some(win) = self.to_pick_up(under) else {
            return;
        };
        let at = under.at;
        let w = self.windows.get_mut(&win).expect("just found");
        let (ws, floated, full) = (w.workspace, w.floating, w.full.take().is_some());
        // One that floats because of its workspace may be a tile where it is put down.
        let tile = !floated || (!resize && w.aside);
        self.sort(win);
        let tiles = self.find(ws).map(|space| self.tiles(space));
        let its = tiles.into_iter().flatten().find(|(tile, _)| *tile == win);
        let w = &self.windows[&win];
        let rect = its.map_or(w.rect, |(_, rect)| rect);
        let size = w.instead_of(rect.size()).unwrap_or(rect.size());
        // For a move a click in the gap is on the nearer edge. A resize needs the
        // exact press, or the split jumps across that part of the gap at once.
        let on = |at: i32, size: i32| at.min(size).max(0);
        let grip = match full {
            _ if resize => (at.0 - rect.x, at.1 - rect.y),
            true => (size.0 / 2, size.1 / 2),
            false => (on(at.0 - rect.x, size.0), on(at.1 - rect.y, size.1)),
        };
        self.carried = Some(Carried {
            win,
            button,
            resize: resize.then_some(rect),
            size,
            grip,
            dpi: self.monitor_of(ws).map_or(96, |m| m.seen.dpi),
            tile,
        });
        if !resize {
            self.windows.get_mut(&win).expect("just found").float(true);
            self.sort(win);
        }
        self.ask_again(win);
        self.go(now, Focus::Win(win), false, out);
    }

    /// The window goes with the mouse. Which workspace it is on, the monitor says that its middle is
    /// on, or for a tile the mouse, as that says too where among the others it goes.
    fn bring(&mut self, at: (i32, i32)) {
        let Some(carried) = self.carried else { return };
        if let Some(start) = carried.resize {
            self.size_from(carried, start, at);
            return;
        }
        let goes_by = match carried.tile {
            true => Rect::new(at.0, at.1, 0, 0),
            false => carried.at(at, carried.dpi),
        };
        let Some(there) = self.monitor_at(&goes_by) else {
            return;
        };
        let (id, top, dpi) = (there.id, there.top(), there.seen.dpi);
        let Some(w) = self.windows.get_mut(&carried.win) else {
            return;
        };
        (w.rect, w.away) = (carried.at(at, dpi), None);
        self.come_over(carried.win, id, top);
    }

    /// Each movement is measured from the press, including after a skipped report or a
    /// turn back from a size limit. A tile moves only the splits on the two chosen sides.
    fn size_from(&mut self, carried: Carried, start: Rect, at: (i32, i32)) {
        let win = carried.win;
        let Some(w) = self.windows.get(&win) else {
            return;
        };
        let left = carried.grip.0 < start.w / 2;
        let top = carried.grip.1 < start.h / 2;
        let dx = at.0 - start.x - carried.grip.0;
        let dy = at.1 - start.y - carried.grip.1;
        if carried.tile {
            let Some(now) = self.room_of(win) else { return };
            let x = dx
                + if left {
                    start.x - now.x
                } else {
                    start.right() - now.right()
                };
            let y = dy
                + if top {
                    start.y - now.y
                } else {
                    start.bottom() - now.bottom()
                };
            if (x, y) != (0, 0) {
                self.resize_tile(win, w.workspace, (x, y), Pull::Corner { left, top });
            }
        } else {
            let mut rect = start;
            rect.w = (start.w + if left { -dx } else { dx }).max(1);
            rect.h = (start.h + if top { -dy } else { dy }).max(1);
            if left {
                rect.x = start.right() - rect.w;
            }
            if top {
                rect.y = start.bottom() - rect.h;
            }
            let w = self.windows.get_mut(&win).expect("just found");
            (w.rect, w.away) = (rect, None);
        }
    }

    /// It is on the workspace that this monitor shows, if it was not.
    fn come_over(&mut self, win: WinId, to: MonitorId, top: WorkspaceId) {
        let ws = self.windows[&win].workspace;
        let is_there = self.monitor_of(ws).is_some_and(|m| m.id == to) && self.visible(ws);
        if !is_there {
            self.go_over(win, to, top);
        }
    }

    /// The user has let go of it there, or where the mouse was last.
    fn put_down(&mut self, now: Millis, at: Option<(i32, i32)>, out: &mut Vec<Command>) {
        self.reach = None;
        let at = at.or(self.pointer.map(|under| under.at));
        if let Some(at) = at {
            self.bring(at);
        }
        if let Some(carried) = self.carried.take() {
            self.let_go(
                now,
                carried.win,
                carried.tile && carried.resize.is_none(),
                at,
                out,
            );
        }
    }

    /// It is out of the user's hand, and a tile among the others there if it was one.
    fn let_go(
        &mut self,
        now: Millis,
        win: WinId,
        tile: bool,
        at: Option<(i32, i32)>,
        out: &mut Vec<Command>,
    ) {
        let Some(w) = self.windows.get_mut(&win).filter(|w| w.managed()) else {
            return;
        };
        if tile {
            w.float(false);
            self.put_among(win, at);
        }
        if self.focus != Some(win) {
            return;
        }
        match self.game_over(win) {
            Some(game) => self.go(now, Focus::Win(game), false, out),
            // It may be beneath one that is full now, as one that a key has sent.
            None => self.hold(win),
        }
    }

    /// It is a tile again, there.
    fn put_among(&mut self, win: WinId, at: Option<(i32, i32)>) {
        // Its new workspace may have it float all the same.
        self.set_aside(win);
        let w = &self.windows[&win];
        if let Some(at) = at.filter(|_| w.tiled()) {
            self.insert_at(win, w.workspace, at);
        }
        self.sort(win);
    }

    /// The user has let go of a tile that Windows has moved for them, by its title bar.
    fn drop_tile(
        &mut self,
        now: Millis,
        win: WinId,
        at: Option<(i32, i32)>,
        out: &mut Vec<Command>,
    ) {
        let there = at.and_then(|(x, y)| self.monitor_at(&Rect::new(x, y, 0, 0)));
        if let Some((id, top)) = there.map(|m| (m.id, m.top())) {
            self.come_over(win, id, top);
        }
        self.let_go(now, win, true, at, out);
    }

    /// The mouse is on a surface of the shell: one that wants the keyboard, or the bar.
    fn on_the_shell(&self) -> bool {
        self.pointer.is_some_and(|under| {
            let (x, y) = under.at;
            let bar = |m: &Monitor| m.seen.rect.contains(x, y) && !m.seen.work.contains(x, y);
            matches!(under.on, Some(Focus::Panel(_)))
                || self.monitors.iter().any(|m| m.here && bar(m))
        })
    }

    /// The mouse goes to the middle of what was named, and not before Windows has given that the
    /// keyboard: who keeps the keyboard keeps the mouse as well. Under a surface that wants the
    /// keyboard for itself alone it goes there all the same, as on Hyprland.
    fn jump(&mut self, out: &mut Vec<Command>) {
        let Some(on) = self.jump else { return };
        let alone = self.exclusive().is_some();
        // When the monitors change nobody knows where the middle is, and it stays.
        let on_its_way = self.asked.is_some_and(|asked| asked.on == on);
        if on_its_way && !alone && !self.shaken {
            return;
        }
        self.jump = None;
        let there = alone || self.asked.is_none() && self.holder() == Some(on);
        if !there || !self.style.jumps {
            return;
        }
        let rect = match on {
            Focus::Win(win) => self.rect_of(win),
            Focus::Empty(monitor) => self.monitor(monitor).map(|m| m.seen.rect),
            Focus::Panel(_) => None,
        };
        let free = |rect: &Rect| self.monitor_at(rect).is_none_or(|m| !self.is_let(m));
        if let Some((x, y)) = rect.filter(free).map(|rect| rect.center()) {
            let (at, on, other) = ((x, y), Some(on), false);
            self.pointer = Some(Under { at, on, other });
            self.put.push_back(at);
            if self.put.len() > PLACES {
                self.put.pop_front();
            }
            out.push(Command::Point { x, y });
        }
    }

    /// No window is the active one.
    fn nobody(&mut self) {
        (self.focus, self.without) = (None, self.top_here());
    }

    /// Asks Windows to put something in front.
    fn call(&mut self, now: Millis, on: Focus, overrule: bool, out: &mut Vec<Command>) {
        self.panel_return = None;
        if let Some(old) = self.asked.take().filter(|old| old.on != on) {
            self.replaced.push(old);
        }
        let until = now + FOCUS_WINDOW;
        self.asks += 1;
        let number = self.asks;
        self.asked = Some(Asked {
            number,
            on,
            until,
            overrule,
            behind: None,
            refused: false,
        });
        out.retain(|command| !matches!(command, Command::Focus { .. }));
        out.push(Command::Focus { number, on, until });
    }

    /// Whether that is so, and not only was before somebody asked for something.
    fn is_in_front(&self, on: Focus) -> bool {
        !self.old && self.foreground == Foreground::Known(on)
    }

    /// Whether this one may have the keyboard now. Whoever takes it by a rule of ours, keeps it,
    /// gets it back or lies under the mouse is asked about here, and nowhere else. What the user
    /// names has it without that, and so has what Windows puts in front.
    fn may_have(&self, on: Focus) -> bool {
        self.away != Away::Elsewhere
            && self.leaves_the_game(on)
            && match on {
                Focus::Panel(wished) => {
                    let stands = self.panels.iter().any(|p| p.wished() == wished);
                    stands && !self.refused.contains(&wished)
                }
                Focus::Win(win) => self.windows.get(&win).is_some_and(|w| match w.managed() {
                    _ if !w.placed || self.is_shy(win) => false,
                    true => self.is_top(w.workspace) && self.can_focus(win, w.workspace),
                    // What is typed into an administrator's window can do anything.
                    false => {
                        let named = self.awaiting() == Some(on);
                        (named || !w.seen.elevated) && !w.seen.minimized && !w.seen.frozen
                    }
                }),
                Focus::Empty(monitor) => self.monitor(monitor).is_some_and(|m| m.here),
            }
    }

    /// The program that has a monitor to itself, when it is in front with any of its windows. Once
    /// the user has named somebody else it is over.
    pub(crate) fn playing(&self) -> Option<u32> {
        let named = self.asked.map(|asked| Foreground::Known(asked.on));
        let Foreground::Known(Focus::Win(front)) = named.unwrap_or(self.foreground) else {
            return None;
        };
        let front = self.windows.get(&front)?.seen.process;
        let here = self.monitors.iter().filter(|m| m.here);
        let mut tenants = here.filter_map(|m| self.tenant(m));
        tenants.any(|w| w.seen.process == front).then_some(front)
    }

    /// Only the user takes the keyboard from it, and a surface that wants it for itself alone.
    fn leaves_the_game(&self, on: Focus) -> bool {
        let Some(game) = self.playing() else {
            return true;
        };
        match on {
            Focus::Win(win) => (self.windows.get(&win)).is_some_and(|w| w.seen.process == game),
            Focus::Panel(wished) => {
                let mut panels = self.panels.iter().filter(|p| p.wished() == wished);
                panels.any(|p| p.wish == Wish::Exclusive)
            }
            Focus::Empty(_) => false,
        }
    }

    /// The surface of the shell that nobody else gets the keyboard beside: of several the one
    /// that came last.
    fn exclusive(&self) -> Option<u64> {
        let all = self.panels.iter().filter(|p| p.wish == Wish::Exclusive);
        let all = all.filter(|p| !self.refused.contains(&p.wished()));
        let came = |p: &&Panel| self.came.get(&p.handle).copied();
        all.max_by_key(came).map(|p| p.handle)
    }

    /// It is the active window that has the keyboard, and no surface wants it.
    pub(crate) fn keys_are_active(&self) -> bool {
        self.keys == Keys::Active && self.exclusive().is_none()
    }

    /// Whether it is a surface that has the keyboard for itself alone, or is to have it back.
    fn keeps_the_keys(&self) -> bool {
        let alone = |p: &Panel| p.wish == Wish::Exclusive && self.keys == Keys::Panel(p.handle);
        self.panels.iter().any(alone)
    }

    /// What is in front when all is as it is to be.
    fn holder(&self) -> Option<Focus> {
        self.whom(self.keys)
    }

    fn whom(&self, keys: Keys) -> Option<Focus> {
        match (keys, self.focus) {
            (Keys::Panel(handle), _) => {
                let mut panels = self.panels.iter();
                let there = panels.find(|p| p.handle == handle);
                there.map(|p| Focus::Panel(p.wished()))
            }
            (Keys::Active, Some(win)) => Some(Focus::Win(win)),
            (Keys::Active, None) | (Keys::Nobody, _) => self.here.map(Focus::Empty),
        }
    }

    /// The keyboard stays with who has it, though Windows has put something else in front. What
    /// is on its way there already is not asked for again.
    fn give_back(&mut self, now: Millis, out: &mut Vec<Command>) {
        let Some(on) = self.holder().filter(|on| self.may_have(*on)) else {
            return;
        };
        match self.asked {
            Some(asked) if asked.on == on => {}
            None if self.is_in_front(on) => {}
            _ => self.call(now, on, false, out),
        }
    }

    /// Somebody is in front of the one that has the keyboard. The first times it is given back.
    /// Then it has lost it to that program, whichever of its windows they were, or that would go
    /// on for ever.
    fn gives_way(&mut self) -> bool {
        let Some(from) = self.holder() else {
            return true;
        };
        let by = match self.foreground {
            Foreground::Known(Focus::Win(win)) => self.class(win),
            _ => "".into(),
        };
        let this = (from, by);
        let before = self.taken.iter().filter(|it| **it == this).count();
        self.taken.push(this);
        let lost = before + 1 >= TIMES;
        if lost {
            if matches!(from, Focus::Panel(_)) {
                let (by, times) = (self.taken[self.taken.len() - 1].1.to_string(), TIMES);
                self.odd.push(Odd::GivenUp { by, times });
            }
            self.taken.retain(|(it, _)| *it != from);
            self.refuse(from);
        }
        lost
    }

    /// Nothing comes of this. The next surface that wants the keyboard for itself alone has it
    /// then, or the active window.
    fn refuse(&mut self, on: Focus) {
        if let Focus::Panel(wished) = on
            && wished.number != 0
        {
            self.refused.insert(wished);
        }
        self.asked = None;
        let next = self.exclusive().map_or(Keys::Active, Keys::Panel);
        self.give(next, By::Loss);
    }

    /// The same request, and it does not last any longer for it.
    fn ask_once_more(&mut self, asked: Asked, out: &mut Vec<Command>) {
        self.asks += 1;
        let (number, on, until) = (self.asks, asked.on, asked.until);
        self.asked = Some(Asked { number, ..asked });
        out.retain(|command| !matches!(command, Command::Focus { .. }));
        out.push(Command::Focus { number, on, until });
    }

    /// What the surfaces of the shell want of the keyboard now. Each wish is decided on once,
    /// by its number, and the latest goes first.
    fn heed(
        &mut self,
        now: Millis,
        panels: Vec<Panel>,
        first: bool,
        under: Option<Focus>,
        out: &mut Vec<Command>,
    ) {
        let was = std::mem::replace(&mut self.panels, panels);
        let raised = std::mem::take(&mut self.raised);
        let open: BTreeSet<Wished> = self.panels.iter().map(Panel::wished).collect();
        self.refused.retain(|wished| open.contains(wished));
        let holder = self.holder();
        self.taken.retain(|(from, _)| match from {
            Focus::Panel(wished) => open.contains(wished),
            from => holder == Some(*from),
        });
        let there = |handle: &u64| open.iter().any(|wished| wished.handle == *handle);
        self.came.retain(|handle, _| there(handle));
        let mut new: Vec<Wished> = open.iter().copied().collect();
        new.retain(|wished| !self.came.contains_key(&wished.handle));
        new.sort_by_key(|wished| wished.number);
        for wished in new {
            self.surfaces += 1;
            self.came.insert(wished.handle, self.surfaces);
        }
        let alone = self.exclusive();
        let before = |p: &Panel| was.iter().find(|was| was.handle == p.handle);
        let known = |p: &Panel| before(p).is_some_and(|was| was.number == p.number);
        let beside = |p: &Panel| {
            let mut others = self.panels.iter().filter(|other| other.handle != p.handle);
            others.any(|p| p.wish == Wish::Exclusive && !self.refused.contains(&p.wished()))
        };
        let takes = |p: &&Panel| match p.wish {
            _ if p.number == 0 || known(p) => false,
            // It was open and wants all of the keyboard now, as another one does already.
            Wish::Exclusive if before(p).is_some() && beside(p) => {
                under == Some(Focus::Panel(p.wished()))
            }
            Wish::Exclusive => alone == Some(p.handle),
            // One that is there before us keeps what Windows gave it, and gets nothing new.
            Wish::OnDemand => !first && self.leaves_the_game(Focus::Panel(p.wished())),
            Wish::SteppedDown => false,
        };
        let newest = self.panels.iter().filter(takes).max_by_key(|p| p.number);
        if let Some(handle) = newest.map(|p| p.handle) {
            if first && let Foreground::Known(Focus::Win(win)) = self.foreground {
                // It was the active one before there was a surface, or nobody could type into it.
                self.hold(win);
            }
            // The user has just opened it, over Start as well.
            self.give(Keys::Panel(handle), By::Choice);
            if let Some(on) = self.holder().filter(|on| !self.is_in_front(*on)) {
                self.call(now, on, false, out);
            } else {
                self.asked = None;
            }
            return;
        }
        let gone = |was: &Panel| !self.panels.iter().any(|p| p.handle == was.handle);
        let steps_down = |p: &Panel| p.wish == Wish::SteppedDown && !first && !known(p);
        if !was.iter().any(gone) && !self.panels.iter().any(steps_down) && !raised {
            return;
        }
        let had = match self.keys {
            Keys::Panel(handle) => Some(handle),
            Keys::Active | Keys::Nobody => None,
        };
        let there = had.and_then(|had| self.panels.iter().find(|p| p.handle == had));
        let loses = had.is_some() && there.is_none_or(steps_down);
        if !loses && self.keeps_the_keys() {
            // Whatever comes to the top or goes beside it.
            return;
        }
        let its = self.asked.is_some_and(|asked| match asked.on {
            Focus::Panel(wished) => loses && had == Some(wished.handle),
            Focus::Win(_) | Focus::Empty(_) => false,
        });
        let closed = there.is_none();
        let next = match (alone, there) {
            // It wants less than all of the keyboard, and another one all of it.
            (Some(other), Some(_)) => Keys::Panel(other),
            (None, Some(_)) => self.keys,
            // It has closed, or wants nothing any more.
            (None, None) if self.focus.is_some() => Keys::Active,
            (_, None) => Keys::Nobody,
        };
        if loses {
            self.give(next, By::Loss);
        }
        if its && closed {
            self.asked = None;
        }
        if self.away == Away::Elsewhere {
            return;
        }
        let holder = self.holder();
        self.look_under(under);
        if loses || self.holder() != holder {
            self.give_back(now, out);
        }
    }

    /// The pointer lies still, and something under it has changed: a window was raised, a
    /// surface of the shell has gone, or wants less than all of the keyboard. What lies there
    /// now has the keyboard if it is a surface that wants it or the active window. Any other
    /// window has it only if nobody has.
    fn look_under(&mut self, under: Option<Focus>) {
        match under {
            Some(Focus::Panel(wished)) => {
                self.give(Keys::Panel(wished.handle), By::Rule);
            }
            Some(Focus::Win(win)) => {
                let Some(win) = self.dialog_in_sight(win) else {
                    return;
                };
                let nobody = match self.keys {
                    Keys::Active => self.focus.is_none(),
                    Keys::Panel(_) => false,
                    Keys::Nobody => true,
                };
                if self.focus == Some(win) {
                    self.give(Keys::Active, By::Rule);
                } else if nobody && self.exclusive().is_none() && self.may_have(Focus::Win(win)) {
                    self.has(win);
                }
            }
            _ => {}
        }
    }

    /// The keyboard stays with its window on whatever monitor that is now, or goes to another
    /// there.
    fn stay(&mut self, now: Millis, out: &mut Vec<Command>) {
        if self.keys != Keys::Active {
            // Windows can have put anything in front meanwhile.
            self.give_back(now, out);
        }
        if let Some(w) = self.focus.and_then(|win| self.windows.get(&win))
            && self.is_top(w.workspace)
        {
            self.here = self.monitor_of(w.workspace).map(|m| m.id);
        }
        self.mend(now, out);
    }

    /// Finds something on screen to focus when the focused window no longer is.
    fn mend(&mut self, now: Millis, out: &mut Vec<Command>) {
        let focused = self.focus.and_then(|win| self.windows.get(&win));
        let lost = match focused {
            Some(w) => w.managed() && !self.is_top(w.workspace),
            None => self.focus.is_some(),
        };
        if lost && let Some(on) = self.top_here().and_then(|ws| self.best(ws)) {
            self.go(now, on, false, out);
        }
    }

    /// Windows that were there first are still to be let in. Until then nobody knows which
    /// workspaces are empty.
    fn waits(&self) -> bool {
        self.windows.values().any(|w| w.early && !w.placed)
    }

    /// As on Hyprland, the workspace that is shown has the keyboard from the start. A Noren that
    /// was ended hard while its workspace was empty has left it with Windows' taskbar, and
    /// nobody types into that.
    fn take_up(&mut self, now: Millis, out: &mut Vec<Command>) {
        // Before the first look it only seems to be empty.
        if self.taken_up || !self.begun || !self.started || self.waits() || self.shaken {
            return;
        }
        self.taken_up = true;
        // Nobody has said who was used last before us, but that one lies over the others.
        let seen = self.seen.iter().filter(|win| !self.history.contains(win));
        let seen: Vec<WinId> = seen.copied().collect();
        self.history.extend(seen);
        let Some(on) = self.top_here().and_then(|ws| self.best(ws)) else {
            return;
        };
        match (self.foreground, on) {
            // It is beneath a surface of the shell that was open before us.
            (Foreground::Known(Focus::Panel(_)), Focus::Win(win)) if self.focus.is_none() => {
                self.hold(win);
            }
            (Foreground::Known(_), _) => {}
            _ if self.asked.is_none() => self.go(now, on, false, out),
            _ => {}
        }
    }

    // What was asked -------------------------------------------------------

    fn ask(&mut self, now: Millis, ask: Ask, out: &mut Vec<Command>) -> Result<(), Nonsense> {
        if let Some(win) = ask.window() {
            if !self.windows.contains_key(&win) {
                return Err(Nonsense::NoWindow(win));
            }
            let w = &self.windows[&win];
            if w.seen.frozen && !matches!(ask, Ask::Admit(_)) {
                // It is not here. Nobody should close one that they cannot see.
                return Ok(());
            }
            let rule = !matches!(ask, Ask::Admit(_) | Ask::Close(_) | Ask::FocusWindow(_));
            if w.kept && !w.let_in && rule {
                // The user has had it since the rules ran on it the first time.
                return Ok(());
            }
            if rule && self.carried.is_some_and(|carried| carried.win == win) {
                // Whatever is to become of what he has in hand, it is out of his hand first. Or it is a
                // tile twice, or lies on another monitor than its workspace.
                self.put_down(now, None, out);
            }
            if !matches!(ask, Ask::Admit(_)) {
                self.ask_again(win);
            }
        }
        match ask {
            Ask::FocusWindow(win) => {
                let win = self.with_dialog(win);
                self.ask_again(win);
                if let Some(w) = self.windows.get(&win).filter(|w| w.managed()) {
                    self.show(w.workspace);
                }
                self.go_along(now, Focus::Win(win), out);
            }
            Ask::FocusDirection(direction) => {
                if let Some(on) = self.toward(direction) {
                    self.go_along(now, on, out);
                }
            }
            Ask::FocusMonitor(id) => {
                let monitor = self.monitor(id).filter(|m| m.here);
                let top = monitor.ok_or(Nonsense::NoMonitor(id))?.top();
                if let Some(on) = self.best(top) {
                    self.go_along(now, on, out);
                }
            }
            Ask::FocusWorkspace(name) => {
                let ws = self.ensure(&name)?;
                // Neither when the scratchpad comes nor when it goes.
                let beneath = self
                    .monitor_of(ws)
                    .is_some_and(|m| m.shown == ws && m.special.is_some());
                let along = self.style.jumps_on_switch && !is_special(&name) && !beneath;
                let along = along && !self.on_the_shell();
                self.show(ws);
                match self.best(ws) {
                    Some(on @ Focus::Win(_)) if along => self.go_along(now, on, out),
                    Some(on) => self.go(now, on, false, out),
                    None => {}
                }
            }
            Ask::PickUp { at, button } | Ask::StartResize { at, button } => {
                self.pressed = None;
                // Nobody has told us that the one before was let go of.
                self.put_down(now, None, out);
                self.reach = Some(Reach {
                    at,
                    button,
                    resize: matches!(ask, Ask::StartResize { .. }),
                });
            }
            Ask::PutDown { at, button } => {
                // Another button can take over before the first one comes up.
                let held = self
                    .reach
                    .and_then(|reach| reach.button)
                    .or_else(|| self.button());
                if button.is_none() || button == held {
                    self.put_down(now, at, out);
                }
            }
            Ask::Leave(window) if self.is_elsewhere(window) => {
                self.away = Away::Leaving;
                if let Some(asked) = self.asked {
                    // The bind itself may already have been refused.
                    self.ask_once_more(asked, out);
                } else {
                    self.give_back(now, out);
                }
            }
            Ask::Leave(_) => {}
            Ask::MoveToWorkspace { window, workspace } => {
                if self.windows[&window].managed() {
                    let to = self.ensure(&workspace)?;
                    let from = self.windows[&window].workspace;
                    let [here, there] = [from, to].map(|ws| self.monitor_of(ws).map(|m| m.id));
                    // One that is pinned would be back before the step ends.
                    let stays = is_special(&workspace) || here == there;
                    if !(stays && self.sticks(window)) {
                        self.move_to(now, window, to, out);
                    }
                }
            }
            Ask::FollowTo { window, workspace } => {
                if self.windows[&window].managed() {
                    let to = self.ensure(&workspace)?;
                    let family = self.family(window);
                    self.send(&family, to);
                    let placed = self.windows[&window].placed;
                    if !placed && self.away == Away::Elsewhere {
                        // Who types into Start stays where he is, and comes back there.
                        return Ok(());
                    }
                    self.show(to);
                    if !placed {
                        // It has the keyboard when it is admitted, and its workspace till then.
                        if let Some(on) = self.best(to) {
                            self.go(now, on, false, out);
                        }
                        return Ok(());
                    }
                }
                let on = self.game_over(window).unwrap_or(window);
                self.go_along(now, Focus::Win(on), out);
            }
            Ask::MoveDirection { window, direction } => {
                let w = &self.windows[&window];
                if w.tiled()
                    && let Some(rect) = self.spot_of(window)
                {
                    let ws = w.workspace;
                    // A special workspace keeps its windows, and so does one nobody sees.
                    let out = self.is_top(ws) && !self.is_open_special(ws);
                    let reach = |other: WorkspaceId| {
                        other == ws || out && self.is_top(other) && !self.is_open_special(other)
                    };
                    let tile = |other: &Win| {
                        other.tiled() && reach(other.workspace) && other.seen.win != window
                    };
                    if let Some(other) = self.neighbour(&rect, direction, tile) {
                        self.trade(window, other);
                        self.jump = Some(Focus::Win(window));
                    }
                }
            }
            Ask::MoveWorkspaceToMonitor { workspace, monitor } => {
                self.carry(&workspace, monitor)?;
                self.stay(now, out);
                if !is_special(&workspace) {
                    self.jump = self.focus.map(Focus::Win);
                }
            }
            Ask::ShowWorkspace { workspace, monitor } => {
                if self.named(&workspace).is_none() {
                    let there = self.monitor(monitor).filter(|m| m.here);
                    there.ok_or(Nonsense::NoMonitor(monitor))?;
                    self.make(workspace.clone(), monitor);
                }
                self.carry(&workspace, monitor)?;
                let ws = self.ensure(&workspace)?;
                self.show(ws);
                let empty = self.focus.is_none() && self.here == Some(monitor);
                if empty && let Some(on @ Focus::Win(_)) = self.best(ws) {
                    self.go(now, on, false, out);
                }
                self.stay(now, out);
            }
            Ask::RenameWorkspace { from, to } => {
                let there = self.named(&to).map(|ws| ws.id);
                if there.is_some_and(|there| !self.is_deserted(there)) {
                    return Err(Nonsense::NameTaken(to));
                }
                if is_special(&from) != is_special(&to) {
                    return Err(Nonsense::OtherKind(to));
                }
                let Some(ws) = self.named(&from).map(|ws| ws.id) else {
                    return Err(Nonsense::NoWorkspace(from));
                };
                if let Some(there) = there {
                    // What is minimised there stays with the name.
                    let all = self.windows.values().filter(|w| w.workspace == there);
                    let left: Vec<WinId> = all.map(|w| w.seen.win).collect();
                    self.send(&left, ws);
                    self.workspaces.retain(|ws| ws.id != there);
                }
                if let Some(ws) = self.workspaces.iter_mut().find(|other| other.id == ws) {
                    ws.name.clone_from(&to);
                }
                self.claim(&to);
            }
            Ask::Close(win) => {
                if let Some(w) = self.windows.get_mut(&win) {
                    w.closing = true;
                }
                out.push(Command::Close(win));
            }
            Ask::Admit(win) => {
                let w = self.windows.get_mut(&win).expect("looked up above");
                w.let_in = true;
                if !w.early {
                    self.admit(now, win, out);
                }
            }
            Ask::Style(style) => {
                let first = !std::mem::replace(&mut self.begun, true);
                self.style = style;
                self.leave_out(now, first, out);
            }
            Ask::WorkspaceGaps { workspace, gaps } => {
                match gaps {
                    Some(gaps) => self.gaps.insert(workspace, gaps),
                    None => self.gaps.remove(&workspace),
                };
            }
            Ask::KeepPainting { workspace, on } => {
                if on {
                    self.painting.insert(workspace);
                } else {
                    self.painting.remove(&workspace);
                }
            }
            shape => self.shape(shape),
        }
        Ok(())
    }

    /// What a request does to the shape or level of one window.
    fn shape(&mut self, ask: Ask) {
        let Some(win) = ask.window() else { return };
        let ws = self.windows[&win].workspace;
        let Some(monitor) = self.monitor_of(ws) else {
            return;
        };
        let (work, shown) = (monitor.seen.work, monitor.shown);
        let w = self
            .windows
            .get_mut(&win)
            .expect("asked about a known window");
        if !w.managed() {
            return;
        }
        match ask {
            Ask::Float { on, .. } => {
                if w.floating != on {
                    w.rect = w.rect.within(&work);
                }
                w.float(on);
                self.sort(win);
            }
            // Hyprland takes only a floating window, and leaves a pinned one the size it has. A
            // dialog is where its window is, as Windows keeps the two together.
            Ask::Pin { on, .. } => {
                let alone = w.seen.owner.is_none();
                w.pinned = on && alone && w.floating && w.full.is_none();
                // From here on it only comes along, until it is given the focus again.
                let space = self.workspaces.iter_mut().find(|space| space.id == shown);
                space.into_iter().for_each(|space| space.last = None);
            }
            Ask::Fullscreen { .. } if w.pinned => {}
            Ask::Fullscreen { maximized, .. } => {
                w.full = Some(if maximized {
                    Full::Maximized
                } else {
                    Full::Fullscreen
                });
                self.sort(win);
                self.stack.retain(|other| *other != win);
                self.stack.insert(0, win);
                self.uncover(ws, Some(win));
            }
            Ask::LeaveFullscreen(_) => {
                w.full = None;
                self.sort(win);
            }
            Ask::Raise { top, .. } => {
                self.raised = true;
                if self.stack.contains(&win) {
                    self.stack.retain(|other| *other != win);
                    let at = if top { 0 } else { self.stack.len() };
                    self.stack.insert(at, win);
                }
            }
            Ask::ToggleSplit(_) => {
                if let Some(tree) = self.tree(ws) {
                    tree.toggle(win);
                }
            }
            Ask::MoveTo { x, y, .. } if w.floating => {
                let mut rect = Rect { x, y, ..w.rect };
                if let Some(near) = self.monitor_at(&rect).map(|m| m.seen.clone())
                    && !near.rect.overlaps(&rect)
                {
                    // No monitor is there, and nobody would see it.
                    rect = rect.within(&near.work);
                }
                let w = self.windows.get_mut(&win).expect("looked up above");
                (w.rect, w.away) = (rect, None);
                self.settle_float(win, None);
            }
            Ask::ResizeTo {
                w: wide, h: high, ..
            } if w.floating => {
                (w.rect.w, w.rect.h, w.away) = (wide.max(1), high.max(1), None);
            }
            Ask::ResizeBy {
                w: wide, h: high, ..
            } if w.floating => {
                // Around its middle.
                let old = w.rect;
                (w.rect.w, w.rect.h) = ((old.w + wide).max(1), (old.h + high).max(1));
                w.rect.x += (old.w - w.rect.w) / 2;
                w.rect.y += (old.h - w.rect.h) / 2;
                w.away = None;
            }
            Ask::Center(_) if w.floating => {
                (w.rect, w.away) = (w.rect.centered_in(&work), None);
            }
            Ask::ResizeTo {
                w: wide, h: high, ..
            } => {
                if let Some(rect) = self.spot_of(win) {
                    self.resize_tile(win, ws, (wide - rect.w, high - rect.h), Pull::Edge);
                }
            }
            Ask::ResizeBy {
                w: wide, h: high, ..
            } => {
                self.resize_tile(win, ws, (wide, high), Pull::Line);
            }
            // A tile's place is the layout's.
            _ => {}
        }
    }

    fn resize_tile(&mut self, win: WinId, ws: WorkspaceId, by: (i32, i32), pull: Pull) {
        let Some(space) = self.find(ws) else { return };
        let mut tree = space.tree.clone();
        self.with_room(space, |room| {
            for (across, by) in [(true, by.0), (false, by.1)] {
                if by != 0 {
                    tree.resize(win, across, by, pull, room);
                }
            }
        });
        if let Some(old) = self.tree(ws) {
            *old = tree;
        }
    }

    fn move_to(&mut self, now: Millis, win: WinId, to: WorkspaceId, out: &mut Vec<Command>) {
        let from = self.windows[&win].workspace;
        if from == to {
            return;
        }
        let family = self.family(win);
        self.send(&family, to);
        if self.focus.is_some_and(|focus| family.contains(&focus)) {
            // The focus stays where it was, and the window goes without it.
            let back = Some(from).filter(|ws| self.is_top(*ws));
            let back = back.or(self.top_here());
            if let Some(on) = back.and_then(|ws| self.best(ws)) {
                self.go(now, on, false, out);
            }
        }
    }

    /// Nobody sees it, and all that is on it is minimised.
    fn is_deserted(&self, ws: WorkspaceId) -> bool {
        let mut on_it = self.windows.values();
        !self.visible(ws) && on_it.all(|w| !w.managed() || w.workspace != ws || w.down())
    }

    /// Takes a workspace to a monitor and shows it there.
    fn carry(&mut self, name: &str, to: MonitorId) -> Result<(), Nonsense> {
        let there = self.monitor(to).filter(|m| m.here);
        there.ok_or(Nonsense::NoMonitor(to))?;
        let ws = self.named(name);
        let ws = ws.ok_or_else(|| Nonsense::NoWorkspace(name.to_owned()))?;
        let (id, from) = (ws.id, ws.monitor);
        if from != to {
            // What is pinned stays with the monitor.
            let on_it = self.windows.values().filter(|w| w.workspace == id);
            let stay = on_it.filter(|w| self.sticks(w.seen.win));
            let stay: Vec<(WinId, Rect)> = stay.map(|w| (w.seen.win, w.rect)).collect();
            self.rehome(id, to, false);
            self.show(id);
            self.fill();
            let shown = self.monitor(from).filter(|m| m.here).map(|m| m.shown);
            for (win, rect) in stay {
                let Some(shown) = shown else { continue };
                self.send(&[win], shown);
                if let Some(w) = self.windows.get_mut(&win) {
                    w.rect = rect;
                }
            }
        }
        Ok(())
    }

    /// Changes a workspace's monitor, and with it where its floating windows are.
    /// `away` is for a monitor that has gone and may come back.
    fn rehome(&mut self, id: WorkspaceId, to: MonitorId, away: bool) {
        let seen = |m: &Monitor| m.seen.clone();
        let from = self.monitor_of(id).map(seen);
        let Some((from, there)) = from.zip(self.monitor(to).map(seen)) else {
            return;
        };
        let Some(ws) = self.workspaces.iter_mut().find(|ws| ws.id == id) else {
            return;
        };
        let was = ws.home.take();
        let back = was.as_ref().is_some_and(|home| home.monitor == Some(to));
        let own = || Home {
            on: Plate::of(&from),
            name: ws.name.clone(),
            monitor: Some(ws.monitor),
        };
        ws.home = away.then(|| was.unwrap_or_else(own));
        ws.monitor = to;
        for monitor in &mut self.monitors {
            monitor.special = monitor.special.filter(|special| *special != id);
        }
        for w in self.windows.values_mut().filter(|w| w.workspace == id) {
            // Where it was at home, however many monitors ago that is.
            let left = w.away.take();
            let home = left.filter(|_| back);
            w.away = match away {
                true => Some(left.unwrap_or((w.rect, from.rect))),
                false => home.filter(|(_, on)| on.size() != there.rect.size()),
            };
            w.rect = match home {
                Some((rect, on)) => moved_along(&rect, &on, &there.rect),
                None => taken(&w.rect, &from, &there),
            };
        }
    }

    /// The monitor of a home, once it is there.
    fn back_at(&self, home: &Home) -> Option<MonitorId> {
        let here = self.monitors.iter().filter(|m| m.here);
        let here: Vec<_> = here.map(|m| (m.id, Plate::of(&m.seen))).collect();
        match home.monitor {
            Some(id) => here.iter().any(|(other, _)| *other == id).then_some(id),
            None => home.on.among(&here).first().copied(),
        }
    }

    /// Gives every monitor a workspace of its own to show.
    fn fill(&mut self) {
        for at in 0..self.monitors.len() {
            let Monitor {
                id,
                shown,
                own: before,
                here,
                ..
            } = self.monitors[at];
            let own = |ws: &&Workspace| ws.monitor == id && !is_special(&ws.name);
            let mut own = self.workspaces.iter().filter(own);
            if !here || own.clone().any(|ws| ws.id == shown) {
                continue;
            }
            // Its own that it showed before a guest, which has gone home. Then what was on a
            // monitor that has gone, and of that first what was in use.
            let used = self.here.and_then(|here| self.monitor(here));
            let gone = used.into_iter().chain(&self.monitors).map(|m| m.shown);
            let seen = before
                .into_iter()
                .chain(gone)
                .find(|shown| own.clone().any(|ws| ws.id == *shown));
            let next = seen.or_else(|| own.next().map(|ws| ws.id));
            self.monitors[at].shown = next.unwrap_or_else(|| {
                let mut names = (1..).map(|n: u32| n.to_string());
                let name = names.find(|name| self.is_free(name));
                self.make(name.expect("endless"), id)
            });
        }
    }

    /// The window whose title bar lies there.
    fn title_under(&self, under: Under) -> Option<WinId> {
        let Some(Focus::Win(win)) = under.on else {
            return None;
        };
        let (x, y) = under.at;
        let mut here = self.monitors.iter().filter(|m| m.here);
        let dpi = here.find(|m| m.seen.rect.contains(x, y))?.seen.dpi;
        let top = self.windows.get(&win)?.seen.rect.y;
        (y < top + TITLE * dpi as i32 / 96).then_some(win)
    }

    /// That is Super+M. Where that does nothing, as with one that is pinned or on the scratchpad,
    /// it comes up again.
    fn put_away(&mut self, now: Millis, win: WinId, out: &mut Vec<Command>) {
        let ws = self.windows.get(&win).and_then(|w| self.find(w.workspace));
        let numbered = ws.is_some_and(|ws| !is_special(&ws.name));
        if numbered
            && !self.sticks(win)
            && let Ok(to) = self.ensure(PUT_AWAY)
        {
            self.move_to(now, win, to, out);
        }
    }

    /// It is in the dock, and nobody looks in there.
    fn is_put_away(&self, win: WinId) -> bool {
        let ws = self.windows.get(&win).and_then(|w| self.find(w.workspace));
        ws.is_some_and(|ws| ws.name == PUT_AWAY && !self.visible(ws.id))
    }

    /// Somebody else has brought it up, its program or its icon in the tray. It comes where a click in
    /// the dock brings it, to the workspace in front.
    fn take_out(&mut self, win: WinId) {
        if let Some(to) = self.here.and_then(|m| self.monitor(m)).map(|m| m.shown) {
            self.send(&self.family(win), to);
            self.came_up.remove(&win);
        }
    }

    fn admit(&mut self, now: Millis, win: WinId, out: &mut Vec<Command>) {
        let Some(w) = self.windows.get_mut(&win).filter(|w| !w.placed) else {
            return;
        };
        w.placed = true;
        // Windows' "minimised" is Omarchy's dock. One that has a mark of ours was a tile, and Windows
        // may have minimised it as the monitors went. A dialog is where its window is, and one that
        // somebody wants already comes up.
        let low = w.seen.minimized && w.managed() && !w.kept && w.seen.owner.is_none();
        let low = low && self.focus != Some(win);
        self.sort(win);
        if low {
            self.put_away(now, win, out);
        }
        let w = &self.windows[&win];
        if w.theirs {
            let (at, minimized) = (w.seen.rect, w.seen.minimized);
            let who = self.who(win);
            self.odd.push(Odd::LeftToProgram { who, at, minimized });
        }
        let w = &self.windows[&win];
        let on_top = !w.managed() || self.is_top(w.workspace);
        let here = self.top_here() == Some(w.workspace);
        let ours = self.may_have(Focus::Win(win));
        let unused = matches!(
            self.last,
            Foreground::Known(Focus::Empty(_)) | Foreground::Desktop
        );
        let idle = unused && self.focus.is_none();
        // Not one that was there before us, nor beside a surface of the shell. While the user is in
        // Start or a menu `ours` says no.
        let menu = matches!(self.last, Foreground::Known(Focus::Panel(_)));
        let new = !w.early && w.managed() && !menu;
        // One that is back with its window has it again if it had it, and if the user is there.
        let new = new && w.back.is_none_or(|had| had && self.focus == w.seen.owner);
        if self.exclusive().is_some() || matches!(self.keys, Keys::Panel(_)) {
            // One that merely opens takes nothing from a surface of the shell.
            self.give_back(now, out);
        } else if self.last == Foreground::Known(Focus::Win(win)) {
            // Windows gave it focus when it opened. Now it is known where it belongs.
            if self.focus == Some(win) {
                // It is known.
            } else if on_top && self.asked.is_some() {
                self.go(now, Focus::Win(win), false, out);
            } else if on_top {
                self.has(win);
            } else if let Some(on) = self.top_here().and_then(|ws| self.best(ws)) {
                self.go(now, on, false, out);
            }
        } else if (idle || new) && here && ours {
            // As on Hyprland, a new window gets the focus. Windows may have kept the
            // foreground from it: it does when a program was started by one that nobody
            // was using, and what the shell's menu starts is such a one.
            self.go(now, Focus::Win(win), false, out);
        }
    }

    /// Those that were there first get their place together, once the look has come and the
    /// rules have run on all of them, or each would get another place with the next. That is
    /// after a look and not when it is said, as they are placed from where they are then.
    fn admit_early(&mut self, now: Millis, out: &mut Vec<Command>) {
        let early = self.windows.values().filter(|w| w.early && !w.placed);
        if !self.begun || self.shaken || early.clone().any(|w| !w.let_in) {
            return;
        }
        let early: Vec<(WinId, bool)> = early.map(|w| (w.seen.win, w.kept)).collect();
        if !early.is_empty() {
            self.homes = Some(self.find_homes());
        }
        for (win, kept) in &early {
            if *kept {
                // Only now is it known which workspaces have their windows float.
                self.set_aside(*win);
            }
            self.admit(now, *win, out);
        }
        if early.is_empty() {
            return;
        }
        self.replant();
        // The empty desk was wished for before they were known, and it is not empty.
        if self
            .asked
            .is_some_and(|asked| matches!(asked.on, Focus::Empty(_)))
            && let Some(on @ Focus::Win(_)) = self.top_here().and_then(|ws| self.best(ws))
        {
            self.go(now, on, false, out);
        }
    }

    /// One that nobody has sent anywhere belongs on the monitor it stands on now. Windows may
    /// have put it there since it was first seen: with three monitors it took 2.8 s for that.
    fn find_homes(&mut self) -> Homes {
        let early = self.windows.values().filter(|w| w.early && !w.placed);
        let early: Vec<&Win> = early.filter(|w| w.managed()).collect();
        let marked = early.iter().filter(|w| w.kept).count();
        let mut read: BTreeMap<MonitorId, (Rect, usize)> = BTreeMap::new();
        let mut late: Vec<(WinId, WorkspaceId)> = Vec::new();
        for w in early.iter().filter(|w| !w.kept) {
            let Some(on) = self.monitor_at(&w.seen.rect) else {
                continue;
            };
            read.entry(on.id).or_insert((on.seen.rect, 0)).1 += 1;
            let given = self.monitor_of(w.workspace).map(|m| m.id);
            if w.stood == Some(w.workspace) && given != Some(on.id) {
                late.push((w.seen.win, on.top()));
            }
        }
        for (win, to) in &late {
            let family = self.family(*win);
            self.send(&family, *to);
            for win in family {
                let w = self.windows.get_mut(&win).expect("one of a family");
                (w.rect, w.away) = (w.seen.rect, None);
            }
        }
        // Where it floats is not on it, only on which monitor.
        let on = |rect: &Rect| self.monitor_at(rect).map(|m| m.id);
        let early = self.windows.values().filter(|w| w.early && !w.placed);
        let moved = early.filter(|w| w.managed() && on(&w.first) != on(&w.seen.rect));
        let moved = moved.count();
        let back = self
            .windows
            .iter()
            .filter(|(_, w)| w.early && !w.placed && w.kept);
        let back = back.filter(|(_, w)| {
            let home = self.monitor_of(w.workspace).map(|m| m.id);
            w.floating && !w.seen.minimized && on(&w.seen.rect) == home
        });
        let back: Vec<WinId> = back.map(|(win, _)| *win).collect();
        for win in back {
            let w = self.windows.get_mut(&win).expect("just seen");
            w.rect = w.seen.rect;
        }
        Homes {
            marked,
            read: read.into_values().collect(),
            late: moved,
            unsteady: self.unsteady,
        }
    }

    // What another of us has left ------------------------------------------

    /// Has the windows that were there first be on the workspaces they were on. That is so
    /// from the first look on, as whoever asks then numbers the workspaces by it. Each
    /// monitor shows what it showed, as far as that can be seen: it lay over the backdrop, so
    /// it is on top. A workspace that was empty cannot be seen, and one that was hidden is
    /// shown instead.
    fn put_back(&mut self, left: Vec<(WinId, Berth)>) {
        let mut left: BTreeMap<WinId, Berth> = left.into_iter().collect();
        for win in left.keys() {
            // It had a place of ours before, and has filled its monitor since.
            if let Some(w) = self.windows.get_mut(win).filter(|w| w.theirs) {
                w.theirs = false;
                if w.managed() {
                    w.full = Some(Full::ByItself { maximized: false });
                }
            }
        }
        left.retain(|win, _| {
            let w = self.windows.get(win);
            w.is_some_and(|w| !w.placed && w.managed())
        });
        let screens = self.monitors.iter().filter(|m| m.here);
        let screens: Vec<_> = screens.map(|m| (m.id, Plate::of(&m.seen))).collect();
        let lay = |berth: &Berth| berth.on.map_or(Vec::new(), |on| on.among(&screens));
        // Somebody has put it on another one while none of us was there. But when the monitors
        // have changed since our start it was Windows, and it is not done yet.
        let moved = left.extract_if(.., |win, berth| {
            let (seen, lay) = (&self.windows[win].seen, lay(berth));
            let lies = self.monitor_with(&seen.rect, !berth.spot.floating);
            let elsewhere = lies.is_some_and(|m| !lay.contains(&m.id));
            !self.unsteady && !seen.minimized && !lay.is_empty() && elsewhere
        });
        let moved: Vec<WinId> = moved.map(|(win, _)| win).collect();
        for win in moved {
            let who = self.who(win);
            self.odd.push(Odd::MovedMeanwhile { who });
        }
        let names: BTreeSet<String> = left.values().map(|b| b.workspace.clone()).collect();
        let order = self.seen.iter().filter(|win| left.contains_key(win));
        let order: Vec<WinId> = order.copied().collect();
        // A tile is on its workspace's monitor, and so is what fills one. What else floats can be
        // anywhere, and where a minimised one was says little, as its workspace can have moved
        // since. One that was minimised when it was marked does not even know its monitor.
        let mut surest = order.clone();
        surest.sort_by_key(|win| {
            let (seen, left) = (&self.windows[win].seen, &left[win]);
            let anywhere = left.spot.floating && left.spot.fill == Fill::Nothing;
            (seen.minimized, left.on.is_none(), anywhere)
        });
        let mut there: BTreeMap<WorkspaceId, Vec<Way>> = BTreeMap::new();
        for win in &surest {
            let (berth, spot) = (&left[win], left[win].spot);
            let w = &self.windows[win];
            let on = self.monitor_with(&w.seen.rect, !spot.floating);
            let Some(on) = on.map(|m| m.id) else {
                return;
            };
            let lay = lay(berth);
            let on = match lay.first() {
                Some(home) if self.unsteady && !lay.contains(&on) => *home,
                _ => on,
            };
            let named = self.named(&berth.workspace);
            let named = named.map(|ws| (ws.id, ws.monitor));
            let ws = match named {
                Some((ws, monitor)) if monitor == on || there.contains_key(&ws) => ws,
                named => {
                    if let Some((ws, _)) = named {
                        // Another monitor was given that name to begin with.
                        let name = self.free_name(&names);
                        let mut all = self.workspaces.iter_mut();
                        let ws = all.find(|other| other.id == ws).expect("just found");
                        ws.name = name;
                    }
                    self.make(berth.workspace.clone(), on)
                }
            };
            self.send(&[*win], ws);
            // Without its monitor the workspace is only a guest here.
            let guest = berth.on.filter(|on| on.among(&screens).is_empty());
            let mut all = self.workspaces.iter_mut();
            if let Some(on) = guest.filter(|_| !there.contains_key(&ws))
                && let Some(space) = all.find(|space| space.id == ws)
            {
                space.home = Some(Home {
                    on,
                    name: berth.workspace.clone(),
                    monitor: None,
                });
            }
            let ways = there.entry(ws).or_default();
            let taken = !spot.floating && ways.iter().any(|other| other.crosses(spot.way));
            let way = (!spot.floating && !taken).then_some(spot.way);
            ways.extend(way);
            if taken {
                let (who, left) = (self.who(*win), spot.bits());
                let why = Spoiled::Taken;
                self.odd.push(Odd::NotPutBack { who, why, left });
            }
            let w = self.windows.get_mut(win).expect("looked up above");
            (w.kept, w.floating, w.aside) = (true, spot.floating, false);
            w.stood = None;
            w.pinned = spot.pinned;
            w.way = way.map(|way| (ws, way));
            w.full = match spot.fill {
                Fill::Nothing => w.full,
                Fill::Maximized => Some(Full::Maximized),
                Fill::Fullscreen => Some(Full::Fullscreen),
            };
        }
        for at in 0..self.monitors.len() {
            let on = self.monitors[at].id;
            let first = |minimized: bool| {
                order.iter().find_map(|win| {
                    let w = &self.windows[win];
                    let ws = self.find(w.workspace)?;
                    let is = w.seen.minimized == minimized;
                    let seen = is && ws.monitor == on && !is_special(&ws.name);
                    seen.then_some(ws.id)
                })
            };
            // With its monitor away Windows has minimised what was in sight, too.
            let shown = first(false).or_else(|| first(true));
            if let Some(ws) = shown {
                self.monitors[at].shown = ws;
            }
        }
        // The others go where a new one would, on their own monitor. A dialog may have opened
        // meanwhile, and that goes with its window.
        let others = self.seen.iter().rev().filter(|win| !left.contains_key(win));
        for win in others.copied().collect::<Vec<_>>() {
            let Some(w) = self.windows.get(&win).filter(|w| w.managed()) else {
                continue;
            };
            let owner = w.seen.owner.and_then(|owner| self.windows.get(&owner));
            let owner = owner.filter(|w| w.managed()).map(|w| w.workspace);
            let top = || self.monitor_at(&w.seen.rect).map(Monitor::top);
            if let Some(ws) = owner.or_else(top) {
                self.send(&[win], ws);
                let w = self.windows.get_mut(&win).expect("just looked up");
                w.stood = w.stood.map(|_| ws);
            }
        }
    }

    /// The monitor of a window that one of us had. A tile's corner is in its place, however
    /// large the window is. One that floats is where most of it is.
    fn monitor_with(&self, rect: &Rect, tile: bool) -> Option<&Monitor> {
        let (w, h) = (rect.w.min(CORNER), rect.h.min(CORNER));
        self.monitor_at(&if tile { Rect { w, h, ..*rect } } else { *rect })
    }

    /// The first number that no workspace has, nor any of these.
    fn free_name(&self, others: &BTreeSet<String>) -> String {
        let mut names = (1..).map(|n: u32| n.to_string());
        let free = |name: &String| self.is_free(name) && !others.contains(name);
        names.find(free).expect("endless")
    }

    /// Gives the tiles that were there before us the tree they were in: by what was left on
    /// them, or else by where they are. The others come behind them, from left to right and
    /// then down. The order in which windows lie over each other never counts: it changes
    /// with every click.
    fn replant(&mut self) {
        let mut old: BTreeMap<WorkspaceId, Vec<Old>> = BTreeMap::new();
        for w in self.windows.values_mut().filter(|w| w.placed) {
            let Some((ws, way)) = w.way.take() else {
                continue;
            };
            if w.tiled() && w.workspace == ws {
                let (win, rect) = (w.seen.win, w.seen.rect);
                let up = !w.seen.minimized;
                let at = (up && w.full.is_none()).then_some(rect);
                old.entry(ws).or_default().push(Old { win, way, up, at });
            }
        }
        let early = self.windows.values().filter(|w| w.early && w.tiled());
        let all: BTreeSet<WorkspaceId> = early.map(|w| w.workspace).collect();
        for id in all {
            let Some(ws) = self.find(id) else { continue };
            let old = old.remove(&id).unwrap_or_else(|| self.standing(ws));
            let back = |win: &WinId| old.iter().any(|tile| tile.win == *win);
            let mut others = ws.tree.leaves();
            others.retain(|win| !back(win));
            others.sort_by_key(|win| {
                let w = &self.windows[win];
                (!w.early, w.seen.rect.x, w.seen.rect.y, *win)
            });
            let tree = self.with_room(ws, |room| Tree::grown(old, room));
            if let Some(there) = self.tree(id) {
                *there = tree;
            }
            for win in others {
                let last = self.find(id).and_then(|ws| self.shares(ws).last().copied());
                self.split(win, id, last, false);
            }
        }
    }

    /// The tiles of a workspace on which nothing was left, as far as one can see them.
    fn standing(&self, ws: &Workspace) -> Vec<Old> {
        let there = self.seen.iter().filter_map(|win| self.windows.get(win));
        let there = there.filter(|w| {
            let whole = !w.seen.minimized && !w.seen.maximized && w.full.is_none();
            whole && w.tiled() && w.workspace == ws.id
        });
        let there: Vec<(WinId, Rect)> = there.map(|w| (w.seen.win, w.seen.rect)).collect();
        self.with_room(ws, |room| Tree::read(&there, room))
    }

    /// Where each window belongs, made of its workspace's name and how it is there.
    pub(crate) fn berths<T>(
        &self,
        mut make: impl FnMut(WinId, &str, Spot, Option<Plate>) -> Option<T>,
    ) -> Vec<(WinId, T)> {
        let ways = self.workspaces.iter().flat_map(|ws| ws.tree.ways());
        let ways: BTreeMap<WinId, Way> = ways.collect();
        let settled = self.windows.iter().filter(|(_, w)| w.placed && w.managed());
        let berths = settled.filter_map(|(win, w)| {
            let fill = match w.full {
                None | Some(Full::ByItself { maximized: false }) => Fill::Nothing,
                Some(Full::Maximized | Full::ByItself { maximized: true }) => Fill::Maximized,
                Some(Full::Fullscreen) => Fill::Fullscreen,
            };
            let spot = Spot {
                way: ways.get(win).copied().unwrap_or(Way::TOP),
                fill,
                floating: w.floating && !w.aside,
                pinned: w.pinned,
            };
            let ws = self.find(w.workspace)?;
            let on = || self.monitor_with(&w.seen.rect, w.tiled());
            let on = || on().filter(|_| !w.seen.minimized);
            // A guest is still marked with where it belongs, however often we start meanwhile.
            let (name, on) = match &ws.home {
                Some(home) => (&home.name, Some(home.on)),
                None => (&ws.name, on().map(|monitor| Plate::of(&monitor.seen))),
            };
            Some((*win, make(*win, name, spot, on)?))
        });
        berths.collect()
    }

    // What was seen --------------------------------------------------------

    /// Who that is, for the user. One that was in sight, or had its menu there, and is not any
    /// more is nobody: Start that has closed, or a program in the tray whose menu has. The
    /// keyboard is of as little use there as on Explorer's desktop. One that has not been seen
    /// yet may be about to be, as Start is each time it opens.
    fn somebody(&mut self, front: Foreground, in_sight: bool) -> Foreground {
        let Foreground::Other(window) = front else {
            if front != Foreground::Nobody {
                self.unlisted = None;
            }
            return front;
        };
        let was = self.unlisted.filter(|(before, _)| *before == window);
        let seen = in_sight || was.is_some_and(|(_, seen)| seen);
        self.unlisted = Some((window, seen));
        match seen && !in_sight {
            true => Foreground::Desktop,
            false => front,
        }
    }

    fn look(&mut self, now: Millis, sight: Sight, old: bool, out: &mut Vec<Command>) {
        if !self.monitors.iter().any(|m| m.here) {
            return;
        }
        let first = !std::mem::replace(&mut self.started, true);
        let had = self.focus;
        let marked = |panels: &[Panel], window| panels.iter().any(|p| p.handle == window);
        self.old = old;
        let up = |win: WinId| {
            let is = |seen: &Seen| seen.win == win && !seen.minimized;
            let mut layers = sight.stack.iter();
            layers.any(|layer| matches!(layer, Layer::Win(seen) if is(seen)))
        };
        let front = match self.foreground {
            _ if !self.old => self.somebody(sight.foreground, sight.in_sight),
            known => known,
        };
        // Windows takes the keyboard from one that is minimised some ms later, and picks another.
        let front = match front {
            Foreground::Known(Focus::Win(win)) if !up(win) => Foreground::Nobody,
            front => front,
        };
        // A surface of the shell whose mark has just gone is in front for a moment longer. Who
        // had the keyboard has lost it all the same.
        let pending = self.asked.filter(|a| now < a.until);
        let closed = self.waiting_for_panel() && front != self.foreground;
        self.away = match front {
            Foreground::Other(_)
                if pending.is_none() && matches!(self.away, Away::Leaving | Away::Told) =>
            {
                Away::Elsewhere
            }
            Foreground::Other(_) if front == self.foreground => self.away,
            Foreground::Other(window) if !marked(&self.panels, window) => Away::Elsewhere,
            _ => Away::Here,
        };
        // When the panel closes Windows restores the previous window. Retry the same
        // request, with its original deadline. Don't count that restoration again as a
        // fresh choice in follow().
        let before = if closed && let Some(asked) = pending {
            // An admission can replace the pending request (the program the
            // chord started). It still gets its retry, but no second return.
            if front != Foreground::Nobody
                && self.panel_return.take() == Some(PanelReturn::First)
                && let Foreground::Known(Focus::Win(win)) = front
                && let Some(w) = self.windows.get(&win)
                && w.managed()
                && !self.visible(w.workspace)
            {
                self.panel_return = Some(PanelReturn::Again(win));
            }
            if front != Foreground::Known(asked.on) {
                self.ask_once_more(asked, out);
            }
            self.unchosen = front == Foreground::Nobody;
            front
        } else {
            self.last
        };
        // That a surface has gone is news once, though nobody is in front after it.
        let gone = match self.last {
            Foreground::Known(Focus::Panel(wished)) => !marked(&sight.panels, wished.handle),
            _ => false,
        };
        self.foreground = front;
        (self.popup_of, self.stranger) = (sight.popup_of, false);
        if gone || self.foreground != Foreground::Nobody {
            self.last = self.foreground;
        }

        let mut seen: Vec<Seen> = Vec::new();
        for layer in sight.stack {
            if let Layer::Win(window) = layer {
                seen.push(window);
            }
        }
        self.seen = seen.iter().map(|w| w.win).collect();
        let there: BTreeSet<WinId> = self.seen.iter().copied().collect();
        let gone = self.windows.keys().filter(|win| !there.contains(win));
        // Windows that closed or were minimised just now.
        let mut away: BTreeSet<WinId> = gone.copied().collect();
        // Those that have gone are still among them.
        for (win, w) in &mut self.windows {
            let after_ms = now.saturating_sub(w.since);
            if !w.let_in && after_ms >= FORGOTTEN && !std::mem::replace(&mut w.left_out, true) {
                let (win, class) = (*win, w.seen.class.clone());
                let who = Who { win, class };
                self.odd.push(Odd::NotLetIn { who, after_ms });
            }
        }
        for win in &away {
            if let Some(owner) = self.windows.get(win).and_then(|w| w.seen.owner) {
                let last = self.history.iter().find(|had| [*win, owner].contains(had));
                let tucked = Tucked {
                    owner,
                    minimized: false,
                    had: last == Some(win),
                };
                self.tucked.insert(*win, tucked);
            }
            self.forget(*win);
        }
        let (mut put_away, mut dropped) = (None, None);
        let mut taken_out = Vec::new();
        // Bottom first, so that the stack comes out in the order they are in.
        for window in seen.into_iter().rev() {
            match self.windows.get(&window.win) {
                Some(w) => {
                    let swept = self.shaken || self.jolted;
                    if window.minimized && !w.seen.minimized && !swept {
                        away.insert(window.win);
                        let pressed = self.pressed == Some(window.win) && w.up();
                        put_away = pressed.then_some(window.win).or(put_away);
                    }
                    // On a workspace that nobody sees we bring none up.
                    if w.seen.minimized
                        && !window.minimized
                        && !swept
                        && self.is_put_away(window.win)
                    {
                        taken_out.push(window.win);
                    }
                    self.returned |= w.seen.frozen && !window.frozen;
                    if w.lifted && !window.moving {
                        dropped = Some(window.win);
                    }
                    self.update(now, window);
                }
                None => self.open(now, window, first),
            }
        }
        if let Some(win) = put_away {
            self.put_away(now, win, out);
        }
        for win in taken_out {
            self.take_out(win);
        }
        let mouse = sight.under.map(|under| under.at);
        if let Some(win) = dropped.filter(|win| self.is_up(*win)) {
            self.drop_tile(now, win, mouse, out);
        }
        let owners = &self.windows;
        self.tucked.retain(|win, of| {
            let owner = owners.get(&of.owner);
            of.minimized |= owner.is_some_and(|owner| owner.seen.minimized);
            owner.is_some() && sight.hidden.contains(win)
        });
        self.replaced.retain(|asked| now < asked.until);
        let under = sight.under.map(|under| Under {
            on: self.lying(under),
            ..under
        });
        self.lies = under;
        // One that has moved is for `point`, which hears of it.
        let rests = |was: Under| under.is_some_and(|under| under.at == was.at);
        if self.pointer.is_none() {
            self.last_report = under.map(|under| under.at);
            self.put.clear();
        }
        if self.pointer.is_none_or(rests) {
            self.pointer = under.or(self.pointer);
        }
        // Before it is judged who has the keyboard.
        self.admit_early(now, out);
        self.heed(
            now,
            sight.panels,
            first,
            under.and_then(|under| under.on),
            out,
        );
        self.judge(now, had, before, &away, out);
        // On the active window no movement changes anything any more. A finger tells of none, and
        // neither does a program that puts the mouse there.
        let active = self.focus.map(Focus::Win);
        if let Some(under) = under.filter(|under| active.is_some() && under.on == active) {
            self.pointer = Some(under);
        }
        self.welcome(now, out);
        self.jump(out);
    }

    /// The user is back from another of Windows' own desktops. If the last window there was
    /// closed, one of ours got the keyboard. Those are on every desktop, so for Windows nobody
    /// here is missing it, and it goes to whoever had it last on the workspace.
    fn welcome(&mut self, now: Millis, out: &mut Vec<Command>) {
        if !self.returned || self.asked.is_some() {
            return;
        }
        match self.foreground {
            Foreground::Known(Focus::Win(_)) => self.returned = false,
            Foreground::Known(Focus::Empty(_)) => {
                self.returned = false;
                let on = self.top_here().and_then(|ws| self.best(ws));
                if let Some(on @ Focus::Win(_)) = on {
                    self.go(now, on, false, out);
                }
            }
            Foreground::Known(Focus::Panel(_))
            | Foreground::Nobody
            | Foreground::Desktop
            | Foreground::Other(_) => {}
        }
    }

    /// A look at nothing but who is in front.
    fn face(&mut self, now: Millis, win: WinId, out: &mut Vec<Command>) {
        let (had, before) = (self.focus, self.last);
        self.foreground = Foreground::Known(Focus::Win(win));
        (self.last, self.old) = (self.foreground, false);
        self.stranger = false;
        self.judge(now, had, before, &BTreeSet::new(), out);
    }

    /// What follows from who is in front.
    fn judge(
        &mut self,
        now: Millis,
        had: Option<WinId>,
        before: Foreground,
        away: &BTreeSet<WinId>,
        out: &mut Vec<Command>,
    ) {
        let stands = |core: &Self| {
            let monitors = core.monitors.iter().map(|m| (m.shown, m.special));
            let full = core.windows.values().filter(|w| w.full.is_some());
            (monitors.collect::<Vec<_>>(), full.count())
        };
        let stood = stands(self);
        self.follow(now, had, before, away, out);
        self.lead(now, out);
        if stands(self) != stood {
            // Floating windows count where they are from when they come on screen, and
            // from when they are no longer maximised.
            let seen: Vec<Seen> = self.windows.values().map(|w| w.seen.clone()).collect();
            for window in seen {
                self.update(now, window);
            }
        }
    }

    fn forget(&mut self, win: WinId) {
        for ws in &mut self.workspaces {
            ws.tree.remove(win);
        }
        self.history.retain(|other| *other != win);
        self.stack.retain(|other| *other != win);
        self.came_up.remove(&win);
        if let Some(w) = self.windows.remove(&win) {
            self.left(w.workspace);
        }
    }

    /// Notes a new window. It is not placed until the rules have run.
    fn open(&mut self, now: Millis, seen: Seen, first: bool) {
        let owner = seen.owner.and_then(|owner| self.windows.get(&owner));
        let owner = owner.filter(|w| w.managed()).map(|w| w.workspace);
        let on = self.monitor_at(&seen.rect);
        // Windows open before we were stay on their monitor. Later ones open where
        // the focus is, wherever Windows put them.
        let near = if first {
            on.map(Monitor::top)
        } else {
            self.top_here()
        };
        let near = near.or_else(|| self.monitors.first().map(Monitor::top));
        let Some(workspace) = owner.or(near) else {
            return;
        };
        let home = self.monitor_of(workspace);
        let between = on.zip(home).filter(|(on, home)| on.id != home.id);
        let rect = between.map_or(seen.rect, |(on, home)| {
            taken(&seen.rect, &on.seen, &home.seen)
        });
        let win = seen.win;
        let at = seen.rect;
        let floating = seen.owner.is_some() || seen.modal || seen.fixed;
        let covers = self
            .monitors
            .iter()
            .any(|m| m.here && m.seen.rect == seen.rect);
        let theirs = self.fills(&seen);
        // One with a title bar is only that big.
        let full = covers && !theirs && !seen.framed && !seen.elevated && !seen.on_top;
        let tucked = self.tucked.remove(&win);
        let back = tucked.filter(|of| of.minimized).map(|of| of.had);
        self.windows.insert(
            win,
            Win {
                seen,
                workspace,
                floating,
                pinned: false,
                full: full.then_some(Full::ByItself { maximized: false }),
                rect,
                away: None,
                placed: false,
                early: first,
                back,
                theirs,
                let_in: false,
                kept: false,
                way: None,
                stood: (first && owner.is_none()).then_some(workspace),
                since: now,
                first: at,
                left_out: false,
                aside: false,
                lifted: false,
                denied: false,
                stays_down: false,
                mark: None,
                loose_order: false,
                round: 0,
                took: None,
                closing: false,
                out: false,
                missed: Vec::new(),
            },
        );
        self.set_aside(win);
        self.sort(win);
    }

    /// It covers a monitor with the taskbar. A minimised one counts by where it comes back to.
    fn fills(&self, seen: &Seen) -> bool {
        let mut here = self.monitors.iter().filter(|m| m.here);
        is_bare(seen) && !seen.frozen && here.any(|m| seen.rect.covers(&m.seen.rect))
    }

    fn update(&mut self, now: Millis, seen: Seen) {
        let win = seen.win;
        let rect = seen.rect;
        let wanted = self.wanted.rects.get(&win).copied();
        let mut here = self.monitors.iter().filter(|m| m.here);
        let covers = here.any(|m| m.seen.rect == rect);
        let shown = self.windows.get(&win).map(|w| w.workspace);
        let shown = shown.is_some_and(|ws| self.visible(ws));
        let shaken = self.shaken || self.jolted;
        let fills = !shaken && self.fills(&seen);
        let pressed = self.pressed == Some(win);
        let Some(w) = self.windows.get_mut(&win) else {
            return;
        };
        if w.took.is_some_and(|(asked, _)| asked == rect.size()) {
            // So it was only slow, or has thought better of it.
            w.took = None;
        }
        let was = w.managed();
        w.theirs |= fills && !w.placed && !w.kept && w.full.is_none();
        let by_hand = seen.moving || w.seen.moving;
        let moved = w.seen.rect != rect || w.seen.framed != seen.framed;
        // Its button was pressed, once to maximise it and once to undo that. What we ask of
        // a window undoes it as well, but not when it is where we want it. When a button went down
        // elsewhere since, also in the window itself, its program has maximised it, or a key that we
        // don't hear of, and it stays a tile. It does so when the button comes up, which we may hear of after we see it.
        let news = w.placed && !w.seen.minimized && w.seen.maximized != seen.maximized;
        let maximizes = news && seen.maximized && pressed;
        let restores = news && !seen.maximized && wanted == Some(w.seen.rect);
        let comes_up = w.seen.minimized && !seen.minimized;
        if comes_up || w.seen.frozen {
            // It is where Windows had it, which may not be where it belongs now.
            w.out = w.placed;
        }
        if comes_up && std::mem::take(&mut w.stays_down) {
            (w.round, w.mark) = (w.round + 1, None);
        } else if comes_up && !w.down() {
            self.came_up.insert(win);
        }
        if wanted == Some(rect) && !seen.minimized {
            w.out = false;
            if !w.loose_order {
                // However late, it has come.
                w.mark = w.mark.filter(|mark| *mark != Reason::Fights);
            }
            if moved {
                // Its calls arrive in the order they were made in.
                w.missed.clear();
            }
        } else if w.missed.contains(&rect) {
            w.out = true;
        }
        w.seen = seen;
        let is = w.managed();
        if was && !is {
            let ws = w.workspace;
            w.full = None;
            if let Some(tree) = self.tree(ws) {
                tree.remove(win);
            }
            self.sort(win);
            self.left(ws);
            return;
        }
        if !is {
            return;
        }
        if !was {
            if let Some(ws) = self.monitor_at(&rect).map(Monitor::top) {
                let w = self.windows.get_mut(&win).expect("just updated");
                (w.workspace, w.rect) = (ws, rect);
            }
            self.sort(win);
            return;
        }
        if self.carried.is_some_and(|carried| carried.win == win) {
            // It goes where the mouse goes, whatever its program does with it meanwhile.
            return;
        }
        let unheeded = self.shaken || self.jolted;
        if w.seen.minimized || unheeded {
            return;
        }
        // By its title bar. As with Super and the mouse it leaves its room to the others at once, and
        // is no longer full. That it is to be moved and not sized shows when it has moved.
        let lifts = w.seen.moving && w.tiled();
        if lifts && wanted.is_some_and(|place| is_moved(&place, &rect)) {
            w.float(true);
            (w.full, w.lifted) = (None, true);
            self.sort(win);
        }
        let w = self.windows.get_mut(&win).expect("just updated");
        let steady = moved && w.placed && !w.seen.moving;
        let maximized = w.full == Some(Full::Maximized);
        // First of all, as it may stop being maximised for it.
        let fills = steady && covers && !w.seen.framed && wanted != Some(rect);
        if fills && (maximized || w.full.is_none()) {
            w.full = Some(Full::ByItself { maximized });
            self.sort(win);
            return;
        }
        if maximizes && w.full.is_none() {
            w.full = Some(Full::Maximized);
            self.sort(win);
            return;
        }
        if restores && maximized {
            w.full = None;
            self.sort(win);
            return;
        }
        if wanted == Some(rect) {
            return;
        }
        if let Some(Full::ByItself { maximized }) = w.full
            && steady
        {
            w.full = maximized.then_some(Full::Maximized);
            self.sort(win);
        } else if w.full.is_none() && !w.placed {
            if !w.floating {
                w.rect = rect;
            }
        } else if w.full.is_none() && w.floating && shown {
            // A floating window is where it and the user put it.
            if w.seen.moving || (w.seen.answering && !w.out) {
                (w.rect, w.away) = (rect, None);
                self.settle_float(win, (!by_hand).then_some(now));
            }
        }
    }

    /// Takes a floating window to the workspace on screen where it now is. `by_itself`
    /// says when, if neither a hand nor a request has taken it there.
    fn settle_float(&mut self, win: WinId, by_itself: Option<Millis>) {
        let w = &self.windows[&win];
        let (rect, ws) = (w.rect, w.workspace);
        let Some(there) = self.monitor_at(&rect) else {
            return;
        };
        let (id, top) = (there.id, there.top());
        let Some(old) = self.monitor_of(ws).filter(|m| m.id != id) else {
            return;
        };
        if let Some(now) = by_itself {
            // A program can do that, and so can Windows: nobody knows yet how often.
            let odd = Odd::MovedByItself {
                who: self.who(win),
                from: old.spot(),
                to: there.spot(),
                settled_ms: now.saturating_sub(self.settled_at),
            };
            self.odd.push(odd);
        }
        self.go_over(win, id, top);
    }

    /// Takes a floating window to this workspace on this monitor, and it stays where it is.
    fn go_over(&mut self, win: WinId, to: MonitorId, ws: WorkspaceId) {
        let rect = self.windows[&win].rect;
        let family = self.family(win);
        self.send(&family, ws);
        if let Some(w) = self.windows.get_mut(&win) {
            w.rect = rect;
        }
        if self.focus.is_some_and(|focus| family.contains(&focus)) {
            self.here = Some(to);
        }
    }

    /// Works out what the foreground means: Windows agreeing with us, the user
    /// choosing, or Windows choosing because the focused window went away. `before` is
    /// the last that was in front before this look.
    fn follow(
        &mut self,
        now: Millis,
        had: Option<WinId>,
        before: Foreground,
        away: &BTreeSet<WinId>,
        out: &mut Vec<Command>,
    ) {
        let nobody = self.foreground == Foreground::Nobody;
        // The first return can come after the request has expired. Between
        // returns the requested window getting focus is not a new choice.
        let retry = matches!(self.panel_return, Some(PanelReturn::Again(_)))
            && self.asked.is_some_and(|a| self.is_in_front(a.on));
        let returned = if !nobody && self.foreground != before && !retry {
            self.panel_return.take()
        } else {
            None
        };
        let unchosen = std::mem::take(&mut self.unchosen);
        // A window or a surface of the shell. Nobody chose what Windows puts there instead.
        let left = match before {
            Foreground::Known(Focus::Win(win)) => away.contains(&win),
            Foreground::Known(Focus::Panel(wished)) => {
                !self.panels.iter().any(|p| p.handle == wished.handle)
            }
            _ => false,
        };
        let gone = left;
        let left = left || unchosen;
        // Nor when somebody we do not list is there first, as long as our request stands.
        let known = matches!(self.foreground, Foreground::Known(_));
        let stands = self.asked.is_some_and(|asked| now < asked.until);
        self.unchosen = left && !known && (nobody || gone || stands);
        if had.is_some_and(|win| away.contains(&win)) {
            if self.exclusive().is_none() || !self.focus.is_some_and(|win| self.is_up(win)) {
                self.nobody();
            }
            if self.exclusive().is_some() {
                if self.keys == Keys::Active {
                    self.give(Keys::Nobody, By::Loss);
                }
                self.give_back(now, out);
                return;
            }
            let Some(on) = self.top_here().and_then(|ws| self.best(ws)) else {
                return;
            };
            if self.is_in_front(on) {
                self.asked = None;
                self.give(Keys::Active, By::Choice);
                if let Focus::Win(win) = on {
                    self.hold(win);
                }
            } else {
                self.go(now, on, true, out);
            }
            return;
        }
        if self.shaken {
            // What has the keyboard now is looked at when the monitors have settled. A
            // request that came meanwhile still ends as any other.
            let agreed = |a: &Asked| self.is_in_front(a.on);
            let agreed = self.asked.as_ref().is_some_and(agreed);
            self.asked = self.asked.filter(|a| !agreed && now < a.until);
            return;
        }
        let jolted = !self.old && std::mem::take(&mut self.jolted);
        self.unchosen |= jolted && nobody;
        let low = |win: &WinId| self.is_up(*win) && self.windows[win].seen.minimized;
        if jolted && let Some(win) = self.focus.filter(low) {
            // The keyboard was taken from it when Windows minimised it.
            self.go(now, Focus::Win(win), true, out);
            return;
        }
        if gone
            && nobody
            && let Some(asked) = self.asked
        {
            // Who was in front when we asked has closed since, perhaps for that very reason, as
            // a box does that closes when it loses the keyboard. Windows says yes then, forgets
            // it, and nothing tells us (noren-hypr-dropdown). So it is asked once more. It is
            // the same request, and it does not last any longer for it.
            self.ask_once_more(asked, out);
            return;
        }
        let mut news = jolted || unchosen || self.foreground != before;
        if let Some(asked) = self.asked {
            if self.is_in_front(asked.on) {
                self.asked = None;
                self.replaced.clear();
                self.came_up.clear();
                return;
            } else if now >= asked.until {
                // Windows has the last word. What it chose is shown, as if the user
                // had picked it: nobody should type into a window they cannot see.
                news = true;
                let beneath = self.keys != Keys::Active;
                self.refuse(asked.on);
                if self.keys != Keys::Active {
                    // The next one that wants it for itself alone.
                    self.last = self.foreground;
                    self.give_back(now, out);
                    return;
                }
                self.focus = match self.foreground {
                    Foreground::Known(Focus::Win(win)) if self.windows.contains_key(&win) => {
                        Some(win)
                    }
                    _ => self.focus.filter(|_| beneath),
                };
                // Whoever comes after nobody now is news.
                self.last = self.foreground;
            }
        }
        if !news {
            return;
        }
        let alone = self.exclusive().is_some();
        if alone || self.keys != Keys::Active {
            // One that is new takes nothing from a surface of the shell, nor does an empty
            // desk or Explorer's. One that is picked does, but not while a surface wants the keyboard for
            // itself alone.
            let on_panel = matches!(self.keys, Keys::Panel(_));
            let picked = |win: &WinId| self.windows.get(win).is_some_and(|w| w.placed);
            let stays = match self.foreground {
                Foreground::Known(Focus::Empty(_)) if self.keys == Keys::Nobody => return,
                Foreground::Known(on) if self.holder() == Some(on) => return,
                Foreground::Known(Focus::Win(win)) => alone || on_panel && !picked(&win),
                Foreground::Known(Focus::Panel(_)) => alone,
                Foreground::Known(Focus::Empty(_)) | Foreground::Desktop => true,
                Foreground::Nobody | Foreground::Other(_) => false,
            };
            // Nobody has taken it when one that was seen there has gone.
            let nobody = self.foreground == Foreground::Desktop && self.unlisted.is_some();
            if stays && (nobody || !self.gives_way() || self.exclusive().is_some()) {
                self.gave_back = alone;
                match self.asked {
                    // Somebody has come between, and it is the same request.
                    Some(asked) if self.holder() == Some(asked.on) => {
                        self.ask_once_more(asked, out)
                    }
                    _ => self.give_back(now, out),
                }
                return;
            }
        }
        let win = match self.foreground {
            Foreground::Known(Focus::Win(win)) => win,
            Foreground::Known(Focus::Empty(monitor)) => {
                self.came_up.clear();
                let its = self.monitor(monitor).filter(|m| m.here);
                let mouse = self.lies.map(|under| under.at);
                let clicked = its
                    .zip(mouse)
                    .is_some_and(|(m, (x, y))| m.seen.rect.contains(x, y));
                if self.focus.is_none() && !clicked && matches!(before, Foreground::Other(_)) {
                    // Start, say, has gone and left it to who had it before. Meanwhile the mouse
                    // can have made another monitor the active one.
                    self.give_back(now, out);
                } else if self.asked.is_none() && its.is_some() {
                    (self.focus, self.here) = (None, Some(monitor));
                }
                return;
            }
            Foreground::Known(Focus::Panel(wished)) => {
                // The shell or the user has seen to that.
                if self.asked.is_none() {
                    self.give(Keys::Panel(wished.handle), By::Choice);
                }
                return;
            }
            Foreground::Nobody | Foreground::Desktop | Foreground::Other(_) => return,
        };
        let came_up = self.came_up.remove(&win);
        if !came_up {
            self.came_up.clear();
        }
        let Some(w) = self.windows.get(&win).filter(|w| w.placed) else {
            return;
        };
        let (ws, managed) = (w.workspace, w.managed());
        let ours = |asked: &Asked| asked.on == Focus::Win(win);
        if self.asked.is_some() && self.replaced.iter().any(ours) {
            return;
        }
        if self.asked.is_some_and(|asked| asked.behind == Some(win)) {
            return;
        }
        // Nor did anybody choose what came to the front as the monitors changed, or to close.
        // The second is good for once: one that is still there then has a question.
        // When a window closes, Windows gives the keyboard to whoever had it before, some ms
        // later (noren-probe-closes). We have asked for another by then, a box's own window
        // say, and that stands. Once: whoever comes next was picked by the user.
        let unasked = left && self.asked.is_some();
        let closes = |w: &mut Win| std::mem::take(&mut w.closing);
        let closes = !self.is_top(ws) && self.windows.get_mut(&win).is_some_and(closes);
        let restored = match returned {
            Some(PanelReturn::First) => !self.visible(ws),
            Some(PanelReturn::Again(old)) => old == win && !self.visible(ws),
            None => false,
        };
        let left = left || jolted || closes || restored;
        let overrule = self.asked.is_some_and(|asked| asked.overrule);
        let on = match self.asked {
            Some(asked) => Some(asked.on),
            None => self.top_here().and_then(|ws| self.best(ws)),
        };
        // One that WE brought up is not taken as chosen the first time it is in front. We ask
        // Windows not to, and it puts such a window in front all the same. That is over at
        // the next change of who is in front. On a workspace nobody sees we bring none up.
        let ours = came_up && self.visible(ws);
        if came_up && !ours {
            let on = self.monitor_of(ws).map(Monitor::spot).unwrap_or_default();
            let (who, settled_ms) = (self.who(win), now.saturating_sub(self.settled_at));
            self.odd.push(Odd::CameUpInFront {
                who,
                on,
                settled_ms,
            });
        }
        let ours = ours && on != Some(Focus::Win(win));
        if unasked && self.keys != Keys::Active {
            self.give_back(now, out);
            return;
        }
        if unasked || managed && (ours || !self.is_top(ws) && (left || overrule)) {
            if let Some(on) = on {
                self.go(now, on, false, out);
                if restored && returned == Some(PanelReturn::First) {
                    self.panel_return = Some(PanelReturn::Again(win));
                }
            }
            return;
        }
        self.asked = None;
        self.give(Keys::Active, By::Choice);
        if self.is_put_away(win) {
            self.take_out(win);
        }
        if managed {
            self.show(self.windows[&win].workspace);
        }
        self.hold(win);
    }

    /// Windows also puts a window in front that takes no input, for whoever asks it to.
    /// Then its dialog is asked for: once, as Windows may not let us.
    fn lead(&mut self, now: Millis, out: &mut Vec<Command>) {
        if self.asked.is_some() || self.shaken || self.foreground == Foreground::Nobody {
            return;
        }
        let Foreground::Known(Focus::Win(win)) = self.foreground else {
            self.led = None;
            return;
        };
        let dialog = self.dialog_in_sight(win).filter(|dialog| *dialog != win);
        let led = std::mem::replace(&mut self.led, dialog.map(|_| win));
        if led != Some(win)
            && let Some(dialog) = dialog
            && self.may_have(Focus::Win(dialog))
        {
            self.go(now, Focus::Win(dialog), false, out);
        }
    }

    /// The mouse has moved. What it is on now gets the keyboard if it is a surface of the shell
    /// that wants it, or the active window. Any other window gets it only if the mouse has come
    /// onto it from elsewhere, and so not when the user has just gone away from it with a key.
    /// Beside a surface that wants the keyboard for itself alone nobody else gets it.
    ///
    /// The monitor that it is on is the active one, whatever lies there and whoever is in front, and
    /// that takes the keyboard from nobody: Hyprland's misc:mouse_move_focuses_monitor. On a window
    /// that counts, too, only if it has come onto it. An open special workspace keeps the mouse to
    /// itself. The monitor and interactive shell surfaces follow even with click-to-focus.
    fn point(&mut self, now: Millis, under: Under, out: &mut Vec<Command>) {
        let on = self.lying(under);
        let under = Under { on, ..under };
        self.lies = Some(under);
        if let Some(reach) = self.reach.take_if(|reach| reach.at == under.at) {
            self.pick_up(now, under, reach, out);
        }
        if self.carried.is_some() {
            self.pointer = Some(under);
            self.bring(under.at);
            return;
        }
        // The screen of a remote desktop sends every place that we put it at back as a movement, after
        // the next request as well (tmp-echo). Nobody has moved it there, and the keyboard stays. A
        // pixel further it is a hand, as in Hyprland.
        let (x, y) = under.at;
        if self.put.contains(&(x, y)) {
            return;
        }
        // After a jump, even a move back to the last reported pixel is real.
        let still = self.put.is_empty() && self.last_report == Some(under.at);
        self.put.clear();
        self.last_report = Some(under.at);
        let was = self.pointer;
        // Start, say. What the mouse comes onto now counts for the keyboard when that has gone.
        let theirs = matches!(self.foreground, Foreground::Other(_));
        if !theirs {
            self.pointer = Some(under);
        }
        let busy = self.windows.values().any(|w| w.seen.moving);
        let Some(was) = was.filter(|_| !busy) else {
            return;
        };
        let mut monitors = self.monitors.iter().filter(|m| m.here);
        let there = monitors.find(|m| m.seen.rect.contains(x, y));
        let here = self.here.and_then(|m| self.monitor(m));
        let (Some(here), Some(there)) = (here, there) else {
            return;
        };
        let (special, there, top) = (here.special, there.id, there.top());
        // A report can precede the cursor. It still counts for a popup's keyboard.
        if !still && special.is_none() && (was.on != on || !matches!(on, Some(Focus::Win(_)))) {
            self.here = Some(there);
        }
        if theirs {
            // What is on its way to an empty desk goes to the active monitor's.
            if let (Some(asked), Some(here)) = (self.asked, self.here) {
                let on = Focus::Empty(here);
                if matches!(asked.on, Focus::Empty(_)) && asked.on != on {
                    self.ask_once_more(Asked { on, ..asked }, out);
                }
            }
            return;
        }
        let alone = self.exclusive();
        let win = match on {
            Some(Focus::Panel(wished)) => {
                let free = alone.is_none_or(|alone| alone == wished.handle);
                if free && self.give(Keys::Panel(wished.handle), By::Rule) {
                    self.give_back(now, out);
                    return;
                }
                None
            }
            // Without hover focus a window is like empty space here. The monitor still
            // changes and, if the desk has the keyboard, its backdrop must change too.
            Some(Focus::Win(win)) => self.style.follow_mouse.then_some(win),
            Some(Focus::Empty(_)) | None => None,
        };
        // An open special workspace keeps the mouse to itself.
        let reach = special.unwrap_or(top);
        let free = |win: &WinId| {
            let reached = self.windows.get(win).is_some_and(|w| match w.managed() {
                true => w.workspace == reach,
                false => special.is_none(),
            });
            alone.is_none() && reached && self.may_have(Focus::Win(*win))
        };
        // Its dialog is an ordinary window, and can be on a hidden workspace.
        let win = win.filter(free).and_then(|win| self.dialog_in_sight(win));
        let Some(win) = win else {
            // The keyboard of an empty desk is the active monitor's.
            if matches!(self.holder(), Some(Focus::Empty(_))) {
                self.give_back(now, out);
            }
            return;
        };
        if self.focus == Some(win) {
            self.give(Keys::Active, By::Rule);
            self.give_back(now, out);
        } else if was.on != on {
            self.go(now, Focus::Win(win), false, out);
        }
    }

    /// What lies there of what may be seen. Windows puts whatever window was used last in front
    /// when a surface goes, also one of a hidden workspace: then it is what that one covers.
    /// And it passes over a window that waits for its dialog, to whatever is beneath.
    fn lying(&self, under: Under) -> Option<Focus> {
        let named = match under.on {
            Some(Focus::Win(win)) => Some(win),
            Some(Focus::Panel(_) | Focus::Empty(_)) => return under.on,
            // It lies on whatever window is there.
            None if under.other => return None,
            None => None,
        };
        let (x, y) = under.at;
        let hidden = |w: &Win| w.managed() && !self.visible(w.workspace);
        let there = |w: &&Win| {
            let down = w.seen.minimized || w.seen.frozen;
            w.seen.rect.contains(x, y) && !down && !hidden(w)
        };
        let win = |win: &WinId| self.windows.get(win);
        let above = self.seen.iter().take_while(|win| Some(**win) != named);
        let mut above = above.filter_map(win).filter(there);
        let deaf = above.find(|w| w.seen.waits_for.is_some());
        let covers = named.and_then(|named| win(&named)).is_some_and(hidden);
        let instead = match deaf {
            None if covers => self.seen.iter().filter_map(win).find(there),
            deaf => deaf,
        };
        match instead {
            None if covers => None,
            None => under.on,
            Some(w) => Some(Focus::Win(w.seen.win)),
        }
    }

    fn learn(&mut self, finding: Finding) {
        let win = finding.window();
        let room = self.room_of(win).map(|room| room.size());
        let wanted = self.wanted.rects.get(&win).map(|rect| rect.size());
        let Some(w) = self.windows.get_mut(&win) else {
            return;
        };
        match finding {
            Finding::Limit { asked, got, .. } => {
                // One that has kept a size of its own was asked for that. What it will not
                // take is still the room its tile has.
                let room = room.filter(|_| wanted == Some(asked));
                w.took = Some((room.unwrap_or(asked), got));
                w.settled();
            }
            Finding::Fights { over, .. } => {
                // Nothing the user arranged changes for it. It keeps its tile and its place in
                // the tree, and nobody asks it again until its next round.
                w.mark = Some(Reason::Fights);
                match over {
                    Property::Order => w.loose_order = true,
                    Property::Place => {
                        w.stays_down = w.seen.minimized;
                        w.settled();
                    }
                }
            }
            Finding::Denied(_) => {
                w.denied = true;
                let ws = w.workspace;
                if let Some(tree) = self.tree(ws) {
                    tree.remove(win);
                }
                self.sort(win);
                self.left(ws);
            }
        }
    }

    /// Lets go of the monitors that the look switches off. The same comes from
    /// [`Settling`](crate::Settling) a moment later, and whoever looks before that is not
    /// to find them. `first` when nothing has been placed yet: then the windows on them
    /// are not taken to be on a workspace of theirs.
    fn leave_out(&mut self, now: Millis, first: bool, out: &mut Vec<Command>) {
        if self.shaken {
            // What the monitors come to is said without them.
            return;
        }
        let here = self.monitors.iter().filter(|m| m.here);
        let off = |m: &&Monitor| m.seen.begins_with(&self.style.disabled);
        let (off, left): (Vec<&Monitor>, Vec<&Monitor>) = here.partition(off);
        if off.is_empty() {
            return;
        }
        let off = off.iter().map(|m| (m.id, m.seen.clone()));
        let off: BTreeMap<MonitorId, MonitorSeen> = off.collect();
        let left = left.into_iter().map(|m| m.seen.clone()).collect();
        let early = self.windows.values().filter(|w| first && !w.placed);
        let early = early.filter_map(|w| {
            let from = self.find(w.workspace)?.monitor;
            Some((w.seen.win, off.get(&from)?.clone()))
        });
        let early: Vec<(WinId, MonitorSeen)> = early.collect();
        self.set_monitors(now, left, out);
        if self.dark {
            return;
        }
        for (win, from) in early {
            let Some(there) = self.monitor_at(&self.windows[&win].seen.rect) else {
                return;
            };
            let (top, there) = (there.top(), there.seen.clone());
            let w = self.windows.get_mut(&win).expect("just looked up");
            (w.workspace, w.away) = (top, None);
            w.stood = w.stood.map(|_| top);
            w.rect = taken(&w.seen.rect, &from, &there);
        }
    }

    /// Nothing has had its place yet, and there is no monitor to have one on. The windows are
    /// taken in when there is, from where they are then.
    fn start_over(&mut self) {
        let mut monitors = std::mem::take(&mut self.monitors);
        monitors.iter_mut().for_each(|m| m.here = false);
        *self = Self {
            monitors,
            style: std::mem::take(&mut self.style),
            begun: self.begun,
            gaps: std::mem::take(&mut self.gaps),
            painting: std::mem::take(&mut self.painting),
            odd: std::mem::take(&mut self.odd),
            asks: self.asks,
            next_workspace: self.next_workspace,
            shaken: self.shaken,
            dark: self.dark,
            ..Self::default()
        };
    }

    /// These are not the monitors there are now. Not counting their work areas: a bar moves no
    /// window from one to another. The first set is a change only when it is none.
    fn changes(&self, set: &[MonitorSeen]) -> bool {
        let first = self.monitors.is_empty() && !self.dark;
        let mut here = self.monitors.iter().filter(|m| m.here);
        let as_before = here.clone().count() == set.len()
            && here.all(|m| {
                let is = |new: &MonitorSeen| (&new.path, new.rect) == (&m.seen.path, m.seen.rect);
                set.iter().any(is)
            });
        set.is_empty() || !first && !as_before
    }

    /// The monitors have settled.
    fn set_monitors(&mut self, now: Millis, set: Vec<MonitorSeen>, out: &mut Vec<Command>) {
        let shaken = std::mem::replace(&mut self.shaken, set.is_empty());
        // Nobody says beforehand that one has another size, place or work area.
        let changed = |old: &Monitor| {
            let is = |new: &&MonitorSeen| {
                let (a, b) = (&old.seen, *new);
                (&a.make, &a.model, &a.serial, &a.path) == (&b.make, &b.model, &b.serial, &b.path)
            };
            let new = set.iter().find(is).filter(|_| old.here);
            new.is_some_and(|new| (new.rect, new.work) != (old.seen.rect, old.seen.work))
        };
        let shaken = shaken || self.monitors.iter().any(changed);
        self.dark = set.is_empty();
        if self.dark {
            if !self.taken_up && !self.windows.values().any(|w| w.placed) {
                self.start_over();
            }
            return;
        }
        self.settled_at = now;
        if shaken {
            self.jolted = true;
            // Windows has moved the mouse as well, into the middle of a monitor. From where it lies
            // now it is a hand again.
            self.pointer = None;
            // Windows has moved windows meanwhile, and where each was is asked for again. A
            // floating one would be taken to belong where Windows has put it.
            for w in self.windows.values_mut() {
                w.out = w.placed;
            }
        }
        let same = |a: &MonitorSeen, b: &MonitorSeen| {
            (&a.make, &a.model, &a.serial) == (&b.make, &b.model, &b.serial)
        };
        // So that two alike do not trade places, those on the port they had come first,
        // and then those in the place they had.
        let port = |a: &MonitorSeen, b: &MonitorSeen| a.path == b.path;
        let place = |a: &MonitorSeen, b: &MonitorSeen| (a.rect.x, a.rect.y) == (b.rect.x, b.rect.y);
        let any = |_: &MonitorSeen, _: &MonitorSeen| true;
        let mut known: Vec<Option<MonitorId>> = vec![None; set.len()];
        for alike in [port, place, any] {
            for (at, new) in set.iter().enumerate() {
                if known[at].is_some() {
                    continue;
                }
                let mut old = self.monitors.iter();
                let old = old.find(|old| {
                    same(&old.seen, new) && alike(&old.seen, new) && !known.contains(&Some(old.id))
                });
                known[at] = old.map(|old| old.id);
            }
        }
        for monitor in &mut self.monitors {
            monitor.here = false;
        }
        for (new, known) in set.into_iter().zip(known) {
            let Some(id) = known else {
                self.monitors.push(Monitor {
                    id: MonitorId(self.monitors.len() as u32 + 1),
                    seen: new,
                    here: true,
                    // None yet: `fill` finds or makes one.
                    shown: WorkspaceId(0),
                    own: None,
                    special: None,
                });
                continue;
            };
            let monitor = self.monitor_mut(id).expect("known");
            let old = std::mem::replace(&mut monitor.seen, new);
            monitor.here = true;
            let (from, to, work) = (old.rect, monitor.seen.rect, monitor.seen.work);
            let here = self.workspaces.iter().filter(|ws| ws.monitor == id);
            let guests: BTreeMap<WorkspaceId, bool> =
                here.map(|ws| (ws.id, ws.home.is_some())).collect();
            if from != to {
                for w in self.windows.values_mut() {
                    match guests.get(&w.workspace) {
                        // `away` is about its own monitor.
                        Some(true) => w.rect = moved_along(&w.rect, &from, &to),
                        Some(false) => {
                            // From where it was put, whatever sizes there have been since.
                            let (rect, on) = w.away.unwrap_or((w.rect, from));
                            w.rect = moved_along(&rect, &on, &to);
                            w.away = (on.size() != to.size()).then_some((rect, on));
                        }
                        None => {}
                    }
                }
            }
            // A bar comes seconds after us and goes before we do. A floating window does not go
            // along with it, or each start would leave it lower. It only goes out from under it,
            // where Windows has moved it already, and stays there. The same goes for where one of
            // ours is to float later, that is a tile now or full or on a workspace nobody sees.
            if old.work != work {
                for w in self.windows.values_mut().filter(|w| w.managed()) {
                    if guests.contains_key(&w.workspace) && to.covers(&w.rect) {
                        let Rect { x, y, .. } = w.rect.within(&work);
                        w.rect = Rect { x, y, ..w.rect };
                    }
                }
            }
        }
        let present = |m: &MonitorId| self.monitor(*m).is_some_and(|m| m.here);
        let first = self.monitors.iter().find(|m| m.here).map(|m| m.id);
        let Some(refuge) = self.here.filter(present).or(first) else {
            return;
        };
        for at in 0..self.workspaces.len() {
            let ws = &self.workspaces[at];
            let (id, monitor) = (ws.id, ws.monitor);
            if let Some(home) = ws.home.clone()
                && let Some(back) = self.back_at(&home)
            {
                self.rehome(id, back, false);
                self.workspaces[at].name = home.name;
            } else if !present_in(&self.monitors)(&monitor) {
                self.rehome(id, refuge, true);
            }
        }
        self.fill();
        self.take_pinned();
        let focused = self.focus.and_then(|win| self.windows.get(&win));
        let focused = focused.filter(|w| w.managed()).map(|w| w.workspace);
        if let Some(ws) = focused.filter(|ws| !self.is_top(*ws)) {
            // Its monitor has gone. It keeps the keyboard, as on Hyprland, and is to be seen.
            self.show(ws);
        }
        let there = focused.and_then(|ws| self.monitor_of(ws));
        let there = there.map(|m| m.id).or(Some(refuge));
        let was = std::mem::replace(&mut self.here, there);
        if self.started
            && !self.waits()
            && self.focus.is_none()
            && was != self.here
            && let Some(on) = self.top_here().and_then(|ws| self.best(ws))
        {
            // What had the focus was our own window on a monitor that has gone.
            self.go(now, on, false, out);
        }
    }

    /// Notes whose place has changed, and who is not there yet.
    pub(crate) fn expect(&mut self, old: &Wanted) {
        for (win, rect) in &self.wanted.rects {
            let before = old.rects.get(win);
            if before != Some(rect)
                && let Some(w) = self.windows.get_mut(win)
            {
                w.missed.extend(before.filter(|_| w.out));
                w.out = w.seen.rect != *rect;
            }
        }
    }
}

fn present_in(monitors: &[Monitor]) -> impl Fn(&MonitorId) -> bool + '_ {
    move |id| monitors.iter().any(|m| m.id == *id && m.here)
}

/// Where a window goes with its monitor. That monitor may be elsewhere now, and then the window
/// has the same place on it. If it is smaller the window has to end inside it.
fn moved_along(rect: &Rect, from: &Rect, to: &Rect) -> Rect {
    if from.size() == to.size() {
        let (x, y) = (rect.x + to.x - from.x, rect.y + to.y - from.y);
        return Rect { x, y, ..*rect };
    }
    rect.carried(from, to)
}

/// A hand has moved it and not sized it: that leaves one of two opposite edges where it was. The size
/// itself says nothing, as a program changes it for a monitor with another scale.
fn is_moved(from: &Rect, to: &Rect) -> bool {
    let across = from.x != to.x && from.right() != to.right();
    let down = from.y != to.y && from.bottom() != to.bottom();
    across || down
}

/// What a game looks like, but for its size: it has no title bar, and somebody can sit in it. What
/// asks not to be activated or lets the mouse through only lies over the others, as a counter does.
/// One that is maximised fills a monitor as well while there is no strip for a bar.
fn is_bare(seen: &Seen) -> bool {
    !(seen.framed || seen.maximized || seen.no_activate || seen.through)
}

/// Where a window goes that is taken to another monitor: to the same place, and there no bar is
/// to be over it.
fn taken(rect: &Rect, from: &MonitorSeen, to: &MonitorSeen) -> Rect {
    rect.carried(&from.rect, &to.rect).within(&to.work)
}
