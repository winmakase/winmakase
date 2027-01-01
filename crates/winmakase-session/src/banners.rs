//! Windows' own notification banners, off the screen while Omarchy's cards show what came.
//!
//! While Windows runs, only its Do Not Disturb does that, in the strength that lets nothing but
//! alarms through. Microsoft documents no way for a program to turn it on. The two calls here and
//! their places are from https://gist.github.com/riverar/085d98ffb1343e92225a10817109b2e3. So
//! whatever goes wrong with them leaves the banners as they are, and never keeps a session from
//! starting.
//!
//! Windows remembers the switch. With it on and nothing of ours there, nobody sees a notification at
//! all. So what the user had is written down first, and a `RunOnce` value stands by, as for the
//! taskbar.
//!
//! Windows can keep something else than what it was told. In 23H2 a notification that comes in the
//! same moment spoils the name: 6 of 3000 writes, none of 4500 without one, and none of 7500 in 26300
//! (tmp-dnd4-1227-165127, -164943). One start in 15 there left five characters that name nothing in
//! its record, and they outlived every start since. Windows takes no such name from anybody, so nobody
//! has chosen it. Whatever we write is read back, and what is no name is written over.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, Result as Said};

use crate::place::Place;
use crate::record::{read, save};
use crate::registry::{self, RUN_ONCE};
use crate::say::Log;
use crate::settings::{Settings, Theirs};
use crate::wide;

const VALUE: &str = "WinmakaseBanners";

const QUIET_HOURS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
/// So begin all that Windows has.
const NAMES: &str = "Microsoft.QuietHoursProfile.";
const NOT_QUIET: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const ALARMS_ONLY: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";
const PRIORITY_ONLY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

// Never put an unrecognised string from Windows or the record in the log.
fn kind(profile: &str) -> &'static str {
    match profile {
        NOT_QUIET => "Unrestricted",
        ALARMS_ONLY => "AlarmsOnly",
        PRIORITY_ONLY => "PriorityOnly",
        _ => "other",
    }
}

/// It has more, which nothing here needs.
#[windows::core::interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    unsafe fn chosen(&self, profile: *mut PWSTR) -> HRESULT;
    unsafe fn choose(&self, profile: PCWSTR) -> HRESULT;
}

/// On a thread of its own, as the keeper's has windows, and COM would have a say in those. One that
/// never comes back is left alone.
fn ask<T: Send + 'static>(what: impl FnOnce() -> Said<T> + Send + 'static) -> Result<T, String> {
    let (tell, told) = channel();
    let asked = move || {
        // SAFETY: it is ended after the last of what came from it is gone.
        let done = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .and_then(|()| {
                    let done = what();
                    CoUninitialize();
                    done
                })
        };
        let _ = tell.send(done);
    };
    std::thread::Builder::new()
        .name("do not disturb".into())
        .spawn(asked)
        .map_err(|error| error.to_string())?;
    let done = told.recv_timeout(Duration::from_secs(5));
    let done = done.map_err(|_| "Windows did not answer for 5 s")?;
    done.map_err(|error| error.message())
}

fn quiet_hours() -> Said<IQuietHoursSettings> {
    // SAFETY: `ask` has started COM on this thread.
    unsafe {
        CoCreateInstance(
            &QUIET_HOURS,
            None,
            CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
        )
    }
}

/// Whether our shell gets to know what comes. Until the user has let programs read notifications it
/// shows no card.
pub fn cards_come() -> bool {
    let status = ask(|| UserNotificationListener::Current()?.GetAccessStatus());
    status == Ok(UserNotificationListenerAccessStatus::Allowed)
}

/// For whoever would see no difference.
pub const NO_CARDS: &str = "Windows doesn't let programs read your notifications, so Omarchy shows no cards and the banners stay for now. It is in Windows' Settings > Privacy & security > Notifications: let apps access your notifications, desktop apps too";

/// For setup, and when somebody changes it.
pub fn about(banners: Theirs) -> &'static str {
    match banners {
        Theirs::Leave => "Windows' own notification banners come beside Omarchy's cards",
        Theirs::Hide => {
            "Windows' own notification banners stay away while Winmakase runs, and only Omarchy's cards show what comes, without a sound. For that it turns on Windows' Do Not Disturb, and back off when it stops. An alarm still rings and shows both"
        }
    }
}

/// Windows' Do Not Disturb, by the names it has for its strengths.
trait Switch {
    fn get(&self) -> Result<String, String>;
    fn set(&self, profile: &str) -> Result<(), String>;
}

struct DoNotDisturb;

