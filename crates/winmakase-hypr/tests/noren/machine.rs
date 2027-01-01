//! A computer for the stand-in that is none. What it has of a desktop is the pretend one, and
//! nothing is started on it.

use crate::start::Desk;
use noren_core::fake::FakeDesk;
use std::cell::RefCell;
use std::time::Duration;
use winmakase_hypr_core::exec::Environment;
use winmakase_hypr_core::layouts::{Layout, Layouts};
use winmakase_hypr_core::machine::{Machine, Started};
use winmakase_hypr_core::origin::{Listing, Process};

pub struct Pretend {
    pub desk: Desk,
    pub processes: Vec<Process>,
    /// What runs in the tabs of any terminal.
    pub tabs: RefCell<Vec<u32>>,
    /// The processes that somebody has had ended.
    pub ended: RefCell<Vec<u32>>,
    /// The chords that it was to type.
    pub typed: RefCell<Vec<(u32, Option<u16>)>>,
    /// The lines for the event socket.
    pub told: RefCell<Vec<String>>,
}

impl Pretend {
    fn desk<T>(&self, does: impl FnOnce(&mut FakeDesk) -> T) -> T {
        does(self.desk.borrow_mut().desk_mut())
    }
}

impl Machine for Pretend {
    fn processes(&self) -> Listing {
        Listing {
            at: u64::MAX,
            all: self.processes.clone(),
        }
    }

    fn began(&self, process: u32) -> Option<u64> {
        let mut all = self.processes.iter();
        all.find(|p| p.pid == process).map(|p| p.order)
    }

    fn tabs(&self, _: u64) -> Vec<u32> {
        self.tabs.borrow().clone()
    }

    fn window_class(&self, _: u64) -> String {
        String::new()
    }

    fn program_and_class(&self, _: u64) -> String {
        "a pretend one".into()
    }

    fn idle(&self) -> Duration {
        Duration::ZERO
    }

    fn cursor(&self) -> (i32, i32) {
        self.desk(|desk| desk.pointer)
    }

    fn layouts(&self) -> Option<Layouts> {
        None
    }

    fn key_at(&self, _: u16) -> Option<u16> {
        None
    }

    fn spawn(&self, _: &str, _: &Environment, _: Option<&str>) -> Result<Started, String> {
        Ok(Started {
            process: 0,
            began: None,
            program: None,
        })
    }

    fn output(&self, command: &str, _: &Environment) -> Result<(Vec<u8>, i32), String> {
        panic!("nothing runs here: {command}")
    }

    fn end_process(&self, process: u32) -> Result<(), String> {
        self.ended.borrow_mut().push(process);
        Ok(())
    }

    fn type_chord(&self, mods: u32, key: Option<u16>) {
        self.typed.borrow_mut().push((mods, key));
    }

    fn move_cursor(&self, x: i32, y: i32) {
        self.desk(|desk| desk.pointer = (x, y));
    }

    fn switch_layout(&self, _: &Layout) -> Result<(), String> {
        Ok(())
    }

    fn tell(&self, line: &str) {
        self.told.borrow_mut().push(line.to_owned());
    }

    fn begin(&self) {}

    fn done(&self, _: u64) {}

    fn claim_input(&self) {}

    fn let_others_take_focus(&self) {
        self.desk(|desk| desk.anyone_may = true);
    }
}
