//! A stop belongs to a single launch. The shell opens these names before starting
//! helpers, then discards the prefix. Nothing started by the user joins the job.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::IO::{CreateIoCompletionPort, GetQueuedCompletionStatus};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::{
    CreateEventW, PROCESS_SYNCHRONIZE, SetEvent, TerminateProcess, WaitForMultipleObjects,
    WaitForSingleObject,
};

use crate::process::Held;
use crate::{rights, wide};

pub(crate) struct Stop {
    pub prefix: String,
    started: std::sync::OnceLock<Instant>,
    stop: OwnedHandle,
    saved: OwnedHandle,
    failed: OwnedHandle,
    helpers: OwnedHandle,
    changes: Option<OwnedHandle>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Save {
    Unasked,
    Confirmed,
    Failed,
    Missing,
}

pub(crate) struct Outcome {
    pub save: Save,
    pub hung: bool,
    pub gone: bool,
}

impl Stop {
    pub fn new() -> io::Result<Self> {
        let id = windows_core::GUID::new()
            .map_err(io::Error::other)?
            .to_u128();
        let prefix = format!(r"Local\Winmakase-{id:032x}");
        let descriptor = rights::from_words(&format!("D:P(A;;GA;;;{})", rights::me()?))?;
        let access = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        // SAFETY: the descriptor and names live through creation. Take ownership
        // exactly once, including on a collision, where no existing state is used.
        unsafe {
            let fresh = |raw: HANDLE| {
                if raw.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let existing = GetLastError() == ERROR_ALREADY_EXISTS;
                let handle = OwnedHandle::from_raw_handle(raw);
                if existing {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                Ok(handle)
            };
            let event = |suffix| {
                fresh(CreateEventW(
                    &access,
                    1,
                    0,
                    wide(format!("{prefix}-{suffix}")).as_ptr(),
                ))
            };
            let stop = event("Stop")?;
            let saved = event("Saved")?;
            let failed = event("SaveFailed")?;
            let helpers = fresh(CreateJobObjectW(
                &access,
                wide(format!("{prefix}-Helpers")).as_ptr(),
            ))?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
            let port = CreateIoCompletionPort(INVALID_HANDLE_VALUE, null_mut(), 0, 1);
            if port.is_null() {
                return Err(io::Error::last_os_error());
            }
            let changes = OwnedHandle::from_raw_handle(port);
            let notify = JOBOBJECT_ASSOCIATE_COMPLETION_PORT {
                CompletionKey: null_mut(),
                CompletionPort: port,
            };
            let job = helpers.as_raw_handle();
            if SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            ) == 0
                || SetInformationJobObject(
                    job,
                    JobObjectAssociateCompletionPortInformation,
                    (&raw const notify).cast(),
                    size_of_val(&notify) as u32,
                ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                started: Default::default(),
                prefix,
                stop,
                saved,
                failed,
                helpers,
                changes: Some(changes),
            })
        }
    }

    /// A crash closes the keeper's handles. The running bar still has its ends.
    /// Only called for the recorded launch after checking its path and birth.
    pub fn reopen(prefix: &str) -> Option<Self> {
        use windows_sys::Win32::System::SystemServices::{JOB_OBJECT_QUERY, JOB_OBJECT_TERMINATE};
        use windows_sys::Win32::System::Threading::{
            EVENT_MODIFY_STATE, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE,
        };
        let nonce = prefix.strip_prefix(r"Local\Winmakase-")?;
        if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        // SAFETY: names are terminated and only successfully opened handles are taken.
        unsafe {
            let owned = |raw: HANDLE| (!raw.is_null()).then(|| OwnedHandle::from_raw_handle(raw));
            let event = |suffix, access| {
                owned(OpenEventW(
                    access,
                    0,
                    wide(format!("{prefix}-{suffix}")).as_ptr(),
                ))
            };
            Some(Self {
                prefix: prefix.to_owned(),
                started: Default::default(),
                stop: event("Stop", EVENT_MODIFY_STATE)?,
                saved: event("Saved", SYNCHRONIZATION_SYNCHRONIZE)?,
                failed: event("SaveFailed", SYNCHRONIZATION_SYNCHRONIZE)?,
                helpers: owned(OpenJobObjectW(
                    JOB_OBJECT_QUERY | JOB_OBJECT_TERMINATE,
                    0,
                    wide(format!("{prefix}-Helpers")).as_ptr(),
                ))?,
                changes: None,
            })
        }
    }

