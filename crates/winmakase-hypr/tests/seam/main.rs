//! The seam between the stand-in and a window manager that does its work on a thread of
//! its own.

mod fake;

use fake::{Fake, Screen, Shared, lock};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use winmakase_hypr::backend::Gaps;
use winmakase_hypr::met::Moment;
use winmakase_hypr::model::*;
use winmakase_hypr::native;
use winmakase_hypr::origin::{Listing, Origins, Process};
use winmakase_hypr::windows::Windows;
use winmakase_hypr_core::server::{Message, Server};

const CONFIG: &str = r#"
hl.get_windows()
hl.config({ general = { gaps_in = 5, gaps_out = 10 } })
hl.workspace_rule({ workspace = "special:console", gaps_in = 0, gaps_out = { top = 0, right = 100, bottom = 400, left = 100 } })
hl.window_rule({ match = { class = "^console$" }, workspace = "special:console silent", float = true })
hl.window_rule({ match = { workspace = "special:agent" }, render_unfocused = true })
hl.window_rule({ match = { agent = true }, workspace = "special:agent silent" })
"#;

/// A program that an agent has started.
const AGENTS: u32 = 2;
/// One of the user's.
const USERS: u32 = 4;

fn process(pid: u32, parent: u32, name: &str) -> Process {
    Process {
        pid,
        parent,
        order: pid.into(),
        name: name.into(),
    }
}

fn processes() -> Vec<Process> {
    let of = [
        (1, 0, "claude"),
        (AGENTS, 1, "chrome"),
        (3, 0, "explorer"),
        (USERS, 3, "chrome"),
    ];
    let of = of.map(|(pid, parent, name)| process(pid, parent, &format!("{name}.exe")));
    of.into()
}

#[derive(Debug, PartialEq)]
enum Step {
    Brought(u64),
    Spare,
}

/// Windows, refusing the foreground this many more times. The spare key helps only
/// against the first.
struct Pretend {
    front: Arc<Mutex<Option<u64>>>,
    refusals: Arc<AtomicU32>,
    steps: Sender<Step>,
}

impl Screen for Pretend {
    fn bring(&mut self, window: u64) -> bool {
        let comes = self.refusals.load(Ordering::SeqCst) == 0;
        if comes {
            *self.front.lock().unwrap() = Some(window);
        }
        let _ = self.steps.send(Step::Brought(window));
        comes
    }

    fn press_spare(&mut self, _: u32) {
        self.refusals.fetch_sub(1, Ordering::SeqCst);
        let _ = self.steps.send(Step::Spare);
    }

    fn front(&self) -> Option<u64> {
        *self.front.lock().unwrap()
    }
}

struct Seam {
    server: Server,
    model: Shared,
    news: Receiver<()>,
    refusals: Arc<AtomicU32>,
    steps: Receiver<Step>,
    config: PathBuf,
}

/// A window of this program, with its process or none.
fn window(handle: u64, process: &str, pid: u32) -> RawWindow {
    RawWindow {
        handle,
        process: process.into(),
        pid,
        ..RawWindow::default()
    }
}

impl Seam {
    fn new(name: &str) -> Self {
        Self::among(name, Vec::new(), None)
    }

    /// With windows that were open before, and one that opens while the config is read.
    fn among(name: &str, before: Vec<RawWindow>, meanwhile: Option<RawWindow>) -> Self {
        let name = format!("winmakase-seam-{name}-{}.lua", std::process::id());
        let config = std::env::temp_dir().join(name);
        std::fs::write(&config, CONFIG).unwrap();
        let refusals = Arc::new(AtomicU32::new(0));
        let (send, steps) = channel();
        let pretend = Pretend {
            front: Arc::default(),
            refusals: refusals.clone(),
            steps: send,
        };
        let monitor = RawMonitor {
            id: "one".into(),
            device: r"\\.\DISPLAY1".into(),
            rect: Rect::new(0, 0, 1920, 1080),
            work: Rect::new(0, 0, 1920, 1080),
            scale: 1.0,
            ..RawMonitor::default()
        };
        let backend = Fake::new(move || pretend, monitor);
        let model = backend.shared();
        for window in before {
            lock(&model).open(window);
        }
        let displays = Box::new(HashMap::new);
        let mut server = Server::new(
            Box::new(backend),
            Rc::new(Windows::default()),
            displays,
            config.clone(),
            true,
        )
        .unwrap();
        server.core.borrow_mut().origins = RefCell::new(Origins::among(processes()));
        if let Some(window) = meanwhile {
            lock(&model).open(window);
            server.core.borrow_mut().dirty = true;
        }
        server.load();
        server.core.borrow_mut().set_apart();
        assert!(lock(&model).admitted.is_empty());
        let (send, news) = channel();
        let pulse = Box::new(move || send.send(()).unwrap());
        server.core.borrow_mut().backend.listen(pulse);
        Self {
            server,
            model,
            news,
            refusals,
            steps,
            config,
        }
    }

