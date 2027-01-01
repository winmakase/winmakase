//! The keyboard: a low-level hook that takes Omarchy's chords and lets every other
//! key through.
//!
//! The callback only looks the chord up, presses a hotkey of ours for a bound one and
//! hands it to another thread. Windows drops a hook that is slow, and every key on the
//! machine waits for it. That includes its message loop, through which Windows calls it, so
//! nothing waits there either: not for the focus, not for a file, and for no lock that a
//! thread of less priority can have. On a PC with every processor busy such a thread can lose
//! its processor with the lock in its hand.
//!
//! **It keeps the keys of a chord and touches no other.** What is typed before a chord has moved
//! the focus goes to the window that has it, as with Windows' own keys. The next chord waits until
//! then, or it could be about the wrong window.
//! Should Windows drop the hook all the same, nobody says so. We notice it when we press a key of
//! ours and the hook does not see that, and put in a new one: see [`with_hook`].
//! What it cannot take: Win+L and Ctrl+Alt+Del, which Windows keeps, and keys
//! typed into a window running as administrator unless we do too. It hears Ctrl+Alt+Del all the
//! same, so [`Core::bind`](crate::core::Core::bind) lets nobody have it.
//!
//! **While Super is held, and never else, a second hook hears the mouse**, for the binds on its
//! wheel. It is in exactly as long as we think that Super is down, see [`Hook::hear_mouse`].

use crate::core::Front;
use crate::keys::{ALT, CTRL, Chord, Key, SHIFT, SUPER, Table};
use crate::log;
use crate::native;
use crate::noren;
use crate::press::{self, Count, Press, Step};
use noren_core::{FOCUS_WINDOW, Typing};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, RwLock, Weak};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winmakase_profile::{Cause, Span, moment, odd};

mod shortcut;

/// Marks the input we send, for our own hook to leave alone.
const OURS: usize = 0x574D_4B48;
/// The release paired with a modifier press in the same SendInput batch,
/// distinct from lifting a modifier to type over it.
const FINISH: usize = 0x574D_4B46;
/// A key code no keyboard has, which is a hotkey of ours. Windows lets only the program that
/// had the last input move the foreground, and neither a swallowed key nor a made-up
/// mouse event reliably counts as that. A hotkey does.
const CLAIM: u16 = 0x97;
/// For a window manager that is a thread of ours and that Windows refused the foreground: it
/// presses a hotkey of its own with this in `dwExtraInfo`, and calls again when that arrives.
/// Which key that is, is its own affair.
pub const SPARE_MARK: usize = 0x4E4F_524E;
/// Tells the hook's own thread that the focus is where the chords take it.
const ARRIVED: u32 = WM_APP;
/// Tells it that there is something in [`FORGET`].
const LOST: u32 = WM_APP + 1;
/// How long a chord waits in line for that, in milliseconds. Longer than any focus should take,
/// so it only says that something is wrong.
const OVERDUE: u32 = 1000;

/// The keys that are Super.
const WINS: [u16; 2] = [VK_LWIN, VK_RWIN];
/// With Super this locks the screen, as it always has with the Windows key.
const VK_L: u16 = 0x4C;

/// What the hook reports.
pub enum Event {
    Key {
        id: i64,
        down: bool,
        /// For [`done`], once whatever the chord does has happened.
        ticket: u64,
        /// The number this press has in the profile log.
        cause: Option<Cause>,
        /// Not for a release.
        press: Option<Arc<Press>>,
        /// What the key is about: who has the keyboard now that the focus of every chord before
        /// it has arrived.
        front: Front,
    },
    /// The way out that no config can take away.
    Panic,
}

/// What the keyboard says and is told. A rehearsal has a pretend one.
struct Keyboard {
    is_down: Box<dyn Fn(u16) -> bool>,
    /// Says whether our own hook has seen them.
    press: fn(&[(u16, bool)]) -> bool,
    /// Takes this hook out, or none, and puts a new one of the kind in if there is to be one.
    hook: fn(WINDOWS_HOOK_ID, HHOOK, bool) -> HHOOK,
    lock: fn(),
    typing: fn() -> Typing,
    /// A program that has a monitor to itself is in front, a game most of the time.
    is_playing: fn() -> bool,
    front: fn() -> Option<u64>,
}

/// What a key of ours has the loop do, when its turn comes.
struct Act {
    /// The window that it was pressed for never came.
    lost: bool,
    id: i64,
    /// False for the end of a bind that wants to hear of it.
    down: bool,
    cause: Option<Cause>,
    press: Option<Arc<Press>>,
    /// Where the mouse was, for a button of it.
    at: Option<(i32, i32)>,
    button: Option<u64>,
}

/// When a key went down, on the clock Windows stamps its input and its events with:
/// milliseconds, which start over after 49 days.
type Tick = u32;

struct Modifier {
    code: u16,
    /// Each repeat confirms the key is still down for forget_what_is_lost.
    last: Tick,
    /// Only for shortcut timings. A replacement hook may never have seen the press.
    pressed: Option<Tick>,
}

impl Modifier {
    /// True on the first down. Keep the original press through repeats.
    fn change(keys: &mut Vec<Self>, code: u16, down: bool, time: Tick) -> bool {
        if let Some(i) = keys.iter().position(|key| key.code == code) {
            if down {
                keys[i].last = time;
            } else {
                keys.remove(i);
            }
            return false;
        }
        if down {
            keys.push(Self {
                code,
                last: time,
                pressed: Some(time),
            });
        }
        down
    }
}

struct Swallowed {
    since: Tick,
    button: Option<u64>,
    /// The binds that want to hear it come up.
    ends: Vec<(i64, Option<Cause>)>,
}

/// What the hook has decided on, for [`with_hook`] to carry out.
#[derive(Default)]
struct Todo {
    /// Keys of ours to press, before the loop hears of a chord.
    press: Vec<(u16, bool)>,
    lock: bool,
    /// What the loop is told.
    tell: Vec<Event>,
}

struct Hook {
    /// Where the loop puts the binds, and those that were there with the last key.
    shared: Arc<RwLock<Arc<Table>>>,
    table: Arc<Table>,
    keyboard: Keyboard,
    send: Rc<dyn Fn(Event)>,
    todo: Todo,
    /// Super keys held now. Only we know: Windows never saw them go down.
    held: Vec<Modifier>,
    /// Those of [`MODIFIERS`] that we let go down to Windows and have not seen come up.
    modifiers: Vec<Modifier>,
    /// Swallowed keys that are down, and buttons of the mouse.
    down: HashMap<u16, Swallowed>,
    space: Option<Tick>,
    /// Nothing else was pressed since Super went down.
    alone: bool,
    /// Nothing but Shift, Ctrl and Alt.
    first: bool,
    handle: HHOOK,
    /// The one for the mouse, or null.
    mouse: HHOOK,
    /// Each press has its own number, even at the same pixel in the same millisecond.
    number: u64,
    dragging: Option<(i32, i32)>,
    /// When the wheel was last turned for the binds.
    turned: Option<Tick>,
    chords: &'static Chords,
    /// Those that wait for the one before them.
    line: VecDeque<Act>,
    /// The timer for [`OVERDUE`], while somebody waits.
    clock: usize,
    /// The last one, as long as anybody is at it.
    last: Weak<Press>,
    forget: &'static AtomicU64,
    /// For [`type_chord`], on another thread.
    says: &'static Held,
    nobody: Option<Nobody>,
}

/// Keys go to nobody, see [`Hook::is_for_nobody`].
#[derive(Clone, Copy)]
struct Nobody {
    since: Tick,
    /// The count of [`Typing`] then.
    count: u64,
    /// It has been too long.
    over: bool,
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}
/// Set where key releases go missing: Windows changed desktops, or a program we get no keys
/// from came to the front or left it. What went down before this tick is forgotten.
static FORGET: AtomicU64 = AtomicU64::new(NOTHING_LOST);
/// More than any tick.
const NOTHING_LOST: u64 = u64::MAX;

/// We hear of a change a little after it happened, and by then the next chord may have
/// begun. So its keys are told from the lost ones by when they went down.
///
/// The hook's own thread sees to it at once, as another key may not come for long.
fn forget_before(tick: Tick) {
    FORGET.store(tick.into(), Ordering::Relaxed);
    let hook = THREAD.load(Ordering::Relaxed);
    // SAFETY: no pointers.
    unsafe { PostThreadMessageW(hook, LOST, 0, 0) };
}
/// How many keys of ours our own hook has seen. While we press one Windows calls every hook, so
/// when this is as before then ours is gone.
static SEEN: AtomicU32 = AtomicU32::new(0);
/// Set while [`CLAIM`] is a hotkey of ours.
static CLAIMS: AtomicBool = AtomicBool::new(false);
/// The chords whose focus is still on its way. While one's is, the window in front can be the
/// one it leaves, so the next one waits.
///
/// Numbers and no lock, as the hook asks with every key. In one order for all threads: of two
/// that end the last two things at the same time, one has to see that nothing is left.
struct Chords {
    /// The last one's ticket. They count up from 1.
    asked: AtomicU64,
    /// The last one that has done all it does.
    handled: AtomicU64,
    /// The loop is at one now, and not at something a program or a timer asked for.
    handling: AtomicBool,
    /// How many [`Hold`]s are out, in the lower half. The upper one goes up when those that are
    /// out don't count any more.
    holds: AtomicU64,
    /// A window that somebody waited for never came. For those in line now.
    lost: AtomicBool,
}

static CHORDS: Chords = Chords::new();
const ERA: u64 = 1 << 32;

impl Chords {
    const fn new() -> Self {
        Self {
            asked: AtomicU64::new(0),
            handled: AtomicU64::new(0),
            handling: AtomicBool::new(false),
            holds: AtomicU64::new(0),
            lost: AtomicBool::new(false),
        }
    }

    fn next(&self) -> u64 {
        self.asked.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn done(&self, ticket: u64) {
        self.handling.store(false, Ordering::SeqCst);
        self.handled.fetch_max(ticket, Ordering::SeqCst);
        self.look();
    }

    /// Has the hook's thread go on with what is in line, once nothing is on its way.
    fn look(&self) {
        if !self.coming() {
            // SAFETY: no pointers. With no such thread it fails, and then there is no line.
            unsafe { PostThreadMessageW(THREAD.load(Ordering::Relaxed), ARRIVED, 0, 0) };
        }
    }

    fn hold(&'static self) -> Option<Hold> {
        self.handling.load(Ordering::SeqCst).then(|| {
            let before = self.holds.fetch_add(1, Ordering::SeqCst);
            let press = press::current();
            Hold(
                self,
                before / ERA,
                press.map(|press| (press, native::foreground())),
            )
        })
    }

    /// Whether the focus may still be on its way because of a chord. A chord takes its `Hold`
    /// before it is handled, so that is asked first.
    fn coming(&self) -> bool {
        self.handled.load(Ordering::SeqCst) < self.asked.load(Ordering::SeqCst)
            || !self.holds.load(Ordering::SeqCst).is_multiple_of(ERA)
    }

    /// Waits for none of them any more, and that for good: a `Hold` that nobody ever drops
    /// would hold up every later chord as well.
    fn give_up(&self) {
        self.lost.store(true, Ordering::SeqCst);
        let asked = self.asked.load(Ordering::SeqCst);
        self.handled.fetch_max(asked, Ordering::SeqCst);
        let next = |holds| Some((holds / ERA + 1) * ERA);
        let _ = self
            .holds
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, next);
    }
}

