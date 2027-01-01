//! The core and the reconciler together, with one desk.
//!
//! What is wanted is in a [`Mind`], which any thread may ask about and change. The desk
//! and the reconciler are on a thread of their own. That one has the mind for as long as
//! the core thinks, and never while it is busy with Windows, so nobody who asks waits for
//! Windows.

use crate::berth::Berths;
use crate::desk::{Desk, Insisted};
use crate::desktop::{Core, FOCUS_WINDOW};
use crate::edge::Edges;
use crate::input::{
    Ask, Finding, Focus, Foreground, Input, Layer, Millis, MonitorSeen, Nonsense, Press, Property,
    Sight, WinId,
};
use crate::profile::{Asked, Episode, First, Key, LetIn, Odd, Profile, Sink, Span, Spoiled, Who};
use crate::reconcile::Reconciler;
use crate::settle::{News, Settled};
use crate::surfaces::Wallpaper;
use crate::typing::{Board, Holder, Typing};
use crate::wanted::{Command, Slot, View, Wanted};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard};

/// Whoever is still in front this long after a focus call that Windows said yes to stays
/// there: that was a refusal, too. Nobody in front is none, however long it lasts. Then
/// the window is on its way: 2 ms as a rule, and some 400 for one that is not answering.
pub const UNMOVED: Millis = 20;
/// A key of ours that has not come back by then got lost, and another is pressed, for as long
/// as the request is out. One that came back and moved nobody is a refusal like any other. A
/// letter typed right behind the chord does that: it gives the last input back to the window
/// in front. So the first time another follows after [`UNMOVED`], and only then as seldom as
/// this, for a window in front that never lets us.
pub const AGAIN: Millis = 250;

type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(shared: &Shared<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// What a step leaves to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Next {
    /// Step again then, or as soon as anything on the desk changes.
    pub again: Option<Millis>,
    /// The desktop is not what the stand-in last saw: tell it to look.
    pub pulse: bool,
}

/// Something that comes along with a request for the focus: the stand-in's word that the
/// focus is on its way, so that the next chord waits and is about the window it goes to. It is
/// dropped when that window is seen in front, when another request brings its own or the
/// user picks a window, and [`FOCUS_WINDOW`] after it came, whatever has happened. Nothing
/// else ends it, but that the desk itself ends: [`Mind::end`].
pub trait Hold: Send {
    /// In place of dropping it when its time has run out and somebody else is in front. What
    /// waits was not pressed for that one.
    fn never_came(self: Box<Self>);
}

pub type Held = Box<dyn Hold>;

/// The request for the focus, from when it is made until it is known how it ended. There is
/// one at most, and every call for it is made only while it is still this one: a turn takes
/// a while, and somebody can ask for something else in the middle of it.
struct Asking {
    /// The core's, for whoever comes back to it.
    number: u64,
    press: Option<Press>,
    at: Millis,
    until: Millis,
    on: Focus,
    /// The next step makes a call for it: none has been made yet, or a key of ours arrived
    /// with somebody in front whom no look had seen.
    due: bool,
    /// With when it is dropped at the latest.
    held: Option<(Held, Millis)>,
    /// When Windows said yes or a key of ours was pressed, and who was in front then.
    called: Option<(Millis, Foreground)>,
    /// How long after that it is known to have been for nothing.
    patience: Millis,
    /// When nobody was in front as we last looked.
    nobody: Option<Millis>,
    /// When the pointer movement that made this request was heard.
    pointer: Option<u64>,
    /// For the profile.
    asked: Asked,
}

impl Asking {
    /// A key of ours has come back, and the call it allowed was made.
    fn arrived(&mut self, insisted: Insisted) {
        let first = self.asked.insisted.replace(insisted).is_none();
        self.patience = if first { UNMOVED } else { AGAIN };
    }
}

/// A settled set of monitors that our own windows do not fit yet.
struct Changed {
    count: usize,
    /// How long it had been changing.
    settled_ms: Millis,
    news: News,
    /// When it had settled, in microseconds.
    at: u64,
    look_us: u64,
    act_us: u64,
    first: First,
}

#[derive(Default)]
struct Thinking {
    core: Core,
    profile: Profile,
    /// Waiting for the next step, which places windows first.
    commands: Vec<Command>,
    shown: View,
    /// Requests whose windows are not all in place yet.
    open: Vec<(Option<Press>, Millis)>,
    asking: Option<Asking>,
    /// For [`Mind::wrong`].
    wrong: Vec<Odd>,
    /// See [`Mind::end`].
    ended: bool,
    /// How often another thread has said something. What a look saw that began before the
    /// last of it can't be about that.
    heard: u64,
    /// Something happened that calls can be the answer to.
    cause: bool,
    /// What has windows be somewhere else since they were last moved. For the profile.
    why: BTreeMap<WinId, &'static str>,
    /// Who has the keyboard, for everybody else.
    board: Board,
    /// The board's count when the stand-in last read it, or was last told to look.
    told: u64,
    /// [`Desk::class_of`]
    class_of: Option<fn(u64) -> String>,
    /// Probed once, only if a style ever asks for composition.
    draws_frames: Option<bool>,
}

/// What the log says of a window that the user takes along with the mouse. In microseconds.
struct Carry {
    win: WinId,
    began: u64,
    places: usize,
    /// Since when the mouse has been elsewhere than the window was sent.
    ahead: Option<u64>,
    /// The longest of those, and all of them together.
    late: u64,
    lates: u64,
    /// The mouse has just come onto another monitor with it.
    over: Option<u64>,
}

impl Carry {
    /// It has its next place.
    fn went(&mut self, at: u64) {
        self.places += 1;
        if let Some(ahead) = self.ahead.take() {
            let late = at.saturating_sub(ahead);
            self.late = self.late.max(late);
            self.lates += late;
        }
    }
}

