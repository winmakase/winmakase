//! Windows, as the [`Machine`] the stand-in's logic runs on.

use crate::pipes::Listeners;
use crate::{exec, hook, layouts, native};
use std::cell::RefCell;
use std::time::Duration;
use winmakase_hypr_core::exec::Environment;
use winmakase_hypr_core::layouts::{Layout, Layouts};
use winmakase_hypr_core::machine::{Machine, Started};
use winmakase_hypr_core::origin::Listing;

#[derive(Default)]
pub struct Windows {
    /// Everyone who listens to the events.
    pub listeners: Listeners,
    /// For the list of processes, kept from one time to the next.
    room: RefCell<Vec<u64>>,
}

impl Machine for Windows {
    fn processes(&self) -> Listing {
        native::processes(&mut self.room.borrow_mut())
    }

    fn began(&self, process: u32) -> Option<u64> {
        native::began(process)
    }

    fn tabs(&self, terminal: u64) -> Vec<u32> {
        native::in_tabs(terminal)
    }

    fn window_class(&self, window: u64) -> String {
        native::window_class(window)
    }

    fn program_and_class(&self, window: u64) -> String {
        native::program_and_class(window)
    }

    fn idle(&self) -> Duration {
        native::idle()
    }

    fn cursor(&self) -> (i32, i32) {
        native::cursor()
    }

    fn layouts(&self) -> Option<Layouts> {
        layouts::look()
    }

    fn key_at(&self, scan: u16) -> Option<u16> {
        hook::key_at(scan)
    }

    fn spawn(
        &self,
        command: &str,
        environment: &Environment,
        token: Option<&str>,
    ) -> Result<Started, String> {
        let program = exec::spawn(command, environment, token)?;
        Ok(Started {
            process: program.id(),
            began: native::began_of(&program),
            program: Some(program),
        })
    }

    fn output(&self, command: &str, environment: &Environment) -> Result<(Vec<u8>, i32), String> {
        exec::output(command, environment)
    }

    fn end_process(&self, process: u32) -> Result<(), String> {
        native::end_process(process)
    }

    fn type_chord(&self, mods: u32, key: Option<u16>) {
        hook::type_chord(mods, key);
    }

    fn move_cursor(&self, x: i32, y: i32) {
        noren_win::put_pointer(x, y);
    }

    fn switch_layout(&self, layout: &Layout) -> Result<(), String> {
        layouts::switch_to(layout)
    }

    fn tell(&self, line: &str) {
        self.listeners.send(line);
    }

    fn begin(&self) {
        hook::begin();
    }

    fn done(&self, ticket: u64) {
        hook::done(ticket);
    }

    fn claim_input(&self) {
        hook::claim_input();
    }

    fn let_others_take_focus(&self) {
        native::let_others_take_focus();
    }
}
