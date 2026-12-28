//! `omarchy-network-captive-portal`: the page where a hotel or a train asks for a sign-in.
//!
//! As in Omarchy it opens in a window and a browser profile of its own, so that nothing of it
//! stays in the user's browser and no proxy or extension stands in its way. The window goes
//! when the internet is there. Windows asks for that by itself while a sign-in is due, and
//! says when it changes. Omarchy also pauses Tailscale meanwhile; this doesn't.

use std::ffi::c_void;
use std::fs;
use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::NetworkManagement::IpHelper::NotifyNetworkConnectivityHintChange;
use windows_sys::Win32::Networking::WinSock::{
    NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintInternetAccess,
};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};

use crate::apps::Apps;
use crate::{Outcome, launch, launch_commands, session};

/// Omarchy's, without the one that is about Linux' keyrings.
const FLAGS: [&str; 5] = [
    "--no-proxy-server",
    "--disable-extensions",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-features=HttpsUpgrades,HttpsFirstBalancedMode,HttpsFirstModeV2,\
     HttpsFirstModeV2ForEngagedSites,HttpsFirstModeV2ForTypicallySecureUsers",
];

fn arguments(url: &str, profile: &Path) -> Vec<String> {
    let mut all = vec![
        format!("--app={url}"),
        format!("--user-data-dir={}", profile.display()),
    ];
    all.extend(FLAGS.map(str::to_owned));
    all
}

/// Windows calls this from a thread of its own, at once and at every change.
unsafe extern "system" fn hears(online: *const c_void, hint: NL_NETWORK_CONNECTIVITY_HINT) {
    if hint.ConnectivityLevel == NetworkConnectivityLevelHintInternetAccess {
        // SAFETY: the event is open until the program ends.
        unsafe { SetEvent(online.cast_mut()) };
    }
}

/// Is set as soon as the internet is there.
fn online() -> io::Result<OwnedHandle> {
    // SAFETY: the event is owned by whoever gets it, and that is this program's last act.
    unsafe {
        let event = CreateEventW(null(), 1, 0, null());
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        let event = OwnedHandle::from_raw_handle(event);
        let mut told = null_mut();
        let asked = NotifyNetworkConnectivityHintChange(
            Some(hears),
            event.as_raw_handle(),
            true,
            &mut told,
        );
        if asked != 0 {
            return Err(io::Error::from_raw_os_error(asked.cast_signed()));
        }
        Ok(event)
    }
}

/// `omarchy-network-captive-portal <url>`
pub fn run(args: &[String]) -> Outcome {
    let [url] = args else {
        return Err("Usage: omarchy-network-captive-portal <url>".into());
    };
    let browser = Apps::load()
        .webapp_browser()
        .filter(|app| app.is_chromium());
    let Some(browser) = browser else {
        return launch_commands::webapp(args);
    };
    let fail = |error: io::Error| format!("could not open the sign-in page: {error}");
    let dir =
        session::runtime_dir().map_or_else(std::env::temp_dir, |dir| session::to_windows(&dir));
    let profile = dir.join("omarchy-captive-portal");
    let arguments = arguments(url, &profile);
    fs::create_dir_all(&dir).map_err(fail)?;
    let turn = fs::File::create(dir.join("omarchy-network-captive-portal.lock")).map_err(fail)?;
    if turn.try_lock().is_err() {
        // The window is there already. The browser opens a second one beside it, which goes
        // with the first.
        return launch::app(&browser.program, &arguments, None)
            .map(|()| 0)
            .map_err(fail);
    }
    // What a browser that ended badly has left.
    let _ = fs::remove_dir_all(&profile);
    let online = online().map_err(fail)?;
    launch::app_until(&browser.program, &arguments, &online).map_err(fail)?;
    let _ = fs::remove_dir_all(&profile);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_gets_a_window_and_a_profile_of_its_own() {
        let url = "http://ping.omacom.io/nm-check.txt";
        let all = arguments(url, Path::new(r"C:\run\portal"));
        assert_eq!(all[0], format!("--app={url}"));
        assert_eq!(all[1], r"--user-data-dir=C:\run\portal");
        assert!(all.iter().all(|word| !word.contains(char::is_whitespace)));
    }
}