/// What a step is to carry out.
struct Plan {
    now: Millis,
    /// Somebody has said something since the look began.
    old: bool,
    /// The request there was, if any.
    number: Option<u64>,
    /// Windows said yes to it and did nothing, or our key did nothing.
    refused: bool,
    wanted: Wanted,
    shaken: bool,
    in_hand: Option<WinId>,
    commands: Vec<Command>,
    profile: Profile,
    /// How many requests it is the answer to.
    open: usize,
    cause: bool,
}

/// The desktop as it should be. All its clones are the same one.
#[derive(Clone)]
pub struct Mind(Shared<Thinking>, Board);

impl Default for Mind {
    fn default() -> Self {
        let thinking = Thinking::default();
        let board = thinking.board.clone();
        Self(Arc::new(Mutex::new(thinking)), board)
    }
}

/// The core, for as long as this is kept. Everybody else waits meanwhile.
pub struct Thought<'a>(MutexGuard<'a, Thinking>);

impl Deref for Thought<'_> {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.0.core
    }
}

impl fmt::Debug for Thought<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.core.fmt(f)
    }
}

impl Mind {
    /// Even a chord that asks nothing of Noren ends the previous choice.
    pub fn chord(&self) {
        lock(&self.0).core.chord();
    }

    pub fn core(&self) -> Thought<'_> {
        Thought(lock(&self.0))
    }

    /// The desktop for the stand-in, which has then seen it.
    pub fn view(&self) -> View {
        let mut mind = lock(&self.0);
        mind.shown = mind.core.view();
        mind.shown.clone()
    }

    /// Who has the keyboard and who had it before the shell's surfaces, for the stand-in, which
    /// has then seen it.
    pub fn holder(&self) -> Holder {
        let mut mind = lock(&self.0);
        let typing = mind.board.read();
        mind.told = typing.count;
        mind.core.beneath(typing)
    }

    /// Who has the keyboard, to be read without the mind.
    pub fn board(&self) -> &Board {
        &self.1
    }

    /// What has gone wrong since this was last asked, for whoever has an ordinary log. The
    /// profile has it already.
    pub fn wrong(&self) -> Vec<Odd> {
        std::mem::take(&mut lock(&self.0).wrong)
    }

    /// Takes in who is in front, by the number that Windows has just given for it, and after it
    /// whoever each belongs to. Windows tells nobody of a window that comes to the front when
    /// it is the active one of its own thread already, so whoever asks for something first says
    /// this. True when it was news, which the next step carries out.
    ///
    /// `up` says of the one before whether it is still on screen. If not, then this one is
    /// what Windows picked in its place and nobody's choice, and only a look can tell. So it
    /// is after anything but a window or an empty desk, such as a surface of the shell, which
    /// may have gone, and with one that comes back from being minimised. But it is known to
    /// have been there before what is asked for next.
    pub fn front(&self, now: Millis, front: &[u64], up: impl FnOnce(u64) -> bool) -> bool {
        let handle = front.first().copied().unwrap_or(0);
        let had = self.board().read().window;
        let (win, before, plain, behind) = {
            let core = self.core();
            let (before, plain) = match core.foreground() {
                Foreground::Known(Focus::Win(old)) => (Some(old), true),
                Foreground::Known(Focus::Empty(_)) => (None, true),
                _ => (None, false),
            };
            let win = core.listed().find(|w| w.handle == handle);
            let win = win.filter(|w| before != Some(w.win));
            let win = win.map(|w| (w.win, w.minimized));
            let before = before.and_then(|old| core.handle(old));
            let plain = plain && core.keys_are_active();
            (win, before, plain, core.behind())
        };
        let (win, unclear) = match win {
            Some((win, minimized)) if minimized || !plain || before.is_some_and(|old| !up(old)) => {
                (None, Some(win))
            }
            win => (win.map(|(win, _)| win), None),
        };
        if unclear != behind {
            self.behind(now, unclear);
        }
        if let Some(win) = win {
            self.faces(now, win);
        } else if had != 0 && handle != 0 && !front.contains(&had) {
            lock(&self.0).apply_quietly(now, Input::Stranger);
        }
        win.is_some()
    }

    /// Somebody else is in front, and only a look can tell what that is about.
    pub fn unclear(&self) -> bool {
        self.core().is_unclear()
    }

    pub(crate) fn behind(&self, now: Millis, win: Option<WinId>) {
        let mut mind = lock(&self.0);
        mind.heard += 1;
        mind.apply_quietly(now, Input::Behind(win));
    }

    /// As a look that shows nothing new but this window in front.
    pub(crate) fn faces(&self, now: Millis, win: WinId) {
        let mut mind = lock(&self.0);
        mind.heard += 1;
        mind.apply_quietly(now, Input::Front(win));
        mind.cause = true;
        mind.told_focus(now);
    }

    /// The desk has ended, by a fault of ours as well, so nothing will come of what is asked
    /// for. Whoever waits for the focus is told so, and nobody is kept waiting after this.
    pub fn end(&self) {
        let mut mind = lock(&self.0);
        mind.ended = true;
        mind.asking = None;
        mind.board.write(Typing::default());
        mind.board.put_playing(false);
    }

    pub fn has_ended(&self) -> bool {
        lock(&self.0).ended
    }

    /// Changes what is wanted. The next step carries it out. `held` is dropped at once
    /// when the request moves no focus.
    pub fn ask(
        &self,
        now: Millis,
        press: Option<Press>,
        held: Option<Held>,
        mut ask: Ask,
    ) -> Result<(), Nonsense> {
        let mut mind = lock(&self.0);
        if mind.draws_frames == Some(false)
            && let Ask::Style(style) = &mut ask
        {
            style.frame = None;
        }
        mind.heard += 1;
        let before = mind.profile.on().then(|| mind.core.wanted().clone());
        let what = ask.name();
        let new = match ask {
            Ask::Admit(win) => Some(win),
            _ => None,
        };
        let by_monitor = new.is_some() || matches!(ask, Ask::FocusWorkspace(_));
        let active = mind.core.here().filter(|_| by_monitor);
        let active = active.and_then(|here| mind.core.place_of(here));
        let start = mind.profile.micros();
        mind.apply(now, press, held, Input::Ask(ask))?;
        let took_us = mind.profile.micros().saturating_sub(start);
        mind.profile.press = press;
        if let Some(before) = before {
            let (moved, restacked) = difference(&before, mind.core.wanted());
            mind.profile.say(now, || Span::Ask {
                what,
                took_us,
                moved,
                restacked,
                active,
                let_in: new.and_then(|win| mind.let_in(win)),
            });
        }
        mind.open.push((press, now));
        mind.shown = mind.core.view();
        Ok(())
    }
}