    pub fn empty(&self) -> bool {
        let mut counts = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: counts is the full output buffer, and the job is ours.
        unsafe {
            QueryInformationJobObject(
                self.helpers.as_raw_handle(),
                JobObjectBasicAccountingInformation,
                (&raw mut counts).cast(),
                size_of_val(&counts) as u32,
                null_mut(),
            ) != 0
                && counts.ActiveProcesses == 0
        }
    }

    /// End the helpers, and hold those there were. The job counts none a moment before the
    /// last one has closed its files, which only that one's own handle tells.
    fn end_helpers(&self) -> Vec<Held> {
        #[repr(C)]
        struct Ids {
            assigned: u32,
            listed: u32,
            ids: [usize; 64],
        }
        let mut list = Ids {
            assigned: 0,
            listed: 0,
            ids: [0; 64],
        };
        let job = self.helpers.as_raw_handle();
        // SAFETY: the list is as long as it says, and the job is ours.
        unsafe {
            QueryInformationJobObject(
                job,
                JobObjectBasicProcessIdList,
                (&raw mut list).cast(),
                size_of_val(&list) as u32,
                null_mut(),
            )
        };
        let mut helpers = Vec::new();
        for &id in list.ids.iter().take(list.listed as usize) {
            // Windows may have given the number to another program since.
            if let Some(held) = Held::open(id as u32, PROCESS_SYNCHRONIZE) {
                let mut is_ours = 0;
                // SAFETY: both handles are open, and the answer is an out-pointer.
                if unsafe { IsProcessInJob(held.raw(), job, &mut is_ours) } != 0 && is_ours != 0 {
                    helpers.push(held);
                }
            }
        }
        // SAFETY: the job is ours.
        unsafe { TerminateJobObject(job, 1) };
        helpers
    }

