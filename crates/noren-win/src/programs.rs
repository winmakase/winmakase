//! Whose windows the desk may see.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::mem::offset_of;
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, HANDLE, STILL_ACTIVE};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::*;

/// Whose windows the desk may see.
#[derive(Clone, Debug)]
pub enum Whose {
    /// Of the programs in a job and of nobody else, for a test on a desk that is in use.
    Job(Arc<Job>),
    /// Everybody's in this session but our own.
    Session,
}

impl Whose {
    /// Whether a window of this program is to be looked at. Asks the program nothing.
    pub(crate) fn has(&self, process: u32) -> bool {
        match self {
            Self::Job(job) => job.has(process),
            Self::Session => process != 0 && process != std::process::id(),
        }
    }
}

/// The programs whose windows the desk may see, and every program they start.
/// Windows keeps the membership: a program cannot get in by its name or its number,
/// nor leave. They all end when the last handle to the job is closed.
#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    pub fn new() -> io::Result<Self> {
        // SAFETY: no name and no attributes. The handle is ours alone.
        let job = unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err(io::Error::last_os_error());
            }
            OwnedHandle::from_raw_handle(job)
        };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: reads one struct of the size it is told.
        let set = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(job))
    }

    pub fn add(&self, process: BorrowedHandle) -> io::Result<()> {
        // SAFETY: both handles are open.
        let done =
            unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.as_raw_handle()) };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The number of every program in it that is running. Windows reads this from the
    /// job, so no program is asked anything. `room` is for how many to begin with.
    fn ids(&self, room: usize) -> Vec<u32> {
        const HEAD: usize = offset_of!(JOBOBJECT_BASIC_PROCESS_ID_LIST, ProcessIdList);
        const { assert!(HEAD == size_of::<usize>()) };
        let mut list = vec![0usize; 1 + room.max(1)];
        loop {
            // SAFETY: writes at most as much as there is room for.
            let whole = unsafe {
                QueryInformationJobObject(
                    self.0.as_raw_handle(),
                    JobObjectBasicProcessIdList,
                    list.as_mut_ptr().cast(),
                    size_of_val(&list[..]) as u32,
                    std::ptr::null_mut(),
                )
            };
            if whole != 0 {
                break;
            }
            if io::Error::last_os_error().raw_os_error() != Some(ERROR_MORE_DATA as i32) {
                return Vec::new();
            }
            list = vec![0; 2 * list.len()];
        }
        // SAFETY: the list begins with this struct, and there is room for all of it.
        let head = unsafe { &*list.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() };
        let ids = &list[1..][..head.NumberOfProcessIdsInList as usize];
        ids.iter().map(|id| *id as u32).collect()
    }

    fn has(&self, process: u32) -> bool {
        self.ids(ROOM).contains(&process)
    }

    fn holds(&self, process: &OwnedHandle) -> bool {
        let mut inside = 0;
        // SAFETY: both handles are open. Writes one number.
        let known =
            unsafe { IsProcessInJob(process.as_raw_handle(), self.0.as_raw_handle(), &mut inside) };
        known != 0 && inside != 0
    }
}

/// For how many programs there is room at first when the job is asked for its list.
const ROOM: usize = 64;

/// A program whose windows may be seen. Its handle stays open, so that Windows gives its
/// number to no other program while it is known here.
struct Program {
    /// None for one that Windows would not open for us.
    process: Option<OwnedHandle>,
    name: Arc<str>,
    elevated: bool,
}

impl Program {
    fn has_ended(&self) -> bool {
        let mut code = 0;
        self.process.as_ref().is_none_or(|process| {
            // SAFETY: the handle is open. Writes one number.
            let known = unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) } != 0;
            known && code != STILL_ACTIVE as u32
        })
    }
}

pub(crate) struct Programs {
    whose: Whose,
    known: HashMap<u32, Program>,
    /// Programs opened, and how many of those turned out not to be in the job.
    pub opened: u64,
    pub strangers: u64,
    /// How many of the others there were of each name.
    pub names: BTreeMap<Arc<str>, u64>,
}

impl Programs {
    pub fn new(whose: Whose) -> Self {
        Self {
            whose,
            known: HashMap::new(),
            opened: 0,
            strangers: 0,
            names: BTreeMap::new(),
        }
    }