impl Thinking {
    fn apply(
        &mut self,
        now: Millis,
        press: Option<Press>,
        mut held: Option<Held>,
        input: Input,
    ) -> Result<(), Nonsense> {
        let why = input.why();
        let trigger = match &input {
            Input::Pointer(_) => "pointer",
            Input::Pressed(_) => "button",
            _ => why,
        };
        let before = self.profile.on().then(|| self.core.wanted().rects.clone());
        let commands = self.core.apply(now, input)?;
        if let Some(before) = before {
            let rects = self.core.wanted().rects.iter();
            let moved = rects.filter(|(win, rect)| before.get(win) != Some(rect));
            self.why.extend(moved.map(|(win, _)| (*win, why)));
        }
        for odd in self.core.odd() {
            self.say_odd(now, press, odd);
        }
        if let Some(homes) = self.core.homes() {
            self.profile.say_for(now, press, || Span::Homes(homes));
        }
        if self.core.gave_back() {
            self.profile.say_for(now, press, || Span::GivenBack);
        }
        self.cause = true;
        for command in commands {
            let Command::Focus { number, on, until } = command else {
                self.commands.push(command);
                continue;
            };
            // One no call has been made for yet never has to be.
            let old = self.asking.take();
            let same = old.as_ref().filter(|old| old.on == on);
            let asked = same.map(|old| old.asked).unwrap_or_default();
            // One of a chord's has its own. The mouse, or Noren itself when the window has
            // closed, sends the focus somewhere else, and it is as much on its way.
            let old = old.and_then(|old| old.held);
            let held = held.take().map(|held| (held, now + FOCUS_WINDOW));
            let held = held.or(old).filter(|_| !self.ended);
            self.asking = Some(Asking {
                number,
                press,
                at: now,
                until,
                on,
                due: true,
                held,
                called: None,
                patience: UNMOVED,
                nobody: None,
                pointer: None,
                asked: Asked {
                    trigger,
                    pointer_us: None,
                    called_ms: None,
                    nobody_ms: 0,
                    ..asked
                },
            });
        }
        if !self.ended {
            self.board.write(self.core.typing());
            self.board.put_playing(self.core.playing().is_some());
        }
        Ok(())
    }

    fn say_odd(&mut self, now: Millis, press: Option<Press>, odd: Odd) {
        self.profile.say_for(now, press, || Span::Odd(odd.clone()));
        if odd.is_wrong() {
            self.wrong.push(odd);
        }
    }

    /// For what is seen, not asked: `cause` is not for it to set.
    fn apply_quietly(&mut self, now: Millis, input: Input) {
        let cause = self.cause;
        self.apply(now, None, None, input)
            .expect("only requests can be nonsense");
        self.cause = cause;
    }

    fn plan(&mut self, now: Millis, refused: bool) -> Plan {
        Plan {
            now,
            old: false,
            number: self.asking.as_ref().map(|asking| asking.number),
            refused,
            wanted: self.core.wanted().clone(),
            shaken: self.core.shaken(),
            in_hand: self.core.in_hand(),
            commands: std::mem::take(&mut self.commands),
            profile: self.profile.clone(),
            open: self.open.len(),
            cause: self.cause,
        }
    }

    /// What a new window has become, and who has the keyboard if that is not the one.
    fn let_in(&self, win: WinId) -> Option<LetIn> {
        let on = Focus::Win(win);
        let front = self.core.foreground();
        let has_it = front == Foreground::Known(on) || self.core.awaiting() == Some(on);
        Some(LetIn {
            front: (!has_it).then(|| self.name_of(front)),
            ..self.core.let_in(win)?
        })
    }

    /// Who is in front, for the log. Never by a title.
    fn name_of(&self, front: Foreground) -> String {
        match front {
            Foreground::Known(Focus::Win(win)) => format!("{} {}", self.core.class(win), win.0),
            Foreground::Known(Focus::Empty(_)) => "an empty workspace".into(),
            Foreground::Known(Focus::Panel(_)) => "a surface of the shell".into(),
            Foreground::Nobody => "nobody".into(),
            Foreground::Desktop => "the desktop".into(),
            Foreground::Other(handle) => {
                let class = self.class_of.map(|class_of| class_of(handle));
                format!("unmanaged:{}", class.unwrap_or_default())
            }
        }
    }