    /// None means the whole session is stopping. Its teardown takes over
    /// this same launch, with the original deadline and the events intact.
    pub fn finish(
        &self,
        bar: &impl AsRawHandle,
        panic: Option<HANDLE>,
        limit: Duration,
    ) -> Option<Outcome> {
        let bar = bar.as_raw_handle();
        // SAFETY: the caller owns this handle through the last wait.
        let already_gone =
            self.started.get().is_none() && unsafe { WaitForSingleObject(bar, 0) } == WAIT_OBJECT_0;
        let began = self.started.get_or_init(Instant::now);
        let left = || limit.saturating_sub(began.elapsed()).as_millis() as u32;
        // SAFETY: the keeper retains the launch and the event handles throughout.
        // The completion port receives only job notifications. No pointer in them
        // is dereferenced, and no notification alone proves that the job is empty.
        unsafe {
            let wait = |events: &[HANDLE]| {
                let mut all = events.to_vec();
                all.extend(panic);
                WaitForMultipleObjects(all.len() as u32, all.as_ptr(), 0, left())
            };
            let saved = self.saved.as_raw_handle();
            let failed = self.failed.as_raw_handle();
            let first = if already_gone {
                WAIT_OBJECT_0 + 2
            } else if SetEvent(self.stop.as_raw_handle()) != 0 {
                wait(&[saved, failed, bar])
            } else {
                u32::MAX
            };
            if first == WAIT_OBJECT_0 + 3 {
                return None;
            }
            let save = if WaitForSingleObject(failed, 0) == WAIT_OBJECT_0 {
                Save::Failed
            } else if WaitForSingleObject(saved, 0) == WAIT_OBJECT_0 {
                Save::Confirmed
            } else if already_gone {
                Save::Unasked
            } else {
                Save::Missing
            };
            let mut helpers = Vec::new();
            // Only Saved releases helpers before the bar exits. SaveFailed is
            // terminal for the writes but the shell may still be using a helper.
            if save == Save::Confirmed {
                helpers = self.end_helpers();
            }
            let last = if first < 2 { wait(&[bar]) } else { first };
            if first < 2 && last == WAIT_OBJECT_0 + 1 {
                return None;
            }
            let hung = last == WAIT_TIMEOUT;
            // TerminateProcess requests exit. Only the signalled handle proves
            // it. Share one additional wait with the helpers, even when the
            // entire save deadline has elapsed.
            let ending = Instant::now();
            let left = || {
                Duration::from_secs(10)
                    .saturating_sub(ending.elapsed())
                    .as_millis() as u32
            };
            if WaitForSingleObject(bar, 0) != WAIT_OBJECT_0 {
                TerminateProcess(bar, 1);
            }
            if save != Save::Confirmed {
                helpers = self.end_helpers();
            }
            let exited = WaitForSingleObject(bar, left()) == WAIT_OBJECT_0;
            while !self.empty() && left() > 0 {
                let Some(changes) = &self.changes else { break };
                if GetQueuedCompletionStatus(
                    changes.as_raw_handle(),
                    &mut 0,
                    &mut 0,
                    &mut null_mut(),
                    left(),
                ) == 0
                {
                    break;
                }
            }
            let closed = helpers
                .iter()
                .all(|held| held.wait_for(Duration::from_millis(left().into())));
            let gone = exited && self.empty() && closed;
            Some(Outcome { save, hung, gone })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Stdio};

    // A separate program which blocks on its own input until we let it go.
    fn waiting() -> Child {
        winmakase_start::quiet("cmd.exe")
            .args(["/d", "/q", "/c", "set /p done="])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn only_this_bars_saved_counts_even_when_exit_is_already_visible() {
        let old = Stop::new().unwrap();
        let new = Stop::new().unwrap();
        let mut bar = waiting();
        drop(bar.stdin.take());
        bar.wait().unwrap();
        // SAFETY: this test retains both events.
        unsafe { SetEvent(old.saved.as_raw_handle()) };
        assert_eq!(
            old.finish(&bar, None, Duration::ZERO).unwrap().save,
            Save::Confirmed
        );
        assert_eq!(
            new.finish(&bar, None, Duration::ZERO).unwrap().save,
            Save::Unasked
        );
    }

    #[test]
    fn a_session_stop_takes_over_a_restart_without_ending_the_bar() {
        let stop = Stop::new().unwrap();
        let mut bar = waiting();
        // Make the session request coincide with the launch's Stop.
        let limit = Duration::from_secs(10);
        assert!(
            stop.finish(&bar, Some(stop.stop.as_raw_handle()), limit)
                .is_none()
        );
        assert!(bar.try_wait().unwrap().is_none());
        // SAFETY: both events remain open throughout the handover.
        unsafe { SetEvent(stop.saved.as_raw_handle()) };
        use std::io::Write;
        bar.stdin.take().unwrap().write_all(b"done\r\n").unwrap();
        assert_eq!(
            stop.finish(&bar, None, limit).unwrap().save,
            Save::Confirmed
        );
        assert!(bar.wait().unwrap().success());
    }

    #[test]
    fn a_frozen_tail_and_a_missing_save_are_different_and_only_helpers_end() {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        let mut app = waiting();
        for saved in [false, true] {
            let stop = Stop::new().unwrap();
            let mut bar = waiting();
            let mut helper = waiting();
            // SAFETY: the job and both children are ours, and all remain open.
            unsafe {
                assert_ne!(
                    AssignProcessToJobObject(stop.helpers.as_raw_handle(), helper.as_raw_handle()),
                    0
                );
                if saved {
                    SetEvent(stop.saved.as_raw_handle());
                }
            }
            let outcome = stop.finish(&bar, None, Duration::from_millis(100)).unwrap();
            assert!(outcome.hung);
            assert_eq!(outcome.save == Save::Confirmed, saved);
            assert!(outcome.gone, "save confirmed: {saved}");
            for child in [&mut bar, &mut helper] {
                assert!(child.try_wait().unwrap().is_some());
            }
            assert!(app.try_wait().unwrap().is_none());
        }
        drop(app.stdin.take());
        app.wait().unwrap();
    }
}

#[cfg(test)]
mod recovery {
    use super::*;
    #[test]
    fn a_cut_off_keeper_can_hear_the_same_failure() {
        let original = Stop::new().unwrap();
        let recovered = Stop::reopen(&original.prefix).unwrap();
        // SAFETY: the events are those of this test's launch.
        unsafe {
            assert_ne!(SetEvent(original.failed.as_raw_handle()), 0);
            assert_eq!(
                WaitForSingleObject(recovered.failed.as_raw_handle(), 0),
                WAIT_OBJECT_0
            );
            assert_eq!(
                WaitForSingleObject(recovered.saved.as_raw_handle(), 0),
                WAIT_TIMEOUT
            );
            assert_ne!(SetEvent(recovered.stop.as_raw_handle()), 0);
            assert_eq!(
                WaitForSingleObject(original.stop.as_raw_handle(), 0),
                WAIT_OBJECT_0
            );
        }
    }
}