impl Switch for DoNotDisturb {
    fn get(&self) -> Result<String, String> {
        ask(|| {
            let mut profile = PWSTR::null();
            // SAFETY: the text is Windows' own, ends with a zero, and is ours to free.
            unsafe {
                quiet_hours()?.chosen(&mut profile).ok()?;
                let text = if profile.is_null() {
                    String::new()
                } else {
                    String::from_utf16_lossy(profile.as_wide())
                };
                CoTaskMemFree(Some(profile.as_ptr().cast()));
                Ok(text)
            }
        })
    }

    fn set(&self, profile: &str) -> Result<(), String> {
        let profile = wide(profile);
        // SAFETY: the text ends with a zero and outlives the call.
        ask(move || unsafe { quiet_hours()?.choose(PCWSTR(profile.as_ptr())).ok() })
    }
}

/// Is there from just before we change the switch until it is the user's again.
#[derive(Serialize, Deserialize)]
struct Taken {
    /// What the user had.
    found: String,
    /// What we have put in its place.
    ours: String,
}

pub fn file(place: &Place) -> PathBuf {
    place.state("banners.json")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Before {
    /// Whoever has it on already keeps it as it is.
    Quiet,
    NotQuiet,
}

/// Until Windows has it. Just after its service broke it named a strength that nobody had chosen,
/// so what it says in the same moment is nobody's choice either.
fn put(switch: &impl Switch, profile: &str) -> Result<(), String> {
    for _ in 0..3 {
        switch.set(profile)?;
        if switch.get()? == profile {
            return Ok(());
        }
    }
    Err("Windows did not take it, asked three times".into())
}

/// Whether there was something to mend.
fn mend(switch: &impl Switch) -> Result<bool, String> {
    let broken = !switch.get()?.starts_with(NAMES);
    if broken {
        // We only ever turn it on for somebody who had it off.
        put(switch, NOT_QUIET)?;
    }
    Ok(broken)
}

/// Says yes only when Windows does. The caller sees to the file when it fails.
fn take(switch: &impl Switch, file: &Path) -> Result<Before, String> {
    let found = switch.get()?;
    if found != NOT_QUIET {
        return Ok(Before::Quiet);
    }
    let ours = ALARMS_ONLY.to_owned();
    save(&Taken { found, ours }, file)?;
    put(switch, ALARMS_ONLY)?;
    Ok(Before::NotQuiet)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// It wasn't changed.
    WasNotOurs,
    AsItWas,
    /// What Windows reports differs from what we set. We don't know why.
    Changed {
        ours: &'static str,
        now: &'static str,
    },
}

#[derive(Clone, Copy)]
pub enum When {
    Stopping,
    Recovering,
}

fn give(switch: &impl Switch, file: &Path, when: When) -> Result<Back, String> {
    let Some(taken) = read::<Taken>(file)? else {
        return Ok(Back::WasNotOurs);
    };
    let now = switch.get()?;
    // After a restart Windows can report PriorityOnly while it still stores AlarmsOnly.
    // Only recovery of our exact change gets this exception.
    let after_crash = matches!(when, When::Recovering)
        && taken.found == NOT_QUIET
        && taken.ours == ALARMS_ONLY
        && now == PRIORITY_ONLY;
    let back = if now == taken.ours || after_crash || !now.starts_with(NAMES) {
        put(switch, &taken.found)?;
        Back::AsItWas
    } else {
        Back::Changed {
            ours: kind(&taken.ours),
            now: kind(&now),
        }
    };
    fs::remove_file(file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(back)
}

/// Has us look at the next sign-in, should nobody have put it back by then.
pub fn leave_word(app: &Path) -> Result<(), String> {
    registry::set(RUN_ONCE, VALUE, &crate::taskbar::put_back_line(app))
}

/// As long as Windows hasn't done it, the file and the `RunOnce` value stay for whoever tries next.
pub fn give_back(file: &Path, log: &Log, when: When) -> Result<Back, String> {
    let back = give(&DoNotDisturb, file, when)?;
    registry::remove(RUN_ONCE, VALUE);
    if let Back::Changed { ours, now } = back {
        log.say(format!(
            "Windows' Do Not Disturb stays at {now}. We had set {ours}"
        ));
    }
    Ok(back)
}

/// What the keeper does about them while a session lasts.
pub struct Banners {
    file: PathBuf,
    app: PathBuf,
    log: Log,
    /// Not any more once the user has had a say in it, or Windows has refused.
    wanted: bool,
    /// Whether the shell has said that it shows what comes.
    cards: bool,
    /// Whether what Windows has was looked at, once in a session.
    mended: bool,
    /// Why they are still there, as the log has it last.
    waits: Option<&'static str>,
}

impl Banners {
    pub fn new(place: &Place, settings: &Settings, log: &Log) -> Self {
        Self {
            file: file(place),
            app: place.app.clone(),
            log: log.clone(),
            wanted: settings.banners == Theirs::Hide,
            cards: false,
            mended: false,
            waits: None,
        }
    }

    /// The shell has said that it shows what comes. One that came with the banners gone and no card
    /// yet would be seen by nobody.
    pub fn shell_is_ready(&mut self) {
        self.cards = true;
        self.look();
    }

    /// With our shell there. Now and then, as the user may no longer let programs read notifications.
    /// Once they may again, the shell says anew that it is ready.
    pub fn look(&mut self) {
        if !self.mended {
            self.mended = true;
            self.mend();
        }
        if !self.wanted {
            return;
        }
        match (cards_come(), self.file.exists()) {
            (true, false) if self.cards => {
                self.waits = None;
                self.hide();
            }
            (true, false) => {
                self.wait("the bar and menu have not said yet that they show what comes");
            }
            (false, true) => self.show("no program may read them any more"),
            (false, false) => self.wait("Windows lets no program read notifications"),
            (true, true) => {}
        }
    }

    /// Also for whoever has the banners left alone now: an earlier session may have hidden them.
    fn mend(&self) {
        match mend(&DoNotDisturb) {
            Ok(false) => {}
            Ok(true) => self.log.say(
                "Windows' Do Not Disturb had something that is no setting of it, left by an earlier start, and is off again",
            ),
            Err(why) => self
                .log
                .say(format!("Windows' Do Not Disturb could not be looked at: {why}")),
        }
    }

    /// `winmakase status` sends people to the log for the reason, so it is there, once.
    fn wait(&mut self, why: &'static str) {
        if self.waits.replace(why) != Some(why) {
            self.log
                .say(format!("Windows' notification banners stay for now: {why}"));
        }
    }

    fn hide(&mut self) {
        let taken = leave_word(&self.app).and_then(|()| take(&DoNotDisturb, &self.file));
        match taken {
            Ok(Before::NotQuiet) => self.log.say(
                "Windows' notification banners stay away, by its Do Not Disturb, and Omarchy's cards show what comes",
            ),
            Ok(Before::Quiet) => {
                let _ = give_back(&self.file, &self.log, When::Stopping);
                self.wanted = false;
                self.log
                    .say("Windows' Do Not Disturb is on already, so it stays as it is");
            }
            Err(why) => {
                self.log
                    .say(format!("Windows' notification banners stay: {why}"));
                self.show("it was not sure");
                self.wanted = false;
            }
        }
    }

    /// With our shell gone there is no card, so Windows shows them again.
    pub fn show(&mut self, because: &str) {
        self.cards = false;
        match give_back(&self.file, &self.log, When::Stopping) {
            Ok(Back::WasNotOurs) => {}
            Ok(Back::AsItWas) => self.log.say(format!(
                "Windows shows its notification banners again: {because}"
            )),
            Ok(Back::Changed { .. }) => self.wanted = false,
            Err(why) => self.log.say(format!(
                "Windows may still be in Do Not Disturb, although {because}: {why}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use When::{Recovering, Stopping};

    const RUBBISH: &str = "\u{56d}\u{c5b9}\u{e0d0}\u{12d4}\u{5}";

    struct Fake {
        on: RefCell<String>,
        /// Says yes to everything and does nothing.
        deaf: Cell<bool>,
        /// What the next writes leave there instead.
        spoils: RefCell<Vec<&'static str>>,
    }

    impl Fake {
        fn new(on: &str) -> Self {
            Self {
                on: RefCell::new(on.into()),
                deaf: Cell::new(false),
                spoils: RefCell::new(Vec::new()),
            }
        }
    }

    impl Switch for Fake {
        fn get(&self) -> Result<String, String> {
            Ok(self.on.borrow().clone())
        }

        fn set(&self, profile: &str) -> Result<(), String> {
            if let Some(spoilt) = self.spoils.borrow_mut().pop() {
                *self.on.borrow_mut() = spoilt.into();
            } else if !self.deaf.get() {
                *self.on.borrow_mut() = profile.into();
            }
            Ok(())
        }
    }

    fn fresh(name: &str) -> PathBuf {
        let file = std::env::temp_dir().join(format!("{name}-{}.json", std::process::id()));
        let _ = fs::remove_file(&file);
        file
    }

    #[test]
    fn do_not_disturb_goes_back_but_never_over_what_the_user_chose() {
        let file = fresh("winmakase-banners");
        let switch = Fake::new(NOT_QUIET);
        assert_eq!(take(&switch, &file), Ok(Before::NotQuiet));
        assert_eq!(switch.get().unwrap(), ALARMS_ONLY);
        assert_eq!(give(&switch, &file, Stopping), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
        assert_eq!(give(&switch, &file, Stopping), Ok(Back::WasNotOurs));

        take(&switch, &file).unwrap();
        switch.set(PRIORITY_ONLY).unwrap();
        assert_eq!(
            give(&switch, &file, Stopping),
            Ok(Back::Changed {
                ours: "AlarmsOnly",
                now: "PriorityOnly",
            })
        );
        assert_eq!(switch.get().unwrap(), PRIORITY_ONLY);

        // On before us. Nothing is written down, so nothing turns it off later.
        assert_eq!(take(&switch, &file), Ok(Before::Quiet));
        assert_eq!(give(&switch, &file, Recovering), Ok(Back::WasNotOurs));
        assert_eq!(switch.get().unwrap(), PRIORITY_ONLY);
    }

    #[test]
    fn recovery_restores_banners_before_a_new_session_can_hide_them() {
        let file = fresh("winmakase-banners-recovery");
        let switch = Fake::new(NOT_QUIET);
        take(&switch, &file).unwrap();
        switch.set(PRIORITY_ONLY).unwrap();
        assert_eq!(give(&switch, &file, Recovering), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
        assert!(!file.exists());
        assert_eq!(take(&switch, &file), Ok(Before::NotQuiet));
        assert_eq!(give(&switch, &file, Stopping), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
    }

    #[test]
    fn recovery_keeps_the_record_until_windows_confirms_the_restore() {
        let file = fresh("winmakase-banners-retry");
        let switch = Fake::new(NOT_QUIET);
        take(&switch, &file).unwrap();
        switch.set(PRIORITY_ONLY).unwrap();
        switch.deaf.set(true);
        assert!(give(&switch, &file, Recovering).is_err());
        assert!(file.exists());
        switch.deaf.set(false);
        assert_eq!(give(&switch, &file, Recovering), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
    }

    #[test]
    fn recovery_leaves_other_profiles_and_other_records_alone() {
        let file = fresh("winmakase-banners-other");
        let other = "Microsoft.QuietHoursProfile.Other";
        for (found, ours, now) in [
            (PRIORITY_ONLY, ALARMS_ONLY, PRIORITY_ONLY),
            (NOT_QUIET, other, PRIORITY_ONLY),
            (NOT_QUIET, ALARMS_ONLY, other),
        ] {
            let switch = Fake::new(now);
            save(&serde_json::json!({ "found": found, "ours": ours }), &file).unwrap();
            assert!(matches!(
                give(&switch, &file, Recovering),
                Ok(Back::Changed { .. })
            ));
            assert_eq!(switch.get().unwrap(), now);
        }
    }

    #[test]
    fn one_that_windows_did_not_put_back_is_tried_again() {
        let file = fresh("winmakase-banners-deaf");
        let switch = Fake::new(NOT_QUIET);
        take(&switch, &file).unwrap();
        switch.deaf.set(true);
        assert!(give(&switch, &file, Stopping).is_err());
        switch.deaf.set(false);
        assert_eq!(give(&switch, &file, Stopping), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
    }

    #[test]
    fn rubbish_that_windows_kept_does_not_stay() {
        let file = fresh("winmakase-banners-rubbish");
        let switch = Fake::new(NOT_QUIET);
        switch.spoils.replace(vec![RUBBISH, PRIORITY_ONLY]);
        assert_eq!(take(&switch, &file), Ok(Before::NotQuiet));
        assert_eq!(switch.get().unwrap(), ALARMS_ONLY);
        switch.spoils.replace(vec![PRIORITY_ONLY, RUBBISH]);
        assert_eq!(give(&switch, &file, Stopping), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);

        // Again and again. It stays written down until Windows takes it.
        switch.spoils.replace(vec![RUBBISH; 6]);
        assert!(take(&switch, &file).is_err());
        assert!(give(&switch, &file, Stopping).is_err());
        assert_eq!(give(&switch, &file, Stopping), Ok(Back::AsItWas));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
    }

    #[test]
    fn a_start_mends_rubbish_and_nothing_that_has_a_name() {
        let switch = Fake::new(RUBBISH);
        assert_eq!(mend(&switch), Ok(true));
        assert_eq!(switch.get().unwrap(), NOT_QUIET);
        for named in [NOT_QUIET, PRIORITY_ONLY, ALARMS_ONLY] {
            let switch = Fake::new(named);
            assert_eq!(mend(&switch), Ok(false));
            assert_eq!(switch.get().unwrap(), named);
        }
    }
}