    /// Once for each look, after the windows were listed and with the programs whose
    /// windows are known. Forgets the programs that have ended.
    ///
    /// With a job this reads its list, too. Only a program on that list is ever opened:
    /// not one of anybody else's, not even to find out whose it is.
    ///
    /// A number can go to another program when its own has ended. One we hold open
    /// keeps its number until it is off the list, and we let go of it here. One that
    /// ends after the list was read and before it is opened, a moment later, is not
    /// held yet. Should its number have a new owner by then, that one is asked whether
    /// it is in the job, nothing else, and let go.
    pub fn look(&mut self, in_use: &HashSet<u32>) {
        let Whose::Job(job) = &self.whose else {
            // One that would not open is not held, so it is known for as long as it has
            // a window.
            self.known
                .retain(|id, program| in_use.contains(id) || !program.has_ended());
            return;
        };
        let job = job.clone();
        let ids = job.ids(ROOM);
        self.known.retain(|id, _| ids.contains(id));
        for id in ids {
            if self.known.contains_key(&id) {
                continue;
            }
            self.opened += 1;
            let Some(process) = open(id) else {
                continue;
            };
            if !job.holds(&process) {
                self.strangers += 1;
                continue;
            }
            self.meet(id, Some(process));
        }
    }

    fn meet(&mut self, id: u32, process: Option<OwnedHandle>) {
        let name = process.as_ref().and_then(name).unwrap_or_default();
        let name: Arc<str> = name.into();
        *self.names.entry(name.clone()).or_default() += 1;
        let program = Program {
            // One that will not say is not one we can count on moving.
            elevated: process.as_ref().and_then(is_over_us).unwrap_or(true),
            name,
            process,
        };
        self.known.insert(id, program);
    }

    /// Whether this program's windows may be looked at. Asks the program nothing.
    pub fn has(&self, process: u32) -> bool {
        match self.whose {
            Whose::Job(_) => self.known.contains_key(&process),
            Whose::Session => self.whose.has(process),
        }
    }

    /// The program's name and whether it is out of our reach. None when it is not one
    /// whose windows we may see. This opens a program that is new, so it is only to be
    /// asked about a window that counts.
    pub fn who(&mut self, process: u32) -> Option<(Arc<str>, bool)> {
        if !self.has(process) {
            return None;
        }
        if !self.known.contains_key(&process) {
            self.opened += 1;
            self.meet(process, open(process));
        }
        let program = self.known.get(&process)?;
        Some((program.name.clone(), program.elevated))
    }
}

#[cfg(test)]
thread_local! {
    /// Every number that was opened on this thread.
    static OPENED: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The only place where a program is opened.
fn open(process: u32) -> Option<OwnedHandle> {
    #[cfg(test)]
    OPENED.with_borrow_mut(|opened| opened.push(process));
    // SAFETY: the handle is ours alone.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        (!handle.is_null()).then(|| OwnedHandle::from_raw_handle(handle))
    }
}

/// The name its windows go by: the file it runs from, without folder and ending. A game from Steam
/// is `steam_app_` and its number there, as on Linux, where Omarchy's rules know games by that.
fn name(process: &OwnedHandle) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut length = text.len() as u32;
    // SAFETY: writes at most as much as there is room for.
    let known = unsafe {
        QueryFullProcessImageNameW(
            process.as_raw_handle(),
            PROCESS_NAME_WIN32,
            text.as_mut_ptr(),
            &mut length,
        )
    };
    let path = (known != 0).then(|| String::from_utf16_lossy(&text[..length as usize]))?;
    let path = Path::new(&path);
    let its_own = || Some(path.file_stem()?.to_string_lossy().into_owned());
    steam_game(path).or_else(its_own)
}

