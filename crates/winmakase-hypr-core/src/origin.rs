//! Who started the program of a window: one of the config's own launches, a coding agent, or the
//! user.
//!
//! Windows keeps for every process the number of the one that started it, and which of two came
//! first. One call lists all of that and opens none of them. It is made when a window opens from
//! a program we have not seen, never for a key and never by a clock. Who is above whom is then
//! kept for all who live and for those they came from. So one who is asked about after his
//! parent has gone is still known, if both were there at one listing.
//!
//! A parent came before its child. If it did not, the number has been given out again since.

use std::collections::{HashMap, HashSet};
use winmakase_profile::Span;

/// Each is one process for everybody, so who started it says nothing about what comes of it:
/// that is the user's. An agent may have started the session, and then its keeper and the shell
/// are here still. The last two start what has no other parent, apps from the Store say.
const HOSTS: [&str; 6] = [
    "explorer",
    "WindowsTerminal",
    "quickshell",
    "winmakase-session",
    "svchost",
    "services",
];

/// A process as Windows lists it.
#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    /// Higher than that of every process that began before it.
    pub order: u64,
    /// The file's name.
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct Listing {
    /// When it was made, or a bit before, by the clock that says when a process began.
    pub at: u64,
    pub all: Vec<Process>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The config, with rules for the window, and this is the launch's number.
    Launch(u64),
    Agent,
    User,
    /// Somebody who has gone, so many steps above it. At 0 that is the one who started it.
    Unknown(u32),
}

/// A program that was started with rules for its window. While we keep it open Windows gives its
/// number to nobody else, also when it has ended.
#[derive(Clone, Copy, Debug)]
pub struct Launch {
    pub number: u64,
    pub pid: u32,
    pub began: u64,
}

/// What an answer depends on beside the list.
pub struct About<'a> {
    pub us: u32,
    /// The names of the agents' programs.
    pub agents: &'a [String],
    pub launches: &'a [Launch],
    /// Whether a program has a window of its own. An agent has none, it runs in a terminal. An
    /// app for the desktop can have the same name, and what is opened from there is the user's.
    pub draws: &'a dyn Fn(u32) -> bool,
}

/// A process: its number, and its order, as Windows gives the number out again.
type Key = (u32, u64);

struct Known {
    name: String,
    /// Who started it. None when nobody knows any more.
    above: Option<Key>,
    /// The launch it is, or that started it and had ended before we saw either.
    launch: Option<u64>,
}

type List = Box<dyn FnMut() -> Listing>;
/// When a process began, by its number. None when it is not there or may not be asked.
type Began = Box<dyn Fn(u32) -> Option<u64>>;

pub struct Origins {
    /// Everybody who was there at the last listing, and those they came from.
    known: HashMap<Key, Known>,
    /// Who was there then.
    there: HashMap<u32, u64>,
    /// When that was.
    at: u64,
    list: List,
    began: Began,
}

impl Origins {
    pub fn new(list: List, began: Began) -> Self {
        Self {
            known: HashMap::new(),
            there: HashMap::new(),
            at: 0,
            list,
            began,
        }
    }

    /// For a test: these there are, and nobody else.
    pub fn among(all: Vec<Process>) -> Self {
        let there = all.clone();
        let began = move |pid| there.iter().find(|p| p.pid == pid).map(|p| p.order);
        let list = move || Listing {
            at: u64::MAX,
            all: all.clone(),
        };
        Self::new(Box::new(list), Box::new(began))
    }

    pub fn of(&mut self, pid: u32, about: &About) -> Origin {
        // One that began before the listing is the one that was in it.
        let listed = (self.began)(pid).is_some_and(|began| began < self.at);
        if !listed || !self.there.contains_key(&pid) {
            self.look(about.launches);
        }
        self.trace(pid, about)
    }

    /// Up from the program to the first who says whose it is.
    fn trace(&self, pid: u32, about: &About) -> Origin {
        let mut at = self.there.get(&pid).map(|order| (pid, *order));
        let mut up = 0;
        let mut host = false;
        while let Some(known) = at.and_then(|key| self.known.get(&key)) {
            // Of a launch that opened the host itself, the first window is what it is about.
            if let Some(launch) = known.launch {
                return Origin::Launch(launch);
            }
            at = known.above;
            let Some((key, above)) = at.and_then(|key| Some((key, self.known.get(&key)?))) else {
                break;
            };
            let is = |other: &str| above.name.eq_ignore_ascii_case(other);
            if key.0 == about.us {
                return Origin::User;
            }
            host |= HOSTS.into_iter().any(is);
            let draws = || self.there.get(&key.0) == Some(&key.1) && (about.draws)(key.0);
            if !host && about.agents.iter().any(|agent| is(agent)) && !draws() {
                return Origin::Agent;
            }
            up += 1;
        }
        if host {
            Origin::User
        } else {
            Origin::Unknown(up)
        }
    }

