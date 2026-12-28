//! A window manager of our own in miniature, to copy from. What is where is a model that
//! answers at once; a thread of its own, the desk, moves the focus. One monitor and no
//! tiling. [`Screen`] is what the desk does to windows, so that the tests can pretend
//! and `examples/seam.rs` can have real ones.

use noren_core::Typing;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use winmakase_hypr::backend::{Action, Backend, Direction, Gaps, Look, Refused};
use winmakase_hypr::hook::{self, Hold};
use winmakase_hypr::model::*;
use winmakase_hypr::native;
use winmakase_profile::{Cause, Span, cause, set_cause};

/// Lives on the desk's thread, where it was made: a hotkey belongs to a thread.
pub trait Screen {
    /// Asks Windows to give this window the foreground, and says whether it came. While
    /// nobody is in front it is still on its way.
    fn bring(&mut self, window: u64) -> bool;
    /// Presses the hotkey with [`hook::SPARE_MARK`] and comes back when the hotkey has arrived. So many times before
    /// it didn't help.
    fn press_spare(&mut self, before: u32);
    fn front(&self) -> Option<u64>;
}

/// A focus change on its way to the desk.
struct Change {
    window: u64,
    /// None when no chord asked for it.
    hold: Option<Hold>,
    cause: Option<Cause>,
}

#[derive(Default)]
pub struct Model {
    pub state: RawState,
    pub look: Option<Look>,
    pub gaps: HashMap<String, Gaps>,
    pub painting: HashSet<String>,
    /// Each window as it was when the rules were done with it.
    pub admitted: Vec<RawWindow>,
    /// What went on painting then.
    pub painting_then: Vec<HashSet<String>>,
    pub released: bool,
    pulse: Option<Box<dyn Fn() + Send>>,
}

pub type Shared = Arc<Mutex<Model>>;

pub fn lock(shared: &Shared) -> MutexGuard<'_, Model> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl Model {
    /// Something changed and the loop did not ask for it.
    pub fn pulse(&self) {
        if let Some(pulse) = &self.pulse {
            pulse();
        }
    }

    /// A window that Windows says is new. It is listed at once and has no place yet.
    pub fn open(&mut self, window: RawWindow) {
        let shown = self.state.monitors[0].top().cloned();
        self.state.focused_window = Some(window.handle);
        self.state.windows.push(RawWindow {
            id: window.handle.to_string(),
            workspace: shown.unwrap_or_default(),
            unplaced: true,
            ..window
        });
        self.pulse();
    }

    fn window(&mut self, handle: u64) -> Result<&mut RawWindow, Refused> {
        let mut windows = self.state.windows.iter_mut();
        let found = windows.find(|window| window.handle == handle);
        found.ok_or_else(|| "no such window".into())
    }

    fn last_on(&self, workspace: &str) -> Option<u64> {
        let windows = self.state.windows.iter().rev();
        let mut windows = windows.filter(|window| window.workspace == workspace);
        windows.next().map(|window| window.handle)
    }

    fn show(&mut self, name: &str) {
        self.ensure(name);
        let monitor = &mut self.state.monitors[0];
        if is_special(name) {
            // The regular one stays on screen beneath it.
            monitor.special = Some(name.to_owned());
        } else {
            monitor.displayed = Some(name.to_owned());
            monitor.special = None;
        }
    }

    fn ensure(&mut self, name: &str) {
        if self.state.workspaces.iter().all(|ws| ws.name != name) {
            self.state.workspaces.push(RawWorkspace {
                id: format!("workspace {name}"),
                name: name.to_owned(),
                monitor: self.state.monitors[0].id.clone(),
            });
        }
    }

    /// The window before or after this one on its workspace, and round again.
    fn beside(&self, direction: Direction) -> Option<u64> {
        let now = self.state.focused_window?;
        let mut all = self.state.windows.iter();
        let home = &all.find(|window| window.handle == now)?.workspace;
        let here = self.state.windows.iter().filter(|w| w.workspace == *home);
        let here: Vec<u64> = here.map(|window| window.handle).collect();
        let at = here.iter().position(|window| *window == now)?;
        let step = match direction {
            Direction::Left | Direction::Up => here.len() - 1,
            _ => 1,
        };
        Some(here[(at + step) % here.len()])
    }
}

pub struct Fake {
    shared: Shared,
    desk: Sender<Change>,
}

impl Fake {
    pub fn new<S: Screen>(
        screen: impl FnOnce() -> S + Send + 'static,
        monitor: RawMonitor,
    ) -> Self {
        let mut model = Model::default();
        model.state.focused_monitor = Some(monitor.id.clone());
        model.state.monitors = vec![monitor];
        model.show("1");
        let shared = Arc::new(Mutex::new(model));
        let (desk, changes) = channel();
        let model = shared.clone();
        std::thread::spawn(move || run_desk(screen(), &changes, &model));
        Self { shared, desk }
    }

