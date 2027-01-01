//! A desk in memory, with the ways of Windows that matter to a tiler, and apps
//! that misbehave on request. Calls take effect at the next look, as they do when
//! each window's own thread carries them out.
//!
//! What it copies from Windows, each measured in the Sandbox or on the test desk:
//! activating a window raises it; a closed window hands the foreground to whatever
//! had it before, hidden or not; owned windows stay above their owner and go where
//! it goes; a minimised window takes its own dialogs off the screen, though not theirs, and
//! brings them back; putting an always-on-top window under another clears that flag; a
//! minimised window that comes up takes the foreground; for a moment after a focus call nobody has
//! it; an elevated window refuses every call. That Windows moves or minimises the windows
//! of a monitor that goes is from its documentation.

use crate::berth::Berth;
use crate::desk::{Call, Desk, Insisted, Place};
use crate::edge::{Outline, Trim};
use crate::geom::Rect;
use crate::input::{
    Focus, Foreground, Layer, Millis, MonitorId, Panel, Seen, Sight, Title, Under, WinId, Wish,
    Wished,
};
use crate::surfaces::{Wallpaper, plan_layers};
use crate::wanted::{Slot, Stage, Surface};
use std::collections::BTreeMap;

/// The shell's window with the wallpaper, in the stack. It is none that we may manage.
const WALLPAPER: Slot = Slot::Win(WinId(0));

/// Start, or whatever else of Windows' own is in front.
const START: u64 = 0x5_7a27;
/// Windows' number for a popup of a program's.
const POPUP: u64 = 0x5_7a28;

/// One program with one window.
#[derive(Clone, Debug)]
pub struct App {
    pub seen: Seen,
    /// It will not be smaller than this.
    pub least: (i32, i32),
    /// It will not be larger than this.
    pub most: (i32, i32),
    /// It comes to the top each time it finds itself hidden.
    pub pushy: bool,
    /// The same, and so soon that no look finds it under one.
    pub springs: bool,
    /// It goes back here each time it finds itself elsewhere.
    pub stubborn: Option<Rect>,
    /// It takes the size it is given, and makes itself this large again each time it
    /// finds itself smaller.
    pub insists: Option<(i32, i32)>,
    /// It minimises itself so many times more when it finds itself up.
    pub sinks: usize,
    /// It takes messages, and what it is to do with its window has to wait.
    pub dawdles: bool,
    /// So many of those things it does all the same, the oldest first.
    pub heeds: usize,
    /// It was called to the front while it was minimised, and is there once it comes up.
    pub called_up: bool,
    /// It is off the screen, as the window it belongs to is minimised.
    pub tucked: bool,
    /// It asks a question instead of closing.
    pub asks_first: bool,
    /// Told to close it comes to the front, and is gone a while later: with [`FakeDesk::quit`].
    pub leaves_late: bool,
    /// Windows denies us this window, and nothing about it says so beforehand.
    pub denied: bool,
    /// Windows has no room for a word on it.
    pub takes_none: bool,
    /// The word on it of where it belongs. An error is what makes no sense.
    pub left: Option<Result<Berth, u64>>,
}

impl App {
    pub fn new(class: &str, rect: Rect) -> Self {
        Self {
            seen: Seen::new(WinId(0), class, rect),
            least: (1, 1),
            most: (i32::MAX, i32::MAX),
            pushy: false,
            springs: false,
            stubborn: None,
            insists: None,
            sinks: 0,
            dawdles: false,
            heeds: 0,
            called_up: false,
            tucked: false,
            asks_first: false,
            leaves_late: false,
            denied: false,
            takes_none: false,
            left: None,
        }
    }

    pub fn titled(mut self, title: &str) -> Self {
        self.seen.title = Title::new(title);
        self
    }
}

/// A surface of the shell, such as a menu or a popup. It lies over every window.
#[derive(Clone, Debug)]
struct Layered {
    name: String,
    handle: u64,
    wish: Option<Wish>,
    /// See [`Panel::number`].
    number: u64,
    rect: Rect,
}

