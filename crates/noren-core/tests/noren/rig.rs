use noren_core::fake::{App, FakeDesk};
use noren_core::{
    Ask, Call, Focus, Foreground, Gaps, Held, Hold, Millis, MonitorId, MonitorSeen, Next, Nonsense,
    Noren, Reason, Rect, Slot, Style, Surface, View, WinId, WindowState, WindowView,
};
use std::collections::BTreeSet;
use std::sync::Arc;

pub const A: MonitorId = MonitorId(1);
pub const B: MonitorId = MonitorId(2);

/// A monitor of 1920 by 1080 with a bar of 40 at the top.
pub fn monitor(name: &str, x: i32) -> MonitorSeen {
    MonitorSeen {
        make: "Acme".into(),
        model: name.into(),
        serial: format!("serial {name}"),
        path: format!("port-{name}"),
        device: format!(r"\\.\DISPLAY{name}"),
        rect: Rect::new(x, 0, 1920, 1080),
        work: Rect::new(x, 40, 1920, 1040),
        dpi: 96,
    }
}

pub fn app(name: &str) -> App {
    App::new(name, Rect::new(200, 200, 800, 600))
}

/// The stand-in's word that the focus is on its way, for as long as it is there.
struct OnItsWay {
    _out: Arc<()>,
}

impl Hold for OnItsWay {
    fn never_came(self: Box<Self>) {}
}

pub fn on_its_way(out: &Arc<()>) -> Held {
    Box::new(OnItsWay { _out: out.clone() })
}

/// Noren on a desk in memory, and a stand-in that has no rules.
pub struct Rig {
    pub noren: Noren<FakeDesk>,
    pub now: Millis,
    /// New windows are let in as soon as they are listed.
    pub admits: bool,
    /// Off for apps that do not fill their tile.
    pub tiles_fill: bool,
    /// Every hold that is out has one of these.
    pub holds: Arc<()>,
}

impl Rig {
    /// It has seen nothing yet, and nobody lets a window in.
    pub fn unstarted() -> Self {
        Self {
            noren: Noren::new(FakeDesk::new()),
            now: 1000,
            admits: false,
            tiles_fill: true,
            holds: Arc::default(),
        }
    }

    /// Two monitors side by side, showing workspaces 1 and 2, with no gaps.
    pub fn new() -> Self {
        Self::on(vec![monitor("1", 0), monitor("2", 1920)])
    }

    pub fn on(monitors: Vec<MonitorSeen>) -> Self {
        let mut rig = Self::unstarted();
        rig.load(monitors);
        rig
    }

    /// Noren has its first look at what is there, and then the stand-in has loaded its config
    /// and lets them in. It is always in that order, as nobody can ask before the first look.
    pub fn load(&mut self, monitors: Vec<MonitorSeen>) {
        self.noren.monitors(self.now, self.now, monitors);
        self.step();
        self.admits = true;
        self.say(Ask::Style(Style::default())).expect("a look");
        self.settle();
    }

    /// Another Noren after this one was killed, on what that left, with the same look.
    pub fn again(&self, monitors: Vec<MonitorSeen>, look: Style) -> Self {
        let mut rig = Self {
            noren: Noren::new(self.fake().after_us()),
            now: self.now + 5000,
            admits: true,
            tiles_fill: self.tiles_fill && !self.hides_a_small_tile(),
            holds: Arc::default(),
        };
        rig.say(Ask::Style(look)).expect("a look");
        rig.start(monitors);
        rig
    }

    /// A window that fills the screen hides how large its tile is. Where that tile was at an edge
    /// and no wider than a bar can be, the next of us takes its room for the one of a bar, and
    /// keeps that free on the whole monitor until something there changes. This goes when that
    /// guess does.
    fn hides_a_small_tile(&self) -> bool {
        let view = self.view();
        let work = |id| view.monitors.iter().find(|m| m.id == id).map(|m| m.work);
        view.workspaces.iter().any(|ws| {
            let here = || view.windows.iter().filter(|w| w.workspace == ws.name);
            let full = |w: &WindowView| {
                matches!(w.state, WindowState::Fullscreen | WindowState::Maximized)
            };
            let tiles = here().filter(|w| w.state == WindowState::Tiled);
            let tiles: Vec<Rect> = tiles.map(|w| self.rect(w.win)).collect();
            let left = tiles.iter().map(|at| at.x).min();
            let top = tiles.iter().map(|at| at.y).min();
            let right = tiles.iter().map(Rect::right).max();
            let bottom = tiles.iter().map(Rect::bottom).max();
            let ends = [left, top, right, bottom].into_iter().flatten();
            let like_a_bar = |work: Rect| {
                let edges = [work.x, work.y, work.right(), work.bottom()];
                let off = |(end, edge): (i32, i32)| (24..=120).contains(&(end - edge).abs());
                ends.zip(edges).any(off)
            };
            here().any(full) && work(ws.monitor).is_some_and(like_a_bar)
        })
    }