    /// Says how a focus request ended, once it has, and lets go of what came with it. That
    /// has its own end: a request that took the place of another starts anew, and what came
    /// with the first does not.
    fn told_focus(&mut self, now: Millis) {
        let Some(asking) = &mut self.asking else {
            return;
        };
        if let Some(since) = asking.nobody.take() {
            asking.asked.nobody_ms += now.saturating_sub(since);
        }
        asking.nobody = (self.core.foreground() == Foreground::Nobody).then_some(now);
        let (on, at, press, key) = (asking.on, asking.at, asking.press, asking.asked.key);
        let ran_out = asking.held.take_if(|(_, until)| now >= *until);
        let (held, ran_out) = ran_out
            .map(|(held, until)| (held, until.saturating_sub(FOCUS_WINDOW)))
            .unzip();
        let over = self.core.request() != Some(asking.number);
        let ended = self.asking.take_if(|_| over).map(|asking| asking.asked);

        let front = self.core.foreground();
        let agreed = front == Foreground::Known(on);
        if let Some(held) = held.filter(|_| !agreed) {
            held.never_came();
        }
        let who = |win| Who {
            win,
            class: self.core.class(win),
        };
        let whose = match on {
            Focus::Win(win) => Some(who(win)),
            Focus::Empty(_) => None,
            Focus::Panel(_) => Some(Who {
                win: WinId(0),
                class: "a-surface-of-the-shell".into(),
            }),
        };
        let expired = (over && now >= at + FOCUS_WINDOW).then_some(at);
        let since = ran_out.or(expired).filter(|_| !agreed);
        let odd = since.map(|since| Odd::FocusRefused {
            who: whose.clone(),
            after_ms: now.saturating_sub(since),
            key,
            front: self.name_of(front),
            held: ran_out.is_some(),
        });
        if let Some(asked) = ended {
            self.profile.say_for(now, press, || Span::Focus {
                who: whose,
                after_ms: now.saturating_sub(at),
                agreed,
                asked,
            });
        }
        if let Some(odd) = odd {
            self.say_odd(now, press, odd);
        }
    }

    /// The request with this number, if it is still the one there is.
    fn still(&mut self, number: Option<u64>) -> Option<&mut Asking> {
        self.asking
            .as_mut()
            .filter(|asking| Some(asking.number) == number)
    }

    /// Notes why a key of ours is pressed for this request, and when. It is not over, and
    /// what came with it stays.
    fn insists(&mut self, now: Millis, number: Option<u64>, why: Key) {
        let front = self.core.foreground();
        if let Some(asking) = self.still(number) {
            asking.called = Some((now, front));
            asking.patience = AGAIN;
            asking.asked.keys += 1;
            if asking.asked.key == Key::No {
                asking.asked.key = why;
            }
            let number = asking.number;
            self.apply_quietly(now, Input::Refused(number));
        }
    }

    /// When it is known that the last call or key was for nothing, if whoever was in front
    /// still is.
    fn unmoved(&self) -> Option<Millis> {
        let asking = self.asking.as_ref()?;
        let (at, front) = asking.called?;
        let still = front != Foreground::Nobody
            && self.core.foreground() == front
            && !self.core.waiting_for_panel();
        still.then_some(at + asking.patience)
    }
}

pub struct Noren<D: Desk> {
    mind: Mind,
    hands: Reconciler,
    edges: Edges,
    berths: Berths,
    desk: D,
    last: Sight,
    retried: usize,
    changed: Option<Changed>,
    /// The first turn since the monitors began to change, and when it began. In microseconds.
    first: Option<(u64, First)>,
    carry: Option<Carry>,
    paper: Option<Wallpaper>,
    /// How each window that was given up on behaved the last time, and whether the log is
    /// still to say that it came round.
    episodes: BTreeMap<(WinId, Property), (Episode, bool)>,
    /// Windows that were said to have a size of their own.
    sized: BTreeSet<WinId>,
    /// How many calls nothing led to, and how many episodes were as before.
    sum: (usize, usize),
}

impl<D: Desk> Noren<D> {
    pub fn new(desk: D) -> Self {
        let mind = Mind::default();
        {
            let mut thinking = lock(&mind.0);
            thinking.class_of = Some(D::class_of);
        }
        Self {
            mind,
            hands: Reconciler::new(),
            edges: Edges::default(),
            berths: Berths::default(),
            desk,
            last: Sight::default(),
            retried: 0,
            changed: None,
            first: None,
            carry: None,
            paper: None,
            episodes: BTreeMap::new(),
            sized: BTreeSet::new(),
            sum: (0, 0),
        }
    }

    pub fn profile_to(&mut self, sink: Box<dyn Sink + Send>) {
        lock(&self.mind.0).profile = Profile::new(sink);
    }

    /// Says in the profile what only counts as a whole. For the way out.
    pub fn sum_up(&mut self, now: Millis) {
        let (calls, as_before) = self.sum;
        let profile = &mut lock(&self.mind.0).profile;
        profile.say_for(now, None, || Span::Sum { calls, as_before });
    }

    pub fn mind(&self) -> &Mind {
        &self.mind
    }