    pub fn shared(&self) -> Shared {
        self.shared.clone()
    }
}

fn run_desk(mut screen: impl Screen, changes: &Receiver<Change>, model: &Shared) {
    while let Ok(mut change) = changes.recv() {
        // Only the last one counts, and a hold goes with its request. When a program's takes
        // the place of a chord's, the next chord waits on for this one.
        while let Ok(mut newer) = changes.try_recv() {
            newer.hold = newer.hold.or(change.hold);
            change = newer;
        }
        let window = change.window;
        set_cause(change.cause);
        let _span = Span::new("focus");
        let came = screen.bring(window)
            || (0..4).any(|before| {
                screen.press_spare(before);
                screen.bring(window)
            });
        // From here on Windows knows best who is in front.
        drop(change.hold);
        let front = screen.front();
        let mut model = lock(model);
        if !came && model.state.focused_window == Some(window) {
            // In vain. The model says what is, and the loop has to hear of it.
            let listed = |handle: &u64| model.state.windows.iter().any(|w| w.handle == *handle);
            model.state.focused_window = front.filter(listed);
            model.pulse();
        }
    }
}

impl Backend for Fake {
    fn state(&mut self) -> Result<RawState, String> {
        Ok(lock(&self.shared).state.clone())
    }

    /// The model knows of every change of the focus, so it has the one that is to come too.
    fn in_front(&self) -> Option<u64> {
        lock(&self.shared).state.focused_window
    }

    fn typing(&self) -> Typing {
        let window = self.in_front().unwrap_or(0);
        Typing {
            window,
            ..Typing::default()
        }
    }

    fn run(&mut self, action: &Action) -> Result<(), Refused> {
        // Before the desk can be done with it, and before the chord is over.
        let hold = hook::hold();
        let mut model = lock(&self.shared);
        match action {
            Action::FocusWindow(handle) => {
                let home = model.window(*handle)?.workspace.clone();
                model.show(&home);
                model.state.focused_window = Some(*handle);
            }
            Action::FocusDirection(direction) => {
                model.state.focused_window = model.beside(*direction);
            }
            Action::FocusWorkspace(name) => {
                model.show(name);
                model.state.focused_window = model.last_on(name);
            }
            Action::MoveToWorkspace { window, workspace } => {
                model.ensure(workspace);
                let from = model.window(*window)?.workspace.clone();
                model.window(*window)?.workspace.clone_from(workspace);
                if model.state.focused_window == Some(*window) {
                    model.state.focused_window = model.last_on(&from);
                }
            }
            Action::FollowTo { window, workspace } => {
                model.window(*window)?.workspace.clone_from(workspace);
                model.show(workspace);
                model.state.focused_window = Some(*window);
            }
            Action::Float { window, on } => {
                model.window(*window)?.state = match on {
                    true => WindowState::Floating,
                    false => WindowState::Tiled,
                };
            }
            Action::Admit(window) => {
                let window = model.window(*window)?;
                window.unplaced = false;
                let window = window.clone();
                model.admitted.push(window);
                let painting = model.painting.clone();
                model.painting_then.push(painting);
            }
            Action::WorkspaceGaps { workspace, gaps } => {
                model.gaps.remove(workspace);
                model
                    .gaps
                    .extend(gaps.map(|gaps| (workspace.clone(), gaps)));
            }
            Action::KeepPainting { workspace, on } => {
                model.painting.remove(workspace);
                model.painting.extend(on.then(|| workspace.clone()));
            }
            // A real one names them all, so that a new one cannot be forgotten.
            _ => return Err(Refused::Cannot("more than the miniature needs")),
        }
        if action.moves_focus()
            && let Some(window) = model.state.focused_window
        {
            let cause = cause();
            let _ = self.desk.send(Change {
                window,
                hold,
                cause,
            });
        }
        Ok(())
    }

    fn look(&mut self, look: &Look) -> Result<(), Refused> {
        lock(&self.shared).look = Some(look.clone());
        Ok(())
    }

    fn listen(&mut self, pulse: Box<dyn Fn() + Send>) {
        lock(&self.shared).pulse = Some(pulse);
    }

    fn release(&mut self) {
        noren_win::no_more();
        lock(&self.shared).released = true;
    }

    /// It hides nothing. One that does has to know what without this object, as
    /// `noren_win::no_more` does.
    fn way_out(&self) -> fn() {
        noren_win::no_more
    }

    fn locked(&self) -> bool {
        native::session_locked()
    }
}
