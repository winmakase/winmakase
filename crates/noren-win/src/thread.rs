//! The thread that has the reconciler, the desk, the event hooks and Noren's windows. It
//! sleeps until something happens. What is wanted is in a [`Mind`], which others reach
//! without it.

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
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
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

pub struct Options {
    /// Whose windows are managed.
    pub whose: Whose,
    pub look: Look,
    /// Which of the monitors that are there to use.
    pub monitors: Choose,
    pub sink: Option<Box<dyn Sink + Send>>,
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
struct Bell(OwnedHandle);

impl Bell {
    fn new() -> io::Result<Self> {
        // SAFETY: no name and no attributes. The handle is ours alone.
        unsafe {
            let event = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
            if event.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(OwnedHandle::from_raw_handle(event)))
        }
    }

    fn ring(&self) {
        // SAFETY: the handle is open.
        unsafe { SetEvent(self.0.as_raw_handle()) };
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

    /// Has the mind know who is in front, as Windows does not always tell. One call, and nobody
    /// waits. True when it was news.
    fn see_front(&self) -> bool {
        let up = |old: u64| sys::is_visible(old as Hwnd) && !sys::is_minimized(old as Hwnd);
        let front = sys::foreground();
        let front = std::iter::once(front).chain(sys::owners(front));
        let front: Vec<u64> = front.map(|hwnd| hwnd as u64).collect();
        self.mind.front(millis(), &front, up)
    }

    /// The same, before something is asked of it.
    pub fn notice(&self) -> bool {
        let news = self.see_front();
        if news || self.mind.unclear() {
            self.line.step();
        }
        news
    }

    /// The same for what depends on whether that window is to stay in front: when it was news, the
    /// desk has looked by the time this comes back. False when it took too long, as when Windows
    /// keeps Noren waiting.
    pub fn look(&self) -> bool {
        if !self.see_front() && !self.mind.unclear() {
            return true;
        }
        let (reply, done) = channel();
        self.line.send(Request::Look(reply));
        let patience = Duration::from_millis(PATIENCE);
        done.recv_timeout(patience) != Err(RecvTimeoutError::Timeout)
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
            sink,
        } = options;
        let mut noren = Noren::new(WinDesk::new(whose.clone(), look));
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
        let now = millis();
        noren.monitors(now, now, set.clone());
        let mut settling = Settling::new(set);
        let mut screen = outline();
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
            take_messages(&mut noren);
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
                        noren.sum_up(millis());
                        return Outcome {
                            counts: noren.desk().counts(),
                            opened: noren.desk().opened(),
                        };
                    }
                }
            }
            let now = millis();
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
            let mut there: Vec<Rect> = Vec::new();
            if heard != Heard::Nothing || settling.due().is_some_and(|due| now >= due) {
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
                noren.settled(now, settled);
                due = Some(now);
            } else if !there.is_empty() && noren.core().shaken() && !noren.core().lets_one() {
                noren.desk_mut().cover(there.into_iter());
            }
            let (in_hand, shaken) = {
                let core = noren.core();
                (core.in_hand(), core.shaken())
            };
            let carries = in_hand.is_some();
            mouse.hear(!shaken, noren.desk().holds());
            // A window has its next place once it has moved for the last. One that hangs doesn't move, and
            // gets the place where he lets go of it.
            let busy = in_hand.is_some_and(|win| !noren.desk().takes(win));
            let moved = mouse.due(carries).filter(|_| !busy);
            if moved.is_some_and(|due| now >= due) {
                if noren.desk().front_changed() {
                    // It may be a menu that has just opened, and that keeps the keyboard.
                    hooks::tell();
                } else if (mouse.counts(now) || carries)
                    && noren.pointer_at(now, Some(mouse.since()))
                {
                    due = Some(now);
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
            self.sleep(next.map(|next| next.saturating_sub(now)), shell.as_ref());
        }
    }

    /// Until a message, a request, the end of the shell, or the time is up.
    fn sleep(&self, time: Option<Millis>, shell: Option<&Shell>) {
        let time = time.map_or(INFINITE, |time| time.clamp(1, 1 << 30) as u32);
        let bell = self.bell.0.as_raw_handle();
        let both = [
            bell,
            shell.map_or(bell, |shell| shell.handle.as_raw_handle()),
        ];
        let count = 1 + u32::from(shell.is_some());
        // SAFETY: so many open handles. Messages that came before the call end it too.
        unsafe {
            MsgWaitForMultipleObjectsEx(
                count,
                both.as_ptr(),
                time,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
    }
}

/// Takes all messages there are. Events and answers come in on the way.
fn take_messages(noren: &mut Noren<WinDesk>) {
    let mut message = MSG::default();
    // SAFETY: the messages are for windows and hooks of this thread.
    unsafe {
        while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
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