/// Says that the focus is still on its way after the chord has been handled, until this is
/// dropped, on any thread. The next chord is about the window it goes to, and waits for it.
#[must_use = "the focus has arrived when it is dropped"]
pub struct Hold(&'static Chords, u64, Option<(Arc<Press>, Option<u64>)>);

impl Hold {
    /// To be dropped with this when Windows never let the window come. What waited for it was
    /// not pressed for the one that is in front now.
    pub fn never_came(self) {
        self.0.lost.store(true, Ordering::SeqCst);
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let Self(chords, era, press) = self;
        // Also dropped when the focus stays where it is, when another request takes the place of
        // this one, and when somebody has waited long enough.
        if let Some((press, before)) = press {
            let front = native::foreground();
            if front.is_some() && front != *before {
                press.step(Step::Front);
            }
        }
        let less = |holds: u64| (holds / ERA == *era).then(|| holds - 1);
        let counted = chords
            .holds
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, less);
        if counted.is_ok() {
            chords.look();
        }
    }
}

/// To be taken within a backend's `run`. None for what no chord asked for: nothing waits for
/// that, whatever a program wants in front.
pub fn hold() -> Option<Hold> {
    CHORDS.hold()
}

/// The loop takes up a chord.
pub fn begin() {
    CHORDS.handling.store(true, Ordering::SeqCst);
}

/// The chord with this ticket did what it does.
pub fn done(ticket: u64) {
    CHORDS.done(ticket);
}

fn is_down(code: u16) -> bool {
    // SAFETY: no pointers.
    unsafe { GetAsyncKeyState(i32::from(code)) < 0 }
}

const fn tap(code: u16) -> [(u16, bool); 2] {
    [(code, true), (code, false)]
}

fn mark(keys: &[(u16, bool)], code: u16, down: bool) -> usize {
    if !down && is_modifier(code) && !WINS.contains(&code) && keys.contains(&(code, true)) {
        FINISH
    } else {
        OURS
    }
}

/// Says whether our own hook is still there to see them.
fn press(keys: &[(u16, bool)]) -> bool {
    let seen = SEEN.load(Ordering::SeqCst);
    let input = |(code, down): &(u16, bool)| {
        let extended = matches!(code, 0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F)
            || matches!(*code, VK_RMENU | VK_RCONTROL | 0xAD..=0xB7);
        let up = if *down { 0 } else { KEYEVENTF_KEYUP };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: *code,
                    // SAFETY: no pointers.
                    wScan: unsafe { MapVirtualKeyW(u32::from(*code), MAPVK_VK_TO_VSC) } as u16,
                    dwFlags: up | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 },
                    time: 0,
                    dwExtraInfo: mark(keys, *code, *down),
                },
            },
        }
    };
    let inputs: Vec<INPUT> = keys.iter().map(input).collect();
    let (count, size) = (inputs.len() as u32, size_of::<INPUT>() as i32);
    // SAFETY: the array and its count match, and the size is the struct's.
    if unsafe { SendInput(count, inputs.as_ptr(), size) } != count {
        log::warn("Windows took not all of the keys we pressed");
        drop(odd("press-refused"));
    }
    SEEN.load(Ordering::SeqCst) != seen
}

/// The keys that nobody but us presses and that Windows takes as down, the claim's and those
/// Noren picks from. No keyboard has them, so one stays down until we let go of it or the PC
/// restarts.
fn own_that_are_down() -> impl Iterator<Item = u16> {
    (CLAIM..=0x9F).filter(|code| is_down(*code))
}

/// To be asked when we end: the log says which we leave down.
pub fn say_left_down() {
    for code in own_that_are_down() {
        odd("key-left-down").set("key", format_args!("0x{code:02x}"));
    }
}

/// Lets go of what one of us before this one left down. Those until 25 December 2026 all did.
fn let_go_of_own() {
    for code in own_that_are_down() {
        press(&[(code, false)]);
        odd("key-found-down").set("key", format_args!("0x{code:02x}"));
    }
}

/// Makes this the program that had the last input, so that it may move the foreground or let
/// another do it.
pub fn claim_input() {
    // For a chord that is being handled the hook did this.
    if CLAIMS.load(Ordering::Relaxed) && !CHORDS.handling.load(Ordering::Relaxed) {
        press(&tap(CLAIM));
    }
}

const MODIFIERS: [(u32, u16); 8] = [
    (SHIFT, VK_LSHIFT),
    (SHIFT, VK_RSHIFT),
    (CTRL, VK_LCONTROL),
    (CTRL, VK_RCONTROL),
    (ALT, VK_LMENU),
    (ALT, VK_RMENU),
    (SUPER, VK_LWIN),
    (SUPER, VK_RWIN),
];

fn is_button(code: u16) -> bool {
    matches!(code, VK_LBUTTON | VK_RBUTTON)
}

fn is_modifier(code: u16) -> bool {
    MODIFIERS.iter().any(|(_, modifier)| *modifier == code)
}

/// Those of [`MODIFIERS`] that somebody holds and what Windows has of them, a bit for each. Only
/// the hook writes here, as they come by, ours too: two programs that press keys at once are in
/// some order there, and nowhere else.
struct Held {
    held: AtomicU8,
    /// Those that are up for Windows all the same: Super, and what we let go of to
    /// type something. They stay up there until a key passes that needs them, and then the hook
    /// presses them ahead of it. Windows waits for the hook with that key, so whoever holds them
    /// can't let go in between. Pressed at any other moment they could come behind their own
    /// release, and stay down for good.
    lifted: AtomicU8,
    /// Modifiers we put down. Those also held were put back for a key that
    /// passed during Super. The rest belong only to the shortcut we type.
    ours: AtomicU8,
}

static HELD: Held = Held::new();

impl Held {
    const fn new() -> Self {
        Self {
            held: AtomicU8::new(0),
            lifted: AtomicU8::new(0),
            ours: AtomicU8::new(0),
        }
    }

    fn bits(codes: impl Fn(u16) -> bool) -> u8 {
        let bits = MODIFIERS.iter().enumerate();
        bits.fold(0, |all, (bit, (_, code))| {
            all | u8::from(codes(*code)) << bit
        })
    }

    fn codes(bits: u8) -> Vec<u16> {
        let codes = MODIFIERS.iter().enumerate();
        let codes = codes.filter(|(bit, _)| bits >> bit & 1 != 0);
        codes.map(|(_, (_, code))| *code).collect()
    }

    /// Those that are held and up for Windows.
    fn lifted(&self) -> u8 {
        let held = self.held.load(Ordering::SeqCst);
        if held & Self::bits(|code| WINS.contains(&code)) == 0 {
            return 0;
        }
        held & self.lifted.load(Ordering::SeqCst)
    }

    fn typing(&self) -> u8 {
        self.ours.load(Ordering::SeqCst) & !self.held.load(Ordering::SeqCst)
    }

    /// Those that are held and down for Windows.
    fn down(&self) -> Vec<u16> {
        Self::codes(self.held.load(Ordering::SeqCst) & !self.lifted.load(Ordering::SeqCst))
    }

    /// One of them comes by, from somebody's hand or from us. True to keep it from Windows, which
    /// gets one release for each press.
    fn comes_by(&self, code: u16, down: bool, by_us: bool) -> bool {
        let one = Self::bits(|held| held == code);
        let has = |of: &AtomicU8| of.load(Ordering::SeqCst) & one != 0;
        let set = |of: &AtomicU8, on| match on {
            true => of.fetch_or(one, Ordering::SeqCst),
            false => of.fetch_and(!one, Ordering::SeqCst),
        };
        let (held, lifted) = (has(&self.held), has(&self.lifted));
        let kept = one != 0
            && !down
            && match by_us {
                true if !held => !has(&self.ours),
                true => lifted,
                false => held && lifted,
            };
        set(&self.lifted, by_us && !down && held);
        // Super itself has its own release, even when we pass it to Windows.
        set(
            &self.ours,
            by_us && down && (!held || lifted && !WINS.contains(&code)),
        );
        if !by_us {
            set(&self.held, down);
        }
        kept
    }

    /// Between preparing a shortcut and seeing its keys, a real press can
    /// take ownership. Its modifier is already down for Windows. The paired
    /// release must neither let it up nor mark it as lifted.
    fn injected(&self, code: u16, down: bool, mark: usize) -> bool {
        if mark == FINISH && self.ours.load(Ordering::SeqCst) & Self::bits(|k| k == code) == 0 {
            return true;
        }
        self.comes_by(code, down, true)
    }

    /// Somebody holds it, and Windows is not to know yet.
    fn withhold(&self, code: u16) {
        let one = Self::bits(|held| held == code);
        self.held.fetch_or(one, Ordering::SeqCst);
        self.lifted.fetch_or(one, Ordering::SeqCst);
    }

    /// What to press ahead of a key that passes, so that it comes with what its owner holds.
    fn as_it_was(&self) -> Vec<(u16, bool)> {
        let up = keys(&Self::codes(self.typing()), false);
        let down = keys(&Self::codes(self.lifted()), true);
        up.into_iter().chain(down).collect()
    }
}

/// Types a chord into the focused window. Modifiers that the user holds for the bind that asked
/// are let go first. Always the whole of it, in one call to Windows: nothing can happen to us
/// between a press and its release then, and no key stays down.
pub fn type_chord(mods: u32, code: Option<u16>) {
    press(&typed_over(mods, code, HELD.down()));
}

/// What to press for that.
fn typed_over(mods: u32, code: Option<u16>, mut held: Vec<u16>) -> Vec<(u16, bool)> {
    let has = |mask: u32| (MODIFIERS.iter()).any(|(of, code)| *of == mask && held.contains(code));
    let left = [
        (SHIFT, VK_LSHIFT),
        (CTRL, VK_LCONTROL),
        (ALT, VK_LMENU),
        (SUPER, VK_LWIN),
    ];
    let wanted = left
        .iter()
        .filter(|(mask, _)| mods & mask != 0 && !has(*mask));
    let wanted: Vec<u16> = wanted.map(|(_, code)| *code).chain(code).collect();
    let wants = |code: &u16| (MODIFIERS.iter()).any(|(of, key)| key == code && mods & of != 0);
    held.retain(|code| !wants(code));

    let mut typed = keys(&held, false);
    typed.extend(keys(&wanted, true));
    typed.extend(keys(&wanted, false).into_iter().rev());
    typed
}

fn keys(codes: &[u16], down: bool) -> Vec<(u16, bool)> {
    codes.iter().map(|code| (*code, down)).collect()
}

/// The virtual key at a place on the keyboard.
pub fn key_at(scan: u16) -> Option<u16> {
    // SAFETY: no pointers.
    let code = unsafe { MapVirtualKeyW(u32::from(scan), MAPVK_VSC_TO_VK) } as u16;
    (code != 0).then_some(code)
}

/// Its place on the keyboard. Remote control programs and some macro tools send a key without
/// one, and Omarchy binds the number row by place.
fn place(key: &KBDLLHOOKSTRUCT) -> u16 {
    if key.scanCode != 0 {
        return key.scanCode as u16;
    }
    // SAFETY: no pointers.
    unsafe { MapVirtualKeyW(key.vkCode, MAPVK_VK_TO_VSC) as u16 }
}

impl Hook {
    fn new(shared: Arc<RwLock<Arc<Table>>>, send: Rc<dyn Fn(Event)>) -> Self {
        Self {
            shared,
            table: Arc::default(),
            keyboard: Keyboard {
                is_down: Box::new(is_down),
                press,
                hook: change_hook,
                lock: native::lock,
                typing: noren::typing,
                is_playing: noren::is_playing,
                front: native::foreground,
            },
            send,
            todo: Todo::default(),
            held: Vec::new(),
            modifiers: Vec::new(),
            down: HashMap::new(),
            space: None,
            alone: false,
            first: false,
            handle: null_mut(),
            mouse: null_mut(),
            number: 0,
            dragging: None,
            turned: None,
            chords: &CHORDS,
            line: VecDeque::new(),
            clock: 0,
            last: Weak::new(),
            forget: &FORGET,
            says: &HELD,
            nobody: None,
        }
    }

    /// The binds. While the loop is putting others there, the ones from before do once more.
    fn binds(&mut self) -> Arc<Table> {
        if let Ok(shared) = self.shared.try_read() {
            self.table.clone_from(&shared);
        }
        self.table.clone()
    }

