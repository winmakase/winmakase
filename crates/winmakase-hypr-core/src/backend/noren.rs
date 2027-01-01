//! Noren, our own window manager, behind the stand-in.
//!
//! What is wanted is in Noren's [`Mind`]: `state` reads it and `run` changes it, on the
//! stand-in's thread and without asking Windows anything. Noren's own thread, the desk,
//! then makes Windows follow, and pulses when something changed that nobody here asked for.
//!
//! That the focus is still on its way is said as [`Backend`] has it: `run` takes the
//! [`Hold`](noren_core::Hold), and Noren keeps it until the window is seen in front,
//! something else is asked for or picked, or the time for it is up. What closes a window or
//! sends one away moves the focus too, so `run` takes one for everything, and Noren drops it
//! at once when it has no focus to ask for.

use super::{Action, Backend, Direction, FLOATS, Gaps, Look, Refused};
use crate::log;
use crate::model::{RawMonitor, RawState, RawWindow, RawWorkspace, Reason, Rect, WindowState};
use noren_core::{
    Ask, Core, Focus, Held, Holder, Millis, Mind, MonitorId, Nonsense, Outline, Press, Sink, Span,
    Style, Typing, View, WinId,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use winmakase_profile::{Cause, cause, now, set_cause};

/// How many of the newest requests are remembered with what asked for them. The lines
/// that follow from one come within a second of it.
const REMEMBERED: usize = 64;

/// The way out has the desk end, which is no breakdown.
static LEAVING: AtomicBool = AtomicBool::new(false);

/// From here on it is no breakdown that Noren ends.
pub fn leaving() {
    LEAVING.store(true, SeqCst);
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// What makes Windows follow the mind. The tests have one that waits to be told.
pub trait Keeper {
    /// Milliseconds on the clock the desk goes by.
    fn now(&self) -> Millis;
    /// The mind wants something else.
    fn step(&self);
    /// Says that the focus is still on its way behind the chord being handled, until this
    /// is dropped. None when no chord is, and then it is a program that asks: what it wants
    /// in front is as much on its way, but it is not to end what a chord waits for.
    fn hold(&self) -> Option<Held>;
    /// Tell the mind who is in front and return that window followed by its owners.
    fn notice(&self) -> Vec<u64>;
    /// Wait for a look when that was not enough.
    fn look(&self) -> bool;
    /// Only a desk drawing wallpaper needs to hear that a fade finished.
    fn patches(&self, _on: bool) {}
    /// Makes a window so solid, of 255.
    fn fade(&self, window: u64, alpha: u8);
    /// Whether the session is locked.
    fn locked(&self) -> bool;
    /// It has not broken down.
    fn is_there(&self) -> bool;
    /// Takes Noren's windows away, makes every window solid, and ends.
    fn end(&mut self);
    /// The same from any thread, for the panic chord. It says so first with [`leaving`].
    fn way_out(&self) -> fn();
}

/// What asked for each of the newest requests. A request goes through Noren with a number
/// of ours, as a cause belongs to the profile log and not to Noren. A clone is the same
/// list.
#[derive(Clone, Default)]
pub struct Causes(Arc<Mutex<Newest>>);

#[derive(Default)]
struct Newest {
    /// The number of the last request.
    last: u64,
    causes: VecDeque<(u64, Cause)>,
}

impl Causes {
    /// Writes Noren's lines to the profile log.
    pub fn sink(&self) -> Box<dyn Sink + Send> {
        Box::new(Lines(self.clone()))
    }

    /// The number for a request. None when nothing is being profiled.
    fn note(&self, cause: Option<Cause>) -> Option<Press> {
        let cause = cause?;
        let mut newest = lock(&self.0);
        newest.last += 1;
        if newest.causes.len() == REMEMBERED {
            newest.causes.pop_front();
        }
        let number = newest.last;
        newest.causes.push_back((number, cause));
        Some(Press(number))
    }

    fn find(&self, press: Option<Press>) -> Option<Cause> {
        let Press(number) = press?;
        let newest = lock(&self.0);
        let found = newest.causes.iter().find(|(other, _)| *other == number);
        found.map(|(_, cause)| *cause)
    }
}

/// Noren's lines for the profile log. The stand-in has events of the same names, so these
/// begin with `noren-`.
struct Lines(Causes);

impl Sink for Lines {
    fn micros(&mut self) -> u64 {
        now() as u64
    }

    fn line(&mut self, _: Millis, press: Option<Press>, span: &Span) {
        let before = cause();
        set_cause(self.0.find(press));
        write(span);
        set_cause(before);
    }
}

fn write(span: &Span) {
    let line = |event| winmakase_profile::Span::new(event).always();
    let ago = |us: u64| now() - us as i64;
    match span {
        Span::Ask {
            what,
            took_us,
            moved,
            restacked,
            active,
            let_in,
        } => {
            let mut line = line("noren-ask").name(what).since(ago(*took_us));
            line.set("moved", moved);
            line.set("restacked", restacked);
            if let Some(rect) = active {
                line.set("active", noren_core::spot(rect));
            }
            if let Some(new) = let_in {
                line.set("win", new.who.win.0);
                line.set("class", &new.who.class);
                line.set("as", new.how);
                line.set("by", new.by);
                if new.down {
                    line.set("down", 1);
                }
                if let Some(front) = &new.front {
                    line.set("front", front);
                }
            }
        }
        Span::Place {
            calls,
            skipped,
            took_us,
        } => {
            let mut line = line("noren-place").since(ago(*took_us));
            line.set("calls", calls);
            line.set("skipped", skipped);
        }
        Span::Moved { who, from, to, why } => {
            let mut line = line("noren-moved");
            line.set("win", who.win.0);
            line.set("class", &who.class);
            line.set("from", noren_core::spot(from));
            line.set("to", noren_core::spot(to));
            line.set("why", why);
        }
        Span::Carried {
            who,
            took_us,
            places,
            late_us,
            mean_us,
        } => {
            let mut line = line("noren-carried").since(ago(*took_us));
            line.set("win", who.win.0);
            line.set("class", &who.class);
            line.set("places", places);
            line.set("late_us", late_us);
            line.set("mean_us", mean_us);
        }
        Span::Crossed {
            took_us,
            look_us,
            place_us,
        } => {
            let mut line = line("noren-crossed").since(ago(*took_us));
            line.set("look_us", look_us);
            line.set("place_us", place_us);
        }
        Span::Settled {
            after_ms,
            retried,
            left,
        } => {
            let mut line = line("noren-settled").since(ago(after_ms * 1000));
            line.set("retried", retried);
            line.set("left", left);
        }
        Span::Focus {
            who,
            after_ms,
            agreed,
            asked,
        } => {
            let mut line = line("noren-focus").since(ago(after_ms * 1000));
            line.set("trigger", asked.trigger);
            if let Some(us) = asked.pointer_us {
                line.set("pointer_us", us);
            }
            if let Some(who) = who {
                line.set("win", who.win.0);
                line.set("class", &who.class);
            }
            if !agreed {
                line.set("expired", true);
            }
            if let Some(called) = asked.called_ms {
                line.set("called_ms", called);
            }
            if asked.nobody_ms > 0 {
                line.set("nobody_ms", asked.nobody_ms);
            }
            if let Some(call) = asked.call_us {
                line.set("call_us", call);
            }
            line.set("key", asked.key);
            if asked.keys > 0 {
                line.set("keys", asked.keys);
                if asked.told {
                    line.set("told", true);
                }
            }
            if let Some(insisted) = asked.insisted {
                line.set("key_us", insisted.waited_us);
                line.set("again_us", insisted.took_us);
                line.set("agreed", insisted.agreed);
            }
        }
        Span::GaveUp {
            who,
            why,
            asked,
            found,
        } => {
            let mut line = line("noren-gave-up");
            line.set("win", who.win.0);
            line.set("class", &who.class);
            line.set("why", format!("{why:?}"));
            for (key, rect) in [("asked", asked), ("found", found)] {
                if let Some(rect) = rect {
                    line.set(key, noren_core::spot(rect));
                }
            }
        }
        Span::NoOutline { who, error } => {
            let mut line = line("noren-no-outline");
            line.set("win", who.win.0);
            line.set("class", &who.class);
            line.set("error", format!("{error:#010x}"));
        }
        Span::OwnSize { who, asked, got } => {
            let mut line = line("noren-own-size");
            line.set("win", who.win.0);
            line.set("class", &who.class);
            for (key, (w, h)) in [("asked", asked), ("found", got)] {
                line.set(key, format!("{w}x{h}"));
            }
        }
        Span::Kept { windows, took_us } => {
            let mut line = line("noren-kept").since(ago(*took_us));
            line.set("windows", windows);
        }
        Span::Homes(homes) => {
            let mut line = line("noren-homes");
            line.set("marked", homes.marked);
            line.set("unmarked", homes.unmarked());
            line.set("on", homes.on());
            line.set("late", homes.late);
            line.set("unsteady", homes.unsteady);
        }
        Span::NotKept { who, error } => {
            let mut line = line("noren-not-kept");
            line.set("win", who.win.0);
            line.set("class", &who.class);
            line.set("error", format!("{error:#010x}"));
        }
        Span::Intruder { who, above_ms } => {
            let mut line = line("noren-intruder").since(ago(above_ms * 1000));
            line.set("win", who.win.0);
            line.set("class", &who.class);
        }
        Span::Monitors {
            count,
            settled_ms,
            news,
            rebuilt_ms,
            look_us,
            act_us,
            first,
            toll,
        } => {
            let mut line = line("noren-monitors").since(ago(rebuilt_ms * 1000));
            line.set("count", count);
            line.set("settled_ms", settled_ms);
            line.set("sets", news.sets);
            line.set("places", news.places);
            line.set("words", news.words);
            line.set("quiet_ms", news.quiet_ms);
            line.set("look_us", look_us);
            line.set("act_us", act_us);
            line.set("pictures_us", toll.pictures_us);
            line.set("cover_us", toll.cover_us);
            line.set("first_us", first.turn_us);
            line.set("first_list_us", first.list_us);
            line.set("first_look_us", first.look_us);
        }
        Span::Wallpaper(paper) => {
            let mut line = line("noren-wallpaper");
            line.set("marked", paper.marked);
            line.set("shown", noren_core::spots(&paper.shown));
            line.set("plain", noren_core::spots(&paper.plain));
        }
        Span::Reveal { windows } => line("noren-reveal").set("windows", windows),
        // Of these only the minute's count is of use.
        Span::GivenBack => drop(winmakase_profile::Span::new("noren-given-back")),
        Span::Sum { calls, as_before } => {
            let mut line = line("noren-sum");
            line.set("calls", calls);
            line.set("as_before", as_before);
        }
        Span::Odd(odd) => {
            let mut line = winmakase_profile::odd(odd.what());
            for (key, value) in odd.fields() {
                line.set(key, value);
            }
        }
    }
}

type Pulse = Box<dyn Fn() + Send>;

/// Whoever is told that something changed. A clone is the same one.
#[derive(Clone, Default)]
pub struct Listener(Arc<Mutex<Option<Pulse>>>);

impl Listener {
    pub fn tell(&self) {
        lock(&self.0).iter().for_each(|pulse| pulse());
    }
}

pub struct Noren<K: Keeper> {
    mind: Mind,
    keeper: K,
    causes: Causes,
    /// Whom the desk tells. Nobody until `listen`, and nothing is missed: the stand-in
    /// looks once more after that.
    pulse: Listener,
}

impl<K: Keeper> Noren<K> {
    pub fn new(mind: Mind, keeper: K, causes: Causes, pulse: Listener) -> Self {
        Self {
            mind,
            keeper,
            causes,
            pulse,
        }
    }

    /// Asks Noren for something, and has the desk carry it out.
    fn ask(&self, held: Option<Held>, ask: Ask) -> Result<(), Refused> {
        if !self.keeper.is_there() {
            return Err(GONE.into());
        }
        let press = self.causes.note(cause());
        let asked = self.mind.ask(self.keeper.now(), press, held, ask);
        asked.map_err(|why: Nonsense| why.to_string())?;
        self.keeper.step();
        Ok(())
    }
}

const GONE: &str = "Noren has broken down, and every window is on screen";

impl<K: Keeper> Backend for Noren<K> {
    fn state(&mut self) -> Result<RawState, String> {
        if !self.keeper.is_there() {
            return Err(GONE.into());
        }
        self.keeper.notice();
        for odd in self.mind.wrong() {
            log::warn(&format!("Noren: {odd}"));
        }
        Ok(describe(self.mind.view()))
    }

    fn chord(&self) {
        self.mind.chord();
    }

    fn run(&mut self, action: &Action) -> Result<(), Refused> {
        if let Action::Leave(window) = action
            && !self.mind.core().is_elsewhere(*window)
        {
            // As with nearly every chord.
            return Ok(());
        }
        // Before the desk can be done with it, and before the chord is over. Every way out
        // of here that asks for no focus lets go of it.
        let held = self.keeper.hold();
        if let Action::Fade { window, alpha } = action {
            self.keeper.fade(*window, *alpha);
            return Ok(());
        }
        // What names no window, such as a direction, starts from the one that is in front
        // now. What names one is done to that one, whoever is in front.
        self.keeper.notice();
        let ask = translate(action, &self.mind.core())?;
        self.ask(held, ask)
    }

    fn in_front(&self) -> Option<u64> {
        let typing = self.typing();
        let core = self.mind.core();
        match core.coming(self.keeper.now()) {
            Some(Focus::Win(win)) => core.handle(win),
            Some(Focus::Empty(_) | Focus::Panel(_)) => None,
            None => Some(typing.window).filter(|window| *window != 0),
        }
    }

    fn typing(&self) -> Typing {
        self.keeper.notice();
        self.mind.board().read()
    }

    fn looked(&self) -> Option<(u64, Typing)> {
        let mut front = self.keeper.notice();
        if self.mind.unclear() {
            if !self.keeper.look() {
                return None;
            }
            front = self.keeper.notice();
        }
        let mut typing = self.mind.board().read();
        // An unlisted popup types for its owner. Nobody can vouch for any other window.
        if !front.contains(&typing.window) {
            typing.window = 0;
        }
        Some((front.first().copied().unwrap_or(0), typing))
    }

    fn holder(&self) -> Holder {
        self.mind.holder()
    }

    fn look(&mut self, look: &Look) -> Result<(), Refused> {
        self.keeper.patches(look.frame && look.blur);
        self.ask(None, style(look))?;
        if look.apart.is_empty() {
            Ok(())
        } else {
            Err(Refused::Cannot(FLOATS))
        }
    }

    fn listen(&mut self, pulse: Pulse) {
        *lock(&self.pulse.0) = Some(pulse);
    }

    fn broken(&self) -> Option<String> {
        let broken = !self.keeper.is_there() && !LEAVING.load(SeqCst);
        broken.then(|| GONE.into())
    }

    fn release(&mut self) {
        self.keeper.end();
    }

    fn way_out(&self) -> fn() {
        self.keeper.way_out()
    }

    fn locked(&self) -> bool {
        self.keeper.locked()
    }
}

fn describe(view: View) -> RawState {
    let rect = |r: noren_core::Rect| Rect::new(r.x, r.y, r.w, r.h);
    let id = |monitor: MonitorId| monitor.0.to_string();
    let monitors = view.monitors.into_iter().map(|m| RawMonitor {
        id: id(m.id),
        device: m.device,
        rect: rect(m.rect),
        work: rect(m.work),
        scale: f64::from(m.dpi) / 96.0,
        displayed: Some(m.displayed),
        special: m.special,
    });
    let workspaces = view.workspaces.into_iter().map(|ws| RawWorkspace {
        id: ws.id.0.to_string(),
        name: ws.name,
        monitor: id(ws.monitor),
    });
    let handle = |win: &WinId| view.windows.iter().find(|w| w.win == *win);
    let handle = |win: &WinId| handle(win).map(|w| w.handle);
    let focused_window = view.focused_window.as_ref().and_then(handle);
    let history = view.history.iter().filter_map(handle).collect();
    let windows = view.windows.into_iter().map(|w| RawWindow {
        id: w.win.0.to_string(),
        handle: w.handle,
        workspace: w.workspace,
        rect: rect(w.rect),
        state: match w.state {
            noren_core::WindowState::Tiled => WindowState::Tiled,
            noren_core::WindowState::Floating => WindowState::Floating,
            noren_core::WindowState::Maximized => WindowState::Maximized,
            noren_core::WindowState::Fullscreen => WindowState::Fullscreen,
            noren_core::WindowState::Minimized => WindowState::Minimized,
        },
        title: w.title.as_str().to_owned(),
        process: w.class.to_string(),
        pid: w.process,
        floats: w.floats,
        modal: w.modal,
        unplaced: !w.placed,
        kept: w.kept,
        pinned: w.pinned,
        unmanaged: w.unmanaged.map(reason),
    });
    RawState {
        monitors: monitors.collect(),
        workspaces: workspaces.collect(),
        windows: windows.collect(),
        focused_window,
        focused_monitor: view.focused_monitor.map(id),
        keys_elsewhere: view.keys_elsewhere,
        keys_kept: view.keys_kept,
        refused: view
            .refused
            .iter()
            .map(|on| (on.handle, on.number))
            .collect(),
        history,
    }
}

fn reason(why: noren_core::Reason) -> Reason {
    match why {
        noren_core::Reason::Elevated => Reason::Elevated,
        noren_core::Reason::Theirs => Reason::Theirs,
        noren_core::Reason::AlwaysOnTop => Reason::AlwaysOnTop,
        noren_core::Reason::RefusesSize => Reason::RefusesSize,
        noren_core::Reason::Fights => Reason::Fights,
    }
}

/// The config's look. Noren leaves out the monitors it disables as if they were not plugged
/// in. The agents' windows pile up on one workspace that nobody looks at, so there it
/// leaves them the size they have. The native line uses the first stop even during a drag.
fn style(look: &Look) -> Ask {
    let line = |colour: noren_core::Gradient| match look.border_size {
        0 => Outline::Without,
        _ => colour.line(),
    };
    Ask::Style(Style {
        active: line(look.active_border),
        inactive: line(look.inactive_border),
        caption: look.caption,
        blur: look.blur,
        frame: (look.frame && (look.border_size > 0 || look.blur)).then_some(noren_core::Frame {
            width: look.border_size,
            active: look.active_border,
            inactive: look.inactive_border,
        }),
        square: look.square,
        gaps: gaps(&look.gaps),
        lone: look.lone.and_then(shape),
        follow_mouse: look.follow_mouse,
        jumps: look.jumps,
        jumps_on_switch: look.jumps_on_switch,
        takes_over: look.takes_over,
        disabled: look.disabled.clone(),
        floating: look.apart.clone(),
    })
}

/// None where Hyprland takes no notice of it either, and for a width of nothing, by which it
/// would take the window off the screen.
fn shape(parts: [f64; 3]) -> Option<noren_core::Shape> {
    let [wide, high, spare] = parts.map(|part| (part * 1000.0).round() as u32);
    (wide > 0 && high > 0).then_some(noren_core::Shape { wide, high, spare })
}

fn gaps(gaps: &Gaps) -> noren_core::Gaps {
    let pixels = |gap: i64| gap.clamp(0, 10_000) as i32;
    noren_core::Gaps {
        between: pixels(gaps.between),
        edges: gaps.edges.map(pixels),
    }
}

/// The request for this action. Err for a window or monitor there is not, and for what
/// Noren cannot do to a window it leaves alone.
fn translate(action: &Action, core: &Core) -> Result<Ask, Refused> {
    let known = |handle: u64| {
        let found = core.listed().find(|seen| seen.handle == handle);
        let win = found.map(|seen| seen.win);
        win.ok_or_else(|| Refused::Failed(format!("no window 0x{handle:x}")))
    };
    let unless = |handle: u64, left_alone: fn(Reason) -> bool| {
        let win = known(handle)?;
        let why = core.reason(win).map(reason).filter(|why| left_alone(*why));
        match why {
            Some(why) => Err(Refused::Failed(format!("Noren leaves it alone: {why}"))),
            None => Ok(win),
        }
    };
    // One that refuses the size of its tile is a tile like any other, and one that fights a
    // floating window.
    let placed = |handle| {
        unless(handle, |why| {
            matches!(why, Reason::Elevated | Reason::Theirs | Reason::AlwaysOnTop)
        })
    };
    let monitor = |id: &str| {
        let number = id.parse().map(MonitorId);
        number.map_err(|_| Refused::Failed(format!("no monitor {id}")))
    };
    Ok(match action {
        Action::FocusWindow(window) => Ask::FocusWindow(known(*window)?),
        Action::FocusDirection(direction) => Ask::FocusDirection(toward(*direction)),
        Action::FocusMonitor(id) => Ask::FocusMonitor(monitor(id)?),
        Action::FocusWorkspace(name) => Ask::FocusWorkspace(name.clone()),
        Action::MoveToWorkspace { window, workspace } => Ask::MoveToWorkspace {
            window: placed(*window)?,
            workspace: workspace.clone(),
        },
        Action::FollowTo { window, workspace } => Ask::FollowTo {
            window: placed(*window)?,
            workspace: workspace.clone(),
        },
        Action::MoveDirection { window, direction } => Ask::MoveDirection {
            window: placed(*window)?,
            direction: toward(*direction),
        },
        Action::MoveWorkspaceToMonitor {
            workspace,
            monitor: id,
        } => Ask::MoveWorkspaceToMonitor {
            workspace: workspace.clone(),
            monitor: monitor(id)?,
        },
        Action::ShowWorkspace {
            workspace,
            monitor: id,
        } => Ask::ShowWorkspace {
            workspace: workspace.clone(),
            monitor: monitor(id)?,
        },
        Action::RenameWorkspace { from, to } => Ask::RenameWorkspace {
            from: from.clone(),
            to: to.clone(),
        },
        Action::Close(window) => Ask::Close(unless(*window, |why| why == Reason::Elevated)?),
        Action::Float { window, on } => Ask::Float {
            window: placed(*window)?,
            on: *on,
        },
        Action::PickUp {
            at,
            button,
            resize: true,
        } => Ask::StartResize {
            at: *at,
            button: *button,
        },
        Action::PickUp {
            at,
            button,
            resize: false,
        } => Ask::PickUp {
            at: *at,
            button: *button,
        },
        Action::PutDown { at, button } => Ask::PutDown {
            at: *at,
            button: *button,
        },
        Action::Leave(window) => Ask::Leave(*window),
        Action::Pin { window, on } => Ask::Pin {
            window: placed(*window)?,
            on: *on,
        },
        Action::Fullscreen { window, maximized } => Ask::Fullscreen {
            window: placed(*window)?,
            maximized: *maximized,
        },
        Action::LeaveFullscreen(window) => Ask::LeaveFullscreen(placed(*window)?),
        Action::MoveTo { window, x, y } => Ask::MoveTo {
            window: placed(*window)?,
            x: *x,
            y: *y,
        },
        Action::ResizeTo { window, w, h } => Ask::ResizeTo {
            window: placed(*window)?,
            w: *w,
            h: *h,
        },
        Action::ResizeBy { window, w, h } => Ask::ResizeBy {
            window: placed(*window)?,
            w: *w,
            h: *h,
        },
        Action::Center(window) => Ask::Center(placed(*window)?),
        Action::ToggleSplit(window) => Ask::ToggleSplit(placed(*window)?),
        Action::Raise { window, top } => Ask::Raise {
            window: placed(*window)?,
            top: *top,
        },
        Action::Admit(window) => Ask::Admit(known(*window)?),
        Action::WorkspaceGaps {
            workspace,
            gaps: own,
        } => Ask::WorkspaceGaps {
            workspace: workspace.clone(),
            gaps: own.as_ref().map(gaps),
        },
        Action::KeepPainting { workspace, on } => Ask::KeepPainting {
            workspace: workspace.clone(),
            on: *on,
        },
        Action::Fade { .. } => return Err(Refused::Cannot("say in how solid a window is")),
    })
}

fn toward(direction: Direction) -> noren_core::Direction {
    match direction {
        Direction::Left => noren_core::Direction::Left,
        Direction::Right => noren_core::Direction::Right,
        Direction::Up => noren_core::Direction::Up,
        Direction::Down => noren_core::Direction::Down,
    }
}
