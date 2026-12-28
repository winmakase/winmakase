//! A window manager in memory: what the config is checked against where a real one
//! must not run, and what the tests watch. It tiles in
//! columns.

use super::{Action, Backend, Direction, FLOATS, Look, Refused};
use crate::model::{RawMonitor, RawState, RawWindow, RawWorkspace, Rect, WindowState, is_special};
use noren_core::Typing;
use std::cell::RefCell;
use std::rc::Rc;

pub type Trace = Rc<RefCell<Vec<Action>>>;

pub struct Mock {
    pub state: RawState,
    pub trace: Trace,
    pub locked: bool,
    pub broken: Option<String>,
    next: u32,
}

impl Mock {
    /// Monitors side by side, each showing one workspace as a window manager
    /// starts them: 1, 2, 3.
    pub fn new(monitors: usize) -> Self {
        let mut state = RawState::default();
        for index in 0..monitors.max(1) {
            let rect = Rect::new(1920 * index as i32, 0, 1920, 1080);
            let name = (index + 1).to_string();
            state.monitors.push(RawMonitor {
                id: format!("mon{index}"),
                device: format!(r"\\.\DISPLAY{}", index + 1),
                rect,
                work: Rect::new(rect.x, 26, 1920, 1054),
                scale: 1.0,
                displayed: Some(name.clone()),
                special: None,
            });
            state.workspaces.push(RawWorkspace {
                id: format!("ws{index}"),
                name,
                monitor: format!("mon{index}"),
            });
        }
        state.focused_monitor = Some("mon0".into());
        Self {
            state,
            trace: Trace::default(),
            locked: false,
            broken: None,
            next: 100,
        }
    }

    pub fn open(&mut self, handle: u64, process: &str, title: &str, workspace: &str) {
        self.workspace(workspace);
        self.state.windows.push(RawWindow {
            id: format!("win{handle}"),
            handle,
            workspace: workspace.into(),
            title: title.into(),
            process: process.into(),
            pid: handle as u32,
            ..RawWindow::default()
        });
        self.state.focused_window = Some(handle);
        self.layout();
    }

    /// As from a window's own minimize button.
    pub fn minimize(&mut self, handle: u64) {
        if let Ok(window) = self.window(handle) {
            window.state = WindowState::Minimized;
        }
    }

    fn bring_back(&mut self, handle: u64) -> Result<(), String> {
        let window = self.window(handle)?;
        if window.state == WindowState::Minimized {
            window.state = WindowState::Tiled;
        }
        Ok(())
    }

    fn window(&mut self, handle: u64) -> Result<&mut RawWindow, String> {
        self.state
            .windows
            .iter_mut()
            .find(|window| window.handle == handle)
            .ok_or_else(|| "no such window".into())
    }

    fn workspace(&mut self, name: &str) -> String {
        if let Some(found) = self.state.workspaces.iter().find(|ws| ws.name == name) {
            return found.monitor.clone();
        }
        let monitor = self.state.focused_monitor.clone().unwrap_or_default();
        self.next += 1;
        self.state.workspaces.push(RawWorkspace {
            id: format!("ws{}", self.next),
            name: name.into(),
            monitor: monitor.clone(),
        });
        monitor
    }

    fn show(&mut self, name: &str) {
        let monitor = self.workspace(name);
        for found in &mut self.state.monitors {
            if found.id == monitor {
                found.special = is_special(name).then(|| name.into());
                if found.special.is_none() {
                    found.displayed = Some(name.into());
                }
            }
        }
    }

    /// Tiles each workspace in columns and drops the empty hidden ones.
    fn layout(&mut self) {
        let monitors = self.state.monitors.iter();
        let shown = monitors.flat_map(|m| [m.displayed.as_ref(), m.top()]);
        let displayed: Vec<String> = shown.flatten().cloned().collect();
        let windows = &mut self.state.windows;
        self.state.workspaces.retain(|ws| {
            displayed.contains(&ws.name) || windows.iter().any(|window| window.workspace == ws.name)
        });
        for ws in &self.state.workspaces {
            let Some(area) = self.state.monitors.iter().find(|m| m.id == ws.monitor) else {
                continue;
            };
            let mut tiled: Vec<&mut RawWindow> = windows
                .iter_mut()
                .filter(|w| w.workspace == ws.name && w.state == WindowState::Tiled)
                .collect();
            let count = tiled.len().max(1) as i32;
            for (column, window) in tiled.iter_mut().enumerate() {
                let width = area.work.w / count;
                window.rect = Rect::new(
                    area.work.x + width * column as i32,
                    area.work.y,
                    width,
                    area.work.h,
                );
            }
        }
    }