    fn is_down(&self, code: u16) -> bool {
        (self.keyboard.is_down)(code)
    }

    /// Down for whoever has a finger on it, whatever Windows was told.
    fn is_held(&self, code: u16) -> bool {
        let one = Held::bits(|held| held == code);
        let ours = self.says.typing() & one != 0;
        self.is_down(code) && !ours || self.says.lifted() & one != 0
    }

    fn mods(&self) -> u32 {
        let held = MODIFIERS.iter();
        let held = held.filter(|(mask, code)| *mask != SUPER && self.is_held(*code));
        let first = if self.held.is_empty() { 0 } else { SUPER };
        held.fold(first, |all, (mask, _)| all | mask)
    }

    /// True to keep the key from everyone else. It came at this time on the profile
    /// log's clock.
    fn key(&mut self, key: &KBDLLHOOKSTRUCT, down: bool, at: i64) -> bool {
        self.forget_what_is_lost();
        let first = self.first;
        let windows = (down && winmakase_profile::enabled() && !is_modifier(key.vkCode as u16))
            .then(|| Held::bits(|code| self.is_down(code)));
        let private = windows.is_some_and(|bits| self.private_input(key, bits));
        let kept = self.decide(key, down, at, private);
        if let Some(bits) = windows.filter(|_| !private) {
            self.shortcut(key, bits, false, kept, first);
        }
        if down && !kept && !is_modifier(key.vkCode as u16) {
            self.todo.press.extend(self.says.as_it_was());
        }
        kept
    }

    fn decide(&mut self, key: &KBDLLHOOKSTRUCT, down: bool, at: i64, private: bool) -> bool {
        let code = key.vkCode as u16;
        if code == VK_SPACE {
            self.space = down.then_some(key.time);
        }
        if code == VK_ESCAPE && down && self.space.is_some() && self.is_held(VK_LCONTROL) {
            // Gone before anything else, so the keyboard is free whatever happens next.
            self.handle = (self.keyboard.hook)(WH_KEYBOARD_LL, self.handle, false);
            self.held.clear();
            self.end_lifts();
            self.down.clear();
            self.line.clear();
            self.todo.tell.push(Event::Panic);
            return true;
        }
        if WINS.contains(&code) {
            return self.super_key(code, down, key.time, at);
        }
        // Asked before the key does anything itself.
        let on_its_way = self.is_on_its_way();
        if !down {
            let lifted = is_modifier(code) && self.modifier(code, false, key.time);
            let ours = self.down.remove(&code);
            // Windows can stop waiting for the hook and deliver a press we kept.
            // Its state still precedes this release, so pair that press too.
            let kept = (ours.is_some() || lifted) && !self.is_down(code);
            self.end(ours, None);
            // Whoever got its press, a bind may be for the release.
            self.released(key, at);
            return kept;
        }
        self.alone = false;

        let table = self.binds();
        let mods = self.mods();
        let ours = self.down.contains_key(&code);
        // Windows had its press, as Super went down behind it. So it is Windows' until it is up.
        let theirs = !ours && self.is_down(code);
        let repeat = ours || theirs;
        let first = self.is_first_behind_super(code) && !theirs;
        if code == VK_L && mods == SUPER {
            self.todo.lock = !repeat;
            return !theirs;
        }
        let (mut takes, mut ends, mut run) = (false, Vec::new(), Vec::new());
        let mut bound = false;
        for entry in table.matching(place(key), code, mods) {
            bound = true;
            if theirs && !entry.passes {
                continue;
            }
            takes |= !entry.passes;
            if !entry.on_release && (!repeat || entry.repeating) {
                run.push(entry.id);
            }
            if entry.both {
                ends.push(entry.id);
            }
        }
        if first && !bound && mods & SUPER != 0 && !private {
            let label = Chord::at(mods, place(key)).label();
            let mut span = Span::new("unbound").name(&label).always();
            span.set("vk", format!("0x{code:X}"));
        }
        // One that we keep is held for nobody else.
        if is_modifier(code) && !takes && !ours {
            self.modifier(code, true, key.time);
        }
        // It comes again in 30 ms, and if not, then the key is up.
        if repeat && on_its_way {
            return ours;
        }
        let press = if run.is_empty() || private {
            None
        } else {
            Press::new(at)
        };
        let cause = press.as_ref().and_then(|press| press.cause);
        for id in run {
            self.act(Act {
                lost: false,
                id,
                down: true,
                cause,
                press: press.clone(),
                at: None,
                button: None,
            });
        }
        if ours {
            // Keep repeats with the original press.
            return true;
        }
        if takes {
            let swallowed = Swallowed {
                since: key.time,
                button: None,
                ends: ends.into_iter().map(|id| (id, cause)).collect(),
            };
            self.down.insert(code, swallowed);
        } else if on_its_way && !is_modifier(code) {
            // How many there are says whether it would help anybody to keep them until then.
            let last = self.last.upgrade();
            last.iter().for_each(|press| press.count(Count::Behind));
        }
        if !takes && !repeat && !is_modifier(code) && self.is_for_nobody(key.time) {
            let ends = Vec::new();
            self.down.insert(
                code,
                Swallowed {
                    since: key.time,
                    button: None,
                    ends,
                },
            );
            return true;
        }
        takes
    }

    /// The wheel was turned, towards the hand or away from it. True to keep that from the window it
    /// is over. As on Hyprland one turn is one step however far it goes, and for a while after it
    /// (`binds:scroll_event_delay`) the wheel is the window's.
    fn wheel(&mut self, down: bool, time: Tick, at: i64) -> bool {
        self.forget_what_is_lost();
        let table = self.binds();
        // Nothing comes of Super by itself after this, whoever the wheel is for.
        self.alone = false;
        let past = |last: Tick| time.wrapping_sub(last) >= table.scroll_delay;
        if !self.turned.is_none_or(past) {
            return false;
        }
        self.turned = Some(time);
        let mut takes = false;
        for entry in table.on(Key::Wheel { down }, self.mods()) {
            takes |= !entry.passes;
            self.run(entry.id, at);
        }
        takes
    }

    /// Keep a bound press and its release together. Noren finds what to take up
    /// at the press itself. Its last look at the pointer may still be in a gap.
    fn button(&mut self, code: u16, spot: (i32, i32), time: Tick, at: i64) -> bool {
        self.forget_what_is_lost();
        self.alone = false;
        if (self.keyboard.is_playing)() {
            return false;
        }
        let table = self.binds();
        let (mut takes, mut ends) = (false, Vec::new());
        let mut button = None;
        for entry in table.on(Key::Virtual(code), self.mods()) {
            takes |= !entry.passes;
            let press = Press::new(at);
            let cause = press.as_ref().and_then(|press| press.cause);
            if entry.both {
                if button.is_none() && !entry.passes {
                    self.number += 1;
                    button = Some(self.number);
                    noren::moved(self.number, None);
                    self.dragging = Some(spot);
                }
                ends.push((entry.id, cause));
            }
            self.act(Act {
                lost: false,
                id: entry.id,
                down: true,
                cause,
                press,
                at: Some(spot),
                button,
            });
        }
        if takes {
            self.down.insert(
                code,
                Swallowed {
                    since: time,
                    ends,
                    button,
                },
            );
        }
        takes
    }

    fn motion(&mut self, spot: (i32, i32)) {
        if let Some(last) = &mut self.dragging {
            *last = spot;
            noren::moved(self.number, Some(spot));
        }
    }

    /// It came up. That is for whoever had the press.
    fn button_up(&mut self, code: u16, spot: (i32, i32)) -> bool {
        self.forget_what_is_lost();
        let ours = self.down.remove(&code);
        let kept = ours.is_some() && !self.is_down(code);
        self.end(ours, Some(spot));
        kept
    }

    /// Tells the binds that want to hear it that these have come up.
    fn end(&mut self, keys: impl IntoIterator<Item = Swallowed>, at: Option<(i32, i32)>) {
        for key in keys {
            let at = if key.button == Some(self.number) {
                noren::moved(self.number, None);
                at.or(self.dragging.take())
            } else {
                at
            };
            for (id, cause) in key.ends {
                self.act(Act {
                    lost: false,
                    id,
                    down: false,
                    cause,
                    press: None,
                    at,
                    button: key.button,
                });
            }
        }
    }

    /// Without Super what a button does with it is over, as on Hyprland. The button is ours all the
    /// same until it is up.
    fn end_buttons(&mut self) {
        if self.held.is_empty() {
            let buttons = self.down.iter_mut().filter(|(code, _)| is_button(**code));
            let buttons = buttons.map(|(_, key)| Swallowed {
                since: key.since,
                button: key.button.take(),
                ends: std::mem::take(&mut key.ends),
            });
            let over: Vec<Swallowed> = buttons.collect();
            self.end(over, None);
        }
    }

    /// Hears the mouse as long as Super is down, or a button that we kept, and no longer. Every move
    /// of the mouse waits for a hook of the mouse, in a game too. To be asked after whatever may
    /// have changed that.
    fn hear_mouse(&mut self) {
        let on = !self.held.is_empty() || self.down.keys().any(|code| is_button(*code));
        if on == self.mouse.is_null() {
            self.mouse = (self.keyboard.hook)(WH_MOUSE_LL, self.mouse, on);
        }
    }

    /// A menu has opened, and Windows has not let it have the keyboard yet. What is typed is meant
    /// for it and would go to the window before it, so it goes to nobody. That is over as soon as
    /// Noren says so, and here as well when Noren says nothing for as long as a request lasts: then
    /// it stands still, and nobody is to lose the keyboard for that.
    fn is_for_nobody(&mut self, at: Tick) -> bool {
        let typing = (self.keyboard.typing)();
        if !typing.refused {
            self.nobody = None;
            return false;
        }
        let count = typing.count;
        let before = self.nobody.filter(|nobody| nobody.count == count);
        let mut nobody = before.unwrap_or_else(|| {
            log::warn("a menu waits for the keyboard, and keys go to nobody until it has it");
            drop(odd("keys-to-nobody"));
            Nobody {
                since: at,
                count,
                over: false,
            }
        });
        if !nobody.over && at.wrapping_sub(nobody.since) >= FOCUS_WINDOW as Tick {
            log::warn("keys go to the window in front again, as Noren says no more of the menu");
            drop(odd("keys-back"));
            nobody.over = true;
        }
        self.nobody = Some(nobody);
        !nobody.over
    }

    /// Whether the next chord has to wait.
    fn is_on_its_way(&self) -> bool {
        self.chords.coming() || !self.line.is_empty()
    }

    /// At once when nothing is on its way, and else in its turn. What it is about is the window
    /// that is in front then, and which one that is must not depend on how busy the PC is.
    fn act(&mut self, act: Act) {
        if let Some(press) = &act.press {
            self.last = Arc::downgrade(press);
        }
        if self.is_on_its_way() {
            self.line.push_back(act);
            if self.line.len() == 1 {
                self.start_the_clock();
            }
        } else {
            self.act_now(act);
        }
    }

    fn act_now(&mut self, act: Act) {
        let Act {
            lost,
            id,
            down,
            cause,
            press,
            at,
            button,
        } = act;
        // Before anyone acts on the chord. When the key is no hotkey of ours, it would only go
        // to the program in front.
        if CLAIMS.load(Ordering::Relaxed) {
            self.todo.press.extend(tap(CLAIM));
        }
        let front = Front {
            typing: (self.keyboard.typing)(),
            window: (self.keyboard.front)().unwrap_or(0),
            unsure: false,
            instead: lost,
            at,
            button,
        };
        let ticket = self.chords.next();
        press.iter().for_each(|press| press.step(Step::Matched));
        self.todo.tell.push(Event::Key {
            id,
            down,
            ticket,
            cause,
            press,
            front,
        });
    }

