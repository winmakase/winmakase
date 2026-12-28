//! The keyboard's layouts, where Omarchy asks one of Linux' programs about them. Which the
//! user has, what they are called and how one is switched the stand-in for Hyprland knows.

use std::collections::BTreeMap;
use std::ptr::null;

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::Globalization::*;
use windows_sys::core::{BOOL, PCWSTR};

use crate::{Outcome, ipc, out};

/// Every name that a layout can have by XKB's rules, with its layout and its language. XKB
/// brings a list of its own, and here Windows' languages and countries are one.
fn known() -> BTreeMap<String, (String, String)> {
    unsafe extern "system" fn note(name: PCWSTR, _: u32, all: LPARAM) -> BOOL {
        // SAFETY: Windows' name ends in a zero, and `all` is the list below, which waits.
        unsafe {
            let length = (0..).take_while(|at| *name.add(*at) != 0).count();
            let all = &mut *(all as *mut Vec<Vec<u16>>);
            all.push(std::slice::from_raw_parts(name, length + 1).to_vec());
        }
        1
    }
    let mut locales: Vec<Vec<u16>> = Vec::new();
    // SAFETY: nothing keeps the list's address after the call.
    unsafe {
        EnumSystemLocalesEx(
            Some(note),
            LOCALE_SPECIFICDATA,
            &raw mut locales as LPARAM,
            null(),
        )
    };
    let mut names = BTreeMap::new();
    for locale in &locales {
        let about = |what: u32| {
            let mut text = [0_u16; 128];
            // SAFETY: the name ends in a zero, and the buffer goes with its length.
            unsafe { GetLocaleInfoEx(locale.as_ptr(), what, text.as_mut_ptr(), 128) };
            plain(&text)
        };
        let whole = plain(locale);
        let short = whole.split('-').next().unwrap_or_default().to_owned();
        let language = about(LOCALE_SENGLISHLANGUAGENAME);
        let land = about(LOCALE_SISO3166CTRYNAME);
        let layout = match (short.as_str(), land.as_str()) {
            ("ar", _) => "ara".to_owned(),
            ("es", other) if other != "ES" => "latam".to_owned(),
            _ => land.to_lowercase(),
        };
        let country = match (short.as_str(), land.as_str()) {
            ("en", "GB") => "UK".to_owned(),
            ("en", _) => land,
            _ => about(LOCALE_SENGLISHCOUNTRYNAME),
        };
        let one = (layout, short);
        names.insert(format!("{language} ({country})"), one.clone());
        // Without a country it is the one that Windows takes for the language.
        let bare: Vec<u16> = one.1.encode_utf16().chain([0]).collect();
        let mut own = [0_u16; 85];
        // SAFETY: as above.
        unsafe { ResolveLocaleName(bare.as_ptr(), own.as_mut_ptr(), 85) };
        if plain(&own) == whole {
            names.insert(language, one);
        } else {
            names.entry(language).or_insert(one);
        }
    }
    names
}

fn plain(text: &[u16]) -> String {
    let end = text.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&text[..end.unwrap_or(text.len())])
}

fn list() -> String {
    let one = |(name, (layout, language)): (String, (String, String))| {
        format!(
            "- layout: '{layout}'\n  variant: ''\n  brief: '{language}'\n  description: {name}\n"
        )
    };
    let all: String = known().into_iter().map(one).collect();
    format!("layouts:\n{all}")
}

/// Whether there is such a layout. Several go with commas, and Windows has no variants.
fn there_is(layouts: &str, variants: &str) -> bool {
    let known = known();
    let has = |layout: &str| known.values().any(|(known, _)| known == layout);
    layouts.split(',').all(has) && variants.split(',').all(str::is_empty)
}

/// `xkbcli <list|compile-keymap> [--layout <layout>] [--variant <variant>]`
///
/// The second is asked for its exit code. A keymap in XKB's own language there is none here.
pub fn xkbcli(args: &[String]) -> Outcome {
    let given = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.get(at + 1).map(String::as_str)
    };
    match args.first().map(String::as_str) {
        Some("list") => {
            out::print(list());
            Ok(0)
        }
        Some("compile-keymap") => {
            let layout = given("--layout").unwrap_or("us");
            let variant = given("--variant").unwrap_or_default();
            if there_is(layout, variant) {
                return Ok(0);
            }
            Err(format!("xkbcli: Windows has no layout {layout} {variant}"))
        }
        _ => Err("Usage: xkbcli <list|compile-keymap> [--layout ...] [--variant ...]".into()),
    }
}

/// In the place of Omarchy's `indicator.py`. That follows Fcitx, and without it one thing is
/// left to do: the shell passes on what Super+I asks for. It lasts as long as the shell
/// listens, which would start it again.
pub fn follow(_: &[String]) -> Outcome {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let which = match line.as_str() {
            "cycle" => "next",
            "cycle back" => "prev",
            _ => continue,
        };
        // The one keyboard that the stand-in has, as Windows switches them all together.
        match ipc::hyprland(&format!("switchxkblayout keyboard {which}")) {
            Ok(said) if said.trim() == "ok" => {}
            Ok(said) => out::tell(format!("the layout stays: {said}")),
            Err(error) => out::tell(format!("the layout stays: {error}")),
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Names and briefs out of XKB's own list, read as KeyboardLayoutModel.js reads it.
    #[test]
    fn the_bar_finds_the_language_of_a_layout() {
        let text = list();
        let (mut briefs, mut brief) = (BTreeMap::new(), "");
        for line in text.lines() {
            if line.starts_with("- ") {
                brief = "";
            } else if let Some(said) = line.strip_prefix("  brief: ") {
                brief = said.trim_matches('\'');
            } else if let Some(said) = line.strip_prefix("  description: ") {
                briefs.insert(said, brief);
            }
        }
        for (name, brief) in [
            ("English (US)", "en"),
            ("English (UK)", "en"),
            ("German", "de"),
            ("German (Switzerland)", "de"),
            ("French (Canada)", "fr"),
            ("Portuguese", "pt"),
            ("Portuguese (Brazil)", "pt"),
            ("Swedish", "sv"),
        ] {
            assert_eq!(briefs.get(name), Some(&brief), "{name}");
        }
    }

    #[test]
    fn a_layout_that_windows_has_can_be_chosen() {
        for layout in ["us", "gb", "de", "se", "latam", "ara", "us,de"] {
            assert!(there_is(layout, ""), "{layout}");
        }
        assert!(there_is("us,de", ","));
        assert!(!there_is("nonsense", ""));
        assert!(!there_is("us,nonsense", ""));
        assert!(!there_is("us", "intl"));
    }
}
