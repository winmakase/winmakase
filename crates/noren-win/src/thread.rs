//! The thread that has the reconciler, the desk, the event hooks and Noren's windows. It
//! sleeps until something happens. What is wanted is in a [`Mind`], which others reach
//! without it.

use crate::Cold;
use crate::desk::{Counts, WinDesk};
use crate::hooks::{self, Hooks};
use crate::monitors::{monitors, outline};
use crate::mouse::Mouse;
use crate::ours::{self, Look};
use crate::programs::Whose;
use crate::sys::{self, Hwnd, millis};
use noren_core::{
    Ask, Desk as _, Heard, Held, Millis, Mind, MonitorSeen, Nonsense, Noren, PATIENCE, Press, Rect,
    Settling, Sink, View, WinId,
};
use std::collections::BTreeMap;
use std::io;
use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::Ime::ImmDisableIME;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, TranslateMessage, WM_HOTKEY,
};

type Choose = Box<dyn FnMut(Vec<MonitorSeen>) -> Vec<MonitorSeen> + Send>;
pub type FirstRoom = Box<dyn Fn(&MonitorSeen) -> Option<(Rect, Rect)> + Send>;
pub type HomeRoom = Box<dyn Fn(&MonitorSeen) -> Option<Rect> + Send>;

pub struct Options {
    /// Whose windows are managed.
    pub whose: Whose,
    pub look: Look,
    /// Which of the monitors that are there to use.
    pub monitors: Choose,
    pub room: Option<(FirstRoom, OwnedHandle)>,
    /// What a monitor leaves for windows once Windows has its taskbar back.
    pub home: Option<HomeRoom>,
    pub stop: Option<OwnedHandle>,
    pub sink: Option<Box<dyn Sink + Send>>,
    /// Once, before the first look.
    pub cold: Option<fn(Cold)>,
}

/// The desktop, and the real window behind each number.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub view: View,
    pub handles: BTreeMap<WinId, Hwnd>,
}

/// What is left when it has stopped.
pub struct Outcome {
    pub counts: Counts,
    /// The programs opened for their name and level, with how many there were of each.
    pub opened: BTreeMap<Arc<str>, u64>,
}

enum Request {
    /// The mind has changed.
    Step,
    Counts(Sender<Counts>),
    /// Look, and say when that is done.
    Look(Sender<()>),
    Screen,
    Stop,
}

/// Wakes the thread.
struct Bell {
    event: OwnedHandle,
    motion: Motion,
}

/// One writer, the mouse hook. The low bit says there is a move to take.
#[derive(Default)]
struct Motion {
    press: AtomicU64,
    point: AtomicU64,
}

impl Motion {
    fn put(&self, button: u64, at: Option<(i32, i32)>) -> bool {
        let Some((x, y)) = at else {
            self.press.store(0, SeqCst);
            return false;
        };
        self.point
            .store((x as u64) << 32 | u64::from(y as u32), SeqCst);
        self.press.swap(button * 2 + 1, SeqCst) != button * 2 + 1
    }

    fn pending(&self, button: u64) -> bool {
        self.press.load(SeqCst) == button * 2 + 1
    }

    fn take(&self, button: u64) -> Option<(i32, i32)> {
        // Claim only our own wake. From here on the next move will ring again.
        self.press
            .compare_exchange(button * 2 + 1, button * 2, SeqCst, SeqCst)
            .ok()?;
        let point = self.point.load(SeqCst);
        (self.press.load(SeqCst) == button * 2).then_some(((point >> 32) as i32, point as i32))
    }
}

impl Bell {
    fn new() -> io::Result<Self> {
        // SAFETY: no name and no attributes. The handle is ours alone.
        unsafe {
            let event = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
            if event.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                event: OwnedHandle::from_raw_handle(event),
                motion: Motion::default(),
            })
        }
    }

    fn ring(&self) {
        // SAFETY: the handle is open.
        unsafe { SetEvent(self.event.as_raw_handle()) };
    }
}

/// Reaches Noren's thread, from any other.
#[derive(Clone)]
pub struct Line {
    requests: Sender<Request>,
    bell: Arc<Bell>,
    thread: Arc<OwnedHandle>,
}