    fn look(&mut self, launches: &[Launch]) {
        let mut span = Span::new("processes");
        let Listing { at, all } = (self.list)();
        span.set("count", all.len());
        let before = std::mem::replace(
            &mut self.there,
            all.iter()
                .map(|process| (process.pid, process.order))
                .collect(),
        );
        for process in all {
            let Process {
                pid, parent, order, ..
            } = process;
            if self.known.contains_key(&(pid, order)) {
                continue;
            }
            // It may have ended since the last listing, or before we saw it at all.
            let mut there = [&self.there, &before].into_iter();
            let above = there.find_map(|there| there.get(&parent).filter(|above| **above < order));
            let above = above.map(|order| (parent, *order));
            let began = || (self.began)(pid);
            let launch = launches.iter().find(|launch| {
                launch.pid == pid
                    || launch.pid == parent
                        && above.is_none()
                        && began().is_some_and(|began| began >= launch.began)
            });
            let known = Known {
                name: stem(process.name),
                above,
                launch: launch.map(|launch| launch.number),
            };
            self.known.insert((pid, order), known);
        }
        let mut stay = HashSet::with_capacity(self.known.len());
        for (pid, order) in &self.there {
            let mut at = Some((*pid, *order));
            while let Some(key) = at.filter(|key| stay.insert(*key)) {
                at = self.known.get(&key).and_then(|known| known.above);
            }
        }
        self.known.retain(|key, _| stay.contains(key));
        self.at = at;
    }
}

