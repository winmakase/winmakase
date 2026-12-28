//! Windows' power modes, by the names they have in Omarchy.
//!
//! Windows keeps one for the mains and one for the battery, goes from one to the other
//! itself when the plug moves, and shows the same two in its settings. So nothing is kept
//! here, and nobody's choice in Windows' settings is overruled.

use windows::core::GUID;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex};
use windows_sys::Win32::System::SystemServices::{GUID_POWERSCHEME_PERSONALITY, NO_SUBGROUP_GUID};
use windows_sys::{s, w};

/// In the order of Omarchy's panel. The numbers are on Microsoft's page about
/// PowerSetUserConfiguredACPowerMode.
const MODES: [(&str, GUID); 3] = [
    (
        "power-saver",
        GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a),
    ),
    ("balanced", GUID::zeroed()),
    (
        "performance",
        GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238),
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Mains,
    Battery,
}

type Get = unsafe extern "system" fn(*mut GUID) -> u32;
type Set = unsafe extern "system" fn(*const GUID) -> u32;

/// One of Windows' functions. They came with Windows 11, and a program that asks for one by
/// name in the usual way doesn't start at all where it is missing.
fn function(name: *const u8) -> Option<unsafe extern "system" fn() -> isize> {
    // SAFETY: both names end in a zero, and the library stays loaded.
    unsafe {
        let library = LoadLibraryExW(
            w!("powrprof.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if library.is_null() {
            return None;
        }
        GetProcAddress(library, name)
    }
}

/// Whether the power plan in use is of the balanced kind, whatever its name. Under any
/// other Windows takes a mode, says that all is well and then applies none.
fn plan_has_modes() -> bool {
    const BALANCED: u32 = 2;
    let mut plan = std::ptr::null_mut();
    let mut kind = 0;
    // SAFETY: the pointers are live, and Windows' copy of the plan's number is given back.
    unsafe {
        if PowerGetActiveScheme(std::ptr::null_mut(), &mut plan) != 0 {
            return false;
        }
        let read = PowerReadACValueIndex(
            std::ptr::null_mut(),
            plan,
            &NO_SUBGROUP_GUID,
            &GUID_POWERSCHEME_PERSONALITY,
            &mut kind,
        );
        LocalFree(plan.cast());
        read == 0 && kind == BALANCED
    }
}

/// The mode the user has for this source, or nothing where Windows has no modes.
pub fn chosen(source: Source) -> Option<&'static str> {
    if !plan_has_modes() {
        return None;
    }
    let get = function(match source {
        Source::Mains => s!("PowerGetUserConfiguredACPowerMode"),
        Source::Battery => s!("PowerGetUserConfiguredDCPowerMode"),
    })?;
    // SAFETY: as powrprof.h declares it.
    let get: Get = unsafe { std::mem::transmute(get) };
    let mut mode = GUID::zeroed();
    // SAFETY: the number is ours to write.
    if unsafe { get(&mut mode) } != 0 {
        return None;
    }
    let found = MODES.iter().find(|(_, known)| *known == mode);
    found.map(|(name, _)| *name)
}

/// As if the user had chosen it in Windows' settings.
pub fn choose(source: Source, name: &str) -> Result<(), String> {
    if !plan_has_modes() {
        return Err("Windows has power modes only under a balanced power plan".into());
    }
    let known = MODES.iter().find(|(known, _)| *known == name);
    let set = function(match source {
        Source::Mains => s!("PowerSetUserConfiguredACPowerMode"),
        Source::Battery => s!("PowerSetUserConfiguredDCPowerMode"),
    });
    let (Some((_, mode)), Some(set)) = (known, set) else {
        return Err(format!("Power profile is not available: {name}"));
    };
    // SAFETY: as powrprof.h declares it.
    let set: Set = unsafe { std::mem::transmute(set) };
    // SAFETY: the number outlives the call.
    match unsafe { set(mode) } {
        0 => Ok(()),
        error => Err(format!("Windows didn't take the power mode: error {error}")),
    }
}

/// What `omarchy-powerprofiles-list [--active-state]` prints.
pub fn list(active: Option<&str>, with_state: bool) -> String {
    let Some(active) = active else {
        return String::new();
    };
    let line = |(name, _): &(&str, GUID)| match with_state {
        true => format!("{name}\t{}\n", u8::from(*name == active)),
        false => format!("{name}\n"),
    };
    MODES.iter().map(line).collect()
}

/// What `omarchy-powerprofiles-set [autodetect|ac|battery] [profile]` is to do. Omarchy
/// calls it without a profile whenever the plug moves. Its own script then takes the last
/// one for that source, which Windows has done by itself, or picks one for a user who never
/// did, which is not done here.
pub fn asked(args: &[String], on_battery: bool) -> Result<Option<(Source, &str)>, &'static str> {
    const USAGE: &str = "Usage: omarchy-powerprofiles-set [autodetect|ac|battery] [power-saver|balanced|performance]";
    let word = |at: usize| args.get(at).map_or("", String::as_str);
    let source = match word(0) {
        "" | "autodetect" if on_battery => Source::Battery,
        "" | "autodetect" | "ac" => Source::Mains,
        "battery" => Source::Battery,
        _ => return Err(USAGE),
    };
    if args.len() > 2 {
        return Err(USAGE);
    }
    Ok(Some(word(1))
        .filter(|name| !name.is_empty())
        .map(|name| (source, name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_gets_the_three_in_its_order() {
        // As Omarchy's script prints them from powerprofilesctl's list, turned around.
        let said = list(Some("balanced"), true);
        assert_eq!(said, "power-saver\t0\nbalanced\t1\nperformance\t0\n");
        assert_eq!(list(None, true), "");
    }

    #[test]
    fn the_plug_alone_changes_no_mode() {
        let words = |words: &[&str]| {
            words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>()
        };
        for source in ["ac", "battery", "autodetect"] {
            assert_eq!(asked(&words(&[source]), true), Ok(None));
        }
        assert_eq!(asked(&[], false), Ok(None));
        let menu = words(&["autodetect", "performance"]);
        assert_eq!(
            asked(&menu, true),
            Ok(Some((Source::Battery, "performance")))
        );
        assert_eq!(
            asked(&menu, false),
            Ok(Some((Source::Mains, "performance")))
        );
        assert!(asked(&words(&["usb"]), false).is_err());
    }
}