impl Line {
    /// From the hook. Forget the last point at both ends of the press.
    pub fn moved(&self, button: u64, at: Option<(i32, i32)>) {
        if self.bell.motion.put(button, at) {
            self.bell.ring();
        }
    }

    /// False when the thread has ended.
    fn send(&self, request: Request) -> bool {
        let there = self.requests.send(request).is_ok();
        self.bell.ring();
        there
    }

    /// Has it carry out what the mind now wants.
    pub fn step(&self) {
        self.send(Request::Step);
    }

    /// Ends the thread, which gives the windows their edges back and takes Noren's own away.
    /// Comes back when it has.
    pub fn end(&self) {
        self.send(Request::Stop);
        // SAFETY: the handle is open for as long as we are.
        unsafe { WaitForSingleObject(self.thread.as_raw_handle(), INFINITE) };
    }
}

/// Noren, running. Dropping it stops the thread and takes Noren's windows away.
pub struct Handle {
    mind: Mind,
    line: Line,
    thread: Option<JoinHandle<Outcome>>,
}

impl Handle {
    /// Comes back after the first look. `pulse` is called on Noren's thread whenever the
    /// desktop is not what [`Mind::view`] last gave, and must not ask anything itself.
    pub fn start(options: Options, pulse: Box<dyn Fn() + Send>) -> io::Result<Self> {
        let (requests, inbox) = channel();
        let bell = Arc::new(Bell::new()?);
        let (ready, first_look) = channel();
        let room = Room {
            inbox,
            bell: bell.clone(),
            pulse,
        };
        let thread = std::thread::Builder::new()
            .name("noren".into())
            .spawn(move || room.run(options, &ready))?;
        let mind = first_look
            .recv()
            .map_err(|_| io::Error::other("Noren's thread did not start"))?;
        Ok(Self {
            mind,
            line: Line {
                requests,
                bell,
                thread: Arc::new(thread.as_handle().try_clone_to_owned()?),
            },
            thread: Some(thread),
        })
    }

    /// What is wanted. Whoever changes it says so with [`Line::step`].
    pub fn mind(&self) -> &Mind {
        &self.mind
    }

    pub fn line(&self) -> &Line {
        &self.line
    }

    /// Whether the thread is still there. It ends by itself only through a fault of ours.
    pub fn is_there(&self) -> bool {
        !self.mind.has_ended()
    }

    /// Changes what is wanted, and waits neither for the thread nor for Windows.
    pub fn ask(&self, press: Option<Press>, held: Option<Held>, ask: Ask) -> Result<(), Nonsense> {
        self.mind.ask(millis(), press, held, ask)?;
        self.line.step();
        Ok(())
    }

    /// Tell the mind who is in front. Return that same window and its owners.
    pub fn notice(&self) -> Vec<u64> {
        let up = |old: u64| sys::is_visible(old as Hwnd) && !sys::is_minimized(old as Hwnd);
        let front = sys::foreground();
        let front = std::iter::once(front).chain(sys::owners(front));
        let front: Vec<u64> = front.map(|hwnd| hwnd as u64).collect();
        if self.mind.front(millis(), &front, up) || self.mind.unclear() {
            self.line.step();
        }
        front
    }

    /// Wait for the desk when the foreground alone could not settle who has the keyboard.
    pub fn look(&self) -> bool {
        let (reply, done) = channel();
        self.line.send(Request::Look(reply));
        let patience = Duration::from_millis(PATIENCE);
        done.recv_timeout(patience).is_ok()
    }

    pub fn shown(&self) -> Shown {
        let view = self.mind.view();
        let windows = view.windows.iter();
        let handles = windows.map(|w| (w.win, w.handle as Hwnd)).collect();
        Shown { view, handles }
    }

    /// Waits for the thread.
    pub fn counts(&self) -> Counts {
        let (reply, answer) = channel();
        self.line.send(Request::Counts(reply));
        answer.recv().expect("Noren's thread is there")
    }

    /// Reads the monitors again, as after a change of them.
    pub fn read_monitors(&self) {
        self.line.send(Request::Screen);
    }

    pub fn stop(mut self) -> Outcome {
        self.line.send(Request::Stop);
        let thread = self.thread.take().expect("stopped once");
        thread.join().expect("Noren's thread ends well")
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.line.send(Request::Stop);
            let _ = thread.join();
        }
    }
}