    fn focus_top_of(&mut self, workspace: &str) {
        self.state.focused_window = self
            .state
            .windows
            .iter()
            .rev()
            .find(|window| window.workspace == workspace)
            .map(|window| window.handle);
    }

    fn neighbour(&self, direction: Direction) -> Option<u64> {
        let from = self
            .state
            .windows
            .iter()
            .find(|window| Some(window.handle) == self.state.focused_window)?;
        let step: i32 = match direction {
            Direction::Left => -1,
            Direction::Right => 1,
            _ => return None,
        };
        self.state
            .windows
            .iter()
            .filter(|w| w.workspace == from.workspace && (w.rect.x - from.rect.x) * step > 0)
            .min_by_key(|w| (w.rect.x - from.rect.x).abs())
            .map(|w| w.handle)
    }
}

impl Backend for Mock {
    fn broken(&self) -> Option<String> {
        self.broken.clone()
    }

    fn state(&mut self) -> Result<RawState, String> {
        let mut history = std::mem::take(&mut self.state.history);
        history.splice(0..0, self.state.focused_window);
        history.extend(self.state.windows.iter().map(|window| window.handle));
        for handle in history {
            let listed = self.window(handle).is_ok();
            if listed && !self.state.history.contains(&handle) {
                self.state.history.push(handle);
            }
        }
        Ok(self.state.clone())
    }

    fn in_front(&self) -> Option<u64> {
        self.state.focused_window
    }

    fn typing(&self) -> Typing {
        Typing {
            window: self.state.focused_window.unwrap_or(0),
            ..Typing::default()
        }
    }