    pub fn start(&mut self, monitors: Vec<MonitorSeen>) {
        self.noren.monitors(self.now, self.now, monitors);
        self.settle();
    }

    /// Windows 1, 2 and 3 on workspace 1, 4 on workspace 2 of the other monitor and
    /// 5 on workspace 3, hidden behind 1. Window 3 has focus.
    pub fn desk() -> (Self, [WinId; 5]) {
        let mut rig = Self::new();
        let one = rig.open("one");
        let two = rig.open("two");
        let three = rig.open("three");
        rig.ask(Ask::FocusMonitor(B));
        let four = rig.open("four");
        rig.ask(Ask::FocusMonitor(A));
        rig.ask(Ask::FocusWorkspace("3".into()));
        let five = rig.open("five");
        rig.ask(Ask::FocusWorkspace("1".into()));
        rig.forget_calls();
        (rig, [one, two, three, four, five])
    }

    pub fn desk_mut(&mut self) -> &mut FakeDesk {
        self.noren.desk_mut()
    }

    pub fn fake(&self) -> &FakeDesk {
        self.noren.desk()
    }

    pub fn open(&mut self, name: &str) -> WinId {
        self.open_app(app(name))
    }

    pub fn open_app(&mut self, app: App) -> WinId {
        let win = self.desk_mut().open(app);
        self.settle();
        win
    }

    /// Asks without looking at the desk.
    pub fn say(&mut self, ask: Ask) -> Result<(), Nonsense> {
        let done = self.noren.ask(self.now, None, ask);
        self.check();
        done
    }

    /// Asks as a chord does, with a hold.
    pub fn hold(&mut self, ask: Ask) -> Result<(), Nonsense> {
        let held = on_its_way(&self.holds);
        let done = self.noren.mind().ask(self.now, None, Some(held), ask);
        self.check();
        done
    }

    /// Asks, and lets everything that follows from it happen.
    pub fn ask(&mut self, ask: Ask) {
        self.say(ask).expect("a request that makes sense");
        self.settle();
    }

    pub fn step(&mut self) -> Next {
        let next = self.noren.step(self.now);
        self.check();
        next
    }

    /// Runs until nothing is left to do, and checks that nothing then is done.
    pub fn settle(&mut self) {
        for turn in 0..200 {
            // One that comes to the top for ever is never done with. It has had its chances now,
            // and when it lets it be it has to be under.
            self.desk_mut().resting = turn > 60;
            let next = self.step();
            let new = self.view().windows.into_iter().filter(|w| !w.placed);
            let new: Vec<WinId> = new.map(|w| w.win).collect();
            if self.admits && !new.is_empty() {
                for win in new {
                    self.say(Ask::Admit(win)).expect("it is listed");
                }
            } else if self.fake().busy() {
                self.now += 10;
            } else if let Some(again) = next.again {
                self.now = again.max(self.now);
            } else {
                let calls = self.fake().calls.len();
                self.now += 10_000;
                let next = self.step();
                let late = &self.fake().calls[calls..];
                assert_eq!(
                    (late, next.again),
                    (&[][..], None),
                    "nothing was left to do"
                );
                assert_eq!(Arc::strong_count(&self.holds), 1, "a hold is still out");
                self.check_desk();
                self.check_typing();
                self.desk_mut().resting = false;
                return;
            }
        }
        let calls = &self.fake().calls;
        let last = &calls[calls.len().saturating_sub(12)..];
        panic!("it never settles: {last:#?}");
    }

    /// Until there is nothing to do, in as little time as that takes. Nobody looks whether the
    /// desk is as it should be, for a test in which it cannot be.
    pub fn goes_quiet(&mut self) {
        for _ in 0..100 {
            let next = self.step();
            if self.fake().busy() {
                self.now += 2;
            } else if let Some(again) = next.again {
                self.now = again.max(self.now);
            } else {
                return;
            }
        }
        panic!("it never settles");
    }

    pub fn pass(&mut self, time: Millis) -> Next {
        self.now += time;
        self.step()
    }