    /// Waits for the backend to say that something changed, and takes that in.
    fn hear(&mut self) {
        self.news.recv().unwrap();
        self.server.handle(Message::Pulse);
        self.server.settle();
    }

    fn open(&mut self, handle: u64, process: &str, unmanaged: Option<Reason>) {
        lock(&self.model).open(RawWindow {
            handle,
            process: process.into(),
            unmanaged,
            ..RawWindow::default()
        });
        self.hear();
    }

    fn dispatch(&mut self, what: &str) -> String {
        let answer = self.server.answer(&format!("dispatch hl.dsp.{what}"));
        self.server.settle();
        answer
    }

    fn visible(&self, workspace: &str) -> bool {
        let core = self.server.core.borrow();
        core.now.workspace(workspace).unwrap().visible
    }
}

impl Drop for Seam {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.config);
    }
}

#[test]
fn the_rules_have_run_before_a_window_gets_its_place() {
    let mut seam = Seam::new("rules");
    seam.open(1, "console", None);
    seam.open(2, "chrome", None);
    let model = lock(&seam.model);
    let console = &model.admitted[0];
    assert_eq!(console.workspace, "special:console");
    assert_eq!(console.state, WindowState::Floating);
    // Once each, also when there are no rules for it.
    let admitted: Vec<u64> = model.admitted.iter().map(|w| w.handle).collect();
    assert_eq!(admitted, [1, 2]);
}

/// An agent's browsers were first tiled among the user's windows and then taken away.
#[test]
fn at_a_start_no_window_gets_its_place_before_the_config_has_had_its_say() {
    let before = vec![window(1, "chrome", AGENTS), window(2, "chrome", USERS)];
    let mut seam = Seam::among("start", before, Some(window(3, "console", USERS)));
    seam.server.settle();
    let model = lock(&seam.model);
    let mut admitted = model.admitted.clone();
    admitted.sort_by_key(|window| window.handle);
    let places: Vec<_> = admitted
        .iter()
        .map(|w| (w.handle, w.workspace.as_str(), w.state))
        .collect();
    assert_eq!(
        places,
        [
            (1, "special:agent", WindowState::Tiled),
            (2, "1", WindowState::Tiled),
            (3, "special:console", WindowState::Floating),
        ]
    );
    let agents: HashSet<String> = ["special:agent".to_owned()].into();
    assert_eq!(model.painting_then, vec![agents; 3]);
}