    pub fn core(&self) -> Thought<'_> {
        self.mind.core()
    }

    pub fn desk(&self) -> &D {
        &self.desk
    }

    pub fn desk_mut(&mut self) -> &mut D {
        &mut self.desk
    }

    /// As [`Mind::view`].
    pub fn view(&self) -> View {
        self.mind.view()
    }

    /// As [`Mind::ask`], with nothing that waits for the focus.
    pub fn ask(&self, now: Millis, press: Option<Press>, ask: Ask) -> Result<(), Nonsense> {
        self.mind.ask(now, press, None, ask)
    }

    /// Monitors are coming or going. Until [`Noren::monitors`] says what they have become no
    /// window is moved, and what is hidden is kept hidden. Whoever has asked Windows for the
    /// monitors says how long that took.
    pub fn changing(&mut self, now: Millis) -> &mut First {
        let mut mind = lock(&self.mind.0);
        mind.apply_quietly(now, Input::Changing);
        mind.cause = true;
        let began = (mind.profile.micros(), First::default());
        &mut self.first.insert(began).1
    }

    /// Takes a set of monitors that nobody had to wait for, or that began to change at
    /// `since`.
    pub fn monitors(&mut self, now: Millis, since: Millis, set: Vec<MonitorSeen>) {
        let news = News::default();
        self.settled(now, Settled { set, since, news });
    }

    /// Takes the settled set of monitors.
    pub fn settled(&mut self, now: Millis, settled: Settled) {
        let Settled { set, since, news } = settled;
        let mut mind = lock(&self.mind.0);
        self.hands.start_afresh(mind.core.shaken());
        if !set.is_empty() {
            mind.open.push((None, since));
        }
        self.changed = Some(Changed {
            count: set.len(),
            settled_ms: now.saturating_sub(since),
            news,
            at: mind.profile.micros(),
            look_us: 0,
            act_us: 0,
            first: self.first.take().unwrap_or_default().1,
        });
        mind.apply_quietly(now, Input::Monitors(set));
        mind.cause = true;
    }

    /// The mouse has moved. True when that moves the focus or a window, which the next step does.
    /// Also for a window that the user has just reached for: which one it is, is asked here.
    pub fn pointer(&mut self, now: Millis) -> bool {
        self.pointer_at(now, None)
    }

    /// When it moved, in microseconds on the profile clock, if known.
    pub fn pointer_at(&mut self, now: Millis, moved_at: Option<u64>) -> bool {
        self.pointer_from(now, moved_at, None)
    }

    /// A hook reports the destination before Windows moves the cursor. The ordinary
    /// pointer can still be at the previous place, even on its last report.
    pub fn pointer_from(
        &mut self,
        now: Millis,
        moved_at: Option<u64>,
        motion: Option<(u64, (i32, i32))>,
    ) -> bool {
        let pressed = lock(&self.mind.0).core.reaches();
        let Some(under) = self.desk.under(pressed.or(motion.map(|(_, at)| at))) else {
            return false;
        };
        let mut mind = lock(&self.mind.0);
        // A release and another press can get here while the desk looks.
        if mind.core.button() != motion.map(|(button, _)| button) {
            return false;
        }
        let (before, here) = (mind.core.request(), mind.core.here());
        let had = mind.core.in_hand();
        let was = had.map(|win| (win, mind.core.wanted().clone()));
        mind.apply_quietly(now, Input::Pointer(under));
        // Where a window that he had in hand goes now, and whether that is all there is to do.
        let along = was.and_then(|(win, mut was)| {
            let to = *mind.core.wanted().rects.get(&win)?;
            let goes = was.rects.insert(win, to) != Some(to);
            goes.then(|| (win, to, was == *mind.core.wanted()))
        });
        let asks = mind.asking.is_some() && mind.core.request() != before;
        if asks && let Some(asking) = &mut mind.asking {
            asking.pointer = moved_at;
        }
        let up = mind.core.in_hand() != had;
        // Nothing on the desk changes with the active monitor, but the shell has to be told.
        let told = mind.core.here() != here;
        if let Some(win) = mind.core.in_hand().filter(|_| mind.profile.on()) {
            let at = moved_at.unwrap_or_else(|| mind.profile.micros());
            let carry = self.carry.get_or_insert(Carry {
                win,
                began: at,
                places: 0,
                ahead: None,
                late: 0,
                lates: 0,
                over: None,
            });
            if along.is_some() {
                carry.ahead.get_or_insert(at);
            }
            if told && had == Some(win) {
                carry.over.get_or_insert(at);
            }
        }
        if let Some((win, to, true)) = along
            && !(asks || up || told || mind.core.shaken())
            && self.desk.takes(win)
        {
            // A look at every window for each place of this one took 4 ms with a fast mouse, and
            // there were up to three of them.
            mind.why.remove(&win);
            let profile = mind.profile.clone();
            drop(mind);
            let let_us = self.hands.along(now, win, to, &mut self.desk);
            let carry = self.carry.as_mut().filter(|carry| carry.win == win);
            if let Some(carry) = carry {
                carry.went(profile.micros());
            }
            return !let_us;
        }
        let moves = asks || up || along.is_some();
        mind.cause |= moves;
        moves || told
    }

    /// A button of the mouse has gone down.
    pub fn pressed(&mut self, now: Millis) {
        if let Some(under) = self.desk.under(None) {
            lock(&self.mind.0).apply_quietly(now, Input::Pressed(under));
        }
    }

    /// The user has clicked on the empty desk. True when that moves the focus, which the next
    /// step does.
    pub fn click(&mut self, now: Millis, x: i32, y: i32) -> bool {
        let mut mind = lock(&self.mind.0);
        let Some(monitor) = mind.core.clicked(x, y) else {
            return false;
        };
        let before = mind.core.request();
        mind.apply_quietly(now, Input::Ask(Ask::FocusMonitor(monitor)));
        let moves = mind.asking.is_some() && mind.core.request() != before;
        mind.cause |= moves;
        moves
    }

    /// Ends the hold as soon as the window it is for is in front. The core hears of that by
    /// the look, but looks take a while, and the next chord waits.
    /// Whoever was in front before is no longer named once our call has come back, so this
    /// needs nothing but the answer of the moment.
    fn let_go(&mut self) {
        let holds = {
            let mind = lock(&self.mind.0);
            let asking = mind.asking.as_ref().filter(|asking| asking.held.is_some());
            asking.map(|asking| (asking.number, asking.on))
        };
        if let Some((number, on)) = holds
            && self.desk.is_in_front(on)
        {
            let held = {
                let mut mind = lock(&self.mind.0);
                let asking = mind.still(Some(number));
                asking.and_then(|asking| asking.held.take())
            };
            drop(held);
        }
    }

    /// Has Windows draw the edges of windows as they are to be now. Returns those it refuses
    /// us for the first time, and why.
    fn trim(&mut self, now: Millis) -> Vec<(WinId, i32)> {
        let high_contrast = self.desk.high_contrast();
        let (trims, mut rings, blur) = {
            let mind = lock(&self.mind.0);
            if mind.core.shaken() {
                drop(mind);
                self.desk.rings(&[], false);
                return Vec::new();
            }
            let blur = mind.core.style.frame.is_some() && mind.core.style.blur;
            let (trims, rings) = self.edges.changes(now, &mind.core, high_contrast);
            (trims, rings, blur)
        };
        let mut refused = Vec::new();
        for (win, trim) in trims {
            if let Err(error) = self.desk.trim(win, trim)
                && !matches!(trim, crate::Trim::Caption(_))
                && self.edges.deny(win)
            {
                refused.push((win, error));
            }
        }
        if !refused.is_empty() {
            rings.retain(|ring| self.edges.allowed(ring));
        }
        rings.retain_mut(|r| {
            r.blur = r.blur && self.desk.faded(r.win);
            r.width > 0 || r.blur
        });
        self.desk.rings(&rings, blur);
        refused
    }

    /// Leaves on the windows where they belong now, on those where that is news. Returns how
    /// many, and those Windows refuses.
    fn keep(&mut self) -> (usize, Vec<(WinId, i32)>) {
        let changes = self.berths.changes(&lock(&self.mind.0).core);
        let mut refused = Vec::new();
        for (win, berth) in &changes {
            if let Err(error) = self.desk.keep(*win, berth) {
                self.berths.deny(*win);
                refused.push((*win, error));
            }
        }
        (changes.len(), refused)
    }

    /// Gives the windows back the edges they had from Windows. For the end.
    pub fn untrim(&mut self) {
        self.desk.rings(&[], false);
        for (win, trim) in self.edges.back() {
            // There is nobody left to do anything about one that refuses.
            let _ = self.desk.trim(win, trim);
        }
    }

    /// Looks, thinks and acts, without waiting on anything. To be called after each
    /// request, whenever something on the desk has changed, and at `Next::again`.
    pub fn step(&mut self, now: Millis) -> Next {
        if lock(&self.mind.0).core.reaches().is_some() {
            self.pointer(now);
        }
        let (heard, start, probe) = {
            let mind = lock(&self.mind.0);
            let probe = mind.draws_frames.is_none() && mind.core.style.frame.is_some();
            (mind.heard, mind.profile.micros(), probe)
        };
        if probe {
            // The hand may have to start a compositor. Never hold the mind while it does.
            let draws = self.desk.draws_frames();
            let mut mind = lock(&self.mind.0);
            mind.draws_frames = Some(draws);
            if !draws {
                let mut style = mind.core.style.clone();
                style.frame = None;
                mind.apply_quietly(now, Input::Ask(Ask::Style(style)));
            }
        }
        self.let_go();
        let sight = self.desk.seen();
        self.let_go();
        let look_us;
        let mut plan = {
            let mut mind = lock(&self.mind.0);
            look_us = mind.profile.micros().saturating_sub(start);
            if let Some(changed) = &mut self.changed {
                changed.look_us = look_us;
            }
            if let Some((_, first)) = &mut self.first
                && first.turn_us == 0
            {
                first.look_us = look_us;
            }
            // Somebody has asked for something since it began. The next turn looks again, and it is
            // on its way.
            let old = mind.heard != heard;
            mind.cause |= sight != self.last;
            self.last.clone_from(&sight);
            let first = !mind.core.has_started();
            mind.apply_quietly(now, Input::Seen { sight, old });
            if first && mind.core.has_started() {
                // Before anybody else can look.
                let mut berths = Vec::new();
                for layer in &self.last.stack {
                    let Layer::Win(seen) = layer else { continue };
                    let win = seen.win;
                    match self.desk.kept(win) {
                        Some(Ok(berth)) => berths.push((win, berth)),
                        Some(Err(left)) => {
                            let class = mind.core.class(win);
                            let who = Who { win, class };
                            let why = Spoiled::Unreadable;
                            mind.say_odd(now, None, Odd::NotPutBack { who, why, left });
                        }
                        None => {}
                    }
                }
                if !berths.is_empty() {
                    for (win, berth) in &berths {
                        self.berths.found(*win, berth.clone());
                    }
                    mind.apply_quietly(now, Input::Berths(berths));
                }
            }
            mind.told_focus(now);
            let refused = mind.unmoved().is_some_and(|until| now >= until);
            Plan {
                old,
                ..mind.plan(now, refused)
            }
        };
        let now = plan.now;

        let desk = &mut self.desk;
        let (wanted, profile) = (&plan.wanted, &plan.profile);
        let start = profile.micros();
        let step = if plan.shaken {
            self.hands.hold(now, wanted, &self.last, desk, profile)
        } else {
            self.hands.step(now, wanted, &self.last, desk, profile)
        };
        if let Some(changed) = &mut self.changed {
            changed.act_us = profile.micros().saturating_sub(start);
        }
        // One line for all the places of the window in hand, when it is over.
        let in_hand = |win: &WinId| plan.in_hand == Some(*win);
        let carry = self.carry.as_mut().filter(|carry| in_hand(&carry.win));
        if let Some(carry) = carry {
            let at = profile.micros();
            if step.placed.iter().any(|(win, _)| in_hand(win)) {
                carry.went(at);
            }
            if let Some(over) = carry.over.take() {
                profile.say(now, || Span::Crossed {
                    took_us: at.saturating_sub(over),
                    look_us,
                    place_us: step.took_us,
                });
            }
        }
        if step.calls > step.placed.iter().filter(|(win, _)| in_hand(win)).count() {
            profile.say(now, || Span::Place {
                calls: step.calls,
                skipped: step.skipped,
                took_us: step.took_us,
            });
        }

        // That took a while. The last word on what to call for is the one there is now.
        let (on, mut press, replaced) = {
            let mut mind = lock(&self.mind.0);
            let at = desk.now(now);
            let replaced = mind.asking.as_ref().map(|asking| asking.number) != plan.number;
            if replaced {
                // Its windows are placed first, in a turn of its own. What is to close waits
                // for it as well, or Windows would choose who has the keyboard then.
                mind.commands.splice(0..0, plan.commands.drain(..));
            }
            let press = plan.refused && !replaced;
            if press {
                mind.insists(at, plan.number, Key::Unmoved);
            }
            let due = mind.still(plan.number);
            let due = due.filter(|asking| asking.due && at < asking.until);
            let on = due.map(|asking| {
                asking.due = false;
                asking.on
            });
            (on, press, replaced)
        };
        if let Some(on) = on {
            let called_at = desk.now(now);
            let start = profile.micros();
            let agreed = desk.focus(on);
            let took_us = profile.micros().saturating_sub(start);
            let mut mind = lock(&self.mind.0);
            let at = desk.now(now);
            // By then it may be another's turn.
            if let Some(asking) = mind.still(plan.number) {
                asking.asked.call_us = Some(took_us);
                if let Some(at) = asking.pointer.take() {
                    asking.asked.pointer_us = Some(start.saturating_sub(at));
                }
                asking
                    .asked
                    .called_ms
                    .get_or_insert(called_at.saturating_sub(asking.at));
                asking.called = Some((at, self.last.foreground));
                asking.patience = UNMOVED;
                press = !agreed;
            }
            if press {
                mind.insists(at, plan.number, Key::Refused);
            }
        }
        let now_on = lock(&self.mind.0).still(plan.number).map(|a| a.on);
        if let Some(on) = now_on.filter(|_| press) {
            let insisted = desk.insist(on);
            if let Some(insisted) = insisted {
                if let Some(asking) = lock(&self.mind.0).still(plan.number) {
                    asking.arrived(insisted);
                }
                shut_out(&self.mind, desk, plan.number, insisted);
            }
        }
        for command in plan.commands {
            match command {
                Command::Close(win) => desk.close(win),
                Command::Point { x, y } => desk.point(x, y),
                Command::Focus { .. } => {}
            }
        }
        // The last thing: nobody waits for it.
        let refused = self.trim(now);
        let start = plan.profile.micros();
        let (kept, not_kept) = self.keep();
        let took_us = plan.profile.micros().saturating_sub(start);

        let mut mind = lock(&self.mind.0);
        for (win, to) in step.placed {
            if in_hand(&win) {
                mind.why.remove(&win);
                continue;
            }
            let from = self.last.stack.iter().find_map(|layer| match layer {
                Layer::Win(seen) if seen.win == win => Some(seen.rect),
                _ => None,
            });
            let Some(from) = from.filter(|_| mind.profile.on()) else {
                continue;
            };
            let class = mind.core.class(win);
            let who = Who { win, class };
            let why = mind.why.remove(&win).unwrap_or("again");
            let moved = Span::Moved { who, from, to, why };
            mind.profile.say(now, || moved);
        }
        if let Some(carry) = self.carry.take_if(|carry| !in_hand(&carry.win)) {
            let (win, class) = (carry.win, mind.core.class(carry.win));
            let took_us = mind.profile.micros().saturating_sub(carry.began);
            mind.profile.say(now, || Span::Carried {
                who: Who { win, class },
                took_us,
                places: carry.places,
                late_us: carry.late,
                mean_us: carry.lates / carry.places.max(1) as u64,
            });
        }
        let open = |win: &WinId| mind.core.windows.contains_key(win);
        self.episodes.retain(|(win, _), _| open(win));
        self.sized.retain(open);
        for odd in step.odd.into_iter().chain(self.desk.odd()) {
            let news = if let Some((of, is)) = odd.episode() {
                let last = self.episodes.get(&of);
                let news = last.is_none_or(|(last, _)| *last != is);
                if news {
                    self.episodes.insert(of, (is, true));
                } else {
                    self.sum.1 += 1;
                }
                news
            } else if let Odd::Arrived { who, over, .. } = &odd {
                // Not after one that was only counted.
                let last = self.episodes.get_mut(&(who.win, *over));
                last.is_some_and(|(_, open)| std::mem::take(open))
            } else {
                true
            };
            if news {
                mind.say_odd(now, None, odd);
            }
        }
        for (win, error) in refused {
            let class = mind.core.class(win);
            let who = Who { win, class };
            mind.profile.say(now, || Span::NoOutline { who, error });
        }
        if kept > 0 {
            let windows = kept;
            mind.profile.say(now, || Span::Kept { windows, took_us });
        }
        for (win, error) in not_kept {
            let class = mind.core.class(win);
            let who = Who { win, class };
            mind.profile.say(now, || Span::NotKept { who, error });
        }
        let at_once = (plan.old || replaced).then_some(now);
        let mut again = step.again.into_iter().chain(at_once).min();
        for finding in step.findings {
            let win = finding.window();
            let (asked, found) = mind.core.whereabouts(win);
            mind.apply_quietly(now, Input::Found(finding));
            let class = mind.core.class(win);
            let who = Who { win, class };
            match finding {
                Finding::Limit { asked, got, .. } => {
                    if self.sized.insert(win) {
                        mind.profile.say(now, || Span::OwnSize { who, asked, got });
                    }
                }
                // That has a line of its own, with what it did.
                Finding::Fights { .. } => {}
                Finding::Denied(_) => {
                    let why = finding.reason();
                    mind.profile.say(now, || Span::GaveUp {
                        who,
                        why,
                        asked,
                        found,
                    });
                }
            }
            again = Some(now);
            self.hands.forget(mind.core.wanted());
        }

        if !plan.cause {
            self.sum.0 += step.calls;
        }
        self.retried += step.retried;
        if step.settled {
            let retried = std::mem::take(&mut self.retried);
            let left = step.left.len();
            let done: Vec<_> = mind.open.drain(..plan.open).collect();
            for (press, at) in done {
                let after_ms = now.saturating_sub(at);
                mind.profile.say_for(now, press, || Span::Settled {
                    after_ms,
                    retried,
                    left,
                });
            }
            // Somebody may have asked for more meanwhile.
            mind.cause = !mind.open.is_empty();
        }
        if let Some((began, first)) = &mut self.first
            && first.turn_us == 0
        {
            first.turn_us = first.list_us + mind.profile.micros().saturating_sub(*began);
        }
        // The step that follows the news is the one that makes our windows fit.
        if let Some(changed) = self.changed.take() {
            let took_ms = mind.profile.micros().saturating_sub(changed.at) / 1000;
            mind.profile.say_for(now, None, || Span::Monitors {
                count: changed.count,
                settled_ms: changed.settled_ms,
                news: changed.news,
                rebuilt_ms: changed.settled_ms + took_ms,
                look_us: changed.look_us,
                act_us: changed.act_us,
                first: changed.first,
                toll: self.desk.toll(),
            });
        }
        // While the monitors change one of ours lies over all of them.
        let paper = self.desk.wallpaper().filter(|_| !plan.shaken);
        if let Some(paper) = paper.filter(|paper| self.paper.as_ref() != Some(paper)) {
            self.paper = Some(paper.clone());
            mind.profile.say_for(now, None, || Span::Wallpaper(paper));
        }

        let view = mind.core.view();
        let typing = mind.board.read().count;
        let pulse = view != mind.shown || typing != mind.told;
        (mind.shown, mind.told) = (view, typing);
        let unmoved = mind.unmoved();
        let held = mind.asking.as_ref().and_then(|asking| asking.held.as_ref());
        let held = held.map(|(_, until)| *until);
        let due = mind.core.next_due().into_iter().chain(unmoved);
        let line = self.edges.next().filter(|_| !plan.shaken);
        let due = due.chain(held).chain(line).min();
        Next {
            again: again.into_iter().chain(due).min(),
            pulse,
        }
    }

    /// A key of ours has arrived. It is Windows' leave to move the focus, and that goes to
    /// what is asked for at this moment, whatever it was pressed for.
    pub fn key(&mut self, now: Millis) {
        let newer = self.desk.front_changed();
        let (number, on) = {
            let mut mind = lock(&self.mind.0);
            let asking = mind.asking.as_mut();
            // One no call has been made for yet has its turn first.
            let refused = asking.filter(|a| !a.due && a.asked.key != Key::No && now < a.until);
            let Some(asking) = refused else {
                return;
            };
            // It may be the user who has gone elsewhere, or Windows that had nobody to put in front.
            // The next look tells, and if this still stands the key lets that step make the call.
            asking.due = newer;
            if newer {
                return;
            }
            (asking.number, asking.on)
        };
        let insisted = self.desk.again(on);
        let mut mind = lock(&self.mind.0);
        let front = mind.core.foreground();
        if let Some(asking) = mind.still(Some(number)) {
            asking.arrived(insisted);
            asking.called = Some((now, front));
        }
        drop(mind);
        shut_out(&self.mind, &mut self.desk, Some(number), insisted);
    }
}

