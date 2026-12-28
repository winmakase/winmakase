//! Windows' keyboard layouts, as Hyprland tells of its own. Choosing them, and the keys
//! that switch, stay Windows'.

use std::ptr::null_mut;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winmakase_hypr_core::layouts::{Layout, Layouts};

/// Windows tells no other program when somebody switches. Asking costs next to nothing.
const ASK: Duration = Duration::from_millis(250);
/// With one layout there is nothing to switch, only one more to be added.
const ASK_ALONE: Duration = Duration::from_secs(2);

/// Pretend ones, by Windows' names for languages.
pub fn of(locales: &[&str], active: usize) -> Layouts {
    let layout = |(handle, locale)| called(handle, locale);
    Layouts {
        all: locales.iter().copied().enumerate().map(layout).collect(),
        active,
    }
}

/// One fact about a locale, in English.
fn about(locale: &str, what: u32) -> String {
    let mut text = [0u16; 128];
    let locale = crate::native::wide(locale);
    // SAFETY: the name ends in a zero, and the buffer goes with its length.
    unsafe { GetLocaleInfoEx(locale.as_ptr(), what, text.as_mut_ptr(), text.len() as i32) };
    crate::native::narrow(&text)
}

fn called(handle: usize, locale: &str) -> Layout {
    let language = about(locale, LOCALE_SENGLISHLANGUAGENAME);
    let country = about(locale, LOCALE_SISO3166CTRYNAME);
    let short = locale.split('-').next().unwrap_or(locale);
    let mut whole = [0u16; 85];
    let wide = crate::native::wide(short);
    // SAFETY: the name ends in a zero, and the buffer goes with its length.
    unsafe { ResolveLocaleName(wide.as_ptr(), whole.as_mut_ptr(), whole.len() as i32) };
    // XKB names a country only when it isn't the language's own.
    let name = match (short, country.as_str()) {
        ("en", "GB") => "English (UK)".to_owned(),
        ("en", _) => format!("{language} ({country})"),
        ("pt", "BR") => "Portuguese (Brazil)".to_owned(),
        ("pt", _) => language,
        _ if crate::native::narrow(&whole) == locale => language,
        _ => {
            let country = about(locale, LOCALE_SENGLISHCOUNTRYNAME);
            format!("{language} ({country})")
        }
    };
    let code = match (short, country.as_str()) {
        ("ar", _) => "ara".to_owned(),
        ("es", "ES") => "es".to_owned(),
        ("es", _) => "latam".to_owned(),
        _ => country.to_lowercase(),
    };
    Layout { handle, code, name }
}

/// The low half of a layout's handle is the language, and the high half the keyboard,
/// unless that is an input method or a variant of the language's own.
fn describe(handle: usize) -> Layout {
    let (language, keyboard) = (handle as u16, (handle >> 16) as u16);
    let own = keyboard == 0 || keyboard >= 0xE000;
    let id = if own { language } else { keyboard };
    let mut locale = [0u16; 85];
    // SAFETY: the buffer goes with its length.
    unsafe { LCIDToLocaleName(id.into(), locale.as_mut_ptr(), locale.len() as i32, 0) };
    called(handle, &crate::native::narrow(&locale))
}

/// The window that gets what is typed: within the one that has the keyboard by Noren's word, the
/// field that does. When that is nobody Noren knows, as with Start, it is Windows' word.
fn typed_into() -> Option<HWND> {
    let window = crate::noren::typing().window as usize as HWND;
    // SAFETY: the structure says its own size, and Windows fills it in. A stale window makes the
    // thread 0, which is the one in front.
    unsafe {
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = size_of::<GUITHREADINFO>() as u32;
        GetGUIThreadInfo(GetWindowThreadProcessId(window, null_mut()), &mut info);
        let focus = [info.hwndFocus, window, GetForegroundWindow()];
        focus.into_iter().find(|window| !window.is_null())
    }
}

/// None when nothing in front types with any of them, as for a moment between two windows.
pub fn look() -> Option<Layouts> {
    let mut handles = [null_mut(); 64];
    // SAFETY: the buffer goes with its length; a stale window makes the thread 0.
    let (count, active) = unsafe {
        let count = GetKeyboardLayoutList(handles.len() as i32, handles.as_mut_ptr());
        let thread = GetWindowThreadProcessId(typed_into()?, null_mut());
        (count.max(0) as usize, GetKeyboardLayout(thread))
    };
    let handles = &handles[..count];
    let active = handles.iter().position(|handle| *handle == active)?;
    let all = handles.iter().map(|handle| describe(*handle as usize));
    let all = all.collect();
    Some(Layouts { all, active })
}

/// Reports them at first and whenever they change, on a thread of its own.
pub fn watch(send: impl Fn(Layouts) + Send + 'static) {
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            if let Some(now) = look()
                && last.as_ref() != Some(&now)
            {
                send(now.clone());
                last = Some(now);
            }
            let alone = last.as_ref().is_none_or(|layouts| layouts.all.len() < 2);
            std::thread::sleep(if alone { ASK_ALONE } else { ASK });
        }
    });
}

/// Asks the window that is typed into to change, as Windows does for its own keys.
pub fn switch_to(layout: &Layout) -> Result<(), String> {
    let window = typed_into().ok_or("no window has the keyboard")?;
    // SAFETY: the message carries a number and no pointer.
    let asked =
        unsafe { PostMessageW(window, WM_INPUTLANGCHANGEREQUEST, 0, layout.handle as isize) != 0 };
    asked
        .then_some(())
        .ok_or_else(|| std::io::Error::last_os_error().to_string())
}
