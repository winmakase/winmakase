//! Locking, sleeping, signing out, and what this computer has.

use std::io;
use std::mem::size_of;
use std::ptr::null_mut;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Power::{
    GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES, SetSuspendState,
};
use windows_sys::Win32::System::Shutdown::{
    EWX_HYBRID_SHUTDOWN, EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, ExitWindowsEx, LockWorkStation,
    SHTDN_REASON_FLAG_PLANNED,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcessToken, SetProcessShutdownParameters,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, HWND_BROADCAST, SC_MONITORPOWER, SM_DIGITIZER, SM_REMOTESESSION,
    SM_SHUTTINGDOWN, SendNotifyMessageW, WM_SYSCOMMAND,
};

use crate::{Outcome, i18n, ipc, launch, notify, out, toggles};

fn done(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// When Windows asks this program to end: 0x280 is every app's place, and the asking
/// goes down from there and stops at the first that says no. What belongs to the desktop
/// comes after the apps, or a restart that is called off leaves a desktop with parts
/// missing. The shell asks for 0x110.
pub enum Asked {
    /// What the shell keeps running: just before the shell.
    BeforeTheShell = 0x120,
    /// What has to see how it ends: after everything else.
    Last = 0x100,
}

pub fn ask_after_the_apps(place: Asked) {
    // SAFETY: takes no pointers. If it fails we are asked with the apps, as before.
    unsafe { SetProcessShutdownParameters(place as u32, 0) };
}

/// `omarchy-system-lock`: Windows' own lock screen. The shell's is not one: it
/// cannot keep Windows from being used behind it.
pub fn lock(_: &[String]) -> Outcome {
    if launch::dry_run("system lock") {
        return Ok(0);
    }
    // SAFETY: takes no arguments.
    done(unsafe { LockWorkStation() }).map_err(|error| format!("could not lock: {error}"))?;
    Ok(0)
}

fn capabilities() -> SYSTEM_POWER_CAPABILITIES {
    // SAFETY: an all-zero struct is valid, reads as "can do nothing", and stays
    // that way if the call fails.
    unsafe {
        let mut found = std::mem::zeroed();
        GetPwrCapabilities(&mut found);
        found
    }
}

/// Ordinary sleep, or the "modern standby" that replaces it on newer laptops.
fn can_sleep(power: &SYSTEM_POWER_CAPABILITIES) -> bool {
    power.SystemS1 || power.SystemS2 || power.SystemS3 || power.AoAc
}

fn can_hibernate(power: &SYSTEM_POWER_CAPABILITIES) -> bool {
    power.SystemS4 && power.HiberFilePresent
}

/// Windows only lets a program end the session after it asks for the right to.
fn claim_shutdown_right() -> io::Result<()> {
    let mut token: HANDLE = null_mut();
    // SAFETY: the out-pointers are valid, and the token is closed before return.
    unsafe {
        done(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ))?;
        let mut luid = LUID {
            LowPart: 0,
            HighPart: 0,
        };
        let claimed = done(LookupPrivilegeValueW(
            std::ptr::null(),
            SE_SHUTDOWN_NAME,
            &mut luid,
        ))
        .and_then(|()| {
            let wanted = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            done(AdjustTokenPrivileges(
                token,
                0,
                &wanted,
                size_of::<TOKEN_PRIVILEGES>() as u32,
                null_mut(),
                null_mut(),
            ))
        });
        CloseHandle(token);
        claimed
    }
}