    // Looking --------------------------------------------------------------

    pub fn view(&self) -> View {
        self.noren.core().view()
    }

    pub fn window(&self, win: WinId) -> WindowView {
        let mut windows = self.view().windows.into_iter();
        windows.find(|w| w.win == win).expect("a listed window")
    }

    pub fn workspace_of(&self, win: WinId) -> String {
        self.window(win).workspace
    }

    pub fn state_of(&self, win: WinId) -> WindowState {
        self.window(win).state
    }

    /// Where the window really is.
    pub fn rect(&self, win: WinId) -> Rect {
        self.fake().rect(win)
    }

    pub fn focused(&self) -> Option<WinId> {
        self.view().focused_window
    }

    pub fn displayed(&self, id: MonitorId) -> String {
        let mut monitors = self.view().monitors.into_iter();
        monitors.find(|m| m.id == id).expect("there").displayed
    }

    pub fn special(&self, id: MonitorId) -> Option<String> {
        let mut monitors = self.view().monitors.into_iter();
        monitors.find(|m| m.id == id).expect("there").special
    }

    pub fn has_workspace(&self, name: &str) -> bool {
        self.view().workspaces.iter().any(|ws| ws.name == name)
    }

    pub fn forget_calls(&mut self) {
        self.desk_mut().calls.clear();
    }

    pub fn position_calls(&self) -> usize {
        self.fake().position_calls()
    }

    pub fn position_calls_for(&self, win: WinId) -> usize {
        let calls = self.fake().calls.iter().filter_map(|call| match call {
            Call::Place { moves, .. } => Some(moves.iter().filter(|m| m.win == win).count()),
            _ => None,
        });
        calls.sum()
    }

    pub fn focus_calls(&self) -> Vec<Focus> {
        let calls = self.fake().calls.iter().filter_map(|call| match call {
            Call::Focus(on) => Some(*on),
            _ => None,
        });
        calls.collect()
    }

    pub fn announcements(&self) -> usize {
        let calls = self.fake().calls.iter();
        calls.filter(|call| **call == Call::Announce).count()
    }

    /// The user moves the mouse there.
    pub fn mouse(&mut self, x: i32, y: i32) -> bool {
        self.desk_mut().pointer = (x, y);
        self.noren.pointer(self.now)
    }

    /// And presses a button of it, on this window's title bar.
    pub fn press(&mut self, win: WinId) {
        let Rect { x, y, w, .. } = self.rect(win);
        self.press_at(x + w / 2, y + 2);
    }

    pub fn press_at(&mut self, x: i32, y: i32) {
        self.mouse(x, y);
        self.noren.pressed(self.now);
    }

    pub fn style(&mut self, gaps: Gaps, follow_mouse: bool) {
        self.ask(Ask::Style(Style {
            gaps,
            follow_mouse,
            ..Style::default()
        }));
    }

    // The rules --------------------------------------------------------------

    /// What must hold of the wanted desktop at every moment.
    fn check(&self) {
        let view = self.view();
        if view.monitors.is_empty() {
            return; // What is wanted is what was wanted before they went.
        }
        let wanted = self.noren.core().wanted().clone();
        for (at, slot) in wanted.order.iter().enumerate() {
            let again = wanted.order[at + 1..].contains(slot);
            assert!(!again, "{slot:?} twice in {:?}", wanted.order);
        }

        let on_screen: BTreeSet<&str> = {
            let shown = view.monitors.iter().map(|m| m.displayed.as_str());
            let special = view.monitors.iter().filter_map(|m| m.special.as_deref());
            shown.chain(special).collect()
        };
        let free = wanted.stages.iter().filter(|stage| !stage.let_out);
        let (mut backdrops, all) = (0, free.count());
        for slot in &wanted.order {
            match slot {
                Slot::Ours(Surface::Backdrop(_)) => backdrops += 1,
                Slot::Ours(_) => {}
                Slot::Win(win) => {
                    let ws = self.workspace_of(*win);
                    let under = if on_screen.contains(ws.as_str()) {
                        0
                    } else {
                        all
                    };
                    assert_eq!(backdrops, under, "{win:?} of {ws} in {:?}", wanted.order);
                }
            }
        }
        for m in &view.monitors {
            for name in m.special.iter().chain([&m.displayed]) {
                self.check_tiles(&view, name, &m.work);
            }
        }
    }