/// The program that draws the shell, to hear its end.
struct Shell {
    process: u32,
    handle: OwnedHandle,
}

impl Shell {
    /// None when Windows does not let us wait for it.
    fn of(process: u32) -> Option<Self> {
        // SAFETY: the handle is ours alone, and lets us wait and nothing else.
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, process);
            (!handle.is_null()).then(|| Self {
                process,
                handle: OwnedHandle::from_raw_handle(handle),
            })
        }
    }

    fn has_ended(&self) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) == WAIT_OBJECT_0 }
    }
}

/// Goes with the thread, whether it was told to end or broke down.
struct Last<'a> {
    mind: Mind,
    pulse: &'a (dyn Fn() + Send),
}

impl Drop for Last<'_> {
    fn drop(&mut self) {
        self.mind.end();
        if std::thread::panicking() {
            // Or the stand-in would not know before it wants something.
            (self.pulse)();
        }
    }
}

struct Room {
    inbox: Receiver<Request>,
    bell: Arc<Bell>,
    pulse: Box<dyn Fn() + Send>,
}

impl Room {
    fn run(self, options: Options, ready: &Sender<Mind>) -> Outcome {
        // SAFETY: a constant. From here on this thread is told real pixels.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // Nobody writes in our windows. Without this the first empty workspace waits
        // for Windows to load the input method: 50 ms, and 750 when it is not in memory.
        // SAFETY: 0 is this thread, which has no window yet.
        unsafe { ImmDisableIME(0) };
        let Options {
            whose,
            look,
            monitors: mut choose,
            room,
            home,
            stop,
            sink,
            cold,
        } = options;
        let mut noren = Noren::new(WinDesk::new(whose.clone(), look));
        noren.desk_mut().stop = stop;
        let _last = Last {
            mind: noren.mind().clone(),
            pulse: &*self.pulse,
        };
        let _hooks = Hooks::new(whose);
        let mut mouse = Mouse::new(noren.desk().ear());
        if let Some(sink) = sink {
            noren.profile_to(sink);
        }
        let set = choose(monitors());
        let mut first = cold.map(|write| (write, Cold::start()));
        let now = millis();
        let mut settling = Settling::new(set.clone());
        let (set, mut rooms) = match room {
            Some((first, event)) => (settling.starting(first), Some(event)),
            None => (set, None),
        };
        noren.monitors(now, now, set);
        let mut screen = match &mut first {
            Some((_, cold)) => cold.outline(),
            None => outline(),
        };
        let mut shell: Option<Shell> = None;
        // Its window that was asked for its program last.
        let mut asked = None;

        // When to step though nothing happens.
        let mut due = Some(now);
        let mut ready = Some(ready);
        let mut looks: Vec<Sender<()>> = Vec::new();
        loop {
            let mut heard = Heard::Nothing;
            let in_hand = noren.core().in_hand();
            noren.desk().takes_along(in_hand);
            if let Some((_, cold)) = &mut first {
                cold.pump(|cold| {
                    take_messages(&mut noren, |msg| {
                        cold.peek(|| peek(msg).then_some(msg.message))
                    })
                });
            } else {
                take_messages(&mut noren, peek);
            }
            if noren.desk_mut().answered() {
                hooks::tell();
            }
            while let Ok(request) = self.inbox.try_recv() {
                match request {
                    Request::Step => due = Some(0),
                    Request::Look(reply) => {
                        looks.push(reply);
                        due = Some(0);
                    }
                    Request::Counts(reply) => {
                        let _ = reply.send(noren.desk().counts());
                    }
                    Request::Screen => heard = Heard::Screen,
                    Request::Stop => {
                        let now = millis();
                        // Once its taskbar is back, Windows pushes up each window that hangs under
                        // it, and the next of us would take that for the user's own split. So
                        // the tiles are out of its way first, and nobody waits for Explorer.
                        if let Some(set) = home.as_ref().and_then(|home| settling.ending(home)) {
                            noren.desk_mut().stop = None;
                            noren.monitors(now, now, set);
                            noren.step(now);
                        }
                        noren.sum_up(now);
                        return Outcome {
                            counts: noren.desk().counts(),
                            opened: noren.desk().opened(),
                        };
                    }
                }
            }
            let at = sys::micros();
            let now = at / 1000;
            if let Some((write, cold)) = first.take() {
                write(cold.finish(at));
            }
            // Before the step, which may see what came of it.
            if mouse.pressed() {
                noren.pressed(now);
            }
            // Windows' word can come after it has already moved windows.
            let old = std::mem::replace(&mut screen, outline());
            match ours::heard() {
                _ if old != screen => heard = Heard::Screen,
                Heard::Nothing => {}
                new => heard = new,
            }
            if rooms.as_ref().is_some_and(|event| {
                // SAFETY: the event stays open through this check.
                unsafe { WaitForSingleObject(event.as_raw_handle(), 0) == WAIT_OBJECT_0 }
            }) {
                rooms = None;
                settling.rooms_ready();
                if heard == Heard::Nothing {
                    heard = Heard::Devices;
                }
            }
            let mut there: Vec<Rect> = Vec::new();
            if (heard != Heard::Nothing || settling.due().is_some_and(|due| now >= due))
                && !noren.desk().stopping()
            {
                let start = sys::micros();
                let set = choose(monitors());
                let list_us = sys::micros() - start;
                there.extend(set.iter().map(|monitor| monitor.rect));
                if settling.look(now, set, heard) {
                    noren.changing(now).list_us = list_us;
                }
            }
            let ended = shell.take_if(|shell| shell.has_ended());
            let bare = ended.and_then(|_| settling.shell(now, false));
            let without = settling.disable(now, noren.core().disabled()).or(bare);
            if let Some(settled) = without.or_else(|| settling.settled(now)) {
                if !noren.desk().stopping() {
                    noren.settled(now, settled);
                    due = Some(now);
                }
            } else if !there.is_empty() && noren.core().shaken() && !noren.core().lets_one() {
                noren.desk_mut().cover(there.into_iter());
            }
            let (in_hand, button, shaken) = {
                let core = noren.core();
                (core.in_hand(), core.button(), core.shaken())
            };
            let carries = in_hand.is_some();
            mouse.hear(!shaken, noren.desk().holds());
            let motion = &self.bell.motion;
            // Step may just have picked it up after its only move. Without a raw or
            // cursor report, due still needs to know it moved, even at zero pace.
            if button.is_some_and(|button| motion.pending(button)) {
                crate::mouse::moved();
            }
            // A window has its next place once it has moved for the last. One that hangs doesn't move, and
            // gets the place where he lets go of it.
            let busy = in_hand.is_some_and(|win| !noren.desk().takes(win));
            let moved = mouse.due(carries).filter(|_| !busy);
            if moved.is_some_and(|due| now >= due) {
                if noren.desk().front_changed() {
                    // It may be a menu that has just opened, and that keeps the keyboard.
                    hooks::tell();
                } else if mouse.counts(now) || carries {
                    let since = Some(mouse.since());
                    let changed = match button {
                        Some(button) => motion
                            .take(button)
                            .is_some_and(|at| noren.pointer_from(now, since, Some((button, at)))),
                        None => noren.pointer_at(now, since),
                    };
                    if changed {
                        due = Some(now);
                    }
                }
            }
            if hooks::new_paper() {
                noren.desk_mut().paper();
            }
            if noren.desk_mut().hung() {
                due = Some(now);
            }
            // Its windows are all gone while there is no monitor. It is there all the same.
            if let Some(paper) = hooks::paper().filter(|paper| asked != Some(*paper)) {
                asked = Some(paper);
                let (process, _) = sys::belongs_to(paper);
                if process != 0 && shell.as_ref().is_none_or(|shell| shell.process != process) {
                    shell = Shell::of(process);
                    settling.shell(now, shell.is_some());
                }
            }
            if hooks::news() || due.is_some_and(|due| now >= due) {
                let next = noren.step(now);
                due = next.again;
                for reply in looks.drain(..) {
                    let _ = reply.send(());
                }
                if next.pulse {
                    (self.pulse)();
                }
                if let Some(ready) = ready.take() {
                    let _ = ready.send(noren.mind().clone());
                }
                continue;
            }
            // After the step, which knows who is in front.
            if let Some((x, y)) = ours::clicked()
                && noren.click(now, x, y)
            {
                due = Some(now);
                continue;
            }
            let next = due.into_iter().chain(settling.due()).chain(moved);
            let next = next.min();
            let time = next.map(|next| next.saturating_sub(now));
            self.sleep(time, shell.as_ref(), rooms.as_ref());
        }
    }