impl<D: Desk> Drop for Noren<D> {
    fn drop(&mut self) {
        self.untrim();
    }
}

/// Windows refuses with a key of ours too. What is in front lets nobody past it then, and if the
/// user has left it, it is told to close, once for each request. That stands meanwhile, and is
/// made again when somebody else is in front.
fn shut_out(mind: &Mind, desk: &mut impl Desk, number: Option<u64>, insisted: Insisted) {
    if insisted.agreed {
        return;
    }
    let window = {
        let mut mind = lock(&mind.0);
        if mind.still(number).is_none() {
            return;
        }
        mind.core.leaving()
    };
    if let Some(window) = window {
        let told = desk.dismiss(window);
        let mut mind = lock(&mind.0);
        if mind.core.leaving() == Some(window) {
            mind.core.dismissed(told);
            if let Some(asking) = &mut mind.asking {
                asking.asked.told = told;
            }
        }
    }
}

/// How many windows have a new place, and how many a new level.
fn difference(before: &Wanted, after: &Wanted) -> (usize, usize) {
    let levels = |wanted: &Wanted| {
        let mut level = None;
        let mut levels = std::collections::BTreeMap::new();
        for slot in &wanted.order {
            match slot {
                Slot::Ours(surface) => level = Some(*surface),
                Slot::Win(win) => {
                    levels.insert(*win, level);
                }
            }
        }
        levels
    };
    let places = after.rects.iter();
    let moved = places.filter(|(win, rect)| before.rects.get(win) != Some(rect));
    let old = levels(before);
    let new = levels(after);
    let restacked = new
        .iter()
        .filter(|(win, level)| old.get(win) != Some(level));
    (moved.count(), restacked.count())
}