/// Steam has a game's files in `steamapps\common` and a folder, and which game that is in
/// `steamapps\appmanifest_<number>.acf`, with the folder in it as "installdir". It writes there when
/// it starts the game, so of hundreds the newest is the one. A game that Steam has no word on is
/// number 0, as one that somebody has added is on Linux.
fn steam_game(path: &Path) -> Option<String> {
    let is = |path: &Path, name: &str| {
        path.file_name()
            .is_some_and(|its| its.eq_ignore_ascii_case(name))
    };
    let folder = path.ancestors().skip(1).find(|folder| {
        let mut over = folder.ancestors().skip(1);
        over.next().is_some_and(|common| is(common, "common"))
            && over.next().is_some_and(|apps| is(apps, "steamapps"))
    })?;
    let number = |file: &std::fs::DirEntry| {
        let name = file.file_name().into_string().ok()?;
        let number = name.strip_prefix("appmanifest_")?.strip_suffix(".acf")?;
        Some(number.to_owned())
    };
    let its = |file: &std::fs::DirEntry| {
        let said = std::fs::read_to_string(file.path()).unwrap_or_default();
        let mut lines = said
            .lines()
            .map(|line| line.trim().split('"').collect::<Vec<_>>());
        lines.any(|words| matches!(words[..], [_, "installdir", _, there, _] if is(folder, there)))
    };
    let apps = std::fs::read_dir(folder.ancestors().nth(2)?);
    let mut apps: Vec<_> = apps
        .into_iter()
        .flatten()
        .flatten()
        .filter(|file| number(file).is_some())
        .collect();
    // Windows has the time with the list, so nothing is opened for it.
    apps.sort_by_key(|file| Reverse(file.metadata().and_then(|file| file.modified()).ok()));
    let game = apps.iter().find(|file| its(file)).and_then(number);
    Some(format!("steam_app_{}", game.as_deref().unwrap_or("0")))
}

/// Whether a program has more rights than we have. Windows then keeps its keys from our hook, and
/// its windows do nothing we ask. None when it will not say.
pub fn outranks_us(process: u32) -> Option<bool> {
    is_over_us(&open(process)?)
}

fn is_over_us(process: &OwnedHandle) -> Option<bool> {
    static OURS: OnceLock<Option<u32>> = OnceLock::new();
    // SAFETY: a handle to ourselves that need not be closed.
    let ours = OURS.get_or_init(|| level(unsafe { GetCurrentProcess() }));
    Some(level(process.as_raw_handle())? > (*ours)?)
}