    /// Until a message, a request, the first rooms, the end of the shell, or the time is up.
    fn sleep(&self, time: Option<Millis>, shell: Option<&Shell>, rooms: Option<&OwnedHandle>) {
        let time = time.map_or(INFINITE, |time| time.clamp(1, 1 << 30) as u32);
        let bell = self.bell.event.as_raw_handle();
        let mut handles = [bell; 3];
        let mut count = 1;
        for handle in rooms.into_iter().chain(shell.map(|s| &s.handle)) {
            handles[count] = handle.as_raw_handle();
            count += 1;
        }
        // SAFETY: so many open handles. Messages that came before the call end it too.
        unsafe {
            MsgWaitForMultipleObjectsEx(
                count as u32,
                handles.as_ptr(),
                time,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
    }
}

fn peek(message: &mut MSG) -> bool {
    // SAFETY: the message is writable and the queue belongs to this thread.
    unsafe { PeekMessageW(message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 }
}

/// Takes all messages there are. Events and answers come in on the way.
fn take_messages(noren: &mut Noren<WinDesk>, mut next: impl FnMut(&mut MSG) -> bool) {
    let mut message = MSG::default();
    // SAFETY: the messages are for windows and hooks of this thread.
    unsafe {
        while next(&mut message) {
            if message.message == WM_HOTKEY {
                noren.key(millis());
                // Windows may have said no again. Then it is time for another key sooner.
                hooks::tell();
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_wake_for_one_press_leaves_the_next_ones_only_move() {
        let motion = Motion::default();
        assert!(motion.put(1, Some((30, 40))));
        assert!(!motion.put(1, Some((50, 60))));
        motion.put(1, None);
        assert!(motion.put(2, Some((-1917, 641))));
        assert_eq!(motion.take(1), None);
        assert!(motion.pending(2));
        assert_eq!(motion.take(2), Some((-1917, 641)));
        assert_eq!(motion.take(2), None);
    }

    #[test]
    fn one_that_breaks_down_says_so_and_its_mind_has_ended() {
        let (told, pulses) = channel();
        let mind = Mind::default();
        let its = mind.clone();
        let thread = std::thread::spawn(move || {
            let mind = its.clone();
            let tell = move || told.send(its.has_ended()).unwrap();
            let _last = Last { mind, pulse: &tell };
            panic!("a fault of ours, meant");
        });
        assert!(thread.join().is_err());
        assert!(mind.has_ended());
        // Whoever looks because of it has to find that out.
        assert_eq!(pulses.recv(), Ok(true));
    }

    fn line(requests: Sender<Request>, thread: &JoinHandle<()>) -> Line {
        Line {
            requests,
            bell: Arc::new(Bell::new().unwrap()),
            thread: Arc::new(thread.as_handle().try_clone_to_owned().unwrap()),
        }
    }

    /// The stand-in lets go of it then, as it does of one that runs.
    #[test]
    fn one_that_has_broken_down_can_be_told_to_end() {
        let (requests, inbox) = channel();
        let thread = std::thread::spawn(move || {
            let _inbox = inbox;
            panic!("a fault of ours, meant");
        });
        let line = line(requests, &thread);
        assert!(thread.join().is_err());
        line.end();
    }

    /// Its windows and hooks go after it has heard its last request.
    #[test]
    fn it_has_ended_when_its_thread_has_and_not_when_it_hears_no_more() {
        let (requests, inbox) = channel();
        let (go, last) = channel::<()>();
        let thread = std::thread::spawn(move || {
            let _ = inbox.recv();
            drop(inbox);
            let _ = last.recv();
        });
        let line = line(requests, &thread);
        let (ended, end) = channel();
        std::thread::spawn(move || {
            line.end();
            ended.send(())
        });
        assert!(end.try_recv().is_err());
        drop(go);
        assert_eq!(end.recv(), Ok(()));
        assert!(thread.is_finished());
    }
}
