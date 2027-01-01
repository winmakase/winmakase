//! The keeper, and the few things that run with nobody at a terminal.

#![windows_subsystem = "windows"]

use std::time::Duration;

use winmakase_session::banners::Back;
use winmakase_session::command::{self, WITHOUT_PLUGINS};
use winmakase_session::keeper::{self, From};
use winmakase_session::place::Place;
use winmakase_session::record::{Record, lock};
use winmakase_session::say::Log;
use winmakase_session::session::{GONE, LET_GO, NEW_BAR, Session};
use winmakase_session::{banners, desk, message, taskbar};

fn main() {
    desk::see_real_pixels();
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let code = match words[..] {
        ["keep"] => keeper::keep(From::Terminal, false),
        ["keep", WITHOUT_PLUGINS] => keeper::keep(From::Terminal, true),
        ["open"] => keeper::keep(From::StartMenu, false),
        ["sign-in"] => keeper::keep(From::SignIn, false),
        // "Stop Winmakase" in the Start menu.
        ["stop"] => command::stop_unseen("the Start menu"),
        [GONE] => command::keeper_gone(),
        [LET_GO] => command::let_go(),
        [NEW_BAR] => new_bar(),
        ["put-back"] => put_back().map_or(1, |()| 0),
        _ => {
            message::show(
                "This program belongs to Winmakase and does its work by itself. The one to use is winmakase, in a terminal.",
                None,
            );
            message::wait();
            2
        }
    };
    std::process::exit(code);
}

/// `omarchy restart shell` starts this and reads the exit code. It has a terminal, or whoever
/// asked it to, so nothing is shown here.
fn new_bar() -> i32 {
    match command::restart_bar() {
        Ok(true) => 0,
        Ok(false) => 3,
        Err(why) => {
            eprintln!("{why}");
            1
        }
    }
}

/// At the first sign-in after a session that hid the taskbar or Windows' own banners and never came
/// to put them back.
fn put_back() -> Result<(), String> {
    let place = Place::here()?;
    let file = Session::file(&place);
    // Windows may run this before its taskbar is there, and runs it only once.
    desk::await_explorer(Duration::from_secs(60));
    let held = lock(&Session::lock_file(&place), Duration::from_secs(5));
    let Some(mut record) = Record::read(&file)? else {
        return Ok(());
    };
    let alive = record.keeper.as_ref().is_some_and(|keeper| keeper.alive());
    let quiet = banners::file(&place);
    if held.is_none() || alive {
        // A session began before Windows came to this, so its own words are what was used up.
        if quiet.exists() {
            banners::leave_word(&place.app)?;
        }
        if held.is_none() || record.taskbar.is_some() {
            taskbar::leave_word(&place.app)?;
        }
        return Ok(());
    }
    let log = Log::new(place.log(), false);
    match taskbar::put_back(&mut record, &file, &log) {
        Ok(taskbar::Back::WasNotOurs) => {}
        Ok(_) => log.say("the Windows taskbar is as it was, after a session that was cut off"),
        Err(why) => {
            log.say(format!(
                "the Windows taskbar has to wait for the next start or sign-in: {why}"
            ));
            taskbar::leave_word(&place.app)?;
        }
    }
    if banners::give_back(&quiet, &log, banners::When::Recovering)? == Back::AsItWas {
        log.say("Windows shows its notification banners again, after a session that was cut off");
    }
    Ok(())
}