/// The integrity level.
fn level(process: HANDLE) -> Option<u32> {
    // Room for the label and its SID, aligned for the pointer inside.
    let mut room = [0u64; 16];
    // SAFETY: the token is closed by its owner, and the SID is read only after the
    // call that wrote it says it did.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let token = OwnedHandle::from_raw_handle(token);
        let mut used = 0;
        let got = GetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            room.as_mut_ptr().cast(),
            size_of_val(&room) as u32,
            &mut used,
        );
        if got == 0 {
            return None;
        }
        let sid = (*room.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let last = u32::from(*GetSidSubAuthorityCount(sid)).checked_sub(1)?;
        Some(*GetSidSubAuthority(sid, last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    /// A program that shows nothing and ends when its input does.
    fn program() -> std::process::Child {
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/q", "/k", "prompt $s"]);
        command.stdin(Stdio::piped()).stdout(Stdio::null());
        command.creation_flags(CREATE_NO_WINDOW).spawn().unwrap()
    }

    fn times_opened(id: u32) -> usize {
        OPENED.with_borrow(|all| all.iter().filter(|other| **other == id).count())
    }

    /// What a manifest looks like is from Steam's own, with other names.
    #[test]
    fn a_game_from_steam_goes_by_its_number_there() {
        let library = std::env::temp_dir().join(format!("noren-steam-{}", std::process::id()));
        let apps = library.join("SteamApps");
        std::fs::create_dir_all(&apps).unwrap();
        for (number, folder) in [(570, "dota 2 beta"), (220, "Half-Life 2"), (1, "Half-Life")] {
            let said = format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{number}\"\n\t\"installdir\"\t\t\"{folder}\"\n\
                 \t\"UserConfig\"\n\t{{\n\t\t\"language\"\t\t\"english\"\n\t}}\n}}\n"
            );
            std::fs::write(apps.join(format!("appmanifest_{number}.acf")), said).unwrap();
        }
        let game = |file: &str| steam_game(&library.join(file));
        let is = |number: u32| Some(format!("steam_app_{number}"));
        assert_eq!(
            game(r"SteamApps\common\dota 2 beta\game\bin\win64\dota2.exe"),
            is(570)
        );
        assert_eq!(game(r"SteamApps\common\half-life 2\hl2.exe"), is(220));
        assert_eq!(game(r"SteamApps\common\Another\another.exe"), is(0));
        assert_eq!(game(r"steam.exe"), None);
        assert_eq!(game(r"SteamApps\common\loose.exe"), None);
        assert_eq!(game(r"common\Half-Life 2\hl2.exe"), None);
        std::fs::remove_dir_all(library).unwrap();
    }

    #[test]
    fn a_program_outside_the_job_is_never_seen_nor_opened() {
        let job = Arc::new(Job::new().unwrap());
        let mut programs = Programs::new(Whose::Job(job.clone()));
        let nobody = HashSet::new();
        let (mut foreign, mut early, mut ours) = (program(), program(), program());
        programs.look(&nobody);
        assert_eq!(programs.who(ours.id()), None);
        // Being looked at too early does not shut it out for good.
        job.add(ours.as_handle()).unwrap();
        job.add(early.as_handle()).unwrap();
        programs.look(&nobody);
        programs.look(&nobody);
        let seen = Some(("cmd".into(), false));
        assert_eq!(programs.who(ours.id()), seen);
        assert_eq!(programs.who(early.id()), seen);
        // Once it has ended its number may be anybody's.
        early.kill().unwrap();
        early.wait().unwrap();
        // Windows takes it off the job's list a moment later.
        while job.has(early.id()) {
            std::thread::yield_now();
        }
        programs.look(&nobody);
        assert_eq!(programs.who(early.id()), None);
        assert_eq!(programs.who(ours.id()), seen);

        for stranger in [foreign.id(), std::process::id()] {
            assert_eq!(programs.who(stranger), None);
            assert!(!programs.has(stranger) && !job.has(stranger));
            assert_eq!(times_opened(stranger), 0);
        }
        assert_eq!((times_opened(ours.id()), times_opened(early.id())), (1, 1));
        assert_eq!(programs.strangers, 0);
        assert_eq!(programs.names.get("cmd"), Some(&2));
        foreign.kill().unwrap();
        ours.kill().unwrap();
    }

    #[test]
    fn in_a_session_a_program_is_opened_once_and_ours_never() {
        let mut programs = Programs::new(Whose::Session);
        let (mut one, mut other) = (program(), program());
        let seen = Some(("cmd".into(), false));
        // With a window, and after its last one has closed.
        for in_use in [HashSet::from([one.id()]), HashSet::new()] {
            assert_eq!(programs.who(one.id()), seen);
            programs.look(&in_use);
        }
        assert_eq!(programs.who(one.id()), seen);
        assert_eq!((times_opened(one.id()), programs.opened), (1, 1));
        // Nobody has asked who this is.
        assert!(programs.has(other.id()));
        assert_eq!(times_opened(other.id()), 0);

        one.kill().unwrap();
        one.wait().unwrap();
        programs.look(&HashSet::new());
        assert!(!programs.known.contains_key(&one.id()));
        assert_eq!(programs.who(std::process::id()), None);
        assert_eq!(times_opened(std::process::id()), 0);
        other.kill().unwrap();
    }

    #[test]
    fn a_program_that_will_not_open_counts_as_elevated_and_is_asked_once() {
        // A number that no program has, which opens for nobody. The system's own does open for
        // an administrator, and then does not say what it is.
        const NOBODY: u32 = u32::MAX - 3;
        const SYSTEM: u32 = 4;
        let mut programs = Programs::new(Whose::Session);
        for _ in 0..3 {
            assert_eq!(programs.who(NOBODY), Some(("".into(), true)));
            programs.look(&HashSet::from([NOBODY]));
        }
        assert_eq!(times_opened(NOBODY), 1);
        assert_eq!(
            [NOBODY, SYSTEM, std::process::id()].map(outranks_us),
            [None, None, Some(false)]
        );
        // Its number may be anybody's once its windows are gone.
        programs.look(&HashSet::new());
        assert!(programs.known.is_empty());
    }

    #[test]
    fn the_list_is_whole_when_there_was_no_room_for_it() {
        let job = Job::new().unwrap();
        assert_eq!(job.ids(1), []);
        let mut all: Vec<_> = (0..5).map(|_| program()).collect();
        for one in &all {
            job.add(one.as_handle()).unwrap();
        }
        let ids = job.ids(1);
        assert!(all.iter().all(|one| ids.contains(&one.id())));
        for one in &mut all {
            one.kill().unwrap();
        }
    }
}