    /// Has the next chord act if nothing is on its way any more.
    fn next_in_line(&mut self) {
        if self.chords.lost.swap(false, Ordering::SeqCst) {
            self.line.iter_mut().for_each(|act| act.lost = true);
        }
        if self.chords.coming() {
            return;
        }
        if let Some(act) = self.line.pop_front() {
            self.act_now(act);
        }
        if !self.line.is_empty() {
            self.start_the_clock();
        }
    }

    /// Each one that is first in line waits for the whole of [`OVERDUE`].
    fn start_the_clock(&mut self) {
        // SAFETY: no pointers. It starts this thread's own timer again, or a first one.
        self.clock = unsafe { SetTimer(null_mut(), self.clock, OVERDUE, None) };
    }

    /// The clock has run out, for a wait that may be over.
    fn overdue(&mut self) {
        // SAFETY: no pointers.
        unsafe { KillTimer(null_mut(), self.clock) };
        self.clock = 0;
        if self.chords.coming() && !self.line.is_empty() {
            log::warn(
                "a chord waited 1 s for the window of the one before it, and is about the window \
                 in front now",
            );
            drop(odd("chord-overdue"));
            self.chords.give_up();
        }
        self.next_in_line();
    }

    fn released(&mut self, key: &KBDLLHOOKSTRUCT, at: i64) {
        let table = self.binds();
        let mods = self.mods();
        for entry in table.matching(place(key), key.vkCode as u16, mods) {
            if entry.on_release {
                self.run(entry.id, at);
            }
        }
    }

    /// A bind that is over with this.
    fn run(&mut self, id: i64, at: i64) {
        let press = Press::new(at);
        self.act(Act {
            lost: false,
            id,
            down: true,
            cause: press.as_ref().and_then(|press| press.cause),
            press,
            at: None,
            button: None,
        });
    }

    /// What went down before [`FORGET`] may have come up unseen.
    fn forget_what_is_lost(&mut self) {
        let Ok(tick) = Tick::try_from(self.forget.swap(NOTHING_LOST, Ordering::Relaxed)) else {
            return;
        };
        let stays = |since: Tick| since.wrapping_sub(tick) as i32 >= 0;
        self.held.retain(|key| stays(key.last));
        self.modifiers.retain(|key| stays(key.last));
        if self.held.is_empty() {
            self.end_lifts();
        } else {
            self.say_what_is_held();
        }
        let lost = self.down.extract_if(|_, key| !stays(key.since));
        let lost: Vec<Swallowed> = lost.map(|(_, key)| key).collect();
        self.end(lost, None);
        self.end_buttons();
        self.space = self.space.filter(|since| stays(*since));
        (self.alone, self.first) = (false, false);
    }

    /// The one key that the profile log may name although no bind has it. Super can count as
    /// held when it isn't, as its release went past us, and then what somebody types would all
    /// look like chords, a password too.
    fn is_first_behind_super(&mut self, code: u16) -> bool {
        !is_modifier(code) && std::mem::take(&mut self.first)
    }

    /// Shift, Ctrl, Alt or Win went down or came up. True to keep that from Windows.
    fn modifier(&mut self, code: u16, down: bool, at: Tick) -> bool {
        let kept = self.says.comes_by(code, down, false);
        Modifier::change(&mut self.modifiers, code, down, at);
        kept
    }

    fn say_what_is_held(&self) {
        let all = self.modifiers.iter().chain(&self.held);
        let held = |code| all.clone().any(|key| key.code == code);
        let held = Held::bits(held);
        self.says.held.store(held, Ordering::SeqCst);
        self.says.lifted.fetch_and(held, Ordering::SeqCst);
    }

    /// A lift belongs to one hold of Super. A release may have gone past
    /// us. End any press we made to put a lifted modifier back, and believe
    /// only Windows about the others. A real release already cleared our bit.
    fn end_lifts(&mut self) {
        let restored =
            self.says.held.load(Ordering::SeqCst) & self.says.ours.load(Ordering::SeqCst);
        self.says.lifted.store(0, Ordering::SeqCst);
        if restored != 0 {
            self.todo
                .press
                .extend(Held::codes(restored).into_iter().map(|code| (code, false)));
        }
        self.modifiers.retain(|key| {
            restored & Held::bits(|code| code == key.code) == 0 && (self.keyboard.is_down)(key.code)
        });
        self.say_what_is_held();
    }

    fn super_key(&mut self, code: u16, down: bool, time: Tick, at: i64) -> bool {
        let before = self.held.len();
        if down && before == 0 {
            self.end_lifts();
        }
        let new = Modifier::change(&mut self.held, code, down, time);
        if new {
            // The other one with it is no Super by itself.
            (self.alone, self.first) = (before == 0, true);
        } else if !down {
            self.end_buttons();
        }
        // Windows gets it ahead of a key that is for Windows, and else not at all. So nothing of
        // Windows' can come of a chord of ours.
        let waits = Held::codes(self.says.lifted()).contains(&code);
        if down && (waits || new && !self.is_down(code)) {
            self.says.withhold(code);
            return true;
        }
        let kept = self.says.comes_by(code, down, false) && !self.is_down(code);
        if self.held.is_empty() {
            self.end_lifts();
        }
        if kept && self.alone {
            self.tapped(code, at);
        }
        kept
    }

    /// Super by itself, let go of again. It does what Super+Alt+Space does, which has the apps on
    /// it. In a game nothing comes of it, as one hits it there without meaning to. With Shift,
    /// Ctrl or Alt it is the Windows key, and so it is when nothing is on Super+Alt+Space.
    fn tapped(&mut self, code: u16, at: i64) {
        if (self.keyboard.is_playing)() {
            return;
        }
        let table = self.binds();
        let mut apps = table.on(Key::Virtual(VK_SPACE), SUPER | ALT).peekable();
        if self.mods() != 0 || apps.peek().is_none() {
            self.todo.press.extend(tap(code));
            return;
        }
        for entry in apps {
            self.run(entry.id, at);
        }
    }

    /// A key went past the hook, so Windows has dropped it, or was too busy to wait for it. False
    /// when it is still there.
    fn put_back(&mut self) -> bool {
        if (self.keyboard.front)().is_some_and(native::outranks_us) {
            // With such a program in front no hook of ours gets a key.
            return false;
        }
        log::warn("a key went past the keyboard hook, so there is a new one");
        drop(odd("key-past-hook"));
        // When Windows refuses, the next Super key gets here again.
        self.handle = (self.keyboard.hook)(WH_KEYBOARD_LL, self.handle, true);
        // SAFETY: no pointers.
        self.begin_again(unsafe { GetTickCount() });
        true
    }

    /// Nobody knows what went past, but Windows knows which keys are down.
    fn begin_again(&mut self, now: Tick) {
        self.held.clear();
        self.modifiers.clear();
        // Nor is there any more that we keep from Windows. A Super key that it has as down by now
        // has to come up there as well.
        self.end_lifts();
        let lost: Vec<Swallowed> = self.down.drain().map(|(_, key)| key).collect();
        self.end(lost, None);
        self.space = None;
        for code in WINS {
            if self.is_down(code) {
                self.super_key(code, true, now, 0);
            }
        }
        for key in &mut self.held {
            key.pressed = None;
        }
        for (_, code) in MODIFIERS {
            if self.is_down(code) && self.is_held(code) {
                self.modifiers.push(Modifier {
                    code,
                    last: now,
                    pressed: None,
                });
            }
        }
        self.say_what_is_held();
    }
}

/// Gives the hook this to do and carries out what it decides on.
///
/// Whoever presses a key waits for every keyboard hook on the PC, and PowerToys and AutoHotkey
/// have one, too. Meanwhile Windows gives us the next key that somebody types. So nothing is
/// borrowed when we press one, and the chord it is for counts as on its way by then: another
/// chord that comes meanwhile waits for it.
fn with_hook<T: Default>(ask: impl FnOnce(&mut Hook) -> T) -> T {
    let decided = HOOK.with(|hook| {
        let Ok(mut hook) = hook.try_borrow_mut() else {
            log::warn("a key went past the keyboard hook, which was at another one");
            drop(odd("key-slipped"));
            return None;
        };
        let hook = hook.as_mut()?;
        let answer = ask(hook);
        hook.hear_mouse();
        let todo = std::mem::take(&mut hook.todo);
        let Keyboard { press, lock, .. } = hook.keyboard;
        Some((answer, todo, (press, lock), hook.send.clone()))
    });
    let Some((answer, todo, (press, lock), send)) = decided else {
        return T::default();
    };
    if !todo.press.is_empty() && !press(&todo.press)
        // A final modifier release after the emergency exit sees no hook by design.
        && !todo.tell.iter().any(|event| matches!(event, Event::Panic))
    {
        // It may have missed that Super came up, and then the wheel would do for ever what it
        // does with Super.
        with_hook(Hook::put_back);
    }
    if todo.lock {
        lock();
    }
    todo.tell.into_iter().for_each(|event| send(event));
    answer
}

unsafe extern "system" fn callback(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // How long keys are held up, and nothing about which: a count of them would already say
        // how long a password is. Those in the few milliseconds behind a chord are counted.
        let mut span = Span::new("hook");
        let at = moment();
        let chords = CHORDS.asked.load(Ordering::Relaxed);
        // SAFETY: Windows passes a KBDLLHOOKSTRUCT that lives for this call.
        let key = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        let down = message as u32 == WM_KEYDOWN || message as u32 == WM_SYSKEYDOWN;
        let code = key.vkCode as u16;
        let taken = if [OURS, FINISH, SPARE_MARK].contains(&key.dwExtraInfo) {
            // A hotkey takes the press of our own two. The release goes on to whoever is in
            // front, as with any hotkey: Windows has a key as down until it has seen that.
            let twice = || with_hook(|hook| hook.says.injected(code, down, key.dwExtraInfo));
            SEEN.fetch_add(1, Ordering::SeqCst);
            if down
                && key.dwExtraInfo == OURS
                && code != CLAIM
                && !is_modifier(code)
                && winmakase_profile::enabled()
            {
                with_hook(|hook| {
                    let windows = Held::bits(|code| hook.is_down(code));
                    if !hook.private_input(key, windows) {
                        hook.shortcut(key, windows, true, false, false);
                    }
                });
            }
            is_modifier(code) && twice()
        } else {
            with_hook(|hook| hook.key(key, down, at))
        };
        span = if CHORDS.asked.load(Ordering::Relaxed) == chords {
            span.uncounted()
        } else {
            span.name("chord")
        };
        drop(span);
        if taken {
            return 1;
        }
    }
    // SAFETY: passes on exactly what came in.
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

/// The mouse, while Super is held. It decides and passes on, and looks at no window.
unsafe extern "system" fn mouse_callback(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: Windows passes an MSLLHOOKSTRUCT that lives for this call.
        let mouse = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        let (spot, time) = ((mouse.pt.x, mouse.pt.y), mouse.time);
        let taken = match message as u32 {
            WM_MOUSEWHEEL => {
                // Less than nothing is towards the hand.
                let down = ((mouse.mouseData >> 16) as i16) < 0;
                let at = moment();
                with_hook(|hook| hook.wheel(down, time, at))
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let code = if message as u32 == WM_LBUTTONDOWN {
                    VK_LBUTTON
                } else {
                    VK_RBUTTON
                };
                let at = moment();
                with_hook(|hook| hook.button(code, spot, time, at))
            }
            WM_LBUTTONUP => with_hook(|hook| hook.button_up(VK_LBUTTON, spot)),
            WM_RBUTTONUP => with_hook(|hook| hook.button_up(VK_RBUTTON, spot)),
            WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEHWHEEL => with_hook(|hook| {
                hook.alone = false;
                false
            }),
            WM_MOUSEMOVE => {
                HOOK.with(|hook| {
                    if let Ok(mut slot) = hook.try_borrow_mut()
                        && let Some(hook) = slot.as_mut()
                    {
                        hook.motion(spot);
                    }
                });
                false
            }
            _ => false,
        };
        if taken {
            return 1;
        }
    }
    // SAFETY: passes on exactly what came in.
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