/// Without its ".exe".
fn stem(mut name: String) -> String {
    let stem = name.len().saturating_sub(4);
    if name
        .get(stem..)
        .is_some_and(|end| end.eq_ignore_ascii_case(".exe"))
    {
        name.truncate(stem);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const US: u32 = 10;
    const EXPLORER: u32 = 20;
    const AGENT: u32 = 30;

    /// Its number, its parent's, when it began and its name.
    type Entry = (u32, u32, u64, &'static str);

    const THERE: [Entry; 3] = [
        (US, 1, 100, "winmakase-hypr.exe"),
        (EXPLORER, 2, 50, "explorer.exe"),
        (AGENT, EXPLORER, 200, "Claude.exe"),
    ];

    struct Desk {
        origins: Origins,
        now: Rc<RefCell<Vec<Process>>>,
        lists: Rc<RefCell<usize>>,
        launches: Vec<Launch>,
        draws: Vec<u32>,
    }

    impl Desk {
        fn new() -> Self {
            let now: Rc<RefCell<Vec<Process>>> = Rc::default();
            let lists = Rc::new(RefCell::new(0));
            let (there, count, one) = (now.clone(), lists.clone(), now.clone());
            let list = move || {
                *count.borrow_mut() += 1;
                let all = there.borrow().clone();
                let at = all.iter().map(|p| p.order + 1).max().unwrap_or(0);
                Listing { at, all }
            };
            let began = move |pid| {
                let there = one.borrow();
                there.iter().find(|p| p.pid == pid).map(|p| p.order)
            };
            let mut desk = Self {
                origins: Origins::new(Box::new(list), Box::new(began)),
                now,
                lists,
                launches: Vec::new(),
                draws: Vec::new(),
            };
            desk.there(&[]);
            desk
        }

        /// These there are now, beside the three.
        fn there(&mut self, more: &[Entry]) {
            let process = |(pid, parent, order, name): &Entry| Process {
                pid: *pid,
                parent: *parent,
                order: *order,
                name: (*name).into(),
            };
            *self.now.borrow_mut() = THERE.iter().chain(more).map(process).collect();
        }

        fn of(&mut self, pid: u32) -> Origin {
            let draws = |pid| self.draws.contains(&pid);
            let about = About {
                us: US,
                agents: &["claude".into()],
                launches: &self.launches,
                draws: &draws,
            };
            self.origins.of(pid, &about)
        }
    }

    #[test]
    fn what_an_agent_starts_is_the_agents_through_any_shell_that_is_there() {
        let mut desk = Desk::new();
        desk.there(&[
            (40, AGENT, 300, "bash.exe"),
            (41, 40, 301, "node.exe"),
            (42, 41, 302, "chrome.exe"),
            (43, EXPLORER, 303, "notepad.exe"),
        ]);
        assert_eq!(desk.of(42), Origin::Agent);
        assert_eq!(desk.of(43), Origin::User);
        // The terminal he runs it in shows the agent itself, and that is his.
        assert_eq!(desk.of(AGENT), Origin::User);
        assert_eq!(*desk.lists.borrow(), 1, "one listing is for everybody");
    }

    #[test]
    fn one_whose_shell_has_gone_is_known_if_the_shell_was_seen() {
        let mut desk = Desk::new();
        desk.there(&[(40, AGENT, 300, "pwsh.exe"), (41, EXPLORER, 301, "a.exe")]);
        assert_eq!(desk.of(41), Origin::User);
        desk.there(&[(42, 40, 302, "b.exe"), (52, 50, 402, "c.exe")]);
        assert_eq!(desk.of(42), Origin::Agent);
        assert_eq!(desk.of(52), Origin::Unknown(0), "nobody ever saw 50");
        // And for good, when nobody is left of those it came from.
        desk.now.borrow_mut().retain(|p| p.pid == 42);
        desk.origins.look(&[]);
        assert_eq!(desk.of(42), Origin::Agent);
        let mut kept: Vec<u32> = desk.origins.known.keys().map(|(pid, _)| *pid).collect();
        kept.sort_unstable();
        assert_eq!(
            kept,
            [EXPLORER, AGENT, 40, 42],
            "those it came from are kept"
        );
        desk.now.borrow_mut().clear();
        desk.origins.look(&[]);
        assert!(desk.origins.known.is_empty(), "and go with it");
    }

    /// Windows gives the numbers of those that have ended to new ones.
    #[test]
    fn a_parent_that_began_after_its_child_is_another_program() {
        let mut desk = Desk::new();
        desk.there(&[(40, AGENT, 300, "bash.exe"), (41, 40, 299, "a.exe")]);
        assert_eq!(desk.of(41), Origin::Unknown(0));
        desk.there(&[(40, AGENT, 300, "bash.exe"), (41, 40, 500, "b.exe")]);
        assert_eq!(desk.of(41), Origin::Agent, "that is another 41");
        desk.there(&[(60, 61, 600, "a.exe"), (61, 60, 601, "b.exe")]);
        assert_eq!(desk.of(61), Origin::Unknown(1), "a circle ends");
    }

    /// Terminal and Explorer have one process for all their windows, and he clicks links in an
    /// agent's app for the desktop.
    #[test]
    fn who_started_a_host_or_uses_an_app_says_nothing() {
        // The last two are the session's, which an agent may have started.
        for host in [
            "explorer.exe",
            "WindowsTerminal.exe",
            "svchost.exe",
            "quickshell.exe",
            "winmakase-session.exe",
        ] {
            let mut desk = Desk::new();
            desk.there(&[(40, AGENT, 300, host), (41, 40, 301, "a.exe")]);
            assert_eq!(desk.of(41), Origin::User, "{host}");
        }
        // An agent has started us, too.
        let mut desk = Desk::new();
        desk.there(&[(41, US, 301, "a.exe")]);
        desk.now.borrow_mut()[0].parent = AGENT;
        desk.now.borrow_mut()[0].order = 201;
        assert_eq!(desk.of(41), Origin::User);
        let mut desk = Desk::new();
        desk.draws = vec![AGENT];
        desk.there(&[(40, AGENT, 300, "chrome.exe")]);
        assert_eq!(desk.of(40), Origin::User);
    }

    /// The app sits by the clock when its helpers are first seen, and draws nothing.
    #[test]
    fn an_app_that_opens_its_window_later_was_never_an_agent() {
        let mut desk = Desk::new();
        desk.there(&[(40, AGENT, 300, "helper.exe"), (41, 40, 301, "a.exe")]);
        assert_eq!(desk.of(41), Origin::Agent);
        desk.draws = vec![AGENT];
        assert_eq!(desk.of(41), Origin::User);
        assert_eq!(*desk.lists.borrow(), 1);
    }

    #[test]
    fn another_list_of_agents_counts_at_once() {
        let mut desk = Desk::new();
        desk.there(&[(40, EXPLORER, 300, "aider.exe"), (41, 40, 301, "a.exe")]);
        assert_eq!(desk.of(41), Origin::User);
        let about = About {
            us: US,
            agents: &["aider".into()],
            launches: &[],
            draws: &|_| false,
        };
        assert_eq!(desk.origins.of(41, &about), Origin::Agent);
    }

    #[test]
    fn a_launch_of_ours_is_known_by_its_program_also_when_that_has_ended() {
        let mut desk = Desk::new();
        let launch = |number, pid, began| Launch { number, pid, began };
        desk.launches = vec![launch(1, 40, 300), launch(2, 50, 400)];
        desk.there(&[
            (40, US, 300, "app.exe"),
            (41, 40, 301, "app.exe"),
            (42, 41, 302, "claude.exe"),
            (43, 42, 303, "tool.exe"),
            (44, 40, 304, "WindowsTerminal.exe"),
            (45, 44, 305, "shell.exe"),
            // 50 has ended.
            (51, 50, 401, "shell.exe"),
            (52, 50, 399, "older.exe"),
            (53, 54, 402, "two-have-gone.exe"),
            (55, 53, 403, "its-child.exe"),
        ]);
        let all = [40, 41, 42, 51].map(|pid| desk.of(pid));
        let [one, two] = [1, 2].map(Origin::Launch);
        assert_eq!(all, [one, one, one, two]);
        assert_eq!(desk.of(43), Origin::Agent, "an agent in it has its own");
        assert_eq!(desk.of(45), one, "it has opened the terminal");
        let all = [52, 53, 55].map(|pid| desk.of(pid));
        assert_eq!(all, [0, 0, 1].map(Origin::Unknown));
    }
}