    /// At rest it names the one that Windows has in front, if that is who is to have the keyboard,
    /// and else nobody.
    fn check_typing(&self) {
        let (view, desk) = (self.view(), self.fake());
        let typing = self.noren.mind().board().read();
        assert!(!typing.refused, "nobody waits for the keyboard any more");
        assert!(typing.window == 0 || desk.fronts().contains(&typing.window));
        let shown = |ws: &str| {
            let mut monitors = view.monitors.iter();
            monitors.any(|m| m.displayed == ws || m.special.as_deref() == Some(ws))
        };
        let active = |w: &&WindowView| {
            let up = w.state != WindowState::Minimized;
            Some(w.win) == view.focused_window && !view.keys_elsewhere && up
        };
        let mut windows = view.windows.iter().filter(active);
        let has = windows.find(|w| desk.in_front() == Some(w.handle));
        if let Some(w) = has.filter(|w| shown(&w.workspace)) {
            assert_eq!(typing.window, w.handle, "{w:?}");
        }
    }

    /// A program has its monitor to itself, and nothing on it is where we want it now.
    pub fn is_let_out(&self, view: &View, workspace: &str) -> bool {
        let core = self.noren.core();
        let mut stages = core.wanted().stages.iter().filter(|stage| stage.let_out);
        let mut on = view.workspaces.iter().filter(|ws| ws.name == workspace);
        on.next()
            .is_some_and(|ws| stages.any(|stage| stage.monitor == ws.monitor))
    }

    fn check_tiles(&self, view: &View, workspace: &str, work: &Rect) {
        if !self.tiles_fill || self.noren.core().wanted().rects.is_empty() {
            return;
        }
        if self.is_let_out(view, workspace) {
            return;
        }
        let here = |w: &&WindowView| w.workspace == workspace && w.placed;
        let here: Vec<&WindowView> = view.windows.iter().filter(here).collect();
        let tiles: Vec<Rect> = {
            let tiles = here.iter().filter(|w| w.state == WindowState::Tiled);
            // One that goes its own way still has its tile.
            let own_way = |w: &WindowView| w.unmanaged == Some(Reason::Fights);
            let room = |w: &WindowView| self.noren.core().whereabouts(w.win).0.unwrap_or(w.rect);
            let tile = |w: &&WindowView| if own_way(w) { room(w) } else { w.rect };
            tiles.map(tile).collect()
        };
        if tiles.iter().any(|tile| tile.w < 2 || tile.h < 2) {
            return; // A pixel cannot be split, and no real window gets this small.
        }
        for (at, a) in tiles.iter().enumerate() {
            let clear = tiles[at + 1..].iter().all(|b| !a.overlaps(b));
            assert!(clear, "tiles overlap on {workspace}: {tiles:?}");
            assert_eq!(a.within(work), *a, "a tile outside the work area");
        }
        let covered =
            |w: &&WindowView| matches!(w.state, WindowState::Fullscreen | WindowState::Maximized);
        if !tiles.is_empty() && !here.iter().any(covered) {
            let size = |r: &Rect| i64::from(r.w) * i64::from(r.h);
            let all: i64 = tiles.iter().map(size).sum();
            assert_eq!(
                all,
                size(work),
                "tiles leave room on {workspace}: {tiles:?}"
            );
        }
    }