impl Layered {
    fn wished(&self) -> Wished {
        Wished {
            handle: self.handle,
            number: self.number,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FakeDesk {
    apps: BTreeMap<WinId, App>,
    /// Top first.
    panels: Vec<Layered>,
    /// So many marks the shell has put a new number on.
    marks: u64,
    /// Windows gives a new surface the number of the one that went last.
    pub reuses: bool,
    /// Whose popup it is.
    popup: Option<WinId>,
    closed: Option<u64>,
    /// The shell takes the keyboard for a surface of its own by itself, as it did until there
    /// were marks, and gives it back.
    pub shell_takes: bool,
    /// Top first.
    stack: Vec<Slot>,
    foreground: Foreground,
    /// Start can be seen, or the menu of the program that is in front instead.
    in_sight: bool,
    /// What gets the foreground after the next look, which shows nobody there.
    coming: Option<Focus>,
    /// What had it before the shell took it.
    aside: Option<Focus>,
    /// Windows that had the foreground, latest first.
    had: Vec<WinId>,
    /// The second says that the window is to come up for it, as it was down or maximised.
    waiting: Vec<(Place, bool)>,
    /// The user does this to a window when we have looked and before we place any:
    /// maximises it to here, or minimises it.
    pub meanwhile: Option<(WinId, Option<Rect>)>,
    /// What the last look showed.
    told: Sight,
    last: u32,
    /// Every call made, in order.
    pub calls: Vec<Call>,
    /// Calls land in the opposite order to the one they were made in.
    pub backwards: bool,
    /// A window that we place takes its owner along, as Windows has it without
    /// `SWP_NOOWNERZORDER`. Then there are orders it does not keep.
    pub drags_owners: bool,
    /// Windows refuses to change the foreground for us.
    pub no_focus: bool,
    /// It refuses until we have pressed a key.
    pub refuses: bool,
    /// What is in front lets nobody past it, with a key of ours neither, until it has closed.
    pub shut: bool,
    /// It says yes, and whoever was in front stays there.
    pub empty_yes: bool,
    /// Nor does a key of ours change anything, whatever the call after it says.
    pub no_key: bool,
    /// It says yes, and nobody is in front until [`FakeDesk::arrives`], as when the
    /// window's program is not answering.
    pub slow: bool,
    on_its_way: Option<Focus>,
    /// A key of ours never arrives.
    pub key_lost: bool,
    /// It takes its time, and the test says when it has arrived.
    pub key_slow: bool,
    /// Those that come up for ever let it be for now.
    pub resting: bool,
    /// After a good focus call the next look finds nobody in front.
    pub gap: bool,
    /// So it does when a window has closed, and Windows puts the one before it in front only
    /// after that look, whatever we have asked for meanwhile.
    pub picks_late: bool,
    /// One that comes up from being minimised is in front only if it was called to be, as Windows
    /// was asked to have it. Else Windows puts it in front all the same, which it does at times.
    pub rises_behind: bool,
    /// Which one that is, and whether that look has been.
    pick: Option<(WinId, bool)>,
    /// How Windows draws the edge of each window: the line, and whether it is square. There
    /// from the start for one that somebody else has been at.
    pub edges: BTreeMap<WinId, (Outline, bool)>,
    pub rings: BTreeMap<WinId, crate::Ring>,
    pub faded: std::collections::BTreeSet<WinId>,
    pub no_compositor: bool,
    pub captions: BTreeMap<WinId, crate::Caption>,
    pub high_contrast: bool,
    pub refuse_caption: Option<WinId>,
    /// How often it was told.
    pub trims: usize,
    /// The same for the word that was left on them.
    pub kept: usize,
    /// What there is of the shell's wallpaper.
    pub wallpaper: Option<Wallpaper>,
    /// Windows says yes when ours are to go over the shell's wallpaper, and does nothing.
    pub stays_sunk: bool,
    /// Where the mouse is.
    pub pointer: (i32, i32),
    /// This window keeps it there as long as it is in front, as a game does.
    pub keeps_mouse: Option<WinId>,
    /// One of ours has let every program come to the front. That is over at the next key.
    pub anyone_may: bool,
    /// The monitors that a program has to itself. What of ours lies there covers nothing elsewhere.
    let_out: Vec<MonitorId>,
}

impl FakeDesk {
    pub fn new() -> Self {
        Self {
            stack: vec![WALLPAPER],
            ..Self::default()
        }
    }

    /// What is left of it when we have been killed: every window where it is, and none of
    /// ours. What we last asked for still arrives. Windows leaves the keyboard with its taskbar
    /// when one of ours had it.
    pub fn after_us(&self) -> Self {
        let mut left = self.clone();
        left.stack.retain(|item| matches!(item, Slot::Win(_)));
        (left.calls, left.kept, left.trims) = (Vec::new(), 0, 0);
        if matches!(left.foreground, Foreground::Known(Focus::Empty(_))) {
            left.foreground = Foreground::Other(START);
        }
        left
    }

    // What the user and the apps do ----------------------------------------

    /// Opens a window on top of the others. Windows gives it the foreground.
    pub fn open(&mut self, app: App) -> WinId {
        let win = self.open_behind(app);
        self.activate(win);
        win
    }

    /// Opens a window on top of the others and leaves the foreground alone.
    pub fn open_behind(&mut self, mut app: App) -> WinId {
        self.last += 1;
        let win = WinId(self.last);
        app.seen.win = win;
        if app.seen.handle == 0 {
            app.seen.handle = win.0.into();
        }
        self.apps.insert(win, app);
        self.stack.insert(0, Slot::Win(win));
        self.lift(win, 0);
        win
    }

    /// The user goes to another of Windows' own desktops, which is empty, and the shell hides
    /// every window there is.
    pub fn leave(&mut self) {
        for app in self.apps.values_mut() {
            app.seen.frozen = true;
        }
        self.show_desktop();
    }

    /// And comes back. Windows gives the foreground to whoever had it here, but not when one
    /// of ours has it, which are on all of them (noren-hypr-desktops-1224-231523).
    pub fn come_back(&mut self) {
        for app in self.apps.values_mut() {
            app.seen.frozen = false;
        }
        if !matches!(self.foreground, Foreground::Known(Focus::Empty(_))) {
            self.back_to_the_last();
        }
    }

    /// The user clicks a window or picks it with Alt+Tab, or it activates itself.
    pub fn activate(&mut self, win: WinId) {
        if self.apps.get(&win).is_some_and(|app| !app.tucked) {
            if std::mem::take(&mut self.app(win).seen.minimized) {
                self.tuck(win, false);
            }
            self.raise(win);
            self.had.retain(|other| *other != win);
            self.had.insert(0, win);
            self.foreground = Foreground::Known(Focus::Win(win));
            (self.coming, self.aside, self.pick) = (None, None, None);
        }
    }

    /// A program wants its window in front, and nobody gave it the right to that. Windows lets
    /// it when it has the keyboard, when nobody has, or when every program may. Else it says
    /// so in the taskbar, and all stays as it is.
    pub fn asks(&mut self, win: WinId) {
        let process = |win: WinId| self.apps[&win].seen.process;
        let its_own = match self.foreground {
            Foreground::Known(Focus::Win(front)) => process(front) == process(win),
            Foreground::Nobody => true,
            _ => false,
        };
        if its_own || self.anyone_may {
            self.activate(win);
        }
    }

    /// The window closes, and its dialogs with it. Whatever had the foreground before gets it
    /// back.
    pub fn quit(&mut self, win: WinId) {
        let of = |app: &&App| app.seen.owner == Some(win);
        let owned: Vec<WinId> = self
            .apps
            .values()
            .filter(of)
            .map(|app| app.seen.win)
            .collect();
        self.apps.remove(&win);
        self.stack.retain(|item| *item != Slot::Win(win));
        self.waiting.retain(|(place, _)| place.win != win);
        self.pass_on(win);
        for dialog in owned {
            self.quit(dialog);
        }
    }

    pub fn minimize(&mut self, win: WinId) {
        self.app(win).seen.minimized = true;
        self.tuck(win, true);
        self.pass_on(win);
    }

    /// Takes a window's dialogs off the screen, or brings them back.
    fn tuck(&mut self, win: WinId, away: bool) {
        let of = |app: &&mut App| app.seen.owner == Some(win) && app.tucked != away;
        let of = self.apps.values_mut().filter(of).map(|app| {
            app.tucked = away;
            app.seen.win
        });
        for dialog in of.collect::<Vec<_>>() {
            if away {
                self.pass_on(dialog);
            }
        }
    }

    /// The maximise button, or the app does it itself. Windows gives it what the bar leaves.
    pub fn maximize(&mut self, win: WinId, work: Rect) {
        self.activate(win);
        let seen = &mut self.app(win).seen;
        (seen.maximized, seen.rect) = (true, work);
    }

    /// The same button again, which gives it the place it had.
    pub fn restore(&mut self, win: WinId, rect: Rect) {
        let seen = &mut self.app(win).seen;
        (seen.maximized, seen.rect) = (false, rect);
    }

    fn pass_on(&mut self, win: WinId) {
        self.had.retain(|other| *other != win);
        let on = Some(Focus::Win(win));
        if self.aside == on {
            self.aside = None;
        }
        if self.holder() == on {
            // Explorer's desktop has it when no window is left.
            (self.foreground, self.coming) = (Foreground::Desktop, None);
            if self.picks_late {
                self.pick = self.last_up().map(|win| (win, false));
            }
            if self.pick.is_some() {
                self.nobody();
            } else {
                self.back_to_the_last();
            }
        }
    }

    fn back_to_the_last(&mut self) {
        if let Some(next) = self.last_up() {
            self.activate(next);
        }
    }

    fn last_up(&self) -> Option<WinId> {
        let is_up = |app: &App| !app.seen.minimized && !app.tucked;
        let up = |win: &&WinId| self.apps.get(win).is_some_and(is_up);
        self.had.iter().find(up).copied()
    }

    /// Who has the foreground, or is about to have it.
    fn holder(&self) -> Option<Focus> {
        match self.foreground {
            Foreground::Known(on) => Some(on),
            _ => self.coming,
        }
    }

    /// The app moves its own window.
    pub fn moves(&mut self, win: WinId, rect: Rect) {
        self.app(win).seen.rect = rect;
    }

    /// The app brings its window to the top without taking the foreground.
    pub fn raise(&mut self, win: WinId) {
        self.lift(win, 0);
        self.group(win);
    }

    /// The user takes hold of a window's edge or title bar, or lets go.
    pub fn grab(&mut self, win: WinId, on: bool) {
        self.app(win).seen.moving = on;
    }

    /// The app stops or starts taking messages.
    pub fn answers(&mut self, win: WinId, on: bool) {
        self.app(win).seen.answering = on;
    }

    /// Start or a password prompt has the foreground.
    pub fn look_away(&mut self) {
        self.look_at(START, None);
    }

    /// A popup of that window has it, a menu say.
    pub fn pops_up(&mut self, win: WinId) {
        self.look_at(POPUP, Some(win));
    }

    fn look_at(&mut self, window: u64, popup: Option<WinId>) {
        self.aside = self.holder().or(self.aside);
        (self.foreground, self.coming) = (Foreground::Other(window), None);
        self.popup = popup;
        self.in_sight = true;
    }

    fn popup_of(&self) -> Option<WinId> {
        let popup = self.foreground == Foreground::Other(POPUP);
        self.popup
            .filter(|win| popup && self.apps.contains_key(win))
    }

    /// What let nobody past it has closed, and Windows has the one before it in front.
    pub fn closes(&mut self) {
        self.shut = false;
        self.foreground = self.aside.map_or(Foreground::Nobody, Foreground::Known);
    }

    /// Start, or a program instead, is in front where nobody sees it any more.
    pub fn is_left_in_front(&self) -> bool {
        self.foreground == Foreground::Other(START) && !self.in_sight
    }

    /// It comes into sight, or goes out of it and stays in front. Start does the first after it is
    /// in front, and a program in the tray the second when its menu closes.
    pub fn is_in_sight(&mut self, on: bool) {
        self.in_sight = on;
    }

    /// It closes, and whatever had the foreground before gets it back.
    pub fn look_back(&mut self) {
        if !matches!(self.foreground, Foreground::Other(START | POPUP)) {
            return;
        }
        self.back_to_who_had_it();
    }

    fn back_to_who_had_it(&mut self) {
        match self.aside.take() {
            Some(Focus::Win(win)) => self.activate(win),
            Some(Focus::Panel(on)) if self.panel(on.handle).is_none() => self.back_to_the_last(),
            Some(on) => self.foreground = Foreground::Known(on),
            None => self.back_to_the_last(),
        }
    }

    /// Which wish of that surface stands.
    pub fn wished(&self, name: &str) -> Option<Wished> {
        let panel = self.panels.iter().find(|panel| panel.name == name);
        panel.map(Layered::wished)
    }

    fn panel(&self, handle: u64) -> Option<&Layered> {
        self.panels.iter().find(|panel| panel.handle == handle)
    }

    /// A surface of the shell comes, over those there are, with the mark for what it wants. A
    /// shell that takes the keyboard itself gets it, as the user is with the shell then.
    pub fn panel_opens(&mut self, name: &str, wish: Option<Wish>, rect: Rect) {
        self.marks += 1;
        let again = self.closed.take().filter(|_| self.reuses);
        let panel = Layered {
            name: name.to_owned(),
            handle: again.unwrap_or(0x9_0000 + self.marks),
            wish,
            number: if wish.is_some() { self.marks } else { 0 },
            rect,
        };
        self.panels.insert(0, panel);
        if wish.is_some() && self.shell_takes {
            self.panel_takes(0);
        }
    }

    /// The shell has it want something else. Its mark has a new number when that is all of the
    /// keyboard, and when it was until now.
    pub fn panel_wants(&mut self, name: &str, wish: Option<Wish>) {
        let at = self.panels.iter().position(|panel| panel.name == name);
        let at = at.expect("an open panel");
        let was = self.panels[at].wish;
        let whole = |wish| matches!(wish, Some(Wish::Exclusive | Wish::SteppedDown));
        let wish = match wish {
            Some(Wish::OnDemand) if whole(was) => Some(Wish::SteppedDown),
            wish => wish,
        };
        if was != wish {
            self.marks += u64::from(whole(wish));
            self.panels[at].number = if whole(wish) { self.marks } else { 0 };
        }
        self.panels[at].wish = wish;
        if !self.shell_takes {
            return;
        }
        if wish == Some(Wish::Exclusive) {
            self.panel_takes(at);
        } else if wish.is_none() && self.panel_in_front() == Some(name) {
            self.back_to_who_had_it();
        }
    }

    /// It goes. When it had the keyboard Windows puts the window that had it before in front.
    pub fn panel_closes(&mut self, name: &str) {
        let had = self.panel_in_front() == Some(name);
        self.closed = self.wished(name).map(|it| it.handle);
        self.panels.retain(|panel| panel.name != name);
        if had {
            self.back_to_who_had_it();
        }
    }

    /// Windows puts it in front by itself, as after a click on it.
    pub fn panel_activates(&mut self, name: &str) {
        let at = self.panels.iter().position(|panel| panel.name == name);
        self.panel_takes(at.expect("an open panel"));
    }

    fn panel_takes(&mut self, at: usize) {
        let on = Focus::Panel(self.panels[at].wished());
        if self.foreground == Foreground::Known(on) {
            return;
        }
        self.aside = self.holder().or(self.aside);
        (self.foreground, self.coming) = (Foreground::Known(on), None);
    }

    /// What Windows names as in front, and after it whoever that belongs to.
    pub fn fronts(&self) -> Vec<u64> {
        let first = match self.foreground {
            Foreground::Other(window) => Some(window),
            _ => self.in_front(),
        };
        let owner = self.popup_of().map(|win| self.apps[&win].seen.handle);
        first.into_iter().chain(owner).collect()
    }

    /// What Windows names as in front, by its number for it: a window, or a surface of the
    /// shell.
    pub fn in_front(&self) -> Option<u64> {
        match self.foreground {
            Foreground::Known(Focus::Win(win)) => Some(self.apps[&win].seen.handle),
            Foreground::Known(Focus::Panel(on)) => Some(on.handle),
            _ => None,
        }
    }

    /// Whether that surface is there.
    pub fn has_panel(&self, name: &str) -> bool {
        self.panels.iter().any(|panel| panel.name == name)
    }

    /// Whether one of them wants the keyboard for itself alone.
    pub fn has_exclusive(&self) -> bool {
        let mut panels = self.panels.iter();
        panels.any(|panel| panel.wish == Some(Wish::Exclusive))
    }

    /// The surface of the shell that has the keyboard.
    pub fn panel_in_front(&self) -> Option<&str> {
        let Foreground::Known(Focus::Panel(on)) = self.foreground else {
            return None;
        };
        self.panel(on.handle).map(|panel| panel.name.as_str())
    }

    /// Explorer's desktop is in front.
    pub fn show_desktop(&mut self) {
        (self.foreground, self.coming) = (Foreground::Desktop, None);
    }

    /// The mouse goes there, whoever moves it. False when a window keeps it where it is.
    pub fn moves_mouse(&mut self, x: i32, y: i32) -> bool {
        let front = self.foreground;
        let kept = self
            .keeps_mouse
            .map(|win| Foreground::Known(Focus::Win(win)));
        let goes = kept != Some(front);
        if goes {
            self.pointer = (x, y);
        }
        goes
    }

    /// Nobody is in front, until something comes.
    pub fn nobody(&mut self) {
        (self.foreground, self.coming) = (Foreground::Nobody, None);
    }

    /// At the next look nobody is in front, and after that it is as it was.
    pub fn blink(&mut self) {
        if let Foreground::Known(on) = self.foreground {
            (self.foreground, self.coming) = (Foreground::Nobody, Some(on));
        }
    }

    /// The monitors change. Windows leaves no window where there is no monitor: it moves
    /// it to the first of those there are, or minimises it, as the user has chosen.
    pub fn screens(&mut self, monitors: &[Rect], minimizes: bool) {
        let Some(first) = monitors.first() else {
            return;
        };
        // Whom it puts in front then, and when, has not been measured.
        let late = std::mem::take(&mut self.picks_late);
        for win in self.apps.keys().copied().collect::<Vec<_>>() {
            let seen = &self.apps[&win].seen;
            let (x, y) = seen.rect.center();
            if seen.minimized || monitors.iter().any(|m| m.contains(x, y)) {
                continue;
            }
            if minimizes && !self.apps[&win].tucked {
                self.minimize(win);
            } else {
                let rect = seen.rect.within(first);
                self.moves(win, rect);
            }
        }
        self.picks_late = late;
    }

    /// Win+D twice: every window ends up above ours, in the order they were in.
    pub fn show_desktop_twice(&mut self) {
        let level = |item: &Slot| (*item == WALLPAPER, matches!(item, Slot::Ours(_)));
        self.stack.sort_by_key(level);
    }

    /// The shell's wallpaper comes to lie over ours, and so over all that is hidden.
    pub fn wallpaper_comes_up(&mut self) {
        self.stack.retain(|item| *item != WALLPAPER);
        let ours = |item: &Slot| matches!(item, Slot::Ours(_));
        let at = self.stack.iter().position(ours);
        self.stack.insert(at.unwrap_or(self.stack.len()), WALLPAPER);
    }

    // What a test looks at -------------------------------------------------

    pub fn app(&mut self, win: WinId) -> &mut App {
        self.apps.get_mut(&win).expect("an open window")
    }

    pub fn sight_of(&self, win: WinId) -> Seen {
        self.apps[&win].seen.clone()
    }

    pub fn rect(&self, win: WinId) -> Rect {
        self.apps[&win].seen.rect
    }

    pub fn owner_of(&self, win: WinId) -> Option<WinId> {
        self.apps[&win].seen.owner
    }

    pub fn is_open(&self, win: WinId) -> bool {
        self.apps.contains_key(&win)
    }

    pub fn foreground(&self) -> Foreground {
        match self.foreground {
            Foreground::Known(Focus::Panel(on)) => match self.panel(on.handle) {
                Some(panel) if panel.wish.is_some() => {
                    Foreground::Known(Focus::Panel(panel.wished()))
                }
                _ => Foreground::Other(on.handle),
            },
            on => on,
        }
    }

    /// The stacking order, top first.
    pub fn stack(&self) -> Vec<Slot> {
        let known = self.stack.iter().filter(|item| **item != WALLPAPER);
        known.copied().collect()
    }

    /// A window's place in the stacking order, 0 at the top.
    pub fn height(&self, win: WinId) -> usize {
        self.at(Slot::Win(win)).expect("an open window")
    }

    pub fn height_of(&self, surface: Surface) -> Option<usize> {
        self.at(Slot::Ours(surface))
    }

    /// Our own windows, top first.
    pub fn surfaces_there(&self) -> Vec<Surface> {
        let ours = self.stack.iter().filter_map(|item| match item {
            Slot::Ours(surface) => Some(*surface),
            Slot::Win(_) => None,
        });
        ours.collect()
    }

    /// Nothing of ours covers it.
    pub fn on_screen(&self, win: WinId) -> bool {
        let app = &self.apps[&win];
        !app.seen.minimized && !app.tucked && self.uncovered(win)
    }

    /// Over every backdrop and the shell's wallpaper, minimised or not.
    pub fn uncovered(&self, win: WinId) -> bool {
        let covers = |item: &Slot| match item {
            Slot::Ours(Surface::Backdrop(on)) => !self.let_out.contains(on),
            _ => *item == WALLPAPER,
        };
        let first = self.stack.iter().position(covers);
        first.is_none_or(|first| self.height(win) < first)
    }

    /// How many windows were moved or restacked, one call each.
    pub fn position_calls(&self) -> usize {
        let calls = self.calls.iter().map(|call| match call {
            Call::Place { moves, .. } => moves.len(),
            _ => 0,
        });
        calls.sum()
    }

    /// The next look will show something new. On a real desk an event says so.
    pub fn busy(&self) -> bool {
        let landing = |(place, _): &(Place, bool)| {
            let app = &self.apps[&place.win];
            app.seen.answering && (!app.dawdles || app.heeds > 0)
        };
        self.waiting.iter().any(landing)
            || self.apps.keys().any(|win| self.restless(*win))
            || self.sight() != self.told
            || self.pick.is_some()
    }

    fn sight(&self) -> Sight {
        let layer = |slot: &Slot| match slot {
            Slot::Ours(surface) => Layer::Ours(*surface),
            slot if *slot == WALLPAPER => Layer::Wallpaper,
            Slot::Win(win) if self.apps[win].seen.frozen => Layer::Win(Seen {
                frozen: true,
                ..self.last_seen(*win)
            }),
            Slot::Win(win) => Layer::Win(Seen {
                owner: self.owner_in_sight(*win),
                waits_for: self.enabled_popup(*win),
                ..self.apps[win].seen.clone()
            }),
        };
        let marked = |panel: &Layered| {
            let (handle, number, rect) = (panel.handle, panel.number, panel.rect);
            panel.wish.map(|wish| Panel {
                handle,
                wish,
                number,
                rect,
            })
        };
        let tucked = |win: &WinId| self.apps.get(win).is_some_and(|app| app.tucked);
        let there = |slot: &&Slot| !matches!(slot, Slot::Win(win) if tucked(win));
        Sight {
            hidden: self.apps.keys().copied().filter(tucked).collect(),
            stack: self.stack.iter().filter(there).map(layer).collect(),
            foreground: self.foreground(),
            popup_of: self.popup_of(),
            in_sight: self.in_sight,
            panels: self.panels.iter().filter_map(marked).collect(),
            under: Some(self.lies_at(self.pointer)),
        }
    }

    fn lies_at(&self, at: (i32, i32)) -> Under {
        let (x, y) = at;
        if let Some(panel) = self.panels.iter().find(|panel| panel.rect.contains(x, y)) {
            let on = panel.wish.map(|_| Focus::Panel(panel.wished()));
            let other = on.is_none();
            return Under { at, on, other };
        }
        let mut windows = self.stack.iter().filter_map(|slot| match slot {
            Slot::Win(win) => self.apps.get(win).map(|app| (*win, app)),
            Slot::Ours(_) => None,
        });
        let hit = windows.find(|(win, app)| {
            // One whose dialog is open takes no input, and Windows passes over it.
            let deaf = self.enabled_popup(*win).is_some();
            let there = !app.seen.frozen && self.on_screen(*win);
            app.seen.rect.contains(x, y) && there && !deaf
        });
        let on = hit.map(|(win, _)| Focus::Win(win));
        Under {
            at,
            on,
            other: false,
        }
    }

    // How it works ---------------------------------------------------------

    /// What was last told of a window that is not here now.
    fn last_seen(&self, win: WinId) -> Seen {
        let mut told = self.told.stack.iter().filter_map(|layer| match layer {
            Layer::Win(seen) => Some(seen),
            Layer::Ours(_) | Layer::Wallpaper => None,
        });
        let told = told.find(|seen| seen.win == win);
        told.unwrap_or(&self.apps[&win].seen).clone()
    }

    /// Its owner, or the next one up that is not hidden. Windows leaves a dialog on the screen
    /// when the window of its window is minimised (noren-probe-owner).
    fn owner_in_sight(&self, win: WinId) -> Option<WinId> {
        let owner = |win: &WinId| self.apps.get(win).and_then(|app| app.seen.owner);
        let hidden = |win: &WinId| self.apps.get(win).is_some_and(|app| app.tucked);
        std::iter::successors(owner(&win), owner).find(|owner| !hidden(owner))
    }

    fn at(&self, item: Slot) -> Option<usize> {
        self.stack.iter().position(|other| *other == item)
    }

    /// It has a dialog open that keeps input from it.
    fn is_disabled(&self, win: WinId) -> bool {
        let mut all = self.apps.values();
        all.any(|app| app.seen.modal && app.seen.owner == Some(win))
    }

    /// The highest window that belongs to a disabled one, at however many removes, and
    /// takes input. Windows calls it the enabled popup.
    fn enabled_popup(&self, win: WinId) -> Option<WinId> {
        let owner = |win: &WinId| self.apps.get(win).and_then(|app| app.seen.owner);
        let belongs = |other: &WinId| {
            let mut line = std::iter::successors(owner(other), owner);
            line.any(|owner| owner == win)
        };
        let mut stack = self.stack.iter().filter_map(|slot| match slot {
            Slot::Win(other) => Some(*other),
            Slot::Ours(_) => None,
        });
        let usable = |other: &WinId| !self.is_disabled(*other) && !self.apps[other].seen.minimized;
        let popup = stack.find(|other| belongs(other) && usable(other));
        popup.filter(|_| self.is_disabled(win))
    }

    fn restless(&self, win: WinId) -> bool {
        let app = &self.apps[&win];
        let (w, h) = app.seen.rect.size();
        (app.pushy && !self.resting && !self.uncovered(win))
            || app.stubborn.is_some_and(|rect| rect != app.seen.rect)
            || app.insists.is_some_and(|least| w < least.0 || h < least.1)
            || app.sinks > 0 && !app.seen.minimized
    }

    fn is_on_top(&self, item: &Slot) -> bool {
        matches!(item, Slot::Win(win) if self.apps.get(win).is_some_and(|app| app.seen.on_top))
    }

    /// Puts a window at a height, or as near to it as always-on-top allows.
    fn lift(&mut self, win: WinId, to: usize) {
        self.stack.retain(|item| *item != Slot::Win(win));
        let on_top = self.stack.iter().take_while(|item| self.is_on_top(item));
        let floor = on_top.count();
        let to = if self.apps[&win].seen.on_top {
            to.min(floor)
        } else {
            to.max(floor)
        };
        self.stack.insert(to.min(self.stack.len()), Slot::Win(win));
    }

    /// Brings a window's owner right under it, and its dialogs right over it.
    fn group(&mut self, win: WinId) {
        let mut above = win;
        while let Some(owner) = self.apps[&above]
            .seen
            .owner
            .filter(|win| self.is_open(*win))
        {
            let at = self.height(above);
            let over = self.height(owner) < at;
            self.lift(owner, if over { at } else { at + 1 });
            above = owner;
        }
        // Top first, so that they keep their order among themselves.
        let owned = self.stack.iter().filter_map(|slot| match slot {
            Slot::Win(other) => {
                let app = self.apps.get(other);
                app.is_some_and(|app| app.seen.owner == Some(win))
                    .then_some(*other)
            }
            Slot::Ours(_) => None,
        });
        for dialog in owned.collect::<Vec<_>>() {
            let at = self.height(win);
            let over = self.height(dialog);
            self.lift(dialog, if over < at { at - 1 } else { at });
            self.group(dialog);
        }
    }

    /// The window that was on its way is in front.
    pub fn arrives(&mut self) {
        if let Some(on) = self.on_its_way.take() {
            self.bring(on);
        }
    }

    /// Something gets the foreground.
    fn bring(&mut self, on: Focus) {
        match on {
            Focus::Win(win) => {
                let pick = self.pick;
                match self.apps.get_mut(&win) {
                    Some(app) if app.dawdles && app.seen.minimized => {
                        app.called_up = true;
                        self.foreground = Foreground::Known(on);
                    }
                    _ => self.activate(win),
                }
                self.pick = pick;
            }
            Focus::Empty(_) => {
                self.foreground = Foreground::Known(on);
                (self.coming, self.aside) = (None, None);
            }
            // Only while it is still that surface, and still wishes that.
            Focus::Panel(on) => {
                let at = self.panels.iter().position(|panel| panel.wished() == on);
                if let Some(at) = at {
                    self.panel_takes(at);
                }
            }
        }
        if self.gap {
            self.blink();
        }
    }

    fn land(&mut self) {
        let mut landing = std::mem::take(&mut self.waiting);
        if self.backwards {
            landing.reverse();
        }
        for (place, comes_up) in landing {
            let Some(app) = self.apps.get_mut(&place.win) else {
                continue;
            };
            let heeds = app.dawdles && app.heeds > 0;
            app.heeds -= usize::from(heeds);
            if !app.seen.answering || app.dawdles && !heeds {
                self.waiting.push((place, comes_up));
                continue;
            }
            if let Some(rect) = place.rect {
                let rises = comes_up && std::mem::take(&mut app.seen.minimized);
                app.seen.maximized &= !comes_up;
                if !app.seen.minimized {
                    let w = rect.w.max(app.least.0).min(app.most.0);
                    let h = rect.h.max(app.least.1).min(app.most.1);
                    app.seen.rect = Rect { w, h, ..rect };
                }
                if rises {
                    let called_up = std::mem::take(&mut app.called_up);
                    self.tuck(place.win, false);
                    if called_up || !self.rises_behind {
                        self.activate(place.win);
                    }
                }
            }
            // A call that waited for the app may name a surface that has gone since.
            if let Some(after) = place.after
                && self.at(Slot::Ours(after)).is_some()
            {
                self.app(place.win).seen.on_top = false;
                self.stack.retain(|item| *item != Slot::Win(place.win));
                let at = self.height_of(after).expect("just found");
                self.stack.insert(at + 1, Slot::Win(place.win));
                if self.apps[&place.win].seen.owner.is_none() || self.drags_owners {
                    self.group(place.win);
                }
                if self.apps[&place.win].springs && !self.uncovered(place.win) {
                    self.raise(place.win);
                }
            }
        }
    }
}

impl Desk for FakeDesk {
    fn draws_frames(&self) -> bool {
        !self.no_compositor
    }
    fn faded(&mut self, win: WinId) -> bool {
        self.faded.contains(&win)
    }
    fn rings(&mut self, rings: &[crate::Ring], _blur: bool) {
        self.rings = rings.iter().map(|r| (r.win, *r)).collect();
    }

    fn class_of(_: u64) -> String {
        "Menu".into()
    }

    fn seen(&mut self) -> Sight {
        let restless: Vec<WinId> = {
            let all = self.apps.keys().copied();
            all.filter(|win| self.restless(*win)).collect()
        };
        self.land();
        if let Some((win, _)) = self.pick.take_if(|(_, looked)| *looked) {
            let up = self.apps.get(&win).is_some_and(|app| !app.seen.minimized);
            let next = if up { Some(win) } else { self.last_up() };
            match next {
                Some(win) => self.activate(win),
                None => self.show_desktop(),
            }
        }
        for win in restless {
            let app = self.app(win);
            if let Some(rect) = app.stubborn {
                app.seen.rect = rect;
            }
            if let Some((w, h)) = app.insists {
                app.seen.rect = Rect {
                    w,
                    h,
                    ..app.seen.rect
                };
            }
            if app.sinks > 0 && !app.seen.minimized {
                app.sinks -= 1;
                self.minimize(win);
            } else if app.pushy {
                self.raise(win);
            }
        }
        self.told = self.sight();
        if let Some(on) = self.coming.take() {
            self.foreground = Foreground::Known(on);
        }
        if let Some((_, looked)) = &mut self.pick {
            *looked = true;
        }
        self.told.clone()
    }

    fn place(&mut self, moves: &[Place]) -> Vec<WinId> {
        match self.meanwhile.take().filter(|(win, _)| self.is_open(*win)) {
            Some((win, Some(work))) => self.maximize(win, work),
            Some((win, None)) => self.minimize(win),
            None => {}
        }
        let denies = |place: &&Place| {
            let app = &self.apps[&place.win];
            app.seen.elevated || app.denied
        };
        let (denied, moved): (Vec<&Place>, Vec<&Place>) = moves.iter().partition(denies);
        let denied: Vec<WinId> = denied.iter().map(|place| place.win).collect();
        for place in moved {
            let told = |layer: &Layer| match layer {
                Layer::Win(seen) if seen.win == place.win => Some((seen.minimized, seen.maximized)),
                _ => None,
            };
            let told = self.told.stack.iter().find_map(told).unwrap_or_default();
            let seen = &self.apps[&place.win].seen;
            let is = (seen.minimized, seen.maximized);
            if place.rect.is_none() || is == told || is == (false, false) {
                self.waiting.push((*place, is != (false, false)));
            }
        }
        self.calls.push(Call::Place {
            moves: moves.to_vec(),
            denied: denied.clone(),
        });
        denied
    }

    fn takes(&self, win: WinId) -> bool {
        self.apps.get(&win).is_some_and(|app| app.seen.answering)
    }

    fn focus(&mut self, on: Focus) -> bool {
        self.calls.push(Call::Focus(on));
        let refused = self.no_focus || self.refuses || self.shut;
        if !refused && self.slow {
            self.nobody();
            self.on_its_way = Some(on);
        } else if !refused && !self.empty_yes {
            self.bring(on);
        }
        !refused
    }

    fn insist(&mut self, on: Focus) -> Option<Insisted> {
        self.calls.push(Call::Insist(on));
        (!self.key_lost && !self.key_slow).then(|| self.again(on))
    }

    fn front_changed(&self) -> bool {
        self.foreground() != self.told.foreground
    }

    fn again(&mut self, on: Focus) -> Insisted {
        let refused = self.no_focus || self.shut;
        if !refused && !self.no_key {
            self.bring(on);
        }
        Insisted {
            waited_us: 1200,
            took_us: 300,
            agreed: !refused,
        }
    }

    /// It takes a while, and then a test says that it has closed: [`FakeDesk::closes`].
    fn dismiss(&mut self, window: u64) -> bool {
        if window != START || self.foreground() != Foreground::Other(window) {
            return false;
        }
        self.calls.push(Call::Dismiss);
        true
    }

    fn is_in_front(&mut self, on: Focus) -> bool {
        self.foreground() == Foreground::Known(on)
    }

    fn under(&mut self, at: Option<(i32, i32)>) -> Option<Under> {
        Some(self.lies_at(at.unwrap_or(self.pointer)))
    }

    fn now(&self, turn: Millis) -> Millis {
        turn
    }

    fn point(&mut self, x: i32, y: i32) {
        self.moves_mouse(x, y);
    }

    fn close(&mut self, win: WinId) {
        self.calls.push(Call::Close(win));
        if !self.is_open(win) {
            return;
        }
        if self.app(win).leaves_late {
            self.activate(win);
        } else if self.app(win).asks_first {
            let mut dialog = App::new("question", self.rect(win));
            dialog.seen.rect.w /= 2;
            dialog.seen.rect.h /= 2;
            (dialog.seen.owner, dialog.seen.modal) = (Some(win), true);
            // Only the program in front may bring something to the front.
            if self.foreground == Foreground::Known(Focus::Win(win)) {
                self.open(dialog);
            } else {
                self.open_behind(dialog);
            }
        } else {
            self.quit(win);
        }
    }

    fn high_contrast(&self) -> bool {
        self.high_contrast
    }

    fn trim(&mut self, win: WinId, trim: Trim) -> Result<(), i32> {
        self.trims += 1;
        let Some(app) = self.apps.get(&win) else {
            return Ok(());
        };
        if app.seen.elevated || app.denied {
            // E_ACCESSDENIED.
            return Err(0x8007_0005_u32 as i32);
        }
        let (outline, square) = self.edges.entry(win).or_default();
        match trim {
            Trim::Outline(new) => *outline = new,
            Trim::Square(new) => *square = new,
            Trim::Caption(_) if self.refuse_caption == Some(win) => return Err(-1),
            Trim::Caption(Some(colours)) => {
                self.captions.insert(win, colours);
            }
            Trim::Caption(None) => {
                self.captions.remove(&win);
            }
        }
        Ok(())
    }

    fn wallpaper(&self) -> Option<Wallpaper> {
        self.wallpaper.clone()
    }

    fn keep(&mut self, win: WinId, berth: &Berth) -> Result<(), i32> {
        self.kept += 1;
        let Some(app) = self.apps.get_mut(&win) else {
            return Ok(());
        };
        if app.seen.elevated || app.denied {
            // ERROR_ACCESS_DENIED.
            return Err(5);
        }
        if app.takes_none {
            // ERROR_OUTOFMEMORY.
            return Err(14);
        }
        app.left = Some(Ok(berth.clone()));
        Ok(())
    }

    fn kept(&mut self, win: WinId) -> Option<Result<Berth, u64>> {
        self.apps.get(&win)?.left.clone()
    }

    fn surfaces(&mut self, stages: &[Stage]) {
        self.calls.push(Call::Surfaces(stages.to_vec()));
        let let_out = stages.iter().filter(|stage| stage.let_out);
        self.let_out = let_out.map(|stage| stage.monitor).collect();
        let monitors: Vec<MonitorId> = stages.iter().map(|s| s.monitor).collect();
        let wallpaper = self.at(WALLPAPER);
        let mut have = self.surfaces_there();
        let made =
            |stage: &&Stage| !stage.let_out || have.iter().any(|s| s.monitor() == stage.monitor);
        let ours: Vec<MonitorId> = stages.iter().filter(made).map(|s| s.monitor).collect();
        let last = have.last().and_then(|last| self.height_of(*last));
        if !self.stays_sunk && wallpaper.zip(last).is_some_and(|(over, last)| over < last) {
            // Each is put in its place again.
            have.clear();
        }
        for (surface, after) in plan_layers(&have, &ours, stages.iter().any(|s| s.frames)) {
            self.stack.retain(|item| *item != Slot::Ours(surface));
            // The first of all goes right over the wallpaper, where it covers nothing else.
            let after = after.and_then(|after| self.height_of(after));
            let ground = self.at(WALLPAPER).unwrap_or(self.stack.len());
            let at = after.map_or(ground, |after| after + 1);
            self.stack.insert(at, Slot::Ours(surface));
        }
        self.stack.retain(|item| match item {
            Slot::Ours(surface) => monitors.contains(&surface.monitor()),
            Slot::Win(_) => true,
        });
        let gone = |on: Option<Focus>| matches!(on, Some(Focus::Empty(monitor)) if !monitors.contains(&monitor));
        if gone(self.aside) {
            self.aside = None;
        }
        if gone(self.holder()) {
            self.nobody();
        }
    }

    fn divide(&mut self, after: WinId, row: &[Surface]) {
        self.stack
            .retain(|slot| !matches!(slot, Slot::Ours(s) if row.contains(s)));
        let at = self.height(after) + 1;
        self.stack
            .splice(at..at, row.iter().copied().map(Slot::Ours));
    }

    fn announce(&mut self) {
        self.calls.push(Call::Announce);
    }
}
