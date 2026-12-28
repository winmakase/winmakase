//! The Windows taskbar, out of the way while a session lasts.
//!
//! One that only hides by itself is not out of the way: Windows brings it up when the
//! mouse is at the lower edge, and that is where Omarchy's dock is. So Explorer is told
//! that it hides by itself, which frees its place, and then its window is hidden. Explorer
//! shows it again whenever it sees a reason, such as the mouse at the edge, so a thread
//! hears of that and hides it again within a moment. Ctrl+Esc opens Start as before.
//!
//! Explorer's setting outlives every process of ours and a restart. So the one from before
//! is written down first, and a `RunOnce` value stands by for a sign-in that nobody of ours
//! lives to see.
//!
//! We turn off taskbars on other displays before asking Explorer to hide the main one.
//! While monitors come one after another it can have two for one edge. Then it takes the setting back,
//! says so in a box and waits, and until that box is closed no program gets room on the screen.
//! It belongs to a taskbar that nobody sees, so nobody closes it. We do, and set it again.

use std::cell::RefCell;
use std::mem::zeroed;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Shell::{
    ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW, GW_OWNER, GetMessageW, GetWindow,
    GetWindowThreadProcessId, IsWindowVisible, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW,
    PostMessageW, PostThreadMessageW, SWP_ASYNCWINDOWPOS, SWP_HIDEWINDOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, WINEVENT_OUTOFCONTEXT,
    WM_APP, WM_CLOSE, WM_QUIT,
};

use crate::desk;
use crate::record::{Record, TaskbarDisplays};
use crate::registry::{self, RUN_ONCE};
use crate::say::Log;
use crate::settings::Theirs;

const VALUE: &str = "WinmakaseTaskbar";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const ALL_DISPLAYS: &str = "MMTaskbarEnabled";
const SILENT: &str = "whoever has the taskbar's window hangs: it did not answer for 5 s";

/// Explorer's setting: the taskbar hides by itself.
pub const AUTOHIDE: u32 = ABS_AUTOHIDE;

/// What our shell, which passes this on, says of the setting when Explorer keeps it waiting or
/// isn't there. No setting has this bit.
const NOBODY: u32 = 0x4000_0000;

fn heard(said: u32) -> Option<u32> {
    (said & NOBODY == 0).then_some(said)
}

/// Nothing when nobody answers. To a change a zero can still mean that.
fn explorer(message: u32, state: u32) -> Option<u32> {
    if !desk::taskbar_listens() {
        return None;
    }
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        lParam: state as isize,
        // SAFETY: any bytes are a valid one.
        ..unsafe { zeroed() }
    };
    // SAFETY: the data is as long as it says.
    heard(unsafe { SHAppBarMessage(message, &mut data) as u32 })
}

pub fn get_state() -> Option<u32> {
    explorer(ABM_GETSTATE, 0)
}

/// Has Explorer set this, and gives what it says then. To the change itself Explorer says yes.
fn set_and_see(state: u32, ask: impl Fn(u32, u32) -> Option<u32>) -> Result<u32, String> {
    if ask(ABM_SETSTATE, state).ok_or(SILENT)? == 0 {
        return Err("Explorer did not answer".into());
    }
    let now = ask(ABM_GETSTATE, 0).ok_or(SILENT)?;
    if (now ^ state) & AUTOHIDE != 0 {
        return Err("Explorer did not change it".into());
    }
    Ok(now)
}

/// Shows or hides every one of them. Explorer does it when it comes to it, so nobody waits for
/// one that hangs.
pub fn show(wanted: bool) {
    let still = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    let how = if wanted {
        SWP_SHOWWINDOW
    } else {
        SWP_HIDEWINDOW
    };
    for bar in desk::taskbars() {
        // One that can still be seen may have been told to hide a moment ago, so it is told
        // to show in any case. Explorer does one after the other.
        // SAFETY: a stale window makes them fail.
        unsafe {
            if wanted || IsWindowVisible(bar) != 0 {
                SetWindowPos(bar, null_mut(), 0, 0, 0, 0, still | how);
            }
        }
    }
}

/// While there is one, a thread keeps the taskbar away.
pub struct Away {
    thread: Option<JoinHandle<()>>,
    id: u32,
}

