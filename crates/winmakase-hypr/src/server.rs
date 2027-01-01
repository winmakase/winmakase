//! Starts everything that hears of something, and the loop that it all goes to.

use crate::backend::Backend;
use crate::hook;
use crate::keeper::{self, Keeper};
use crate::met::Met;
use crate::pipes;
use crate::windows::Windows;
use crate::{consoles, ipc, layouts, log, native, noren};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::Duration;
use winmakase_hypr_core::core::changed_hands;
use winmakase_hypr_core::server::{Displays, Message, Server};
use winmakase_profile::moment;

pub struct Options {
    pub config: PathBuf,
    /// Winmakase's own config, whether or not it is there.
    pub settings: Option<PathBuf>,
    pub palette: Option<PathBuf>,
    /// Where to remember monitors.
    pub met: Option<PathBuf>,
    /// XDG_RUNTIME_DIR and HYPRLAND_INSTANCE_SIGNATURE.
    pub runtime: String,
    pub signature: String,
    /// None to leave the keyboard alone.
    pub keys: bool,
    /// Run the programs Omarchy starts at login.
    pub autostart: bool,
    /// The windows are real ones.
    pub live: bool,
    /// Write commands to the log and run none.
    pub dry_run: bool,
    /// Whoever would stop the session if something went wrong.
    pub keeper: Option<Keeper>,
}

/// None for what no message loop is asked about: the way out.
pub fn message(event: hook::Event) -> Option<Message> {
    match event {
        hook::Event::Key {
            id,
            down,
            ticket,
            cause,
            press,
            front,
        } => Some(Message::Key {
            id,
            down,
            ticket,
            cause,
            press,
            front: Some(front),
        }),
        hook::Event::Panic => None,
    }
}

/// Runs the stand-in until it is told to stop.
pub fn run(options: Options, backend: Box<dyn Backend>, displays: Displays) -> Result<(), String> {
    let windows = Rc::new(Windows::default());
    let machine = windows.clone();
    let mut server = Server::new(backend, machine, displays, options.config, options.dry_run)?;
    server.settings = options.settings;
    server.palette = options.palette;
    server.core.borrow_mut().pretend = options.dry_run;
    server.core.borrow_mut().met = Met::new(options.met);
    server.core.borrow_mut().dirty = true;
    let (send, inbox) = channel::<Message>();

    let directory = crate::paths::to_windows(&options.runtime);
    let directory = PathBuf::from(directory)
        .join("hypr")
        .join(&options.signature);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    // What "hyprctl instances" reads: our process id, then the display's socket.
    let lock = format!("{}\nwayland-1\n", std::process::id());
    std::fs::write(directory.join("hyprland.lock"), lock).map_err(|error| error.to_string())?;

    // Loaded before anyone can connect, so that nobody sees half a config.
    server.load();
    server.core.borrow_mut().set_apart();

    let requests = send.clone();
    let names = |socket| pipes::names(&options.runtime, &options.signature, socket);
    let greeting = || changed_hands(noren::typing().count);
    windows.listeners.serve(&names(pipes::EVENTS), greeting)?;
    pipes::serve_requests(&names(pipes::REQUESTS), move |request, client| {
        let (reply, answer) = channel();
        let arrived = moment();
        // It may be gone once it is answered.
        let from = ipc::changes(&request).then(|| native::program(client));
        let _ = requests.send(Message::Request(request, reply, arrived, from));
        answer.recv().unwrap_or_default()
    })?;

    let pulse = send.clone();
    let pulse = Box::new(move || {
        let _ = pulse.send(Message::Pulse);
    });
    server.core.borrow_mut().backend.listen(pulse);
    // Since the config was loaded something may have changed.
    server.core.borrow_mut().dirty = true;
    if options.live {
        native::at_the_sessions_end(signed_out);
        let news = send.clone();
        consoles::watch(move || {
            let _ = news.send(Message::Console);
        });
        let layouts = send.clone();
        layouts::watch(move |now| {
            let _ = layouts.send(Message::Layouts(now));
        });
    }
    if options.keys {
        let table = server.core.borrow().table.clone();
        let way_out = server.core.borrow().backend.way_out();
        let kept = options.keeper.is_some();
        hook::start(table, move |event| match message(event) {
            Some(message) => {
                let _ = send.send(message);
            }
            None => {
                std::thread::spawn(move || let_go(way_out, "the panic chord", "panic-chord", kept));
            }
        });
    }
    if let Some(keeper) = options.keeper {
        let way_out = server.core.borrow().backend.way_out();
        keeper.watch(move || {
            log::warn("the session's keeper is gone, so the session is stopped");
            if let Err(error) = keeper::stop_the_session() {
                log::error(&error);
                let_go(
                    way_out,
                    "nothing can stop the session",
                    "keeper-gone",
                    false,
                );
            }
        });
    }

    server.settle();
    server.start(options.autostart);
    log::line("ready");
    // Every chord goes through here, and so does what the shell draws after it.
    native::hurry();
    let ended = server.run(&inbox);
    let _ = std::fs::remove_file(directory.join("hyprland.lock"));
    ended?;
    log::line("ended: asked to");
    say_the_end(if keeper::is_gone() {
        "keeper-gone"
    } else {
        "asked"
    });
    Ok(())
}

/// The last of us in the log, on every way out.
fn say_the_end(why: &'static str) {
    hook::say_left_down();
    winmakase_profile::end(why);
}

/// The way out: the keyboard is already free. Gives the windows back and ends,
/// whatever the loop is doing. The process ends even if the window manager is stuck, and
/// the session with it even if its keeper is.
fn let_go(way_out: fn(), why: &str, name: &'static str, kept: bool) {
    log::line(&format!("{why}: letting go"));
    let (done, over) = channel();
    std::thread::spawn(move || {
        way_out();
        let _ = done.send(());
    });
    if over.recv_timeout(Duration::from_secs(4)).is_err() {
        log::warn("the windows were not all given back when we ended");
        drop(winmakase_profile::odd("give-back-overdue"));
    }
    log::line(&format!("ended: {why}"));
    say_the_end(name);
    if kept && let Err(error) = keeper::finish_the_way_out() {
        log::error(&error);
    }
    log::finish();
    // The session's keeper takes this for the chord, so that nobody is told of a breakdown.
    std::process::exit(3);
}

/// Windows ends us as soon as this returns.
fn signed_out() {
    log::line("ended: Windows signs out or shuts down");
    say_the_end("session");
    log::finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::mock::Mock;
    use std::collections::HashMap;

    /// The keys would be taken and do nothing, and whoever watches us would see nothing wrong.
    #[test]
    fn it_ends_when_the_window_manager_can_do_nothing_more() {
        let name = format!("winmakase-broken-{}.lua", std::process::id());
        let config = std::env::temp_dir().join(name);
        std::fs::write(&config, "").unwrap();
        let mut mock = Mock::new(1);
        mock.broken = Some("it has broken down".into());
        let displays = Box::new(HashMap::new);
        let mut server = Server::new(
            Box::new(mock),
            Rc::new(Windows::default()),
            displays,
            config.clone(),
            true,
        )
        .unwrap();
        let (_send, inbox) = channel();
        assert_eq!(server.run(&inbox), Err("it has broken down".into()));
        std::fs::remove_file(config).unwrap();
    }
}