/// On a busy PC a terminal can take seconds to its first tab, and only that says who asked for
/// it. An agent's once stood in front of the user until then.
#[test]
fn a_terminal_is_out_of_sight_until_its_tab_says_whose_it_is() {
    static HAS: AtomicU32 = AtomicU32::new(NO_TAB);
    const NO_TAB: u32 = u32::MAX;
    for (name, tab) in [("agents-tab", AGENTS), ("users-tab", USERS)] {
        HAS.store(NO_TAB, Ordering::SeqCst);
        let mut seam = Seam::new(name);
        seam.open(2, "chrome", None);
        let started = std::time::Instant::now();
        let late = Arc::new(AtomicU32::new(0));
        let ahead = late.clone();
        {
            let mut core = seam.server.core.borrow_mut();
            core.tabs = Box::new(|_| {
                let pid = HAS.load(Ordering::SeqCst);
                Vec::from_iter((pid != NO_TAB).then_some(pid))
            });
            core.clock = Box::new(move || Moment {
                at: started.elapsed() + Duration::from_secs(ahead.load(Ordering::SeqCst).into()),
                ..Moment::default()
            });
        }
        let look = |seam: &mut Seam| {
            seam.server.core.borrow_mut().dirty = true;
            seam.server.settle();
            let core = seam.server.core.borrow();
            let terminal = core.now.window(1);
            terminal.map(|window| window.workspace.clone())
        };
        lock(&seam.model).open(window(1, "WindowsTerminal", 0));
        assert_eq!(look(&mut seam), None, "nobody knows whose it is");
        for seconds in [2, 60] {
            late.store(seconds, Ordering::SeqCst);
            assert_eq!(look(&mut seam).as_deref(), Some("special:agent"));
        }
        let first = lock(&seam.model).admitted.last().unwrap().workspace.clone();
        assert_eq!(first, "special:agent", "it was never anywhere else");
        let focused = |seam: &Seam| lock(&seam.model).state.focused_window;
        assert_eq!(focused(&seam), Some(2));

        HAS.store(tab, Ordering::SeqCst);
        let (place, front) = if tab == USERS {
            ("1", 1)
        } else {
            ("special:agent", 2)
        };
        assert_eq!(look(&mut seam).as_deref(), Some(place));
        assert_eq!(focused(&seam), Some(front));
        // And that once: the user may have it where they want.
        seam.dispatch(r#"window.move({ workspace = "2", window = "address:0x1" })"#);
        assert_eq!(look(&mut seam).as_deref(), Some("2"));
    }
}

/// Omarchy starts a terminal through a command that is gone when its window comes, and Windows
/// Terminal shows what others started. It is no matter that this one has gone, as we started
/// it ourselves. When one in between has gone unseen, nobody knows any more.
#[test]
fn rules_for_a_program_reach_what_it_starts_and_goes() {
    const ONE: &str = "cmd.exe /c start /b %WAITS% -n 60 127.0.0.1";
    const TWO: &str = "cmd.exe /c start /b cmd.exe /c start /b %WAITS% -n 60 127.0.0.1";
    static TAB: AtomicU32 = AtomicU32::new(0);
    let mut seam = Seam::new("launch");
    let name = format!("winmakase-seam-{}.exe", std::process::id());
    let waits = std::env::temp_dir().join(&name);
    std::fs::copy(r"C:\Windows\System32\PING.EXE", &waits).expect("it comes with Windows");
    let list = || native::processes(&mut Vec::new());
    {
        let mut core = seam.server.core.borrow_mut();
        core.tabs = Box::new(|_| vec![TAB.load(Ordering::SeqCst)]);
        core.environment.set("WAITS", &waits.to_string_lossy());
        core.origins = RefCell::new(Origins::new(Box::new(list), Box::new(native::began)));
    }
    let mut known = Vec::new();
    let mut start = |seam: &Seam, line: &str, workspace: &str| {
        let rules = serde_json::json!({ "workspace": format!("{workspace} silent") });
        let started = seam.server.core.borrow_mut().start(line, &rules);
        started.expect("cmd.exe comes with Windows");
        let since = std::time::Instant::now();
        loop {
            let all = list().all;
            let is_there = |pid: u32| all.iter().any(|other| other.pid == pid);
            let mut ours = all.iter().filter(|p| p.name == name);
            // Those between us and it have to be gone, or it is found by them.
            let left = |p: &&Process| !is_there(p.parent) && !known.contains(&p.pid);
            if let Some(process) = ours.find(left) {
                known.push(process.pid);
                return process.pid;
            }
            assert!(
                since.elapsed() < Duration::from_secs(20),
                "it never started"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let place = |seam: &Seam, handle: u64| {
        let core = seam.server.core.borrow();
        core.now.window(handle).unwrap().workspace.clone()
    };
    let program = start(&seam, ONE, "7");
    for (handle, workspace) in [(1, "7"), (2, "1")] {
        lock(&seam.model).open(window(handle, "demo", program));
        seam.hear();
        assert_eq!(
            place(&seam, handle),
            workspace,
            "the rules are for its first window"
        );
    }

    TAB.store(start(&seam, ONE, "8"), Ordering::SeqCst);
    seam.open(3, "WindowsTerminal", None);
    assert_eq!(place(&seam, 3), "8");

    let program = start(&seam, TWO, "9");
    lock(&seam.model).open(window(4, "demo", program));
    seam.hear();
    assert_eq!(place(&seam, 4), "1");
    for pid in known {
        native::end_process(pid).unwrap();
    }
    let _ = std::fs::remove_file(waits);
}

/// Claude's app for the desktop has the agent's name. He clicks a link in it.
#[test]
fn what_an_app_with_a_window_opens_is_the_users_whatever_its_name() {
    let mut seam = Seam::new("app");
    seam.open(1, "claude", None);
    let mut place = |handle, process: &str, pid| {
        lock(&seam.model).open(window(handle, process, pid));
        seam.hear();
        let core = seam.server.core.borrow();
        core.now.window(handle).unwrap().workspace.clone()
    };
    assert_eq!(place(2, "chrome", AGENTS), "special:agent");
    assert_eq!(place(3, "claude", 1), "1", "the app itself");
    assert_eq!(place(4, "chrome", AGENTS), "1");
}

/// The keeper of the session and the shell are an agent's children then, and so is all he opens
/// from the bar.
#[test]
fn what_he_opens_from_the_bar_is_his_though_an_agent_has_started_the_session() {
    let mut seam = Seam::new("session");
    let there = [
        (1, 0, "claude.exe"),
        (2, 1, "bash.exe"),
        (3, 2, "winmakase-session.exe"),
        (4, 3, "quickshell.exe"),
        (5, 4, "firefox.exe"),
        (6, 2, "chrome.exe"),
        (7, 3, "helper.exe"),
    ];
    let there = there.map(|(pid, parent, name)| process(pid, parent, name));
    seam.server.core.borrow_mut().origins = RefCell::new(Origins::among(there.into()));
    for (pid, place) in [(5, "1"), (6, "special:agent"), (7, "1")] {
        lock(&seam.model).open(window(pid.into(), "demo", pid));
        seam.hear();
        let core = seam.server.core.borrow();
        assert_eq!(core.now.window(pid.into()).unwrap().workspace, place);
    }
}

#[test]
fn a_terminal_with_one_tab_of_the_users_is_the_users() {
    let mut seam = Seam::new("tabs");
    seam.server.core.borrow_mut().tabs = Box::new(|window| match window {
        1 => vec![AGENTS, AGENTS],
        _ => vec![AGENTS, USERS],
    });
    for (handle, place) in [(1, "special:agent"), (2, "1")] {
        seam.open(handle, "WindowsTerminal", None);
        let core = seam.server.core.borrow();
        assert_eq!(core.now.window(handle).unwrap().workspace, place);
    }
}

/// It takes some ms with a thousand of them, and a chord has none to give.
#[test]
fn processes_are_listed_for_a_window_of_a_new_program_and_for_nothing_else() {
    let mut seam = Seam::new("lists");
    let count = Rc::new(Cell::new(0));
    {
        let count = count.clone();
        let list = move || {
            count.set(count.get() + 1);
            let all = processes();
            Listing { at: u64::MAX, all }
        };
        let began = |pid: u32| Some(pid.into());
        let origins = Origins::new(Box::new(list), Box::new(began));
        seam.server.core.borrow_mut().origins = RefCell::new(origins);
    }
    let open = |seam: &mut Seam, handle, pid| {
        lock(&seam.model).open(window(handle, "chrome", pid));
        seam.hear();
        count.get()
    };
    assert_eq!(open(&mut seam, 1, USERS), 1);
    assert_eq!(open(&mut seam, 2, USERS), 1);
    assert_eq!(open(&mut seam, 3, AGENTS), 1, "it was in the first list");
    for what in [
        r#"focus({ workspace = "2" })"#,
        r#"focus({ workspace = "1" })"#,
        r#"focus({ window = "address:0x1" })"#,
        r#"window.move({ workspace = "4", follow = false })"#,
        r#"workspace.toggle_special("agent")"#,
        "window.close()",
    ] {
        seam.dispatch(what);
    }
    assert!(seam.server.answer("j/clients").contains("chrome"));
    assert_eq!(count.get(), 1);
}

/// Said later, it has the window put out of sight a second time.
#[test]
fn a_workspace_is_known_to_go_on_painting_before_its_first_window_gets_a_place() {
    let mut seam = Seam::new("first");
    lock(&seam.model).open(window(1, "chrome", AGENTS));
    seam.hear();
    let model = lock(&seam.model);
    assert_eq!(model.admitted[0].workspace, "special:agent");
    let agents: HashSet<String> = ["special:agent".to_owned()].into();
    assert_eq!(model.painting_then, [agents]);
}

/// As a program does that hides its window for a moment. Without a word from us it would stay
/// without a place.
#[test]
fn a_window_that_went_and_came_back_between_two_looks_is_a_new_one() {
    let mut seam = Seam::new("again");
    seam.open(1, "console", None);
    lock(&seam.model).state.windows.clear();
    seam.open(1, "console", None);
    let model = lock(&seam.model);
    let places: Vec<&str> = model.admitted.iter().map(|w| &*w.workspace).collect();
    assert_eq!(places, ["special:console"; 2]);
}

#[test]
fn a_workspace_can_have_gaps_of_its_own() {
    let seam = Seam::new("gaps");
    let of = |name: &str| lock(&seam.model).gaps.get(name).copied();
    let general = Gaps {
        between: 10,
        edges: [10; 4],
    };
    assert_eq!(lock(&seam.model).look.as_ref().unwrap().gaps, general);
    let console = Gaps {
        between: 0,
        edges: [0, 100, 400, 100],
    };
    assert_eq!(of("special:console"), Some(console));
    assert!(seam.server.core.borrow().recorded.is_empty());

    // Omarchy sets them again when a monitor changes. What a rule leaves out is general.
    let mut seam = seam;
    let rule = r#"eval hl.workspace_rule({ workspace = "4", gaps_out = 30 })"#;
    assert_eq!(seam.server.answer(rule), "ok");
    seam.server.settle();
    let of = |seam: &Seam, name: &str| lock(&seam.model).gaps.get(name).copied();
    let own = Gaps {
        between: 10,
        edges: [30; 4],
    };
    assert_eq!(of(&seam, "4"), Some(own));

    // The one that was made by hand is not in the config.
    seam.server.load();
    assert_eq!(of(&seam, "4"), None);
    assert_eq!(of(&seam, "special:console"), Some(console));
}

#[test]
fn a_hidden_workspace_goes_on_painting_while_the_agent_has_a_window_there() {
    let mut seam = Seam::new("painting");
    let painting = |seam: &Seam| lock(&seam.model).painting.clone();
    seam.open(1, "chrome", None);
    assert!(painting(&seam).is_empty());
    seam.dispatch(r#"window.move({ workspace = "special:agent", follow = false })"#);
    assert_eq!(painting(&seam), ["special:agent".to_owned()].into());
    seam.dispatch(r#"window.move({ workspace = "2", window = "address:0x1" })"#);
    assert!(painting(&seam).is_empty());
}

#[test]
fn a_special_workspace_can_lie_over_the_one_on_screen() {
    let mut seam = Seam::new("special");
    seam.open(1, "chrome", None);
    seam.dispatch(r#"workspace.toggle_special("console")"#);
    assert!(seam.visible("special:console") && seam.visible("1"));
    seam.dispatch(r#"workspace.toggle_special("console")"#);
    assert!(seam.visible("1"));
    assert!(lock(&seam.model).state.monitors[0].special.is_none());
}

#[test]
fn a_window_that_is_always_on_top_counts_as_pinned() {
    let mut seam = Seam::new("pinned");
    seam.open(1, "chrome", None);
    seam.open(2, "Magnify", Some(Reason::AlwaysOnTop));
    seam.open(3, "Taskmgr", Some(Reason::Elevated));
    let clients: Value = serde_json::from_str(&seam.server.answer("j/clients")).unwrap();
    let pinned = |client: &Value| client["pinned"] == true;
    let pinned = clients.as_array().unwrap().iter().filter(|c| pinned(c));
    let pinned: Vec<&Value> = pinned.map(|client| &client["class"]).collect();
    assert_eq!(pinned, ["Magnify"]);
}

#[test]
fn the_desk_moves_the_focus_after_the_loop_went_on() {
    let mut seam = Seam::new("focus");
    seam.open(1, "chrome", None);
    seam.open(2, "Alacritty", None);
    let focus = |handle: u64| format!(r#"focus({{ window = "address:0x{handle:x}" }})"#);
    let focused = |seam: &Seam| seam.server.core.borrow().now.focused_window;

    assert_eq!(seam.dispatch(&focus(1)), "ok");
    assert_eq!(focused(&seam), Some(1), "asked, and so in the state");
    assert_eq!(seam.steps.recv().unwrap(), Step::Brought(1));

    seam.refusals.store(1, Ordering::SeqCst);
    seam.dispatch(&focus(2));
    let steps = [(); 3].map(|()| seam.steps.recv().unwrap());
    assert_eq!(steps, [Step::Brought(2), Step::Spare, Step::Brought(2)]);

    // Windows will have none of it, and the stand-in hears where the focus stayed.
    seam.refusals.store(5, Ordering::SeqCst);
    seam.dispatch(&focus(1));
    seam.hear();
    assert_eq!(focused(&seam), Some(2));

    let answer = seam.dispatch("window.close()");
    assert!(answer.contains("the window manager has no "), "{answer}");
    let backend = &mut seam.server.core.borrow_mut().backend;
    backend.release();
    assert!(lock(&seam.model).released);
    // On a thread of its own and without the backend, as the panic chord does it.
    std::thread::spawn(backend.way_out()).join().unwrap();
}
