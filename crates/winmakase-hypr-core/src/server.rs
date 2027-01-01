//! The loop: everything that happens arrives here as a message, on one thread, and
//! leaves as events.

use crate::backend::{Action, Backend};
use crate::core::{Asker, Core, Event, Front, Timer};
use crate::keys::SUPER;
use crate::layouts::Layouts;
use crate::lua::Engine;
use crate::machine::Machine;
use crate::model::Display;
use crate::press::{self, Press, Step};
use crate::settings;
use crate::{ipc, log};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use winmakase_profile::{Cause, Kind, Span, moment};

/// How often to look even though nothing was heard: a window manager need not say when a
/// window is dragged.
const LOOK: Duration = Duration::from_secs(2);
/// The same while a new window is waited for.
const SOON: Duration = Duration::from_millis(20);
/// Handlers that keep causing events for one another are cut off here.
const ROUNDS: usize = 20;

pub enum Message {
    /// With the time it came in, on the profile log's clock, and the program that sent it if it
    /// may change something.
    Request(String, Sender<String>, i64, Option<String>),
    Key {
        id: i64,
        down: bool,
        ticket: u64,
        cause: Option<Cause>,
        press: Option<Arc<Press>>,
        /// The window in front when the key acts. None is whichever is in front by now.
        front: Option<Front>,
    },
    /// Something about the windows changed.
    Pulse,
    /// A console somewhere has its unseen window, or that has another owner.
    Console,
    /// Windows' keyboard layouts are others, or another one is in use.
    Layouts(Layouts),
}

pub type Displays = Box<dyn Fn() -> HashMap<String, Display>>;

pub struct Server {
    pub core: Rc<RefCell<Core>>,
    engine: Engine,
    config: PathBuf,
    /// Winmakase's own config, to be read with every load.
    pub settings: Option<PathBuf>,
    /// The session passes this path only when programs follow the theme.
    pub palette: Option<PathBuf>,
    machine: Rc<dyn Machine>,
    /// None when the windows are pretend.
    autoreload: bool,
    /// Once there was a monitor, and each began with a workspace of its own.
    numbered: bool,
}

impl Server {
    pub fn new(
        backend: Box<dyn Backend>,
        machine: Rc<dyn Machine>,
        displays: Displays,
        config: PathBuf,
        dry_run: bool,
    ) -> Result<Self, String> {
        let mut core = Core::new(backend, machine.clone(), displays);
        core.dry_run = dry_run;
        core.config.clone_from(&config);
        // The monitors have to be there for the config to ask about.
        core.sync();
        let core = Rc::new(RefCell::new(core));
        let engine = Engine::new(&core).map_err(|error| error.to_string())?;
        Ok(Self {
            core,
            engine,
            config,
            settings: None,
            palette: None,
            machine,
            autoreload: true,
            numbered: false,
        })
    }