    fn run(&mut self, action: &Action) -> Result<(), Refused> {
        self.trace.borrow_mut().push(action.clone());
        match action {
            Action::FocusWindow(handle) => {
                self.bring_back(*handle)?;
                let workspace = self.window(*handle)?.workspace.clone();
                self.show(&workspace);
                self.state.focused_monitor = Some(self.workspace(&workspace));
                self.state.focused_window = Some(*handle);
            }
            Action::FocusDirection(direction) => {
                if let Some(handle) = self.neighbour(*direction) {
                    self.state.focused_window = Some(handle);
                }
            }
            Action::FocusMonitor(id) => {
                self.state.focused_monitor = Some(id.clone());
                let shown = self.state.monitors.iter().find(|m| m.id == *id);
                if let Some(name) = shown.and_then(|m| m.top().cloned()) {
                    self.focus_top_of(&name);
                }
            }
            Action::FocusWorkspace(name) => {
                self.show(name);
                self.state.focused_monitor = Some(self.workspace(name));
                self.focus_top_of(name);
            }
            Action::MoveToWorkspace { window, workspace } => {
                self.bring_back(*window)?;
                self.workspace(workspace);
                let from =
                    std::mem::replace(&mut self.window(*window)?.workspace, workspace.clone());
                if self.state.focused_window == Some(*window) {
                    self.focus_top_of(&from);
                }
            }
            Action::FollowTo { window, workspace } => {
                self.bring_back(*window)?;
                self.window(*window)?.workspace.clone_from(workspace);
                self.show(workspace);
                self.state.focused_monitor = Some(self.workspace(workspace));
                self.state.focused_window = Some(*window);
            }
            Action::ShowWorkspace { workspace, monitor } => {
                let (window, there) = (self.state.focused_window, self.workspace(workspace));
                let on = self.state.focused_monitor.replace(monitor.clone());
                if there == *monitor {
                    self.show(workspace);
                } else {
                    let (workspace, monitor) = (workspace.clone(), monitor.clone());
                    self.run(&Action::MoveWorkspaceToMonitor { workspace, monitor })?;
                    self.trace.borrow_mut().pop();
                }
                (self.state.focused_monitor, self.state.focused_window) = (on, window);
            }
            Action::MoveDirection { window, direction } => {
                if let Some(other) = self.neighbour(*direction) {
                    let index = |handle| self.state.windows.iter().position(|w| w.handle == handle);
                    if let (Some(a), Some(b)) = (index(*window), index(other)) {
                        self.state.windows.swap(a, b);
                    }
                }
            }
            Action::MoveWorkspaceToMonitor { workspace, monitor } => {
                let from = self.workspace(workspace);
                for ws in &mut self.state.workspaces {
                    if ws.name == *workspace {
                        ws.monitor = monitor.clone();
                    }
                }
                self.show(workspace);
                let left = self
                    .state
                    .workspaces
                    .iter()
                    .find(|ws| ws.monitor == from && !is_special(&ws.name))
                    .map(|ws| ws.name.clone());
                let fill = left.unwrap_or_else(|| {
                    let free = (1..).find(|n: &i32| {
                        !self
                            .state
                            .workspaces
                            .iter()
                            .any(|ws| ws.name == n.to_string())
                    });
                    let name = free.unwrap_or(1).to_string();
                    self.next += 1;
                    self.state.workspaces.push(RawWorkspace {
                        id: format!("ws{}", self.next),
                        name: name.clone(),
                        monitor: from.clone(),
                    });
                    name
                });
                for found in &mut self.state.monitors {
                    if found.id != from {
                        continue;
                    }
                    if found.displayed.as_ref() == Some(workspace) {
                        found.displayed = Some(fill.clone());
                    }
                    if found.top() == Some(workspace) {
                        found.special = None;
                    }
                }
            }
            Action::RenameWorkspace { from, to } => {
                if self.state.workspaces.iter().any(|ws| ws.name == *to) {
                    return Err(format!("workspace {to} exists").into());
                }
                for ws in &mut self.state.workspaces {
                    if ws.name == *from {
                        ws.name = to.clone();
                    }
                }
                for window in &mut self.state.windows {
                    if window.workspace == *from {
                        window.workspace = to.clone();
                    }
                }
                for monitor in &mut self.state.monitors {
                    if monitor.displayed.as_ref() == Some(from) {
                        monitor.displayed = Some(to.clone());
                    }
                }
            }
            Action::Close(handle) => {
                let workspace = self.window(*handle)?.workspace.clone();
                self.state.windows.retain(|window| window.handle != *handle);
                if self.state.focused_window == Some(*handle) {
                    self.focus_top_of(&workspace);
                }
            }
            Action::Pin { window, on } => self.window(*window)?.pinned = *on,
            Action::Float { window, on } => {
                self.window(*window)?.state = if *on {
                    WindowState::Floating
                } else {
                    WindowState::Tiled
                };
            }
            Action::Fullscreen { window, maximized } => {
                self.window(*window)?.state = if *maximized {
                    WindowState::Maximized
                } else {
                    WindowState::Fullscreen
                };
            }
            Action::LeaveFullscreen(window) => self.window(*window)?.state = WindowState::Tiled,
            Action::MoveTo { window, x, y } => {
                let rect = &mut self.window(*window)?.rect;
                (rect.x, rect.y) = (*x, *y);
            }
            Action::ResizeTo { window, w, h } => {
                let rect = &mut self.window(*window)?.rect;
                (rect.w, rect.h) = (*w, *h);
            }
            Action::ResizeBy { .. }
            | Action::PickUp { .. }
            | Action::PutDown { .. }
            | Action::Leave(_)
            | Action::Center(_)
            | Action::ToggleSplit(_)
            | Action::Raise { .. }
            | Action::Fade { .. } => {}
            Action::Admit(window) => {
                let window = self.window(*window)?;
                window.unplaced = false;
                // Noren leaves none minimised.
                if window.state == WindowState::Minimized {
                    window.state = WindowState::Tiled;
                    window.workspace = "special:minimized".into();
                    self.workspace("special:minimized");
                }
            }
            Action::WorkspaceGaps { .. } => {
                return Err(Refused::Cannot("gaps for one workspace"));
            }
            Action::KeepPainting { .. } => {
                return Err(Refused::Cannot("painting on a hidden workspace"));
            }
        }
        self.layout();
        Ok(())
    }

    fn look(&mut self, look: &Look) -> Result<(), Refused> {
        if look.apart.is_empty() {
            return Ok(());
        }
        Err(Refused::Cannot(FLOATS))
    }

    /// Nothing changes by itself.
    fn listen(&mut self, _pulse: Box<dyn Fn() + Send>) {}

    fn release(&mut self) {}

    fn way_out(&self) -> fn() {
        || ()
    }

    fn locked(&self) -> bool {
        self.locked
    }
}