    /// What must be true of the desk itself once it has settled.
    fn check_desk(&mut self) {
        let wanted = self.noren.core().wanted().clone();
        let view = self.view();
        if view.monitors.is_empty() {
            return; // Nothing is put right until there is one again.
        }
        // One that refuses the size of its tile is a tile like any other.
        let kept = |why| why == Reason::RefusesSize;
        let left = self.fake().after_us();
        for w in view.windows.iter().filter(|w| w.unmanaged.is_none_or(kept)) {
            let seen = &self.desk_mut().app(w.win).seen;
            let asleep = !seen.answering || seen.frozen || self.is_let_out(&view, &w.workspace);
            if !w.placed || w.state == WindowState::Minimized || asleep {
                continue;
            }
            let hidden = {
                let shown = |m: &noren_core::MonitorView| {
                    m.displayed == w.workspace || m.special.as_ref() == Some(&w.workspace)
                };
                !view.monitors.iter().any(shown)
            };
            assert_eq!(self.fake().on_screen(w.win), !hidden, "{w:?}");
            // One that Windows minimised is on the taskbar, and comes up over everything.
            let down = self.desk_mut().app(w.win).seen.minimized;
            assert!(
                down || left.uncovered(w.win),
                "out of sight when we end: {w:?}"
            );
            // One that Windows minimised gets its place when it is to be seen.
            if !self.desk_mut().app(w.win).seen.minimized {
                assert_eq!(Some(&self.rect(w.win)), wanted.rects.get(&w.win), "{w:?}");
                let maximized = self.desk_mut().app(w.win).seen.maximized;
                assert!(!maximized || w.state != WindowState::Tiled, "{w:?}");
            }
        }
        // Whatever touches on screen is over what it belongs over.
        let screen = wanted.order.iter();
        let screen = screen.take_while(|slot| !matches!(slot, Slot::Ours(Surface::Backdrop(_))));
        let screen: Vec<WinId> = screen
            .filter_map(|slot| match slot {
                Slot::Win(win) => Some(*win),
                Slot::Ours(_) => None,
            })
            .filter(|win| !self.is_let_out(&view, &self.workspace_of(*win)))
            .collect();
        // Windows lets us put a window over a dialog of its own, so we may not want that.
        for (at, over) in screen.iter().enumerate() {
            let owner = self.desk_mut().app(*over).seen.owner;
            let above = owner.and_then(|owner| screen[..at].iter().find(|win| **win == owner));
            let above =
                above.filter(|owner| self.workspace_of(**owner) == self.workspace_of(*over));
            assert_eq!(above, None, "over its own dialog {over:?}");
        }
        for (at, over) in screen.iter().enumerate() {
            for under in &screen[at + 1..] {
                let asleep = [over, under].map(|win| {
                    let seen = &self.desk_mut().app(*win).seen;
                    !seen.answering || seen.frozen
                });
                let right = asleep.contains(&true)
                    || self.fake().height(*over) < self.fake().height(*under);
                let (a, b) = (self.rect(*over), self.rect(*under));
                let mut all = view.monitors.iter().map(|m| m.rect);
                let apart = !a.overlaps(&b) || !all.any(|m| m.overlaps(&a) && m.overlaps(&b));
                assert!(
                    right || apart,
                    "{under:?} covers {over:?}: {:?}",
                    stacked(self)
                );
            }
        }
        // Nothing that we place is left minimised, but for one that will not stay up.
        for w in view.windows.iter().filter(|w| w.placed) {
            let seen = &self.fake().sight_of(w.win);
            // Beneath a game nothing is touched.
            let beneath = self.is_let_out(&view, &w.workspace);
            let ours = !beneath && w.unmanaged.is_none() && w.state != WindowState::Minimized;
            let shown = view
                .monitors
                .iter()
                .any(|m| m.displayed == w.workspace || m.special.as_ref() == Some(&w.workspace));
            assert!(
                !(seen.minimized && ours && shown && seen.answering),
                "left minimised: {w:?} {seen:?}"
            );
        }
        // Windows and Noren agree on who has the keyboard, and it is on screen.
        match self.fake().foreground() {
            Foreground::Known(Focus::Win(win)) => {
                let frozen = self.desk_mut().app(win).seen.frozen;
                // Until it is let in, what it is to Noren is not known.
                let known = !frozen && self.window(win).placed;
                assert_eq!(view.focused_window, known.then_some(win));
                // One that hangs comes up only when it answers again, and one that was
                // let go is where that left it.
                let hangs = !self.desk_mut().app(win).seen.answering;
                let window = self.window(win);
                let let_go = window.unmanaged == Some(Reason::Fights)
                    || self.is_let_out(&view, &window.workspace);
                assert!(
                    hangs || let_go || self.fake().on_screen(win),
                    "typing into a hidden window: {:?}, {:?}",
                    self.window(win),
                    self.desk_mut().app(win).seen
                );
            }
            Foreground::Known(Focus::Empty(monitor)) => {
                // Or nobody has the keyboard while a window is the active one, and then it is all
                // the same which of ours is in front.
                if !view.keys_elsewhere {
                    assert_eq!(view.focused_window, None);
                    assert_eq!(view.focused_monitor, Some(monitor));
                }
            }
            // The active window is the one beneath.
            Foreground::Known(Focus::Panel(_)) => {}
            Foreground::Nobody | Foreground::Desktop | Foreground::Other(_) => {}
        }
    }
}

/// The desk's windows, top first, for comparing with an expected order.
pub fn stacked(rig: &Rig) -> Vec<WinId> {
    let windows = rig
        .fake()
        .stack()
        .into_iter()
        .filter_map(|slot| match slot {
            Slot::Win(win) => Some(win),
            Slot::Ours(_) => None,
        });
    windows.collect()
}
