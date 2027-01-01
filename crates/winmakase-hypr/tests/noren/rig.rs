//! The adapter, with Noren's desk beside it and a clock that a test moves.

use noren_core::fake::{App, FakeDesk};
use noren_core::{Focus, Foreground, Held, Hold, Millis, Mind, MonitorSeen, Next, Rect, WinId};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use winmakase_hypr::backend::noren::{Causes, Keeper, Listener, Noren, leaving};
use winmakase_hypr::backend::{Action, Backend, Refused};
use winmakase_hypr::model::{RawMonitor, RawState, RawWindow};

/// What the desk thread is to the adapter.
#[derive(Default)]
pub struct Clock {
    pub now: Cell<Millis>,
    /// How many times it was told that there is something to do.
    pub told: Cell<usize>,
    pub gone: Cell<bool>,
    /// Which window is in front when somebody asks Windows, and 0 for one of nobody's.
    pub front: Cell<u64>,
    /// How many say that the focus is on its way.
    pub holds: Arc<AtomicUsize>,
    /// It is a program that asks, and no chord is being handled.
    pub program: Cell<bool>,
}

/// Counts itself for as long as it is there.
struct Counted(Arc<AtomicUsize>);

impl Hold for Counted {
    fn never_came(self: Box<Self>) {}
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

pub struct Told(pub Rc<Clock>, pub Mind);

impl Keeper for Told {
    fn now(&self) -> Millis {
        self.0.now.get()
    }

    fn step(&self) {
        self.0.told.set(self.0.told.get() + 1);
    }

    fn hold(&self) -> Option<Held> {
        if self.0.program.get() {
            return None;
        }
        self.0.holds.fetch_add(1, SeqCst);
        Some(Box::new(Counted(self.0.holds.clone())))
    }

    fn notice(&self) -> Vec<u64> {
        let front = vec![self.0.front.get()];
        self.1.front(self.now(), &front, |_| true);
        front
    }

    fn look(&self) -> bool {
        true
    }

    fn fade(&self, _: u64, _: u8) {}

    fn locked(&self) -> bool {
        false
    }

    fn is_there(&self) -> bool {
        !self.0.gone.get()
    }

    fn end(&mut self) {
        self.0.gone.set(true);
    }

    fn way_out(&self) -> fn() {
        leaving
    }
}

pub struct Rig {
    pub desk: noren_core::Noren<FakeDesk>,
    pub noren: Noren<Told>,
    pub clock: Rc<Clock>,
}

/// The real handle of the window with this number.
pub fn handle(number: u64) -> u64 {
    0x10_000 + number
}

pub fn app(name: &str, number: u64) -> App {
    let mut app = App::new(name, Rect::new(200, 200, 800, 600)).titled(&format!("{name}'s title"));
    app.seen.handle = handle(number);
    app.seen.process = 100 + number as u32;
    app
}

pub fn monitor(number: i32, dpi: u32) -> MonitorSeen {
    let x = (number - 1) * 1920;
    MonitorSeen {
        make: "Acme".into(),
        model: "Wide".into(),
        serial: number.to_string(),
        path: format!("port {number}"),
        device: format!(r"\\.\DISPLAY{number}"),
        rect: Rect::new(x, 0, 1920, 1080),
        work: Rect::new(x, 40, 1920, 1040),
        dpi,
    }
}

impl Rig {
    /// Two monitors, the second at 150%. They show workspaces 1 and 2.
    pub fn new() -> Self {
        let desk = noren_core::Noren::new(FakeDesk::new());
        let clock = Rc::new(Clock::default());
        clock.now.set(1000);
        let causes = Causes::default();
        let noren = Noren::new(
            desk.mind().clone(),
            Told(clock.clone(), desk.mind().clone()),
            causes,
            Listener::default(),
        );
        let mut rig = Self { desk, noren, clock };
        let monitors = vec![monitor(1, 96), monitor(2, 144)];
        rig.desk.monitors(1000, 1000, monitors);
        rig.settle();
        rig
    }

    /// These are the monitors now, and that has settled.
    pub fn monitors(&mut self, set: Vec<MonitorSeen>) {
        let now = self.clock.now.get();
        self.desk.changing(now);
        self.desk.monitors(now, now, set);
        self.settle();
    }

    /// Windows 1 and 2 on workspace 1, and 3 on workspace 3, which is hidden. Window 2
    /// has the focus.
    pub fn desk() -> Self {
        let mut rig = Self::new();
        rig.open(app("one", 1));
        rig.open(app("two", 2));
        rig.run(Action::FocusWorkspace("3".into()));
        rig.open(app("three", 3));
        rig.run(Action::FocusWorkspace("1".into()));
        rig.focus(2);
        rig
    }

    /// Opens a window and lets it in.
    pub fn open(&mut self, app: App) -> WinId {
        let handle = app.seen.handle;
        let win = self.fake().open(app);
        self.step();
        self.run(Action::Admit(handle));
        win
    }

    /// This window comes to the front, and Windows says nothing of it.
    pub fn comes_unheard(&mut self, number: u64) {
        let app = |win: &WinId| self.desk.core().handle(*win) == Some(handle(number));
        let win = (1..10).map(WinId).find(app).expect("an open window");
        self.fake().activate(win);
    }

    /// What Windows says when Noren asks who is in front.
    fn ask_windows(&mut self) {
        let front = match self.fake().foreground() {
            Foreground::Known(Focus::Win(win)) => self.fake().app(win).seen.handle,
            _ => 0,
        };
        self.clock.front.set(front);
    }

    pub fn focus(&mut self, number: u64) {
        self.run(Action::FocusWindow(handle(number)));
    }

    pub fn fake(&mut self) -> &mut FakeDesk {
        self.desk.desk_mut()
    }

    pub fn step(&mut self) -> Next {
        self.desk.step(self.clock.now.get())
    }

    pub fn pass(&mut self, time: Millis) -> Next {
        self.clock.now.set(self.clock.now.get() + time);
        self.step()
    }

    /// Lets the desk do all there is to do.
    pub fn settle(&mut self) {
        for _ in 0..100 {
            let next = self.step();
            if !self.desk.desk().busy() && next.again.is_none() {
                return;
            }
            let later = self.clock.now.get() + 10;
            self.clock.now.set(next.again.unwrap_or(later).max(later));
        }
        panic!("it never settles");
    }

    /// Asks without giving the desk a chance.
    pub fn say(&mut self, action: Action) -> Result<(), Refused> {
        self.ask_windows();
        self.noren.run(&action)
    }

    pub fn run(&mut self, action: Action) {
        self.say(action).expect("Noren can do this");
        self.settle();
    }

    /// How many keep the keyboard waiting.
    pub fn holds(&self) -> usize {
        self.clock.holds.load(SeqCst)
    }

    /// What a script closes that names no window.
    pub fn in_front(&mut self) -> Option<u64> {
        self.ask_windows();
        self.noren.in_front()
    }

    pub fn state(&mut self) -> RawState {
        self.ask_windows();
        self.noren.state().expect("Noren is there")
    }

    pub fn monitor(&mut self, at: usize) -> RawMonitor {
        self.state().monitors.swap_remove(at)
    }

    pub fn displayed(&mut self) -> String {
        self.monitor(0).displayed.expect("a workspace")
    }

    pub fn window(&mut self, number: u64) -> RawWindow {
        let mut windows = self.state().windows.into_iter();
        let found = windows.find(|w| w.handle == handle(number));
        found.expect("a listed window")
    }

    pub fn focused(&mut self) -> Option<u64> {
        self.state().focused_window
    }
}