unsafe extern "system" fn desktop_switched(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    at: Tick,
) {
    forget_before(at.wrapping_add(1));
    // What was pressed here is not for the lock screen, and its time is over after it. That
    // something is over is said all the same.
    with_hook(|hook| hook.line.retain(|act| !act.down));
}

unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    at: Tick,
) {
    // Windows says so for a change it refused, too, so it is asked who is in front.
    // SAFETY: no pointers.
    let front = unsafe { GetForegroundWindow() };
    look_up_to(front as u64, at);
}

/// With a program in front that has more rights than we have, every chord goes to it and
/// none to us, the way out included. Nobody can tell from the outside, so the log says it.
/// It came to the front at this tick.
fn look_up_to(front: u64, at: Tick) {
    static BEYOND: AtomicBool = AtomicBool::new(false);
    let beyond = native::outranks_us(front);
    log::trace(|| {
        let rank = if beyond { "more" } else { "no more" };
        format!("in front: {front:x}, with {rank} rights than ours")
    });
    if BEYOND.swap(beyond, Ordering::Relaxed) != beyond {
        // A tick is up to 16 ms. A key of the same one was there before such a program, and
        // after it when it left: while it was in front we saw none.
        forget_before(at.wrapping_add(u32::from(beyond)));
    }
    if beyond {
        log::once(&format!(
            "WARN {} runs as administrator and we do not: while it is in front Windows gives \
             us no keys, so no chord works, and it cannot be moved or tiled",
            native::program_and_class(front)
        ));
    }
}

/// With every modifier there is, as a chord's own are still held when it is pressed.
fn register_claim() {
    let refused = |mods: &HOT_KEY_MODIFIERS| {
        // SAFETY: no pointers. The bits are MOD_ALT, MOD_CONTROL, MOD_SHIFT and MOD_WIN.
        unsafe { RegisterHotKey(null_mut(), 1 + *mods as i32, *mods, CLAIM.into()) == 0 }
    };
    match (0..16).filter(refused).count() {
        0 => CLAIMS.store(true, Ordering::Relaxed),
        _ => log::warn("a hotkey of ours is taken; what a chord starts may open behind"),
    }
}

/// The thread that the hook is on.
static THREAD: AtomicU32 = AtomicU32::new(0);

/// Watches from a thread of its own which window is in front.
fn watch() {
    // SAFETY: the callback is a plain function; this loop is what calls it.
    unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        look_up_to(GetForegroundWindow() as u64, 0);
        let mut message = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// Takes this hook of our thread's out, or none, and puts a new one in if there is to be one.
/// Null when there is none, or when Windows refuses.
fn change_hook(which: WINDOWS_HOOK_ID, there: HHOOK, on: bool) -> HHOOK {
    if !there.is_null() {
        // SAFETY: the handle is this thread's own hook, or no hook any more.
        unsafe { UnhookWindowsHookEx(there) };
    }
    if !on {
        return null_mut();
    }
    let callback: HOOKPROC = match which {
        WH_MOUSE_LL => Some(mouse_callback),
        _ => Some(callback),
    };
    // SAFETY: the callback is a plain function that lives as long as the process.
    let handle = unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        SetWindowsHookExW(which, callback, module, 0)
    };
    if handle.is_null() {
        let error = std::io::Error::last_os_error();
        let what = match which {
            WH_MOUSE_LL => "Super and the mouse do nothing, Windows gives us no hook for it",
            _ => "no Super key works, Windows gives us no keyboard hook",
        };
        log::error(&format!("{what}: {error}"));
        drop(odd("no-hook"));
    }
    handle
}

/// Starts the hook on a thread of its own.
pub fn start(table: Arc<RwLock<Arc<Table>>>, send: impl Fn(Event) + Send + Sync + 'static) {
    std::thread::spawn(watch);
    std::thread::spawn(move || {
        // SAFETY: the callbacks are plain functions that live as long as the
        // process; the message loop below is what Windows calls them from.
        unsafe {
            SetThreadPriority();
            THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
            let_go_of_own();
            let handle = change_hook(WH_KEYBOARD_LL, null_mut(), true);
            HOOK.with(|hook| {
                let mut new = Hook::new(table, Rc::new(send));
                new.handle = handle;
                *hook.borrow_mut() = Some(new);
            });
            SetWinEventHook(
                EVENT_SYSTEM_DESKTOPSWITCH,
                EVENT_SYSTEM_DESKTOPSWITCH,
                null_mut(),
                Some(desktop_switched),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            register_claim();
            log::line("keyboard hook on");
            let mut message = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                if message.message == WM_TIMER {
                    with_hook(Hook::overdue);
                }
                if message.message == LOST {
                    with_hook(Hook::forget_what_is_lost);
                }
                if message.message == ARRIVED {
                    with_hook(Hook::next_in_line);
                }
                DispatchMessageW(&message);
            }
        }
    });
}

/// Hands the callback keys nobody typed, each a virtual key and whether it goes down,
/// one millisecond apart, and gives back what it reports. Windows is not told, and nothing
/// is typed. The focus takes from one chord to the next.
pub fn rehearse(table: Arc<RwLock<Arc<Table>>>, typed: &[(u16, bool)]) -> Vec<Event> {
    let down = Rc::new(RefCell::new(Vec::<u16>::new()));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let (held, reports) = (down.clone(), reported.clone());
    let arrive = || {
        while CHORDS.coming() {
            done(CHORDS.asked.load(Ordering::Relaxed));
            with_hook(Hook::next_in_line);
        }
    };
    let mut hook = Hook::new(table, Rc::new(move |e| reports.borrow_mut().push(e)));
    hook.keyboard = Keyboard {
        is_down: Box::new(move |code| held.borrow().contains(&code)),
        press: |_| true,
        hook: |_, _, on| {
            if on {
                std::ptr::dangling_mut()
            } else {
                null_mut()
            }
        },
        lock: || (),
        typing: Typing::default,
        is_playing: || false,
        front: || None,
    };
    HOOK.set(Some(hook));
    for (time, (code, goes_down)) in typed.iter().enumerate() {
        // SAFETY: no pointers.
        let scan = unsafe { MapVirtualKeyW(u32::from(*code), MAPVK_VK_TO_VSC) };
        let key = KBDLLHOOKSTRUCT {
            vkCode: u32::from(*code),
            scanCode: scan,
            flags: 0,
            time: time as Tick,
            dwExtraInfo: 0,
        };
        let message = if *goes_down { WM_KEYDOWN } else { WM_KEYUP };
        if *goes_down && WINS.contains(code) {
            arrive();
        }
        // SAFETY: what Windows would pass, alive for the call.
        let kept = unsafe {
            callback(
                HC_ACTION as i32,
                message as WPARAM,
                &raw const key as LPARAM,
            )
        };
        let mut down = down.borrow_mut();
        down.retain(|held| held != code);
        if *goes_down && kept == 0 {
            down.push(*code);
        }
    }
    arrive();
    HOOK.set(None);
    reported.take()
}