impl Away {
    fn begin(log: Log) -> Result<Self, String> {
        let (tell, told) = channel();
        let thread = std::thread::Builder::new()
            .name("taskbar".into())
            .spawn(move || keep_away(&tell, &log))
            .map_err(|error| error.to_string())?;
        let id = told.recv().map_err(|error| error.to_string())?;
        KEEPS_AWAY.store(id, Ordering::SeqCst);
        Ok(Self {
            thread: Some(thread),
            id,
        })
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        KEEPS_AWAY.store(0, Ordering::SeqCst);
        // SAFETY: the thread made its queue before it told its id, and ends at this message.
        unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The thread that keeps it away, while there is one.
static KEEPS_AWAY: AtomicU32 = AtomicU32::new(0);

/// What that thread is told.
const NEW_EXPLORER: u32 = WM_APP;
const OTHER_SCREENS: u32 = WM_APP + 1;
const BOX_SHOWN: u32 = WM_APP + 2;
const BOX_GONE: u32 = WM_APP + 3;

thread_local! {
    /// The boxes that it has asked to close.
    static CLOSING: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// A new Explorer has said that its taskbar is there.
pub fn is_new() {
    tell(NEW_EXPLORER);
}

/// A monitor came, went or changed.
pub fn screens_changed() {
    tell(OTHER_SCREENS);
}

fn tell(what: u32) {
    let thread = KEEPS_AWAY.load(Ordering::SeqCst);
    if thread != 0 {
        // SAFETY: takes no pointers, and fails when the thread has just ended.
        unsafe { PostThreadMessageW(thread, what, 0, 0) };
    }
}

/// Closes the box in which Explorer says that it has taken the setting back; there can be two. Its
/// words are in the user's language, so it is told by what it is and by that setting.
fn close_boxes(log: &Log) {
    let mut open = desk::taskbar_boxes();
    open.retain(|one| CLOSING.with_borrow(|closing| !closing.contains(one)));
    if open.is_empty() || get_state().is_none_or(|state| state & AUTOHIDE != 0) {
        return;
    }
    for one in open {
        CLOSING.with_borrow_mut(|closing| closing.push(one));
        // SAFETY: takes no pointers, and fails when it is gone.
        unsafe { PostMessageW(one, WM_CLOSE, 0, 0) };
        log.say("Explorer waited for an answer in a box of its hidden taskbar, and programs can get no room on the screen meanwhile: closed");
    }
}

/// Hides it at once when Explorer shows it, also the one of a new monitor. A new Explorer has
/// a new one, and says so to every window: then this goes round once. One that comes after a
/// crash has the user's setting, and would keep room for a taskbar that nobody sees.
fn keep_away(tell: &Sender<u32>, log: &Log) {
    let mut hook: (u32, HWINEVENTHOOK) = (0, null_mut());
    // Asking once more and once more would only bring box after box, where another program has the
    // edge. So it is once for each change of the monitors.
    let (mut set_again, mut gave_up) = (false, false);
    // SAFETY: the message is written before it is read, and the hook belongs to this thread,
    // which gives it back.
    unsafe {
        let mut message: MSG = zeroed();
        PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
        message.message = NEW_EXPLORER;
        let _ = tell.send(GetCurrentThreadId());
        loop {
            match message.message {
                BOX_SHOWN => close_boxes(log),
                BOX_GONE if !set_again => {
                    set_again = true;
                    self::explorer(ABM_SETSTATE, AUTOHIDE);
                }
                BOX_GONE if !gave_up => {
                    gave_up = true;
                    log.say("the Windows taskbar keeps its room for now: something else hides at the same edge");
                }
                BOX_GONE => {}
                OTHER_SCREENS if gave_up => {
                    gave_up = false;
                    self::explorer(ABM_SETSTATE, AUTOHIDE);
                }
                OTHER_SCREENS => set_again = false,
                _ => {
                    show(false);
                    let mut explorer = 0;
                    if let Some(bar) = desk::taskbars().first() {
                        GetWindowThreadProcessId(*bar, &mut explorer);
                    }
                    if explorer != 0 && explorer != hook.0 {
                        UnhookWinEvent(hook.1);
                        let (from, to) = (EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW);
                        let how = WINEVENT_OUTOFCONTEXT;
                        let new =
                            SetWinEventHook(from, to, null_mut(), Some(heard_of), explorer, 0, how);
                        hook = (explorer, new);
                        (set_again, gave_up) = (false, false);
                        self::explorer(ABM_SETSTATE, AUTOHIDE);
                        // One may be open since before.
                        close_boxes(log);
                    }
                }
            }
            // The hook is called in here. Zero is the message to end, and below is an error.
            if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
                break;
            }
        }
        UnhookWinEvent(hook.1);
    }
}

unsafe extern "system" fn heard_of(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if object != OBJID_WINDOW || child != 0 {
        return;
    }
    if event == EVENT_OBJECT_DESTROY {
        let last = CLOSING.with_borrow_mut(|closing| {
            let before = closing.len();
            closing.retain(|one| *one != window);
            before != 0 && closing.is_empty()
        });
        if last {
            tell(BOX_GONE);
        }
        return;
    }
    let bars = desk::taskbars();
    if bars.contains(&window) {
        show(false);
    // SAFETY: a stale window has no owner.
    } else if bars.contains(&unsafe { GetWindow(window, GW_OWNER) }) {
        tell(BOX_SHOWN);
    }
}

/// What puts everything back that Windows itself remembers.
pub fn put_back_line(app: &Path) -> String {
    format!(
        "\"{}\" put-back",
        app.join("winmakase-session.exe").display()
    )
}

/// Has Windows put it back at the next sign-in, should nobody have done that by then.
pub fn leave_word(app: &Path) -> Result<(), String> {
    registry::set(RUN_ONCE, VALUE, &put_back_line(app))
}

fn displays() -> Result<TaskbarDisplays, String> {
    Ok(match registry::read_number(ADVANCED, ALL_DISPLAYS)? {
        None => TaskbarDisplays::Absent,
        Some(value) => TaskbarDisplays::Dword(value),
    })
}

fn set_displays(wanted: TaskbarDisplays) -> Result<(), String> {
    if displays()? == wanted {
        return Ok(());
    }
    match wanted {
        TaskbarDisplays::Absent => registry::remove(ADVANCED, ALL_DISPLAYS),
        TaskbarDisplays::Dword(value) => registry::set_number(ADVANCED, ALL_DISPLAYS, value)?,
    }
    if displays()? != wanted {
        return Err("could not change Show my taskbar on all displays".into());
    }
    desk::announce_taskbars();
    Ok(())
}

/// Save both choices and arrange recovery before changing either, even with one screen.
fn remember(record: &mut Record, before: u32, all: TaskbarDisplays) -> Result<(), String> {
    if record.taskbar.is_some() {
        return Err("the last session has not given the Windows taskbar back".into());
    }
    record.taskbar = Some(before);
    record.taskbar_displays = Some(all);
    record.taskbar_found = Some(before);
    record.taskbar_left = None;
    Ok(())
}

pub fn hide(record: &mut Record, file: &Path, app: &Path, log: &Log) -> Result<Away, String> {
    remember(record, get_state().ok_or(SILENT)?, displays()?)?;
    record.save(file)?;
    leave_word(app)?;
    set_displays(TaskbarDisplays::Dword(0))?;
    if !crate::session::within(3, || !desk::has_secondary_taskbars()) {
        return Err("Explorer still has taskbars on other displays".into());
    }
    log.say("Show my taskbar on all displays is off while the Windows taskbar is hidden");
    Away::begin(log.clone())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Back {
    WasNotOurs,
    WasThere,
    IsNow,
}

/// Asked first, as Explorer works out every edge anew when it is told.
fn see_or_set(before: u32, ask: impl Fn(u32, u32) -> Option<u32>) -> Result<(Back, u32), String> {
    let now = ask(ABM_GETSTATE, 0).ok_or(SILENT)?;
    if (now ^ before) & AUTOHIDE == 0 {
        return Ok((Back::WasThere, now));
    }
    Ok((Back::IsNow, set_and_see(before, ask)?))
}

fn restore(
    record: &Record,
    auto_hide: impl FnOnce(u32) -> Result<(Back, u32), String>,
    all_displays: impl FnOnce(TaskbarDisplays) -> Result<(), String>,
) -> Result<(Back, u32), String> {
    let Some(before) = record.taskbar else {
        return Ok((Back::WasNotOurs, 0));
    };
    // Don't bring back extra taskbars while Explorer still auto-hides on our behalf.
    let back = auto_hide(before)?;
    if let Some(all) = record.taskbar_displays {
        all_displays(all)?;
    }
    Ok(back)
}

fn give_back(record: &Record) -> Result<(Back, u32), String> {
    restore(
        record,
        |before| {
            if desk::taskbars().is_empty() {
                return Err("Explorer isn't there".into());
            }
            see_or_set(before, explorer)
        },
        set_displays,
    )
}

/// While our shell still runs, which the word goes through. One that hangs keeps it, so beside
/// that this has to wait. The record and the `RunOnce` value stay until `put_back` has heard from
/// Explorer itself.
pub fn put_back_early(record: &Record) -> Result<Back, String> {
    give_back(record).map(|(back, _)| back)
}

/// Puts Explorer's setting back as it was, if the record says that we changed it. As long as
/// Explorer hasn't said so, the record and the `RunOnce` value stay for whoever tries next.
pub fn put_back(record: &mut Record, file: &Path, log: &Log) -> Result<Back, String> {
    let (back, now) = give_back(record)?;
    if back != Back::WasNotOurs {
        let before = record.taskbar.take();
        let all = record.taskbar_displays.take();
        record.taskbar_left = Some(now);
        if let Err(why) = record.save(file) {
            record.taskbar = before;
            record.taskbar_displays = all;
            record.taskbar_left = None;
            return Err(why);
        }
        registry::remove(RUN_ONCE, VALUE);
        if all.is_some() {
            log.say("Show my taskbar on all displays is as it was");
        }
    }
    Ok(back)
}

/// How many taskbars Explorer has, one on each monitor as a rule, and how many can be seen.
pub fn count() -> (usize, usize) {
    let all = desk::taskbars();
    // SAFETY: takes any handle.
    let seen = all
        .iter()
        .filter(|bar| unsafe { IsWindowVisible(**bar) } != 0);
    (all.len(), seen.count())
}

/// Explorer's setting in words.
pub fn say_state(state: u32) -> &'static str {
    if state & AUTOHIDE == 0 {
        "always there"
    } else {
        "hides by itself"
    }
}

/// What to tell somebody whose taskbar would come up in front of Omarchy's dock.
pub fn covers_the_dock(settings: Theirs) -> Option<&'static str> {
    let by_us = registry::text(RUN_ONCE, VALUE).is_some();
    let hides = || get_state().is_some_and(|state| state & AUTOHIDE != 0);
    (settings == Theirs::Leave && !by_us && hides()).then_some(
        "your Windows taskbar hides by itself, and comes up where Omarchy's dock is. Have it always there, in Windows' settings, or let Winmakase hide it: winmakase taskbar hide",
    )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Windows' own: the setting, and yes to a change of it.
    fn explorer(setting: &Cell<u32>, message: u32, state: u32) -> Option<u32> {
        if message == ABM_SETSTATE {
            setting.set(state);
            return Some(1);
        }
        Some(setting.get())
    }

    #[test]
    fn a_new_keeper_recovers_both_choices_before_it_can_take_them_again() {
        use TaskbarDisplays::{Absent, Dword};
        for all in [Absent, Dword(0), Dword(1)] {
            let mut first = Record::default();
            remember(&mut first, 0, all).unwrap();
            // Kill the keeper. The new one has only what survived on disk.
            let saved = serde_json::to_vec(&first).unwrap();
            let mut next: Record = serde_json::from_slice(&saved).unwrap();
            assert!(remember(&mut next, AUTOHIDE, Dword(0)).is_err());
            let hidden = Cell::new(AUTOHIDE);
            let restored = Cell::new(None);
            let put_back = |setting| {
                assert_eq!(hidden.get(), 0);
                restored.set(Some(setting));
                Ok(())
            };
            // A silent Explorer must not get its secondary taskbars back first.
            assert!(restore(&next, |_| Err("busy".into()), put_back).is_err());
            assert_eq!(restored.get(), None);
            restore(
                &next,
                |before| see_or_set(before, |m, s| explorer(&hidden, m, s)),
                put_back,
            )
            .unwrap();
            assert_eq!(restored.get(), Some(all));
        }
    }

    #[test]
    fn leave_and_records_from_before_we_took_the_setting_never_write_it() {
        let leave = Record::default();
        let never = |_| panic!("no setting to give back");
        assert_eq!(
            restore(&leave, |_| panic!("leave"), never),
            Ok((Back::WasNotOurs, 0))
        );
        let old: Record = serde_json::from_str(r#"{"taskbar":1}"#).unwrap();
        assert_eq!(
            restore(&old, |state| Ok((Back::IsNow, state)), never),
            Ok((Back::IsNow, 1))
        );
    }

    #[test]
    fn the_taskbar_counts_as_back_only_when_explorer_has_said_so() {
        let hides = Cell::new(AUTOHIDE);
        let always_there = 0;
        let back = set_and_see(always_there, |message, state| {
            explorer(&hides, message, state)
        });
        assert_eq!((back, hides.get()), (Ok(always_there), always_there));

        // Our shell hangs, or Explorer does with nobody in front of it.
        assert!(set_and_see(always_there, |_, _| None).is_err());
        // Explorer hangs behind our shell, which passes everything on and says zero to a change
        // when nothing comes back.
        assert!(set_and_see(always_there, |_, _| Some(0)).is_err());
        // It has said yes to the change, and hangs when it is asked what it has now.
        let hangs_then = |message, _| heard(if message == ABM_SETSTATE { 1 } else { NOBODY });
        assert!(set_and_see(always_there, hangs_then).is_err());
        assert!(see_or_set(always_there, hangs_then).is_err());
    }

    #[test]
    fn explorer_is_told_only_when_it_has_something_else() {
        let setting = Cell::new(0);
        let told = Cell::new(0);
        let ask = |message, state| {
            told.set(told.get() + u32::from(message == ABM_SETSTATE));
            explorer(&setting, message, state)
        };
        assert_eq!(see_or_set(0, ask), Ok((Back::WasThere, 0)));
        assert_eq!(told.get(), 0);
        setting.set(AUTOHIDE);
        assert_eq!(see_or_set(0, ask), Ok((Back::IsNow, 0)));
        assert_eq!((told.get(), setting.get()), (1, 0));
    }
}
