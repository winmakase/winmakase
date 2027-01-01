//! The desk on Windows.

use crate::app_id;
use crate::berth;
use crate::edge;
use crate::hooks;
use crate::mouse;
use crate::ours::{Look, Ours};
use crate::permission::{self, Question};
use crate::programs::{Programs, Whose};
use crate::sys::{self, Hwnd, raw};
use crate::window::{Facts, Frame, counts, is_picture, lets_through, stayed_behind};
use noren_core::{
    Berth, Desk, FOCUS_WINDOW, Focus, Foreground, Insisted, Layer, Millis, Odd, Panel, Place, Rect,
    Seen, Sight, Stage, Surface, Title, Toll, Trim, Under, Wallpaper, Who, WinId, Wish,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, HWND, LRESULT, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::WaitForSingleObject;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, RegisterHotKey,
    SendInput, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A program that has not taken a message for this long is not answering, in
/// microseconds. Windows itself takes 5 s to say so, by which time a tiler that had
/// asked twice would have given the window up. Shorter than the reconciler's
/// `PATIENCE`, so that it knows before it asks again. All it decides is that nobody waits for
/// that window until it answers: what was asked of it stands, and is judged from then on.
const LATE: u64 = 60_000;

/// Of the windows nobody said anything about, this many are asked everything at a look
/// that has nothing else to do, each at most once in [`AGAIN`]. Nothing depends on it
/// unless Windows has failed to say something.
///
/// What a look asks of every window is not in question here, and that is nearly all. This finds a
/// title, and a frame that Windows draws otherwise than before in the same place, which has the
/// window lie some pixels off. The second is counted ([`Odd::Untold`]): with none in a week on
/// a desk this can go.
const TURNS: usize = 2;
const AGAIN: u64 = 1_000_000;

/// So many windows at a time have somebody waiting for them in [`put_under`], which is for as
/// long as a program takes to start, or for good if it hangs. The number is a guess, as no
/// run has had windows open out of sight by the dozen. One too many is in view for a moment,
/// and the log says so. [`Counts::most_helpers`] is what there really were.
const HELPERS: usize = 16;

/// The shell's program. A mark for the keyboard counts on its windows alone. Any program can
/// have this name, so that is no wall against one that lies, and nothing here is.
const SHELL: &str = "quickshell";

/// Keys no keyboard has. The first that nobody has yet is a hotkey of the desk's thread: see
/// [`WinDesk::insist`]. The stand-in has 0x97 and 0xE8 for itself.
const SPARE: u16 = 0x98;
const LAST_SPARE: u16 = 0x9F;

/// Marks it when we press it, for the stand-in's hook to tell it from anybody else's. Nobody
/// is to see it come up.
pub const SPARE_MARK: usize = 0x4E4F_524E;

/// What the desk did, for a measurement or a test to look at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub looks: u64,
    pub looks_us: u64,
    pub longest_look_us: u64,
    /// Times Windows refused to change the foreground at the first call, and still
    /// after we had pressed a key of our own.
    pub refused: u64,
    pub refused_twice: u64,
    /// Which key that is. None if others have them all, and then we only ask again.
    pub key: Option<u16>,
    /// Longest that a focus call kept us.
    pub longest_focus_us: u64,
    /// Times Windows was told how to draw the edge of a window, and the longest of them.
    pub trims: u64,
    pub longest_trim_us: u64,
    /// Times it was left on a window where that belongs, and the longest of them.
    pub keeps: u64,
    pub longest_keep_us: u64,
    /// Looks at which some window was not answering.
    pub unanswered: u64,
    /// Times a window was asked everything, which is what takes time at a look.
    pub read: u64,
    /// Programs opened for their name and level, and those of them that turned out not
    /// to be in the job, which is to be none.
    pub opened: u64,
    pub strangers: u64,
    /// The most that ever waited in [`put_under`] after a round of calls.
    pub most_helpers: usize,
}

/// What can be read of a window in no time. While this is as it was, and no event says
/// otherwise, so is the rest. Of a hidden window not even this is read.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Outline {
    outer: Option<Rect>,
    style: u32,
    ex: u32,
    minimized: bool,
    maximized: bool,
}

/// What is remembered of a window from one look to the next.
struct Known {
    win: WinId,
    process: u32,
    thread: u32,
    class: Arc<str>,
    elevated: bool,
    /// Explorer paints the tab strip but leaves its new-tab button black.
    explorer_folder: bool,
    captioned: bool,
    frame: Frame,
    /// It was sent a message at this time, in microseconds, and has not taken it yet.
    asked: Option<u64>,
    /// It opened under our eyes and has never taken one. Its program may still be starting.
    fresh: bool,
    /// How it looked when it was last listed.
    last: Option<Seen>,
    outline: Option<Outline>,
    /// When it was last asked everything, in microseconds.
    read: u64,
    /// It is to be asked everything at the next look.
    stale: bool,
    /// For no other reason than that its turn has come.
    turn: bool,
    /// See [`Seen::frozen`].
    frozen: bool,
    /// Which window of ours it was last put right under. Shared with whoever waits for it in
    /// [`put_under`], so there is somebody as long as there are two holders.
    under: Arc<AtomicIsize>,
    /// Its owner, the owner of that, and so on. What happens to them changes it as well.
    owners: Vec<Hwnd>,
    /// Its program is halfway through something as far as we can tell, and has not answered since.
    /// When it does it is through with all of it. Until then a look counts it as it was:
    /// - It has turned always-on-top on. Some windows come to the top by turning that on and off
    ///   again at once. A look in between would take a hidden one off its workspace, and the next
    ///   would put it on the one that is shown.
    /// - It has taken its frame off and lies where it lay. A film takes the frame off and then fills
    ///   the monitor. In between it can be seen in a few pixels more than its tile has, and a place
    ///   that we ask for then arrives after the program's own and takes the film back.
    halfway: bool,
    /// Where it was last sent.
    sent: Option<Rect>,
    /// Its program moves it along with the mouse, or has made it for that, as when a tab is
    /// torn off. Windows knows only of the moving it does itself.
    held: bool,
}

thread_local! {
    /// Windows that took the message they were sent.
    static ANSWERED: RefCell<Vec<WinId>> = const { RefCell::new(Vec::new()) };
}

pub struct WinDesk {
    pub(crate) stop: Option<OwnedHandle>,
    programs: Programs,
    question: Option<Question>,
    windows: HashMap<Hwnd, Known>,
    /// What was in front at the last look.
    front: Hwnd,
    /// The program that had the mouse then, if a button was down.
    hand: Option<u32>,
    handles: BTreeMap<WinId, Hwnd>,
    last: u32,
    ours: Ours,
    counts: Counts,
    names: berth::Names,
    /// When a key of ours was last pressed, in microseconds.
    pressed: u64,
    /// A window of those we knew that was hidden while it was in front.
    closing: Hwnd,
    unseen: Unseen,
    /// Everybody who waits in [`put_under`] holds this too.
    helpers: Arc<()>,
    odd: Vec<Odd>,
}