fn sleep(hibernate: bool) -> io::Result<()> {
    let power = capabilities();
    if !hibernate && power.AoAc && !power.SystemS3 {
        // Modern standby has no call of its own. Turning the display off is
        // what starts it.
        // SAFETY: a posted message with no pointers in it.
        return done(unsafe {
            SendNotifyMessageW(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER as usize, 2)
        });
    }
    // SAFETY: takes no pointers.
    if unsafe { SetSuspendState(hibernate, false, false) } {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// The shell's picture over every screen while the computer goes down. Says
/// whether there is one, once it is all there.
fn cover() -> bool {
    let shown = ipc::call(&["shell", "showShutdownCover"]).ok();
    let Some(fade) = shown.and_then(|fade| fade.trim().parse::<u16>().ok()) else {
        return false;
    };
    if fade > 0 {
        thread::sleep(Duration::from_millis(u64::from(fade) + 100));
    }
    true
}

fn uncover() {
    ipc::call_quietly(&["shell", "hideShutdownCover"]);
}

/// An app may ask to stay open, and then the user can call the whole thing off.
/// Otherwise this program ends with everything else.
fn uncover_if_called_off() {
    // SAFETY: takes no pointers.
    let ending = || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0;
    let asked = Instant::now();
    while !ending() && asked.elapsed() < Duration::from_secs(10) {
        thread::sleep(Duration::from_millis(50));
    }
    while ending() {
        thread::sleep(Duration::from_millis(100));
    }
    uncover();
}

/// `omarchy-system <suspend|hibernate|logout|reboot|shutdown>`
pub fn power(args: &[String]) -> Outcome {
    const USAGE: &str = "Usage: omarchy-system <suspend|hibernate|logout|reboot|shutdown>";
    let action = args.first().map_or("", String::as_str);
    if !matches!(
        action,
        "suspend" | "hibernate" | "logout" | "reboot" | "shutdown"
    ) {
        eprintln!("{USAGE}");
        return Ok(2);
    }
    if launch::dry_run(&format!("system {action}")) {
        return Ok(0);
    }
    // Omarchy shows no cover for a logout. Over Remote Desktop Windows asks first
    // whether to shut down a computer that nobody can start again from afar, and that
    // question would be behind the cover.
    // SAFETY: a plain question.
    let asks_first = action == "shutdown" && unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
    let covered = matches!(action, "reboot" | "shutdown") && !asks_first && {
        let _ = toggles::state(&["clear".into(), "re*-required".into()]);
        cover()
    };
    let end = |how| {
        // Apps are asked to close and may still say no, as from the Start menu.
        // This program is asked last, to be there if one does.
        ask_after_the_apps(Asked::Last);
        // SAFETY: takes no pointers.
        done(unsafe { ExitWindowsEx(how, SHTDN_REASON_FLAG_PLANNED) })
    };
    let ended = claim_shutdown_right()
        .and_then(|()| match action {
            "suspend" => sleep(false),
            "hibernate" => sleep(true),
            "logout" => end(EWX_LOGOFF),
            "reboot" => end(EWX_REBOOT),
            _ => end(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN),
        })
        .map_err(|error| format!("could not {action}: {error}"));
    match &ended {
        Ok(()) if covered => uncover_if_called_off(),
        Err(_) if matches!(action, "logout" | "reboot" | "shutdown") => {
            if covered {
                uncover();
            }
            let say = |what| i18n::text(&format!("system.{action}{what}"), &[]);
            notify::failure(&say("Failed"), &say("Retry"));
        }
        _ => {}
    }
    ended.map(|()| 0)
}

fn answer(yes: bool) -> Outcome {
    Ok(i32::from(!yes))
}

/// `omarchy-sleep-disabled`
pub fn sleep_disabled(_: &[String]) -> Outcome {
    answer(!can_sleep(&capabilities()))
}

/// `omarchy-hibernation-available`
pub fn hibernation_available(_: &[String]) -> Outcome {
    answer(can_hibernate(&capabilities()))
}

/// `omarchy-hw-laptop`
pub fn laptop(_: &[String]) -> Outcome {
    let power = capabilities();
    answer(power.LidPresent || (power.SystemBatteriesPresent && !power.BatteriesAreShortTerm))
}

/// `omarchy-hw-touchscreen`
pub fn touchscreen(_: &[String]) -> Outcome {
    const INTEGRATED_TOUCH: i32 = 0x01;
    // SAFETY: takes no pointers.
    let present = unsafe { GetSystemMetrics(SM_DIGITIZER) } & INTEGRATED_TOUCH != 0;
    if present {
        out::say("touchscreen");
    }
    answer(present)
}

pub fn x86(_: &[String]) -> Outcome {
    answer(cfg!(target_arch = "x86_64"))
}

pub fn aarch64(_: &[String]) -> Outcome {
    answer(cfg!(target_arch = "aarch64"))
}

/// `omarchy-cmd-present <command>...`
pub fn command_present(args: &[String]) -> Outcome {
    answer(args.iter().all(|name| launch::find_command(name).is_some()))
}

/// `omarchy-cmd-missing <command>...`
pub fn command_missing(args: &[String]) -> Outcome {
    answer(args.iter().any(|name| launch::find_command(name).is_none()))
}