/// Every key on the machine waits for this thread, so it must not wait for others.
#[allow(non_snake_case)]
unsafe fn SetThreadPriority() {
    use windows_sys::Win32::System::Threading as threading;
    // SAFETY: the pseudo-handle for this thread is always valid.
    unsafe {
        threading::SetThreadPriority(
            threading::GetCurrentThread(),
            threading::THREAD_PRIORITY_TIME_CRITICAL,
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{Entry, Key};
    use std::cell::Cell;

    #[test]
    fn a_focus_is_on_its_way_until_its_chord_and_its_hold_are_over() {
        let chords: &'static Chords = Box::leak(Box::new(Chords::new()));
        assert!(chords.hold().is_none(), "what a timer wants is no key's");
        let first = chords.next();
        assert!(chords.coming());
        chords.handling.store(true, Ordering::SeqCst);
        let hold = chords.hold();
        chords.done(first);
        assert!(
            chords.coming(),
            "the chord ran, and the focus has yet to arrive"
        );
        drop(hold);
        assert!(!chords.coming());
    }

    const TWO: u16 = 0x32;
    const BUTTON: Key = Key::Virtual(VK_LBUTTON);

    /// With one chord, Super and this key. That of the button wants to hear the release as well.
    fn hook_for(key: Key) -> Hook {
        hook_for_chord(SUPER, key)
    }

    fn hook_for_chord(mods: u32, key: Key) -> Hook {
        let mut table = Table::default();
        table.add(
            key,
            Entry {
                id: 7,
                mods,
                ignore_mods: false,
                on_release: false,
                both: matches!(key, Key::Virtual(VK_LBUTTON | VK_RBUTTON)),
                repeating: true,
                passes: false,
            },
        );
        let table = Arc::new(RwLock::new(Arc::new(table)));
        let mut hook = Hook::new(table, Rc::new(|_| ()));
        hook.keyboard = Keyboard {
            is_down: Box::new(|_| false),
            press: |_| true,
            hook: |_, _, on| {
                if on {
                    std::ptr::dangling_mut()
                } else {
                    null_mut()
                }
            },
            lock: || (),
            typing: Typing::default,
            is_playing: || false,
            front: || None,
        };
        hook.chords = Box::leak(Box::new(Chords::new()));
        hook.forget = Box::leak(Box::new(AtomicU64::new(NOTHING_LOST)));
        hook.says = Box::leak(Box::new(Held::new()));
        hook
    }

    /// Whether the hook keeps the key, which it does for a chord. It comes without a place.
    fn keeps(hook: &mut Hook, code: u16, time: Tick) -> bool {
        let key = KBDLLHOOKSTRUCT {
            vkCode: u32::from(code),
            scanCode: 0,
            flags: 0,
            time,
            dwExtraInfo: 0,
        };
        hook.key(&key, true, 0)
    }

    #[test]
    fn only_a_chords_own_keys_are_kept_also_while_its_focus_is_on_its_way() {
        const A: u16 = 0x41;
        let mut hook = hook_for(Key::Virtual(TWO));
        keeps(&mut hook, VK_LWIN, 100);
        assert!(!keeps(&mut hook, A, 200));
        keeps(&mut hook, TWO, 300);
        let press = Arc::new(Press::made(0));
        hook.last = Arc::downgrade(&press);
        assert!(!keeps(&mut hook, VK_LSHIFT, 400) && !keeps(&mut hook, A, 500));
        hook.chords.done(1);
        assert!(!keeps(&mut hook, A, 600));
        assert_eq!(
            press.counted(Count::Behind),
            1,
            "no modifier, and none later"
        );
    }

    thread_local! {
        static SAID: Cell<Typing> = const { Cell::new(Typing { window: 0, alone: false, refused: false, count: 0 }) };
    }

    /// A menu is to have the keyboard, and Windows has said no so far. Nothing of what is typed for
    /// it goes to the window it opened over, and nobody loses the keyboard when Noren stands still.
    #[test]
    fn while_a_menu_waits_for_the_keyboard_keys_go_to_nobody_and_not_for_ever() {
        const A: u16 = 0x41;
        const LONG: Tick = FOCUS_WINDOW as Tick;
        let goes_up = |hook: &mut Hook, code: u16| {
            let key = KBDLLHOOKSTRUCT {
                vkCode: code.into(),
                ..KBDLLHOOKSTRUCT::default()
            };
            hook.key(&key, false, 0)
        };
        let says = |refused, count| {
            SAID.set(Typing {
                refused,
                count,
                ..Typing::default()
            })
        };
        let mut hook = hook_for(Key::Virtual(TWO));
        hook.keyboard.typing = || SAID.get();
        says(false, 1);
        assert!(!keeps(&mut hook, A, 100) && !goes_up(&mut hook, A));
        says(true, 2);
        // The whole of a key, and its repeats. Shift and the like do nothing by themselves.
        assert!(keeps(&mut hook, A, 200) && keeps(&mut hook, A, 230));
        assert!(!keeps(&mut hook, VK_LSHIFT, 240) && !goes_up(&mut hook, VK_LSHIFT));
        says(false, 3);
        assert!(goes_up(&mut hook, A), "it never went down for anybody");
        assert!(!keeps(&mut hook, A, 300) && !goes_up(&mut hook, A));

        says(true, 4);
        assert!(keeps(&mut hook, A, 1000) && goes_up(&mut hook, A));
        assert!(keeps(&mut hook, A, 999 + LONG) && goes_up(&mut hook, A));
        assert!(!keeps(&mut hook, A, 1000 + LONG) && !goes_up(&mut hook, A));
        assert!(!keeps(&mut hook, A, 5000 + LONG) && !goes_up(&mut hook, A));
        // The next time it is another one.
        says(true, 5);
        assert!(keeps(&mut hook, A, 9000) && goes_up(&mut hook, A));
        // A chord is a chord all the while.
        keeps(&mut hook, VK_LWIN, 9100);
        assert!(keeps(&mut hook, TWO, 9200) && hook.todo.tell.len() == 1);
    }

    /// Whoever got its press gets the rest of it. A key that Windows has as down and never hears
    /// come up stays down.
    #[test]
    fn a_key_belongs_to_whoever_got_its_press_until_it_is_up() {
        let goes_up = |hook: &mut Hook, code: u16| {
            let key = KBDLLHOOKSTRUCT {
                vkCode: code.into(),
                ..KBDLLHOOKSTRUCT::default()
            };
            hook.key(&key, false, 0)
        };
        let windows = Rc::new(RefCell::new(vec![TWO]));
        let has = |hook: &mut Hook| {
            let windows = windows.clone();
            hook.keyboard.is_down = Box::new(move |code| windows.borrow().contains(&code));
        };
        let mut hook = hook_for(Key::Virtual(TWO));
        has(&mut hook);
        // Typed, and still held when Super goes down.
        keeps(&mut hook, VK_LWIN, 100);
        assert!(!keeps(&mut hook, TWO, 200) && hook.todo.tell.is_empty());
        assert!(!goes_up(&mut hook, TWO));
        windows.borrow_mut().clear();
        assert!(keeps(&mut hook, TWO, 300), "pressed again, it is a chord");
        assert!(goes_up(&mut hook, TWO));

        // One that is kept is held for nobody, however long it is down.
        let mut hook = hook_for(Key::Virtual(VK_RMENU));
        has(&mut hook);
        keeps(&mut hook, VK_LWIN, 100);
        for at in [200, 700, 730] {
            assert!(keeps(&mut hook, VK_RMENU, at) && hook.modifiers.is_empty());
        }
    }

    #[test]
    fn a_late_chord_releases_left_for_windows_and_the_next_press_is_ours() {
        let mut hook = hook_for_chord(SUPER | CTRL | SHIFT, Key::Virtual(VK_LEFT));
        let left = Rc::new(Cell::new(false));
        let seen = left.clone();
        hook.keyboard.is_down = Box::new(move |key| match key {
            VK_LCONTROL | VK_LSHIFT => true,
            VK_LEFT => seen.get(),
            _ => false,
        });
        assert!(keeps(&mut hook, VK_LWIN, 100));
        assert!(keeps(&mut hook, VK_LEFT, 200));
        hook.chords.done(1);
        // Windows stopped waiting for our answer and delivered the press too.
        left.set(true);
        let up = KBDLLHOOKSTRUCT {
            vkCode: VK_LEFT.into(),
            time: 300,
            ..Default::default()
        };
        assert!(!hook.key(&up, false, 0), "Windows must see Left come up");
        left.set(false);
        assert!(keeps(&mut hook, VK_LEFT, 400));
        assert_eq!(told(&hook), [(true, None), (true, None)]);
    }

    #[test]
    fn a_late_super_press_gets_one_release_and_no_second_tap() {
        let mut hook = hook_for(Key::Virtual(TWO));
        assert!(keeps(&mut hook, VK_LWIN, 100));
        hook.keyboard.is_down = Box::new(|key| key == VK_LWIN);
        assert!(!hook.super_key(VK_LWIN, false, 200, 0));
        assert!(pressed(&mut hook).is_empty());
        assert_eq!(hook.mods(), 0);
    }

    #[test]
    fn a_late_button_press_ends_the_drag_and_releases_for_windows() {
        let mut hook = hook_for(BUTTON);
        keeps(&mut hook, VK_LWIN, 100);
        assert!(hook.button(VK_LBUTTON, (5, 6), 200, 0));
        hook.keyboard.is_down = Box::new(|key| key == VK_LBUTTON);
        assert!(!hook.button_up(VK_LBUTTON, (7, 8)));
        assert_eq!(told(&hook), [(true, Some((5, 6))), (false, Some((7, 8)))]);
    }

    #[test]
    fn a_chord_waits_for_the_one_before_it_and_a_repeat_is_dropped() {
        let mut hook = hook_for(Key::Virtual(TWO));
        let acted = |hook: &Hook| hook.todo.tell.len();
        keeps(&mut hook, VK_LWIN, 100);
        assert!(keeps(&mut hook, TWO, 200) && acted(&hook) == 1);
        // Held down while its focus is on its way.
        assert!(keeps(&mut hook, TWO, 700) && acted(&hook) == 1);
        hook.down.clear();
        // Pressed again, and held.
        assert!(keeps(&mut hook, TWO, 800) && keeps(&mut hook, TWO, 1300));
        hook.next_in_line();
        assert_eq!(acted(&hook), 1, "it is not known yet what it is about");
        hook.chords.done(1);
        hook.next_in_line();
        assert_eq!(acted(&hook), 2);
        hook.chords.done(2);
        hook.next_in_line();
        assert_eq!(acted(&hook), 2, "the key may be up by now");
        assert!(keeps(&mut hook, TWO, 1330) && acted(&hook) == 3);
    }

    /// Its backend can have lost it, or hang for good.
    #[test]
    fn a_hold_that_nobody_ends_costs_one_wait_and_no_more() {
        let mut hook = hook_for(Key::Virtual(TWO));
        let acted = |hook: &Hook| hook.todo.tell.len();
        let chord = |hook: &mut Hook, at| {
            hook.down.clear();
            keeps(hook, VK_LWIN, at);
            assert!(keeps(hook, TWO, at + 1));
        };
        chord(&mut hook, 100);
        hook.chords.handling.store(true, Ordering::SeqCst);
        let hold = hook.chords.hold();
        hook.chords.done(1);
        chord(&mut hook, 200);
        hook.next_in_line();
        assert_eq!(acted(&hook), 1);
        hook.overdue();
        assert_eq!(acted(&hook), 2);
        let meant = |hook: &Hook| match hook.todo.tell.last() {
            Some(Event::Key { front, .. }) => !front.instead,
            _ => panic!("no chord"),
        };
        assert!(!meant(&hook));
        // It ends after all, and that says nothing of the chord that is on its way now.
        chord(&mut hook, 300);
        drop(hold);
        hook.next_in_line();
        assert_eq!(acted(&hook), 2);
        hook.chords.done(2);
        hook.next_in_line();
        assert_eq!(acted(&hook), 3);
        assert!(meant(&hook), "nobody gave up on what it waited for");
        // The window manager gives up before we do.
        hook.chords.handling.store(true, Ordering::SeqCst);
        let hold = hook.chords.hold().unwrap();
        hook.chords.done(3);
        chord(&mut hook, 400);
        hold.never_came();
        hook.next_in_line();
        assert_eq!(acted(&hook), 4);
        assert!(!meant(&hook));
    }

    /// The modifiers it presses for Windows, less what it keeps of that.
    fn pressed(hook: &mut Hook) -> Vec<(u16, bool)> {
        let batch = std::mem::take(&mut hook.todo).press;
        batch
            .iter()
            .copied()
            .filter(|&(code, down)| {
                is_modifier(code) && !hook.says.injected(code, down, mark(&batch, code, down))
            })
            .collect()
    }

    #[test]
    fn windows_gets_win_with_a_key_of_its_own_or_alone() {
        const E: u16 = 0x45;
        let win = [(VK_LWIN, true), (VK_LWIN, false)];
        let mut hook = hook_for(Key::Virtual(TWO));
        assert!(keeps(&mut hook, VK_LWIN, 100));
        hook.super_key(VK_LWIN, false, 150, 0);
        assert_eq!(pressed(&mut hook), win, "nobody has the apps' chord");

        assert!(keeps(&mut hook, VK_LWIN, 200) && keeps(&mut hook, TWO, 210));
        assert!(hook.super_key(VK_LWIN, false, 220, 0));
        assert_eq!(pressed(&mut hook), [], "ours, so none of its business");

        assert!(keeps(&mut hook, VK_LWIN, 300) && !keeps(&mut hook, E, 310));
        assert_eq!(pressed(&mut hook), win[..1]);
        assert!(!keeps(&mut hook, E, 340));
        assert_eq!(pressed(&mut hook), [], "it has it already");
        assert!(
            !hook.super_key(VK_LWIN, false, 350, 0),
            "and hears of the release"
        );
        assert_eq!(pressed(&mut hook), []);
    }

    /// Omarchy has the apps on Super+Alt+Space, and Super by itself does the same.
    #[test]
    fn super_by_itself_opens_the_apps_and_after_anything_else_it_does_not() {
        const E: u16 = 0x45;
        /// Whether the apps open, and whether Windows gets the key.
        fn tap(meanwhile: fn(&mut Hook)) -> (bool, bool) {
            let mut hook = hook_for_chord(SUPER | ALT, Key::Virtual(VK_SPACE));
            keeps(&mut hook, VK_LWIN, 100);
            meanwhile(&mut hook);
            hook.super_key(VK_LWIN, false, 6000, 0);
            let opens = |event: &Event| matches!(event, Event::Key { id: 7, .. });
            let opens = hook.todo.tell.iter().any(opens);
            (opens, pressed(&mut hook).contains(&(VK_LWIN, true)))
        }
        assert_eq!(tap(|_| ()), (true, false));
        let held = tap(|hook| assert!(keeps(hook, VK_LWIN, 5000)));
        assert_eq!(
            held,
            (true, false),
            "it repeats, however long somebody holds it"
        );
        let playing = tap(|hook| hook.keyboard.is_playing = || true);
        assert_eq!(playing, (false, false));
        let clicked = tap(|hook| assert!(!hook.button(VK_LBUTTON, (5, 6), 200, 0)));
        assert_eq!(clicked, (false, false));
        let turned = tap(|hook| assert!(!hook.wheel(true, 200, 0)));
        assert_eq!(turned, (false, false));
        // The wheel is the window's, so soon after the turn before.
        let again = tap(|hook| {
            let mut table = Table::clone(&hook.shared.read().unwrap());
            table.scroll_delay = 300;
            *hook.shared.write().unwrap() = Arc::new(table);
            hook.turned = Some(50);
            assert!(!hook.wheel(true, 200, 0));
        });
        assert_eq!(again, (false, false));
        let both = tap(|hook| {
            assert!(keeps(hook, VK_RWIN, 200) && hook.super_key(VK_RWIN, false, 300, 0));
        });
        assert_eq!(both, (false, false));
        // With another key, Shift, Ctrl or Alt it is Windows' own.
        assert_eq!(tap(|hook| assert!(!keeps(hook, E, 200))), (false, true));
        let shift = tap(|hook| hook.keyboard.is_down = Box::new(|code| code == VK_LSHIFT));
        assert_eq!(shift, (false, true));
    }

    // Windows receives a key after the hook has seen it. Track its Ctrl state
    // separately from what the hook believes, including our own shortcut.
    fn real_ctrl_after(bind: u16, offset: i32, before_up: bool, pending: bool) {
        let mut hook = hook_for(Key::Virtual(bind));
        let ctrl = Rc::new(Cell::new(false));
        let seen = ctrl.clone();
        hook.keyboard.is_down = Box::new(move |key| key == VK_LCONTROL && seen.get());
        let flush = |hook: &mut Hook| {
            for (code, down) in pressed(hook) {
                if code == VK_LCONTROL {
                    ctrl.set(down);
                }
            }
        };
        assert!(keeps(&mut hook, VK_LWIN, 100));
        assert!(keeps(&mut hook, bind, 130));
        let up = |hook: &mut Hook, code: u16, time| {
            let key = KBDLLHOOKSTRUCT {
                vkCode: code.into(),
                time,
                ..Default::default()
            };
            assert!(hook.key(&key, false, 0));
            flush(hook);
        };
        up(&mut hook, bind, 140);
        let mut shortcut = if bind == TWO {
            vec![]
        } else {
            typed_over(CTRL, Some(bind), hook.says.down())
        };
        if !pending {
            hook.todo.press.append(&mut shortcut);
            flush(&mut hook);
        }
        if !before_up {
            up(&mut hook, VK_LWIN, 200);
        }
        assert!(!keeps(&mut hook, VK_LCONTROL, (200 + offset) as Tick));
        ctrl.set(true);
        hook.todo.press.append(&mut shortcut);
        flush(&mut hook);
        if before_up {
            up(&mut hook, VK_LWIN, 200);
        }
        let letter = if bind == TWO { 0x56 } else { 0x43 };
        assert!(!keeps(&mut hook, letter, 260));
        flush(&mut hook);
        assert!(
            ctrl.get(),
            "Ctrl missing after Super+{bind:X}, offset {offset}, before_up={before_up}, pending={pending}"
        );
        assert_eq!(hook.mods(), CTRL);
    }

    #[test]
    fn real_ctrl_after_a_workspace_or_clipboard_chord() {
        for bind in [TWO, 0x43, 0x56] {
            for gap in [0, 5, 20, 50] {
                real_ctrl_after(bind, -gap, true, false);
                real_ctrl_after(bind, gap, false, false);
            }
        }
    }

    #[test]
    fn real_ctrl_after_a_clipboard_chord_queued_before_the_press() {
        for bind in [0x43, 0x56] {
            for before in [true, false] {
                real_ctrl_after(bind, 0, before, true);
            }
        }
    }

    // Reset zoom sends Win+Esc over the Ctrl and Alt that came with Win+Ctrl+Alt+Z.
    // Windows has Ctrl up. Its owner's release has not reached the hook.
    fn zoom_reset() -> Hook {
        let mut hook = hook_for(Key::Virtual(0xBF));
        keeps(&mut hook, VK_LWIN, 100);
        keeps(&mut hook, VK_LCONTROL, 160);
        keeps(&mut hook, VK_LMENU, 220);
        hook.todo.press = typed_over(SUPER, Some(VK_ESCAPE), hook.says.down());
        pressed(&mut hook);
        hook.modifier(VK_LMENU, false, 340);
        hook
    }

    /// cmds-windows-has-1227-225810. Both Ctrl keys up immediately before slash,
    /// yet it read Win+Ctrl+slash and left Ctrl down in Windows.
    #[test]
    fn a_lost_ctrl_release_after_zoom_reset_cannot_reach_a_letter_or_the_next_chord() {
        for letter_first in [true, false] {
            let mut hook = zoom_reset();
            hook.super_key(VK_LWIN, false, 350, 0);
            if letter_first {
                assert!(!keeps(&mut hook, 0x41, 400));
            }
            assert!(pressed(&mut hook).is_empty());
            keeps(&mut hook, VK_LWIN, 1400);
            assert!(keeps(&mut hook, 0xBF, 1460), "Win+slash");
            assert!(pressed(&mut hook).is_empty());
        }
    }

    #[test]
    fn a_ctrl_we_put_back_for_windows_comes_up_once_by_the_end_of_super() {
        for released in [false, true] {
            let mut hook = zoom_reset();
            assert_eq!(hook.mods(), SUPER | CTRL);
            assert!(!keeps(&mut hook, 0x45, 400));
            assert!(pressed(&mut hook).contains(&(VK_LCONTROL, true)));
            if released {
                assert!(!hook.modifier(VK_LCONTROL, false, 450));
            } else {
                hook.keyboard.is_down = Box::new(|code| code == VK_LCONTROL);
                assert_eq!(hook.mods(), SUPER | CTRL);
            }
            hook.super_key(VK_LWIN, false, 500, 0);
            let ups = pressed(&mut hook);
            assert_eq!(ups.contains(&(VK_LCONTROL, false)), !released);
            hook.keyboard.is_down = Box::new(|_| false);
            assert!(!keeps(&mut hook, 0x41, 600));
            assert!(pressed(&mut hook).is_empty());
        }
    }

    #[test]
    fn letting_go_of_ctrl_on_the_way_out_does_not_install_the_hook_again() {
        let mut hook = zoom_reset();
        keeps(&mut hook, VK_SPACE, 400);
        assert!(pressed(&mut hook).contains(&(VK_LCONTROL, true)));
        hook.keyboard.is_down = Box::new(|code| code == VK_LCONTROL);
        hook.keyboard.press = |_| false; // the hook is off
        HOOK.set(Some(hook));
        assert!(taken(VK_ESCAPE, WM_KEYDOWN));
        assert!(HOOK.take().unwrap().handle.is_null());
    }

    #[test]
    fn ctrl_held_through_zoom_reset_counts_until_super_comes_up() {
        let mut hook = zoom_reset();
        assert_eq!(hook.mods(), SUPER | CTRL);
        hook.super_key(VK_LWIN, false, 420, 0);
        pressed(&mut hook);
        keeps(&mut hook, VK_LWIN, 500);
        assert!(keeps(&mut hook, 0xBF, 560), "Ctrl needs another press");
    }

    /// Two chords that type something, with Shift held all the while, and then a letter.
    #[test]
    fn a_modifier_that_we_let_go_of_stays_up_until_a_key_needs_it() {
        const E: u16 = 0x45;
        let mut hook = hook_for(Key::Virtual(TWO));
        let types_some = |hook: &Hook, all: Vec<(u16, bool)>| {
            let gets = |(code, down): &(u16, bool)| !hook.says.comes_by(*code, *down, true);
            all.into_iter().filter(gets).collect::<Vec<_>>()
        };
        let types = |hook: &Hook| types_some(hook, typed_over(CTRL, Some(E), hook.says.down()));
        let [ctrl, e] = [VK_LCONTROL, E].map(|code| [(code, true), (code, false)]);
        let ctrl_e = [ctrl[0], e[0], e[1], ctrl[1]];
        keeps(&mut hook, VK_LWIN, 50);
        assert!(!keeps(&mut hook, VK_LSHIFT, 100));
        pressed(&mut hook);
        assert_eq!(types(&hook)[0], (VK_LSHIFT, false));
        assert_eq!(hook.mods(), SUPER | SHIFT, "it is held still");
        assert_eq!(types(&hook), ctrl_e);
        assert!(!keeps(&mut hook, E, 400));
        assert_eq!(pressed(&mut hook), [(VK_LSHIFT, true), (VK_LWIN, true)]);
        assert!(!keeps(&mut hook, E, 500));
        assert_eq!(pressed(&mut hook), []);
        hook.super_key(VK_LWIN, false, 510, 0);
        assert_eq!(pressed(&mut hook), [(VK_LSHIFT, false)]);

        // Let go of before any key needs it, it is never pressed again. A key that comes before
        // we have let go of Ctrl is no chord with it.
        keeps(&mut hook, VK_LWIN, 520);
        keeps(&mut hook, VK_LSHIFT, 530);
        let mut typed = typed_over(CTRL, Some(E), hook.says.down());
        let rest = typed.split_off(3);
        assert_eq!(types_some(&hook, typed)[1..], [ctrl[0], e[0]]);
        hook.keyboard.is_down = Box::new(|code| code == VK_LCONTROL);
        assert!(hook.modifier(VK_LSHIFT, false, 600));
        assert_eq!(hook.mods(), SUPER);
        assert!(!keeps(&mut hook, E, 700));
        assert_eq!(pressed(&mut hook), [ctrl[1], (VK_LWIN, true)]);
        types_some(&hook, rest);
        assert!(!keeps(&mut hook, E, 800));
        assert_eq!(pressed(&mut hook), []);
    }

    /// Somebody lets go of Shift between any two keys of ours.
    #[test]
    fn windows_gets_one_release_for_each_press() {
        const E: u16 = 0x45;
        for let_go in 0..6 {
            let held = Held::new();
            held.comes_by(VK_LSHIFT, true, false);
            let mut keys: Vec<_> = typed_over(CTRL, Some(E), held.down())
                .into_iter()
                .map(|(code, down)| (code, down, true))
                .collect();
            keys.insert(let_go.min(keys.len()), (VK_LSHIFT, false, false));
            keys.retain(|(code, down, by_us)| !held.comes_by(*code, *down, *by_us));
            let up = |of| {
                keys.iter()
                    .filter(move |key| (key.0, key.1) == (of, false))
                    .count()
            };
            assert_eq!(up(VK_LSHIFT), 1, "let go at {let_go}");
            assert_eq!(up(VK_LCONTROL), 1);
        }
    }

    /// Windows' own chords, with Super held as well and without.
    #[test]
    fn a_modifier_that_is_wanted_and_held_is_left_alone() {
        const D: u16 = 0x44;
        let typed = |held: &[u16]| typed_over(SUPER | CTRL, Some(D), held.to_vec());
        let [win, d] = [VK_LWIN, D].map(|code| [(code, true), (code, false)]);
        let mut without = vec![win[0], d[0], d[1], win[1]];
        assert_eq!(typed(&[VK_RCONTROL]), without);
        assert_eq!(typed(&[VK_RCONTROL, VK_RWIN]), d);
        without.insert(0, (VK_LSHIFT, false));
        assert_eq!(typed(&[VK_RCONTROL, VK_LSHIFT]), without);
    }

    /// The hook was gone, and a Super key went down past it.
    #[test]
    fn a_super_key_that_is_held_counts_for_the_next_hook() {
        let mut hook = hook_for(Key::Virtual(TWO));
        let down = Rc::new(RefCell::new(vec![VK_LWIN]));
        let windows = down.clone();
        hook.keyboard.is_down = Box::new(move |code| windows.borrow().contains(&code));
        hook.begin_again(100);
        assert!(keeps(&mut hook, TWO, 200));
        assert_eq!(hook.held.len(), 1);
        // Windows has it as down, and has to hear that it comes up.
        assert!(!hook.super_key(VK_LWIN, false, 400, 0) && hook.held.is_empty());
        down.borrow_mut().clear();
        assert!(keeps(&mut hook, VK_LWIN, 500));
        let kept = hook.super_key(VK_LWIN, false, 600, 0);
        assert!(kept, "it never saw this one");
    }

    /// We kept its press. Then the hook was gone, and it came up and went down again past us.
    #[test]
    fn a_super_key_that_went_down_past_us_comes_up_for_windows_as_well() {
        let mut hook = hook_for(Key::Virtual(TWO));
        assert!(keeps(&mut hook, VK_LWIN, 100));
        hook.keyboard.is_down = Box::new(|code| code == VK_LWIN);
        hook.begin_again(200);
        assert_eq!(hook.mods(), SUPER);
        assert!(!hook.super_key(VK_LWIN, false, 300, 0));
    }

    #[test]
    fn the_log_may_name_one_key_behind_super_and_no_second() {
        const A: u16 = 0x41;
        let mut hook = hook_for(Key::Virtual(TWO));
        let down = |hook: &mut Hook, at| hook.super_key(VK_LWIN, true, at, 0);
        assert!(!hook.is_first_behind_super(A), "there is no Super");
        down(&mut hook, 100);
        assert!(!hook.is_first_behind_super(VK_LSHIFT));
        assert!(hook.is_first_behind_super(A));
        // It repeats, or its release went past us.
        down(&mut hook, 200);
        assert!(!hook.is_first_behind_super(A));
        hook.super_key(VK_LWIN, false, 300, 0);
        down(&mut hook, 400);
        assert!(hook.is_first_behind_super(TWO));
    }

    /// Its release went to the lock screen.
    #[test]
    fn win_is_forgotten_with_everything_that_was_held() {
        let mut hook = hook_for(Key::Virtual(TWO));
        keeps(&mut hook, VK_LWIN, 100);
        hook.forget.store(1000, Ordering::Relaxed);
        assert!(!keeps(&mut hook, TWO, 1100), "a 2 that somebody types");
        assert_eq!(pressed(&mut hook), []);
        keeps(&mut hook, VK_LWIN, 1200);
        assert!(keeps(&mut hook, TWO, 1300));
    }

    #[test]
    fn super_and_l_is_the_lock_and_no_bind_of_ours() {
        let mut hook = hook_for(Key::Virtual(VK_L));
        keeps(&mut hook, VK_LWIN, 100);
        assert!(keeps(&mut hook, VK_L, 200) && hook.todo.lock);
        assert!(hook.todo.tell.is_empty() && hook.todo.press.is_empty());
    }

    const TOWARDS: Key = Key::Wheel { down: true };

    /// Three hundred ms are Hyprland's own.
    fn hook_for_wheel() -> Hook {
        let hook = hook_for(TOWARDS);
        let mut table = Table::clone(&hook.shared.read().unwrap());
        table.scroll_delay = 300;
        *hook.shared.write().unwrap() = Arc::new(table);
        hook
    }

    #[test]
    fn the_wheel_is_for_a_bind_once_and_then_for_the_window_for_a_while() {
        let mut hook = hook_for_wheel();
        assert!(!hook.wheel(true, 100, 0), "without Super");
        keeps(&mut hook, VK_LWIN, 1000);
        let turns = [(1000, true), (1100, false), (1299, false), (1300, true)];
        for (time, kept) in turns {
            assert_eq!(hook.wheel(true, time, 0), kept, "at {time}");
        }
        assert!(!hook.wheel(false, 2000, 0), "nothing is on the other way");
        let waits = hook.line.len();
        assert_eq!(
            (hook.todo.tell.len(), waits),
            (1, 1),
            "in its turn, as any chord"
        );
        // Its release went to the lock screen.
        hook.forget.store(2500, Ordering::Relaxed);
        assert!(!hook.wheel(true, 3000, 0));
    }

    /// The mouse waits for a hook of the mouse with every move. So ours is out again as soon as
    /// Super is up or nobody knows any more that it is down.
    #[test]
    fn the_mouse_is_heard_while_super_is_down_and_no_longer() {
        let hears = || HOOK.with_borrow(|hook| !hook.as_ref().unwrap().mouse.is_null());
        let begin = |hook: Hook| {
            HOOK.set(Some(hook));
            taken(VK_LWIN, WM_KEYDOWN);
            assert!(hears());
            taken(VK_LWIN, WM_KEYDOWN);
            assert!(hears(), "it repeats");
        };
        begin(hook_for_wheel());
        taken(VK_LWIN, WM_KEYUP);
        assert!(!hears(), "Super is up");

        begin(hook_for_wheel());
        with_hook(|hook| {
            hook.forget.store(1, Ordering::Relaxed);
            hook.forget_what_is_lost();
        });
        assert!(!hears(), "another desktop, or an administrator's window");

        let mut hook = hook_for_wheel();
        hook.keyboard.is_down = Box::new(|code| code == VK_LCONTROL);
        begin(hook);
        taken(VK_SPACE, WM_KEYDOWN);
        assert!(taken(VK_ESCAPE, WM_KEYDOWN) && !hears(), "the way out");

        // Windows has dropped the hook of the keyboard, and Super came up past it. The first turn
        // presses the claim, and no hook of ours sees that.
        CLAIMS.store(true, Ordering::Relaxed);
        let mut hook = hook_for_wheel();
        hook.keyboard.press = |_| false;
        begin(hook);
        assert!(with_hook(|hook| hook.wheel(true, 1000, 0)));
        assert!(!hears() && !with_hook(|hook| hook.wheel(true, 2000, 0)));
        HOOK.set(None);
    }

    /// What the binds are told, or will be in its turn: whether it went down, and where.
    fn told(hook: &Hook) -> Vec<(bool, Option<(i32, i32)>)> {
        let told = hook.todo.tell.iter().filter_map(|event| match event {
            Event::Key { down, front, .. } => Some((*down, front.at)),
            Event::Panic => None,
        });
        let waits = hook.line.iter().map(|act| (act.down, act.at));
        told.chain(waits).collect()
    }

    #[test]
    fn a_press_of_the_button_belongs_to_one_side_until_it_is_up() {
        let mut hook = hook_for(BUTTON);
        let down = |hook: &mut Hook, time| hook.button(VK_LBUTTON, (5, 6), time, 0);
        let up = |hook: &mut Hook| hook.button_up(VK_LBUTTON, (7, 8));
        assert!(!down(&mut hook, 100) && !up(&mut hook), "without Super");
        keeps(&mut hook, VK_LWIN, 200);
        hook.keyboard.is_playing = || true;
        assert!(!down(&mut hook, 300), "a game in front");
        hook.keyboard.is_playing = || false;
        assert!(!up(&mut hook), "it had the press");
        assert_eq!(told(&hook), []);
        assert!(down(&mut hook, 400), "even straight out of a gap");
        hook.keyboard.is_playing = || true;
        assert!(up(&mut hook) && !up(&mut hook));
        assert_eq!(told(&hook), [(true, Some((5, 6))), (false, Some((7, 8)))]);
    }

    #[test]
    fn the_last_move_belongs_to_its_press_even_when_the_loop_is_behind() {
        for reset in [false, true] {
            let mut hook = hook_for(BUTTON);
            keeps(&mut hook, VK_LWIN, 50);
            let down = (5, 6);
            assert!(hook.button(VK_LBUTTON, down, 100, 0));
            hook.motion((200, 90));
            assert!(hook.button_up(VK_LBUTTON, (201, 90)));
            assert!(hook.button(VK_LBUTTON, down, 110, 0));
            hook.motion((-1700, 530));
            if reset {
                hook.begin_again(120);
            } else {
                hook.super_key(VK_LWIN, false, 120, 0);
            }
            hook.motion((700, 40));
            assert_eq!(
                told(&hook),
                [
                    (true, Some(down)),
                    (false, Some((201, 90))),
                    (true, Some(down)),
                    (false, Some((-1700, 530))),
                ]
            );
        }
    }

    /// Whatever ends it, the window is put down once, no program gets a release whose press it has
    /// not seen, and our hook of the mouse is out afterwards.
    #[test]
    fn what_was_taken_up_is_put_down_when_super_is_up_or_nobody_knows_that_it_is_down() {
        for button in [VK_LBUTTON, VK_RBUTTON] {
            check_release(button);
        }
    }

    fn check_release(button: u16) {
        let hears = || HOOK.with_borrow(|hook| !hook.as_ref().unwrap().mouse.is_null());
        let ends = || with_hook(|hook| hook.line.iter().filter(|act| !act.down).count());
        let up = || with_hook(|hook| hook.button_up(button, (7, 8)));
        let begin = || {
            HOOK.set(Some(hook_for(Key::Virtual(button))));
            taken(VK_LWIN, WM_KEYDOWN);
            assert!(with_hook(|hook| hook.button(button, (5, 6), 0, 0)));
            assert_eq!((ends(), hears()), (0, true));
        };
        begin();
        taken(VK_LWIN, WM_KEYUP);
        assert_eq!((ends(), hears()), (1, true), "the button is still down");
        assert!(up());
        assert_eq!((ends(), hears()), (1, false));

        // Another desktop, or an administrator's window. The release went there.
        begin();
        with_hook(|hook| {
            hook.forget.store(1, Ordering::Relaxed);
            hook.forget_what_is_lost();
        });
        assert_eq!((ends(), hears()), (1, false));

        // Windows has dropped the hook of the keyboard.
        begin();
        with_hook(|hook| hook.begin_again(0));
        assert_eq!((ends(), hears()), (1, false));
        HOOK.set(None);
    }

    #[test]
    fn a_key_sent_without_its_place_is_found_by_place() {
        let mut hook = hook_for(Key::Scan(3));
        keeps(&mut hook, VK_LWIN, 100);
        assert!(keeps(&mut hook, TWO, 200));
    }

    #[test]
    fn a_chord_begun_before_we_hear_of_the_new_window_still_counts() {
        let mut hook = hook_for(Key::Virtual(TWO));
        let forget = hook.forget;
        let forget_before = |tick: Tick| forget.store(tick.into(), Ordering::Relaxed);
        let mut key = |code: u16, time: Tick| keeps(&mut hook, code, time);
        // Super came up unseen while an administrator's window was in front, until 1000.
        key(VK_LWIN, 900);
        forget_before(1000);
        assert!(!key(TWO, 1100), "Super was stuck");
        // This time it went down after that window had gone, and the notice came late.
        key(VK_LWIN, 2010);
        forget_before(2000);
        assert!(key(TWO, 2020), "the first chord did nothing");
    }

    /// What the callback says to a key that some program types.
    fn taken(code: u16, message: u32) -> bool {
        taken_from(0, code, message)
    }

    /// The same with this mark.
    fn taken_from(mark: usize, code: u16, message: u32) -> bool {
        let key = KBDLLHOOKSTRUCT {
            vkCode: u32::from(code),
            scanCode: 0,
            flags: LLKHF_INJECTED,
            time: 0,
            dwExtraInfo: mark,
        };
        // SAFETY: what Windows would pass, alive for the call.
        let taken = unsafe {
            callback(
                HC_ACTION as i32,
                message as WPARAM,
                &raw const key as LPARAM,
            )
        };
        taken != 0
    }

    /// With a second keyboard hook on the PC, PowerToys' for one, Windows gives us other keys
    /// while we wait for it to look at a key of ours.
    #[test]
    fn what_comes_while_we_press_a_key_of_ours_is_looked_at_as_well() {
        const A: u16 = 0x41;
        thread_local! {
            static KEPT: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
        }
        let mut hook = hook_for(Key::Virtual(TWO));
        CLAIMS.store(true, Ordering::Relaxed);
        hook.keyboard.press = |_| {
            // Super and the chord's own key come up, and somebody types on.
            let keys = [(TWO, WM_KEYUP), (VK_LWIN, WM_KEYUP), (A, WM_KEYDOWN)];
            KEPT.with_borrow_mut(|kept| kept.extend(keys.map(|(code, how)| taken(code, how))));
            true
        };
        HOOK.set(Some(hook));
        assert!(taken(VK_LWIN, WM_KEYDOWN) && taken(TWO, WM_KEYDOWN));
        // Neither of them counts as held after that.
        assert!(!taken(TWO, WM_KEYDOWN));
        HOOK.set(None);
        assert_eq!(KEPT.take(), [true, true, false]);
    }

    /// Windows has a key as down, or up again, only when that has got past the hook. Until 25
    /// December 2026 we kept the release of these two to ourselves, and they stayed down from
    /// the first chord on, long after we had ended.
    #[test]
    fn a_key_that_we_press_is_up_again() {
        const SPARE: u16 = 0x99;
        let down_after = |mark, code| {
            let passes = [WM_KEYDOWN, WM_KEYUP].map(|message| !taken_from(mark, code, message));
            assert!(passes[0], "its press has to get to the hotkey");
            !passes[1]
        };
        let none_down = || !down_after(OURS, CLAIM) && !down_after(SPARE_MARK, SPARE);
        assert!(none_down());
        // Nor does what brings the focus wait for the focus.
        let mut hook = hook_for(Key::Virtual(TWO));
        keeps(&mut hook, VK_LWIN, 100);
        keeps(&mut hook, TWO, 200);
        HOOK.set(Some(hook));
        assert!(none_down());
        HOOK.set(None);
    }
}