/// Who has been in front unseen while a surface of the shell was to have the keyboard alone, and
/// since when, in microseconds. For the log only.
#[derive(Default)]
struct Unseen(Option<(Hwnd, u64)>);

impl Unseen {
    /// Who is in front now, if it is unseen before a waiting surface, or 0, and whom one can see
    /// by now. Says who has gone after so long that something must have been wrong.
    fn step(&mut self, unseen: Hwnd, seen: Hwnd, now: u64) -> Option<(Hwnd, Millis)> {
        let was = self.0.filter(|(hwnd, _)| *hwnd != unseen);
        self.0 = match self.0 {
            Some(same) if was.is_none() => Some(same),
            _ => (unseen != 0).then_some((unseen, now)),
        };
        // One that is seen now was about to open.
        let (hwnd, since) = was.filter(|(hwnd, _)| *hwnd != seen)?;
        let stayed = now.saturating_sub(since) / 1000;
        (stayed >= FOCUS_WINDOW).then_some((hwnd, stayed))
    }
}

impl WinDesk {
    /// To be used on the thread it is made on, which has to take its messages.
    pub fn new(whose: Whose, look: Look) -> Self {
        // They stay ours until the thread ends.
        let id = |mods: u32| mods as i32 + 1;
        let key = spare(
            // SAFETY: no pointers. The bits are those of alt, control, shift and win.
            |key, mods| unsafe { RegisterHotKey(raw(0), id(mods), mods, u32::from(key)) } != 0,
            |mods| {
                // SAFETY: no pointers.
                unsafe { UnregisterHotKey(raw(0), id(mods)) };
            },
        );
        Self {
            stop: None,
            programs: Programs::new(whose),
            question: None,
            windows: HashMap::new(),
            front: 0,
            hand: None,
            handles: BTreeMap::new(),
            last: 0,
            ours: Ours::new(look),
            counts: Counts {
                key,
                ..Counts::default()
            },
            names: berth::Names::default(),
            pressed: 0,
            closing: 0,
            unseen: Unseen::default(),
            helpers: Arc::default(),
            odd: Vec::new(),
        }
    }

    /// The keeper restores the taskbar without waiting for us. The stop event
    /// stays set, including when we are still catching up on earlier requests.
    pub(crate) fn stopping(&self) -> bool {
        self.stop.as_ref().is_some_and(|event| {
            // SAFETY: the open handle is borrowed and the test never blocks.
            unsafe { WaitForSingleObject(event.as_raw_handle(), 0) == WAIT_OBJECT_0 }
        })
    }

    /// The window that hears what Windows tells this thread.
    pub(crate) fn ear(&self) -> Hwnd {
        self.ours.ear()
    }

    pub fn counts(&self) -> Counts {
        Counts {
            opened: self.programs.opened,
            strangers: self.programs.strangers,
            ..self.counts
        }
    }

    /// The programs that were opened, by name, with how many there were of each.
    pub(crate) fn opened(&self) -> BTreeMap<Arc<str>, u64> {
        self.programs.names.clone()
    }

    /// Keeps what is hidden hidden while the monitors change.
    pub fn cover(&mut self, monitors: impl Iterator<Item = Rect>) {
        self.ours.cover(monitors);
    }

    /// The shell's wallpapers are others now, or elsewhere.
    pub fn paper(&mut self) {
        self.ours.paper();
    }

    /// They are on our backdrops since the last time this was asked, and the log is to say so.
    pub fn hung(&mut self) -> bool {
        self.ours.hung()
    }

    /// The user takes this one along with the mouse, or none.
    pub fn takes_along(&self, win: Option<WinId>) {
        let hwnd = win.and_then(|win| self.handles.get(&win).copied());
        hooks::takes_along(hwnd.unwrap_or(0));
    }

    /// Takes note of the programs that have answered. True when there is something to see then: not
    /// of a window in hand, which has its next place.
    pub fn answered(&mut self) -> bool {
        let mut news = false;
        for win in ANSWERED.take() {
            if let Some((hwnd, known)) = self.window(win) {
                (known.asked, known.fresh, known.stale) = (None, false, true);
                news |= hwnd != hooks::in_hand();
            }
        }
        news
    }

    /// Whether a window is held by the mouse without Windows knowing.
    pub fn holds(&self) -> bool {
        self.windows.values().any(|known| known.held)
    }

    /// Marks the windows that are to be asked everything at this look: those something was
    /// said of, those that were asked for something and have not answered, and in turn a
    /// few of the others.
    fn wear(&mut self, now: u64) {
        let changed = hooks::changed();
        let (mut idle, mut rest) = (true, Vec::new());
        for (hwnd, known) in &mut self.windows {
            let last = known.last.as_ref();
            let busy = last.is_none_or(|last| last.moving || !last.answering);
            known.stale |= busy || known.asked.is_some() || known.halfway;
            let mut concerned = std::iter::once(hwnd).chain(&known.owners);
            known.stale |= concerned.any(|hwnd| changed.contains(hwnd));
            if known.stale {
                idle = false;
            } else if now > known.read + AGAIN {
                rest.push((known.read, known));
            }
        }
        if !idle {
            return;
        }
        rest.sort_unstable_by_key(|(read, _)| *read);
        for (_, known) in rest.into_iter().take(TURNS) {
            (known.stale, known.turn) = (true, true);
        }
    }