    /// Loads the config into a new Lua state. Whatever goes wrong in it, the
    /// desktop has what loaded before that.
    pub fn load(&mut self) {
        press::end(Cause::next(Kind::Config));
        let _span = Span::new("load").always();
        let started = Instant::now();
        {
            let mut core = self.core.borrow_mut();
            core.forget_config();
            core.reload = false;
        }
        self.read_settings();
        self.core.borrow_mut().settings.caption = self
            .palette
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| settings::caption(&text));
        match Engine::new(&self.core) {
            Ok(engine) => self.engine = engine,
            Err(error) => {
                log::error(&format!("Lua: {error}"));
                return;
            }
        }
        self.core.borrow_mut().loading = true;
        let loaded = self.engine.load(&self.config);
        {
            // A window that opened meanwhile still has to go through the rules.
            let mut core = self.core.borrow_mut();
            core.loading = false;
            core.dirty = true;
        }
        if let Err(error) = loaded {
            log::failure("ERROR config, see hyprctl configerrors", &error);
            self.core.borrow_mut().errors.push(error);
        }
        self.engine.give_chords();
        if let Some(file) = self.engine.missed() {
            let error = format!("Winmakase's own windows.lua did not run: {file} was not loaded");
            log::error(&error);
            self.core.borrow_mut().errors.push(error);
        }
        let mut core = self.core.borrow_mut();
        core.apply_look();
        core.publish_binds();
        self.autoreload = core
            .option("misc.disable_autoreload")
            .is_none_or(|value| value != true);
        log::line(&format!(
            "config loaded in {} ms: {} binds, {} rules, {} errors",
            started.elapsed().as_millis(),
            core.binds.len(),
            core.rules.len(),
            core.errors.len()
        ));
    }

    fn read_settings(&self) {
        let Some(path) = &self.settings else { return };
        let mut core = self.core.borrow_mut();
        // Also when it is not there, to notice when it is.
        let changed = std::fs::metadata(path).and_then(|meta| meta.modified());
        core.loaded.push((path.clone(), changed.ok()));
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let (settings, errors) = settings::parse(&text);
        core.settings = settings;
        for error in errors {
            log::warn(&format!("config.toml: {error}"));
            core.errors.push(format!("{}: {error}", path.display()));
        }
    }

    /// Announces what changed, and what the handlers changed in turn.
    pub fn settle(&mut self) {
        if !self.numbered {
            // The config may just have said that the only one there is none.
            self.core.borrow_mut().sync();
            self.numbered = !self.core.borrow().now.monitors.is_empty();
            if self.numbered {
                let own = self.engine.own_workspaces();
                self.core.borrow_mut().number_monitors(&own);
            }
        }
        self.core.borrow_mut().begin();
        for _ in 0..ROUNDS {
            let events = self.core.borrow_mut().changes();
            if events.is_empty() {
                self.core.borrow_mut().announced();
                self.core.borrow_mut().publish_binds();
                press::end(None);
                return;
            }
            for Event { lines, lua } in events {
                for line in lines {
                    self.machine.tell(&line);
                }
                if let Some((name, arguments)) = lua {
                    self.engine.fire(name, &arguments);
                }
            }
            self.core.borrow_mut().announced();
        }
        log::warn("the config's handlers keep causing events; waiting");
    }

    /// Tells the config the session began. Its handlers run either way; the
    /// programs they start do so only with `autostart`.
    pub fn start(&self, autostart: bool) {
        press::end(Cause::next(Kind::Config));
        self.core.borrow_mut().hold_programs = !autostart;
        self.fire("hyprland.start");
        self.core.borrow_mut().hold_programs = false;
    }

    pub fn fire(&self, event: &str) {
        self.engine.fire(event, &[]);
    }

    pub fn answer(&self, request: &str) -> String {
        {
            let mut core = self.core.borrow_mut();
            core.asked_by = Asker::Program;
            // Windows does not tell of every window that comes to the front.
            core.dirty = true;
        }
        let answer = ipc::answer(&self.core, &self.engine, request);
        self.core.borrow_mut().asked_by = Asker::Config;
        answer
    }

    /// Pressed in this window.
    pub fn key(&self, id: i64, down: bool, front: Option<Front>) {
        let bind = self
            .core
            .borrow()
            .bind_of(id)
            .map(|b| (b.id, b.both, b.chord.mods));
        let (id, both, mods) = bind.unwrap_or((id, false, 0));
        // Who does not hear that it is over cannot begin with it either.
        let front = front.map(|front| Front {
            at: front.at.filter(|_| both),
            ..front
        });
        {
            let mut core = self.core.borrow_mut();
            core.asked_by = Asker::Key;
            if down && !core.dry_run {
                core.backend.chord();
            }
            core.pressed_in = front.map(|front| core.with_a_look(front));
            core.came_up = !down;
            // A focus dispatch clears pressed_in. Keep the original destination through
            // the whole bind, but never run it again for the release of a mouse button.
            core.leave = front
                .filter(|_| down && mods & SUPER != 0 && !core.dry_run)
                .map(|f| f.window);
            // Whatever the key does is about that window, so the last look won't do.
            core.dirty = true;
        }
        self.engine.key(id, down);
        let mut core = self.core.borrow_mut();
        if let Some(window) = core.leave.take() {
            let _ = core.backend.run(&Action::Leave(window));
        }
        core.asked_by = Asker::Config;
        (core.pressed_in, core.came_up) = (None, false);
    }

    /// Does what is due and announces it, and says when to wake next.
    pub fn turn(&mut self) -> Duration {
        self.timers();
        self.settle();
        // Only now, as what was announced can have started a timer.
        self.rest()
    }

    /// Runs what is due, each once. One that takes longer than its interval is due again right
    /// away, and a key has to get in between.
    pub fn timers(&mut self) {
        let now = Instant::now();
        let is_due = |timer: &&Timer| timer.enabled && timer.due <= now;
        let mut due: Vec<(Instant, i64)> = (self.core.borrow().timers.iter())
            .filter(is_due)
            .map(|timer| (timer.due, timer.id))
            .collect();
        due.sort_unstable();
        for (_, id) in due {
            {
                let mut core = self.core.borrow_mut();
                let mut timers = core.timers.iter();
                // The one before it can have stopped it.
                let Some(at) = timers.position(|timer| timer.id == id && timer.enabled) else {
                    continue;
                };
                let timer = &mut core.timers[at];
                timer.due = Instant::now() + timer.every;
                if !timer.repeat {
                    core.timers.remove(at);
                }
            }
            // What came before has its own cause.
            self.settle();
            press::end(Cause::next(Kind::Timer));
            self.engine.timer(id);
        }
    }

    /// How long until something is due.
    fn rest(&mut self) -> Duration {
        let mut core = self.core.borrow_mut();
        if core.waits() {
            core.dirty = true;
            return SOON;
        }
        let now = Instant::now();
        let timers = core.timers.iter().filter(|timer| timer.enabled);
        let timers = timers.map(|timer| timer.due.saturating_duration_since(now));
        timers.fold(LOOK, Duration::min)
    }

    /// Whether a file of the config is another than when it was loaded, or has come since.
    pub fn config_changed(&self) -> bool {
        self.autoreload
            && self.core.borrow().loaded.iter().any(|(path, changed)| {
                std::fs::metadata(path)
                    .and_then(|meta| meta.modified())
                    .ok()
                    != *changed
            })
    }

    /// Does what a message asks. What came of it is announced by [`Self::settle`].
    pub fn handle(&mut self, message: Message) {
        match message {
            Message::Request(request, reply, arrived, from) => {
                press::end(Cause::next(Kind::Request));
                let mut span = Span::new("request")
                    .name(ipc::kind(&request))
                    .since(arrived);
                span.set("wait", moment() - arrived);
                // A chord has a line of its own. Whoever finds a workspace changed without one
                // has to see who asked.
                if let Some(from) = from {
                    span = span.always();
                    span.set("from", from);
                }
                let started = Instant::now();
                let answer = self.answer(&request);
                if ipc::changes(&request) {
                    let took = started.elapsed().as_micros();
                    let answered = answer.lines().next().unwrap_or("");
                    let came = if answered == "ok" { "ok" } else { "not ok" };
                    log::private(
                        &format!("{took} us {} -> {came}", ipc::kind(&request)),
                        &format!("{took} us {} -> {answered}", request.replace('\n', " ")),
                    );
                } else {
                    log::trace(|| format!("asked {request} -> {} bytes", answer.len()));
                }
                let _ = reply.send(answer);
            }
            Message::Key {
                id,
                down,
                ticket,
                cause,
                press,
                front,
            } => {
                let started = Instant::now();
                if let Some(press) = &press {
                    let core = self.core.borrow();
                    let bind = core.bind_of(id);
                    press.name(|| bind.map(|bind| bind.chord.label()).unwrap_or_default());
                }
                press::begin(press, cause);
                self.machine.begin();
                self.key(id, down, front);
                press::step(Step::Ran);
                self.machine.done(ticket);
                if down {
                    let core = self.core.borrow();
                    let bind = core.bind_of(id);
                    let name = bind.map(|bind| bind.chord.label()).unwrap_or_default();
                    let took = started.elapsed().as_micros();
                    log::line(&format!("key {name} took {took} us"));
                }
            }
            Message::Pulse => {
                // News that comes before a chord was announced is mostly about it, and
                // is announced with it.
                if winmakase_profile::cause().is_none() {
                    press::end(Cause::next(Kind::Window));
                }
                self.core.borrow_mut().dirty = true;
            }
            // Every console has one, so most say nothing about a terminal.
            Message::Console => {
                let mut core = self.core.borrow_mut();
                if core.asks_whose() {
                    press::end(Cause::next(Kind::Window));
                    core.dirty = true;
                }
            }
            Message::Layouts(layouts) => self.core.borrow_mut().set_layouts(layouts),
        }
    }

    /// Until it is told to stop, or the window manager can do nothing more, which is an error.
    pub fn run(&mut self, inbox: &Receiver<Message>) -> Result<(), String> {
        let mut looked = Instant::now();
        loop {
            let broken = self.core.borrow().backend.broken();
            if let Some(why) = broken {
                self.let_go();
                return Err(why);
            }
            let rest = self.turn();
            match inbox.recv_timeout(rest) {
                Ok(message) => {
                    self.handle(message);
                    // A burst of the same news is one piece of news.
                    while let Ok(message) = inbox.try_recv() {
                        if !matches!(message, Message::Pulse) {
                            self.settle();
                        }
                        self.handle(message);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            if looked.elapsed() >= LOOK {
                self.settle();
                press::end(None);
                looked = Instant::now();
                self.core.borrow_mut().dirty = true;
                if self.config_changed() {
                    log::line("the config changed on disk");
                    self.core.borrow_mut().reload = true;
                }
            }
            if self.core.borrow().quit {
                self.fire("hyprland.shutdown");
                self.let_go();
                return Ok(());
            }
            if self.core.borrow().reload {
                self.load();
                self.settle();
                press::end(Cause::next(Kind::Config));
                self.fire("config.reloaded");
                self.machine.tell("configreloaded>>");
            }
        }
    }

    /// Leaves every window as plain Windows has it.
    fn let_go(&self) {
        let mut core = self.core.borrow_mut();
        let now = (core.clock)();
        core.met.close(now);
        core.backend.release();
    }
}