    /// Whether this window goes on the list. Only here are windows let in, so that one
    /// of a program we may not see gets no number, and without a number no call can
    /// be made on it.
    fn lists(&mut self, hwnd: Hwnd, now: u64, question: &mut Option<Question>) -> bool {
        // First of all whose it is. A window we may not see is asked nothing more.
        let whose = sys::belongs_to(hwnd);
        if !self.programs.has(whose.0) {
            return false;
        }
        let same = |known: &Known| (known.process, known.thread) == whose;
        let known = self.windows.get(&hwnd).is_some_and(same);
        // Windows hides a window that hangs and shows a picture of it instead.
        let hung = || self.windows.contains_key(&hwnd) && sys::is_hung(hwnd);
        let visible = sys::is_visible(hwnd);
        if !visible && !hung() {
            return false;
        }
        let as_it_was = known && self.windows.get(&hwnd).is_some_and(|known| !known.stale);
        if visible && !as_it_was {
            let (style, ex) = sys::styles(hwnd);
            let cloak = sys::cloak(hwnd);
            // One we know is still there. Windows' own call for this answers up to 13 ms
            // later, and not at all while Explorer hangs.
            let frozen = known && stayed_behind(cloak);
            let facts = Facts {
                style,
                ex,
                owned: sys::owner(hwnd) != 0,
                cloaked: cloak != 0 && !frozen,
                size: sys::outer(hwnd).map_or((0, 0), |rect| rect.size()),
            };
            if !counts(&facts) {
                return false;
            }
            if let Some(known) = self.windows.get_mut(&hwnd) {
                known.frozen = frozen;
            }
        }
        if known {
            return true;
        }
        let for_windows = sys::class(hwnd);
        if for_windows == permission::CLASS {
            question.get_or_insert(Question {
                window: hwnd,
                process: whose.0,
                thread: whose.1,
            });
            return false;
        }
        let Some((class, elevated)) = self.programs.who(whose.0) else {
            return false;
        };
        if is_picture(&for_windows, elevated) {
            return false;
        }
        self.last += 1;
        let win = WinId(self.last);
        let class = match for_windows == app_id::FRAME {
            true => app_id::inside(hwnd).map_or_else(
                || {
                    let who = Who {
                        win,
                        class: class.clone(),
                    };
                    self.odd.push(Odd::Nameless { who });
                    class.clone()
                },
                Arc::from,
            ),
            false => class,
        };
        let known = Known {
            win,
            process: whose.0,
            thread: whose.1,
            class,
            elevated,
            explorer_folder: !edge::accepts_caption(&for_windows),
            captioned: false,
            frame: Frame::default(),
            asked: None,
            // One that was there before us started long ago.
            fresh: self.counts.looks > 0,
            last: None,
            outline: None,
            read: now,
            stale: true,
            turn: false,
            frozen: false,
            under: Arc::default(),
            owners: Vec::new(),
            halfway: false,
            sent: None,
            held: false,
        };
        if let Some(old) = self.windows.insert(hwnd, known) {
            self.handles.remove(&old.win);
        }
        self.handles.insert(win, hwnd);
        true
    }

    /// How a hidden window looked at the last look, if nothing has happened to it since.
    /// There can be any number of them, and what they cost has to stay next to nothing.
    fn at_rest(&self, hwnd: Hwnd) -> Option<Seen> {
        let known = self.windows.get(&hwnd).filter(|known| !known.stale)?;
        known.last.clone()
    }

    /// The line of owners, as far as it goes through windows we may see.
    fn owners(&self, hwnd: Hwnd) -> Vec<Hwnd> {
        let up = |hwnd: &Hwnd| {
            let owner = sys::owner(*hwnd);
            self.programs.has(sys::belongs_to(owner).0).then_some(owner)
        };
        std::iter::successors(up(&hwnd), up).take(32).collect()
    }

    fn look(&mut self, hwnd: Hwnd, listed: &HashSet<Hwnd>, now: u64) -> Seen {
        let known = self.windows.get_mut(&hwnd).expect("just listed");
        if known.frozen
            && let Some(last) = &mut known.last
        {
            last.frozen = true;
            (known.read, known.stale) = (now, false);
            // Back again, it is asked everything.
            (known.outline, known.halfway) = (None, false);
            return last.clone();
        }
        let owners = self.owners(hwnd);
        let owner = owners.iter().copied().find(|owner| listed.contains(owner));
        let owned_by = owner.and_then(|owner| self.windows.get(&owner));
        let owned_by = owned_by.map(|owner| owner.win);
        let known = self.windows.get_mut(&hwnd).expect("just listed");
        known.owners = owners;
        let hung = sys::is_hung(hwnd);
        if hung && !known.elevated {
            // So that we hear when it wakes.
            ask(hwnd, known, now);
        }
        let late = known.asked.is_some_and(|at| now > at + LATE);
        let (style, ex) = sys::styles(hwnd);
        let on_top = ex & WS_EX_TOPMOST != 0;
        let was = known.last.as_ref().is_none_or(|last| last.on_top);
        let rises = on_top && !was;
        let outer = sys::outer(hwnd);
        let framed = style & (WS_CAPTION | WS_THICKFRAME) != 0;
        let had_one = known.last.as_ref().is_some_and(|last| last.framed);
        let lies = known.outline.is_some_and(|had| had.outer == outer);
        let bares = had_one && !framed && lies;
        if (rises || bares) && !known.halfway {
            ask(hwnd, known, now);
        }
        known.halfway = (rises || bares) && known.asked.is_some();
        let rose = rises && known.halfway;
        // To the core it is as it was, and not to be asked anything.
        let answering = !hung && !late && !known.halfway;
        if (!sys::is_visible(hwnd) || bares && known.halfway)
            && let Some(last) = &known.last
        {
            return Seen {
                answering,
                frozen: false,
                ..last.clone()
            };
        }

        let minimized = sys::is_minimized(hwnd);
        let modal = owner.is_some_and(|owner| !sys::is_enabled(owner));
        let outline = Outline {
            outer,
            style,
            ex,
            minimized,
            maximized: sys::is_maximized(hwnd),
        };
        if !known.stale
            && known.outline == Some(outline)
            && let Some(last) = &mut known.last
        {
            (last.owner, last.modal, last.answering) = (owned_by, modal, answering);
            last.on_top = on_top && !rose;
            return last.clone();
        }
        self.counts.read += 1;
        let quiet = std::mem::take(&mut known.turn) && known.outline == Some(outline);
        (known.outline, known.read, known.stale) = (Some(outline), now, false);
        let rect = if minimized {
            // It is parked far off the screen.
            let last = known.last.as_ref().map(|last| last.rect);
            last.or_else(|| sys::resting_place(hwnd))
        } else {
            let outer = outline.outer;
            let drawn = sys::drawn(hwnd);
            let frame = &mut known.frame;
            outer.map(|outer| frame.seen(&outer, drawn, outline.maximized))
        };
        let last = known.last.as_ref().map(|last| last.rect);
        if quiet && rect != last {
            let who = Who {
                win: known.win,
                class: known.class.clone(),
            };
            self.odd.push(Odd::Untold { who });
        }
        let by_itself = rect != last && rect != known.sent;
        known.held = self.hand == Some(known.process) && (known.held || by_itself);
        let seen = Seen {
            win: known.win,
            handle: hwnd as u64,
            process: known.process,
            class: known.class.clone(),
            title: Title::new(&sys::title(hwnd)),
            rect: rect.unwrap_or_default(),
            owner: owned_by,
            modal,
            waits_for: None,
            fixed: style & WS_THICKFRAME == 0 || style & WS_MAXIMIZEBOX == 0,
            framed,
            minimized,
            maximized: outline.maximized,
            elevated: known.elevated,
            no_activate: ex & WS_EX_NOACTIVATE != 0,
            through: lets_through(ex),
            on_top: on_top && !rose,
            moving: known.held || sys::is_dragged(hwnd, known.thread),
            answering,
            frozen: false,
        };
        known.last = Some(seen.clone());
        seen
    }

    /// The window that has to be answered before this one takes input again, if it takes
    /// none now: the highest of its own that does, however far down the line. When it has
    /// none that is its owner's, as a program can disable all its windows for one question.
    ///
    /// Windows' own word for it, the enabled popup, is of no use: it leaves out what has no
    /// `WS_POPUP`, and so every dialog of Windows Forms.
    fn dialog_of(&self, hwnd: Hwnd, stack: &[Hwnd]) -> Option<WinId> {
        let known = |hwnd: &Hwnd| self.windows.get(hwnd);
        let deaf = |known: &Known| known.outline.is_some_and(|o| o.style & WS_DISABLED != 0);
        let answers = |known: &Known| {
            let can = |o: Outline| !o.minimized && o.ex & WS_EX_NOACTIVATE == 0;
            !deaf(known) && known.outline.is_some_and(can)
        };
        let this = known(&hwnd)?;
        let line = std::iter::once(&hwnd).chain(&this.owners);
        // One that is not listed, such as the hidden owner that some programs have, says
        // nothing.
        let mut line = line.take_while(|of| known(of).is_none_or(deaf));
        line.find_map(|of| {
            let mut own = stack.iter().filter_map(known);
            let dialog = own.find(|other| other.owners.contains(of) && answers(other));
            dialog.map(|dialog| dialog.win)
        })
    }

    /// The window behind a number, if it is still that window. Windows gives the
    /// handle of a window that has gone to a new one, of any program.
    fn window(&mut self, win: WinId) -> Option<(Hwnd, &mut Known)> {
        let hwnd = *self.handles.get(&win)?;
        let known = self.windows.get_mut(&hwnd)?;
        let still = sys::belongs_to(hwnd) == (known.process, known.thread);
        still.then_some((hwnd, known))
    }

    /// What is to come forward.
    fn target(&mut self, on: Focus) -> Option<Hwnd> {
        match on {
            Focus::Win(win) => self.window(win).map(|(hwnd, _)| hwnd),
            Focus::Empty(monitor) => self.ours.handle(Surface::Backdrop(monitor)),
            // The same goes for a surface of the shell, which can also wish something else by now.
            Focus::Panel(wished) => {
                let hwnd = wished.handle as Hwnd;
                let stands = self.surface(hwnd).is_some_and(|it| it.wished() == wished);
                stands.then_some(hwnd)
            }
        }
    }

    /// The surface of the shell that this window is, if it is on screen and wants the keyboard.
    fn surface(&mut self, hwnd: Hwnd) -> Option<Panel> {
        let panel = panel(hwnd).filter(|_| in_sight(hwnd));
        panel.filter(|_| self.is_the_shells(hwnd))
    }

    /// Only to be asked of a window with a mark: it opens a program that is new.
    fn is_the_shells(&mut self, hwnd: Hwnd) -> bool {
        let program = self.programs.who(sys::belongs_to(hwnd).0);
        program.is_some_and(|(name, _)| name.eq_ignore_ascii_case(SHELL))
    }
}

fn bring(hwnd: Hwnd) -> bool {
    // SAFETY: a handle that is no window gives false.
    let done = unsafe { SetForegroundWindow(raw(hwnd)) } != 0;
    if done {
        // The keyboard may be waiting to hear of it. Windows' own event comes later.
        hooks::tell();
    }
    done
}

// Notifications, Start and search on Windows 11. A refusal alone could also
// be a game or a dialog. Never send a keystroke to whoever happens to be next.
fn shell_panel(band: Option<u32>) -> bool {
    matches!(band, Some(4 | 6 | 13))
}

#[test]
fn refusal_without_a_known_windows_panel_band_never_allows_close() {
    for band in [None, Some(0), Some(1), Some(5), Some(u32::MAX)] {
        assert!(!shell_panel(band));
    }
}

fn close(hwnd: Hwnd) -> bool {
    // SAFETY: a handle that is no window makes the call fail. No pointers are sent.
    unsafe { PostMessageW(raw(hwnd), WM_CLOSE, 0, 0) != 0 }
}

fn send(inputs: &[INPUT]) {
    // SAFETY: the array and its count match, and the size is the struct's.
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
}

/// The first spare key we can have with every modifier there is, for some may be held when it
/// is pressed. Of one that somebody else has a part of we keep nothing.
fn spare(register: impl Fn(u16, u32) -> bool, give_back: impl Fn(u32)) -> Option<u16> {
    (SPARE..=LAST_SPARE).find(|key| {
        let got = (0..16).take_while(|mods| register(*key, *mods)).count();
        if got < 16 {
            (0..got as u32).for_each(&give_back);
        }
        got == 16
    })
}

fn key(code: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let ki = KEYBDINPUT {
        wVk: code,
        dwFlags: flags,
        dwExtraInfo: SPARE_MARK,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

impl Desk for WinDesk {
    fn class_of(handle: u64) -> String {
        sys::class(handle as Hwnd)
    }

    fn seen(&mut self) -> Sight {
        let now = sys::micros();
        // The foreground before the windows. The other way round, a window that closes
        // in between would still be there while another has the foreground already.
        let front = sys::foreground();
        let stack = sys::stack();
        self.front = front;
        self.hand = mouse::is_down().then(|| sys::belongs_to(front).0);
        self.answered();
        // Before those that are gone are forgotten, as it is one of them.
        let knew = self.closing == front || self.windows.contains_key(&front);
        let there: HashSet<Hwnd> = stack.iter().copied().collect();
        self.windows.retain(|hwnd, _| there.contains(hwnd));
        self.wear(now);
        let windows = &self.windows;
        self.handles.retain(|win, hwnd| {
            let known = windows.get(hwnd);
            known.is_some_and(|known| known.win == *win)
        });
        let in_use = self.windows.values().map(|known| known.process);
        self.programs.look(&in_use.collect());

        let mut all: Vec<(Hwnd, Option<Layer>)> = Vec::new();
        let (mut hidden, mut marked, mut panels) = (false, Vec::new(), Vec::new());
        let mut question = None;
        for hwnd in stack {
            // Only of those that are shown: the mark has to be asked of Windows, which was two thirds
            // of a look on a desk with 556 windows, 34 of them visible. Of one that is about to be
            // shown there is an event.
            let marks = sys::is_visible(hwnd).then(|| panel(hwnd)).flatten();
            if let Some(panel) = marks.filter(|_| self.is_the_shells(hwnd)) {
                marked.push(hwnd);
                if in_sight(hwnd) {
                    panels.push(panel);
                }
            } else if let Some(surface) = self.ours.which(hwnd) {
                hidden |= matches!(surface, Surface::Backdrop(_));
                all.push((hwnd, Some(Layer::Ours(surface))));
            } else if self.ours.has(hwnd) {
                // Its monitor is away.
            } else if hidden && let Some(seen) = self.at_rest(hwnd) {
                all.push((hwnd, Some(Layer::Win(seen))));
            } else if self.ours.is_paper(hwnd) {
                all.push((hwnd, Some(Layer::Wallpaper)));
            } else if self.lists(hwnd, now, &mut question) {
                all.push((hwnd, None));
            }
        }
        // Keep hearing it even when it was shown before it was minimised.
        if let Some(q) = question {
            marked.push(q.window);
        }
        let waiting = question.filter(|q| sys::is_minimized(q.window));
        if waiting != self.question {
            self.question = waiting;
            permission::changed(waiting);
        }
        let listed = all
            .iter()
            .filter(|(_, layer)| !matches!(layer, Some(Layer::Ours(_) | Layer::Wallpaper)));
        let listed: HashSet<Hwnd> = listed.map(|(hwnd, _)| *hwnd).collect();
        let mut stack: Vec<Layer> = all
            .into_iter()
            .map(|(hwnd, layer)| layer.unwrap_or_else(|| Layer::Win(self.look(hwnd, &listed, now))))
            .collect();
        let order: Vec<Hwnd> = {
            let handle = |layer: &Layer| match layer {
                Layer::Win(seen) => Some(seen.handle as Hwnd),
                Layer::Ours(_) | Layer::Wallpaper => None,
            };
            stack.iter().filter_map(handle).collect()
        };
        for layer in &mut stack {
            if let Layer::Win(seen) = layer {
                // For each at every look: a second dialog opens without a word from here.
                seen.waits_for = self.dialog_of(seen.handle as Hwnd, &order);
            }
        }
        // One whose mark is taken off is heard of once more, and so is one that is hidden.
        hooks::listed(listed.iter().copied().chain(marked));

        self.closing = if knew && !sys::is_visible(front) {
            front
        } else {
            0
        };
        let foreground = match self.ours.which(front) {
            Some(Surface::Backdrop(monitor)) => Foreground::Known(Focus::Empty(monitor)),
            _ if listed.contains(&front) => Foreground::Known(Focus::Win(self.windows[&front].win)),
            _ if let Some(panel) = panels.iter().find(|p| p.handle as Hwnd == front) => {
                Foreground::Known(Focus::Panel(panel.wished()))
            }
            // None, or one that has closed since. Whether it is in the snapshot does not
            // say so: Start is not in there either. One we knew that is hidden is closing, and
            // Windows leaves it in front until somebody else is, even when it is no window
            // any more (noren-hypr-dropdown).
            _ if front == 0 || sys::belongs_to(front) == (0, 0) => Foreground::Nobody,
            _ if self.closing == front => Foreground::Nobody,
            // Its monitor has gone, and Windows may leave it in front when it is hidden.
            _ if self.ours.has(front) => Foreground::Nobody,
            _ if front == sys::desktop() => Foreground::Desktop,
            _ => Foreground::Other(front as u64),
        };
        let popup_of = match foreground {
            Foreground::Other(_) => sys::owners(front).find(|owner| listed.contains(owner)),
            _ => None,
        };
        let popup_of = popup_of.map(|owner| self.windows[&owner].win);
        let unlisted = matches!(foreground, Foreground::Other(_));
        // Before we look, so that nothing after it is missed.
        hooks::unlisted(if unlisted { front } else { 0 });
        let in_sight = unlisted && sys::shows(front, &listed);
        let alone = panels.iter().any(|panel| panel.wish == Wish::Exclusive);
        let unseen = if unlisted && !in_sight && alone {
            front
        } else {
            0
        };
        let seen = if in_sight { front } else { 0 };
        if let Some((gone, stayed_ms)) = self.unseen.step(unseen, seen, now) {
            // Its number can be gone by now, and then it has no class.
            let class = sys::class(gone);
            self.odd.push(Odd::BehindUnseen { class, stayed_ms });
        }
        let under = self.under(None);
        let asleep = |layer: &Layer| matches!(layer, Layer::Win(seen) if !seen.answering);
        let took = sys::micros() - now;
        self.counts.looks += 1;
        self.counts.looks_us += took;
        self.counts.longest_look_us = self.counts.longest_look_us.max(took);
        self.counts.unanswered += u64::from(stack.iter().any(asleep));
        let known = self.windows.iter();
        let hidden = known.filter(|(hwnd, _)| !listed.contains(hwnd));
        let mut hidden: Vec<WinId> = hidden.map(|(_, known)| known.win).collect();
        hidden.sort_unstable();
        Sight {
            stack,
            hidden,
            foreground,
            popup_of,
            in_sight,
            panels,
            under,
        }
    }

    fn place(&mut self, moves: &[Place]) -> Vec<WinId> {
        let now = sys::micros();
        let (mut denied, mut late) = (Vec::new(), 0);
        let helpers = self.helpers.clone();
        // What is to be seen goes up before the rest goes under, or there is nothing but
        // backdrop on the screen in between: 17 ms of it with ten windows a workspace.
        let goes_under = |place: &&Place| {
            let after = place.after;
            matches!(after, Some(Surface::Sheet(_) | Surface::Backdrop(_)))
        };
        let (under, up): (Vec<&Place>, Vec<&Place>) = moves.iter().partition(goes_under);
        let families = match moves.iter().any(|place| place.after.is_some()) {
            true => sys::with_one_on_top(),
            false => HashMap::new(),
        };
        for place in up.into_iter().chain(under) {
            if self.stopping() {
                break;
            }
            let after = match place.after.map(|surface| self.ours.last_beside(surface)) {
                Some(None) => continue,
                Some(surface) => surface,
                None => None,
            };
            let Some((hwnd, known)) = self.window(place.win) else {
                continue;
            };
            let rect = place.rect.map(|rect| known.frame.around(&rect));
            let is = (sys::is_minimized(hwnd), sys::is_maximized(hwnd));
            let told = known.last.as_ref();
            let news = told.is_none_or(|seen| (seen.minimized, seen.maximized) != is);
            let comes_up = place.rect.is_some() && is != (false, false);
            if comes_up && news {
                // The user did it just now.
                known.stale = true;
                continue;
            }
            let alone = !known.owners.is_empty() || families.contains_key(&hwnd);
            if let Some(after) = after {
                known.under.store(after, SeqCst);
                let first = Arc::strong_count(&known.under) == 1;
                if known.fresh && first && goes_under(&place) {
                    // Without a helper the ordinary call has to do.
                    let room = Arc::strong_count(&helpers) - 2 < HELPERS;
                    let helped =
                        room && put_under(hwnd, alone, known.under.clone(), helpers.clone());
                    late += usize::from(!helped);
                }
            }
            if comes_up {
                // It would keep the look of a maximised window at its new size, or stay
                // minimised. One that is on its way down is still in front, and Windows has somebody
                // else there when it is. To the call for it it says yes and does nothing, so it
                // has to come up in front (noren-hypr-dialogs-1227-103239).
                let how = match hwnd == sys::foreground() {
                    true => SW_RESTORE,
                    false => SW_SHOWNOACTIVATE,
                };
                // SAFETY: as in `put`.
                unsafe { ShowWindowAsync(raw(hwnd), how) };
            }
            if let Some(rect) = &rect
                && sys::is_arranged(hwnd)
            {
                let_go(hwnd, rect);
            }
            if put(hwnd, alone, after, rect) {
                known.sent = place.rect.or(known.sent);
                known.stale = true;
                ask(hwnd, known, now);
                if let Some(rect) = rect.filter(|_| hwnd == hooks::in_hand()) {
                    hooks::sent_along(rect);
                }
                // The lowest first, so that they lie as they did. Those that Noren has a place for
                // get a call of their own.
                let owned = families.get(&hwnd).into_iter().flatten().rev();
                let owned = owned.filter(|hwnd| !self.windows.contains_key(hwnd));
                for owned in owned.filter(|_| after.is_some()) {
                    put(*owned, true, after, None);
                }
            } else if io::Error::last_os_error().raw_os_error() == Some(ERROR_ACCESS_DENIED as i32)
            {
                denied.push(place.win);
            }
        }
        // This one and the desk's own are nobody waiting.
        let waiting = Arc::strong_count(&helpers) - 2;
        self.counts.most_helpers = self.counts.most_helpers.max(waiting);
        if late > 0 {
            let windows = late;
            self.odd.push(Odd::UnderLate { windows, waiting });
        }
        denied
    }

    fn odd(&mut self) -> Vec<Odd> {
        self.odd.append(&mut self.ours.odd());
        std::mem::take(&mut self.odd)
    }

    /// Windows lets a program change the foreground when it had the last input. After a
    /// chord we have. When an app closed by itself nobody pressed anything, and then
    /// Windows refuses: 200 times in 200.
    ///
    /// Nor have we when the mouse brings the focus along. Windows let us after no input at
    /// all, 39 times in 39, but refused after a key and after a click into another program,
    /// 40 times in 40 each. So there the way is [`WinDesk::insist`], which worked every time
    /// and took 2 to 3 ms (the median; 4 to 5 behind the stand-in, 7 at most), and this call
    /// going through is the exception.
    fn focus(&mut self, on: Focus) -> bool {
        let Some(hwnd) = self.target(on) else {
            // It is gone, and no key would bring it back.
            return true;
        };
        if matches!(on, Focus::Win(_)) && sys::is_minimized(hwnd) {
            // SAFETY: as in `place`.
            unsafe { ShowWindowAsync(raw(hwnd), SW_RESTORE) };
        }
        let start = sys::micros();
        let done = bring(hwnd);
        self.counts.refused += u64::from(!done);
        let took = sys::micros() - start;
        self.counts.longest_focus_us = self.counts.longest_focus_us.max(took);
        done
    }

    fn is_in_front(&mut self, on: Focus) -> bool {
        self.target(on) == Some(sys::foreground())
    }

    fn takes(&self, win: WinId) -> bool {
        let hwnd = self.handles.get(&win).copied();
        hwnd.is_some_and(|hwnd| hwnd != hooks::in_hand() || hooks::has_arrived())
    }

    fn under(&mut self, at: Option<(i32, i32)>) -> Option<Under> {
        let at = at.or_else(sys::pointer)?;
        let hwnd = sys::lies_at(at);
        let whose = sys::belongs_to(hwnd);
        let known = self.windows.get(&hwnd);
        let known = known.filter(|known| (known.process, known.thread) == whose);
        let on = match known {
            Some(known) => Some(Focus::Win(known.win)),
            None => self.surface(hwnd).map(|it| Focus::Panel(it.wished())),
        };
        // Without our backdrop there is the wallpaper, and Explorer's desktop without that.
        let empty =
            hwnd == 0 || self.ours.has(hwnd) || self.ours.is_paper(hwnd) || hwnd == sys::desktop();
        let other = on.is_none() && !empty;
        Some(Under { at, on, other })
    }

    /// We press a key ourselves, and the call is made when it comes back as a hotkey.
    fn insist(&mut self, on: Focus) -> Option<Insisted> {
        self.pressed = sys::micros();
        let Some(code) = self.counts.key else {
            return Some(self.again(on));
        };
        send(&[key(code, 0), key(code, KEYEVENTF_KEYUP)]);
        None
    }

    fn front_changed(&self) -> bool {
        sys::foreground() != self.front
    }

    fn again(&mut self, on: Focus) -> Insisted {
        let arrived = sys::micros();
        // One that is gone needs none, and no key would bring it back.
        let agreed = self.target(on).is_none_or(bring);
        self.counts.refused_twice += u64::from(!agreed);
        Insisted {
            waited_us: arrived.saturating_sub(self.pressed),
            took_us: sys::micros().saturating_sub(arrived),
            agreed,
        }
    }

    fn dismiss(&mut self, window: u64) -> bool {
        let hwnd = window as Hwnd;
        // Address the panel itself. A keystroke could go to whoever comes next.
        sys::is_top_level(hwnd)
            && sys::owner(hwnd) == 0
            && shell_panel(sys::window_band(hwnd))
            && sys::foreground() == hwnd
            && close(hwnd)
    }

    fn now(&self, _: Millis) -> Millis {
        sys::millis()
    }

    fn point(&mut self, x: i32, y: i32) {
        sys::put_pointer(x, y);
    }

    fn close(&mut self, win: WinId) {
        if let Some((hwnd, _)) = self.window(win) {
            close(hwnd);
        }
    }

    fn high_contrast(&self) -> bool {
        edge::high_contrast()
    }

    fn draws_frames(&self) -> bool {
        self.ours.draws_frames()
    }

    fn faded(&mut self, win: WinId) -> bool {
        self.window(win)
            .is_some_and(|(hwnd, _)| crate::glass::faded(hwnd))
    }

    fn rings(&mut self, rings: &[noren_core::Ring], blur: bool) {
        let target = rings.iter().find(|r| r.front).and_then(|r| {
            let (hwnd, known) = self.window(r.win)?;
            Some((hwnd, (known.process, known.thread)))
        });
        self.ours.rings(rings, target, blur);
    }

    fn trim(&mut self, win: WinId, trim: Trim) -> Result<(), i32> {
        let Some((hwnd, known)) = self.window(win) else {
            return Ok(());
        };
        if let Trim::Caption(pair) = trim {
            if known.explorer_folder || (pair.is_none() && !known.captioned) {
                return Ok(());
            }
            let done = edge::trim(hwnd, trim);
            if done.is_ok() {
                known.captioned = pair.is_some();
            }
            return done;
        }
        let start = sys::micros();
        let done = edge::trim(hwnd, trim);
        let took = sys::micros() - start;
        self.counts.trims += 1;
        self.counts.longest_trim_us = self.counts.longest_trim_us.max(took);
        // It may have closed meanwhile.
        done.or_else(|error| self.window(win).map_or(Ok(()), |_| Err(error)))
    }

    fn wallpaper(&self) -> Option<Wallpaper> {
        self.ours.wallpaper.clone()
    }

    fn toll(&mut self) -> Toll {
        std::mem::take(&mut self.ours.toll)
    }

    fn keep(&mut self, win: WinId, berth: &Berth) -> Result<(), i32> {
        let Some((hwnd, _)) = self.window(win) else {
            return Ok(());
        };
        let start = sys::micros();
        let done = berth::keep(hwnd, berth, &mut self.names);
        let took = sys::micros() - start;
        self.counts.keeps += 1;
        self.counts.longest_keep_us = self.counts.longest_keep_us.max(took);
        // As above.
        done.or_else(|error| self.window(win).map_or(Ok(()), |_| Err(error)))
    }

    fn kept(&mut self, win: WinId) -> Option<Result<Berth, u64>> {
        berth::kept(self.window(win)?.0)
    }

    fn surfaces(&mut self, stages: &[Stage]) {
        let windows = &self.windows;
        self.ours.fit(stages, |hwnd| {
            windows.contains_key(&hwnd)
                && sys::is_visible(hwnd)
                && !sys::is_minimized(hwnd)
                && sys::styles(hwnd).1 & WS_EX_TOPMOST == 0
        });
    }

    fn divide(&mut self, after: WinId, row: &[Surface]) {
        if let Some((hwnd, known)) = self.window(after) {
            let owner = (known.process, known.thread);
            self.ours.divide(hwnd, owner, row);
        }
    }

    fn announce(&mut self) {
        self.ours.announce();
    }
}

/// Whether a call is for this window alone. Windows takes its owner up along with it, over
/// whatever lies between the two, and that may be what the window is to be over. An owner takes
/// what it owns along, which is as it should be (noren-probe-owner). But when one of those is always
/// on top, Windows puts the others right under all that are, whatever was asked, and says yes. The
/// hidden tip of a folder is enough for it, and no folder went under ours (tmp-under-1227-134222).
/// Then each gets a call of its own.
fn by_itself(alone: bool) -> SET_WINDOW_POS_FLAGS {
    if alone { SWP_NOOWNERZORDER } else { 0 }
}

/// Whether it is on screen, as far as Windows knows. The shell puts the mark on before it shows a
/// surface, and one that nobody sees keeps the keyboard from nobody.
fn in_sight(hwnd: Hwnd) -> bool {
    sys::is_visible(hwnd) && sys::cloak(hwnd) == 0
}

/// What the shell wants of the keyboard for this window, if it is one of its surfaces.
fn panel(hwnd: Hwnd) -> Option<Panel> {
    let mark = sys::keyboard_mark(hwnd);
    if mark == 0 {
        // As nearly every window. It is asked nothing else.
        return None;
    }
    Panel::marked(hwnd as u64, mark, sys::outer(hwnd)?)
}

/// Gives a window a place, or one right under a surface of ours, or both. False when Windows
/// does not let us.
fn put(hwnd: Hwnd, alone: bool, after: Option<Hwnd>, rect: Option<Rect>) -> bool {
    let mut flags = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | by_itself(alone);
    if after.is_none() {
        flags |= SWP_NOZORDER;
    }
    flags |= match rect {
        // Or Windows asks the window first, and gives it the least or the only size it
        // names instead of ours. A tile is to have its room, as GlazeWM has it too.
        Some(_) => SWP_NOSENDCHANGING,
        None => SWP_NOMOVE | SWP_NOSIZE,
    };
    let Rect { x, y, w, h } = rect.unwrap_or_default();
    let after = after.map_or(HWND_TOP, raw);
    // SAFETY: a handle that is no window makes the call fail. It leaves the work to the
    // window's own thread and does not wait for it.
    unsafe { SetWindowPos(raw(hwnd), after, x, y, w, h, flags) != 0 }
}

/// Gives a snapped window a place and ends that it is snapped, which no call in [`put`] does.
/// Until then Windows moves it by itself whenever the free area changes, and the other tiles
/// only when they stick out. Every other way to end it shows the window somewhere else first.
/// Runs of 24 December 2026, noren-probe-refit-1224-202456. [`put`] comes behind it, for the
/// order and for a program that names another size.
fn let_go(hwnd: Hwnd, rect: &Rect) {
    if let Some(placement) = sys::placed_at(hwnd, rect) {
        // SAFETY: reads one struct, which has its size in it. It leaves the work to the
        // window's own thread and does not wait for it.
        unsafe { SetWindowPlacement(raw(hwnd), &placement) };
    }
}

/// Puts a window that has only just opened right under one of ours, at once. Its thread is
/// busy starting the program and takes the ordinary call some 70 ms later, and all that time
/// the window is in full view. Windows can change the order without that thread. It only
/// tells the window afterwards, and waits until that has been heard. Hence a thread for it,
/// one for a window. False when there is none to be had.
fn put_under(hwnd: Hwnd, alone: bool, under: Arc<AtomicIsize>, helpers: Arc<()>) -> bool {
    let work = move || {
        let _waiting = helpers;
        put_where_wanted(&under, |after| {
            let flags = SWP_NOSENDCHANGING | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            let flags = flags | by_itself(alone);
            // SAFETY: a handle that is no window makes the call fail.
            unsafe { SetWindowPos(raw(hwnd), raw(after), 0, 0, 0, 0, flags) };
        });
    };
    std::thread::Builder::new().spawn(work).is_ok()
}

/// Until this has begun, and while it waits, somebody may want to see the window. The
/// ordinary call for that may have come through first, and then this one would hide it.
fn put_where_wanted(under: &AtomicIsize, mut put: impl FnMut(Hwnd)) {
    loop {
        let after = under.load(SeqCst);
        put(after);
        if under.load(SeqCst) == after {
            return;
        }
    }
}

/// Sends the window a message that means nothing. Its thread takes it when it next
/// takes any, and then we are told. Until then nobody waits.
fn ask(hwnd: Hwnd, known: &mut Known, now: u64) {
    if known.asked.is_none() {
        // SAFETY: the callback is below, and gets a number and no pointer.
        let sent = unsafe {
            let win = known.win.0 as usize;
            SendMessageCallbackW(raw(hwnd), WM_NULL, 0, 0, Some(on_answer), win)
        };
        known.asked = (sent != 0).then_some(now);
    }
}

unsafe extern "system" fn on_answer(_: HWND, _: u32, win: usize, _: LRESULT) {
    ANSWERED.with_borrow_mut(|answered| answered.push(WinId(win as u32)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{HANDLE, LPARAM, RECT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::core::w;

    #[test]
    fn whom_nobody_ever_saw_in_front_is_named_when_it_goes() {
        const TIME: u64 = 5_000_000;
        let (mut unseen, long) = (Unseen::default(), FOCUS_WINDOW * 1000 + 100_000);
        for (then_unseen, then_seen, after, said) in [
            (0, 0, long, Some((7, FOCUS_WINDOW + 100))),
            // Another such comes, or the surface has gone.
            (8, 0, long, Some((7, FOCUS_WINDOW + 100))),
            // It opened, late.
            (0, 7, long, None),
            // It was in front in passing.
            (0, 0, 100_000, None),
        ] {
            unseen.step(0, 0, TIME);
            assert_eq!(unseen.step(7, 0, TIME), None);
            assert_eq!(unseen.step(7, 0, TIME + after / 2), None);
            assert_eq!(unseen.step(then_unseen, then_seen, TIME + after), said);
        }
    }

    /// The words are the ones agreed with the shell: 1 for itself alone, 2 on demand, and a time
    /// over them that takes the rest of the 64 bits. Its program is not asked for any of it.
    #[test]
    fn a_surface_that_wants_the_keyboard_is_known_by_its_mark() {
        let time = 0x1234_5678_9ABC_DEF0;
        sys::with_a_window_that_hangs(|hwnd| {
            let found = |mark: u64| {
                // SAFETY: a constant name, and a number where a handle could be.
                unsafe { SetPropW(raw(hwnd), w!("winmakase-keyboard"), mark as HANDLE) };
                panel(hwnd).map(|panel| (panel.wish, panel.number))
            };
            assert_eq!(panel(hwnd), None);
            assert_eq!(found(time << 2 | 1), Some((Wish::Exclusive, time)));
            assert_eq!(found(time << 2 | 2), Some((Wish::OnDemand, time)));
            assert_eq!(found(2), Some((Wish::OnDemand, 0)));
            assert_eq!(found(time << 2), None);
            // This one is hidden, and so it does not count, whatever is on it.
            assert!(!in_sight(hwnd));
            // SAFETY: as above.
            unsafe { RemovePropW(raw(hwnd), w!("winmakase-keyboard")) };
            assert_eq!(panel(hwnd), None);
        });
    }

    /// On 24 December 2026 a review found that the first of the sixteen somebody else had
    /// ended it, and the ones before that stayed registered with nobody to press them.
    #[test]
    fn a_spare_key_is_ours_with_every_modifier_or_not_at_all() {
        for (theirs, ours) in [
            (vec![], Some(0x98)),
            (vec![(0x98, 0)], Some(0x99)),
            (vec![(0x98, 5), (0x99, 15)], Some(0x9A)),
            ((0x98..=0x9F).map(|key| (key, 8)).collect(), None),
        ] {
            // What Windows has us down for, by our number for it, as it does.
            let has = RefCell::new(BTreeMap::new());
            let register = |key, mods| {
                let free = !theirs.contains(&(key, mods));
                assert!(!free || has.borrow_mut().insert(mods, key).is_none());
                free
            };
            let got = spare(register, |mods| {
                assert!(has.borrow_mut().remove(&mods).is_some());
            });
            assert_eq!(got, ours);
            let all = (0..16).filter_map(|mods| Some((mods, ours?))).collect();
            assert_eq!(has.into_inner(), all);
        }
    }

    /// A window with one size only, as programs name theirs.
    unsafe extern "system" fn only(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_GETMINMAXINFO {
            // SAFETY: that is what this message carries.
            let limits = unsafe { &mut *(lp as *mut MINMAXINFO) };
            (limits.ptMinTrackSize.x, limits.ptMinTrackSize.y) = (800, 500);
            limits.ptMaxTrackSize = limits.ptMinTrackSize;
            return 0;
        }
        // SAFETY: passes on what Windows gave.
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    #[test]
    fn whoever_waits_puts_it_where_it_is_wanted_by_then() {
        let (sheet, front) = (7, 9);
        // Somebody asks to see it during the call, and before there was one.
        for asked_first in [false, true] {
            let under = AtomicIsize::new(if asked_first { front } else { sheet });
            let mut puts = Vec::new();
            put_where_wanted(&under, |after| {
                puts.push(after);
                under.store(front, SeqCst);
            });
            assert_eq!(puts.last(), Some(&front));
            assert_eq!(puts.contains(&sheet), !asked_first);
        }
    }

    #[test]
    fn whoever_waits_is_counted_until_the_window_has_heard() {
        let (tell, handles) = std::sync::mpsc::channel();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let program = std::thread::spawn(move || {
            // SAFETY: windows for messages only, of a class that Windows has.
            let [first, second] = [(); 2].map(|()| unsafe {
                let (none, class) = (null_mut(), w!("Static"));
                CreateWindowExW(
                    0,
                    class,
                    null(),
                    0,
                    0,
                    0,
                    9,
                    9,
                    HWND_MESSAGE,
                    none,
                    none,
                    null(),
                )
            });
            tell.send((first as Hwnd, second as Hwnd)).unwrap();
            wait.recv().unwrap();
            let mut message = MSG::default();
            // SAFETY: takes what was sent to this thread's windows.
            while wait.try_recv() == Err(std::sync::mpsc::TryRecvError::Empty) {
                unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) };
                std::thread::yield_now();
            }
        });
        let (first, second) = handles.recv().unwrap();
        let (under, helpers) = (Arc::new(AtomicIsize::new(first)), Arc::new(()));
        assert!(put_under(second, false, under.clone(), helpers.clone()));
        let is = || (Arc::strong_count(&under), Arc::strong_count(&helpers));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(is(), (2, 2), "its program is busy");
        go.send(()).unwrap();
        let since = std::time::Instant::now();
        while is() != (1, 1) {
            assert!(since.elapsed().as_secs() < 5);
            std::thread::yield_now();
        }
        drop(go);
        program.join().unwrap();
    }

    #[test]
    fn a_window_gets_the_size_it_is_given_whatever_it_names() {
        // SAFETY: the class name is a constant, and the callback is above. The window has
        // no place on any screen: it is there for messages only.
        let window = unsafe {
            let class = w!("noren-only");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(only),
                lpszClassName: class,
                ..Default::default()
            });
            let (style, none) = (WS_OVERLAPPEDWINDOW, null_mut());
            let module = GetModuleHandleW(null());
            CreateWindowExW(
                0,
                class,
                class,
                style,
                0,
                0,
                800,
                500,
                HWND_MESSAGE,
                none,
                module,
                null(),
            )
        };
        assert!(!window.is_null());
        let size = || {
            let mut r = RECT::default();
            // SAFETY: writes one rectangle.
            unsafe { GetWindowRect(window, &mut r) };
            (r.right - r.left, r.bottom - r.top)
        };
        for (w, h) in [(300, 200), (1200, 900)] {
            // An ordinary call does not get past it.
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            // SAFETY: a window of this thread.
            unsafe { SetWindowPos(window, HWND_TOP, 0, 0, w, h, flags) };
            assert_eq!(size(), (800, 500));
            assert!(put(
                window as Hwnd,
                false,
                None,
                Some(Rect::new(0, 0, w, h))
            ));
            assert_eq!(size(), (w, h));
        }
        // SAFETY: a window of this thread.
        unsafe { DestroyWindow(window) };
    }
}
