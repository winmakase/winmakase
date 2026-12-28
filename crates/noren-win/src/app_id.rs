//! Which app a window is of, by the mark that the taskbar goes by. The mark lies with the window, so
//! no program is opened for it and none is asked. Here for the Store's apps: their windows are drawn
//! by a program of Windows', the same for all of them.

use crate::sys::{Hwnd, raw};
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::PROPERTYKEY;
use windows_sys::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows_sys::Win32::System::Variant::VT_LPWSTR;
use windows_sys::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreForWindow;
use windows_sys::core::{GUID, HRESULT};

/// The class for Windows of a window that is drawn round a Store app.
pub(crate) const FRAME: &str = "ApplicationFrameWindow";

/// IPropertyStore.
const STORE: GUID = GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);
/// PKEY_AppUserModel_ID.
const APP_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

type Get = unsafe extern "system" fn(*mut c_void, *const PROPERTYKEY, *mut PROPVARIANT) -> HRESULT;
type Set =
    unsafe extern "system" fn(*mut c_void, *const PROPERTYKEY, *const PROPVARIANT) -> HRESULT;

/// Its functions, in the order that Windows has them.
#[repr(C)]
struct Functions {
    query: *const c_void,
    add: *const c_void,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    count: *const c_void,
    at: *const c_void,
    get: Get,
    set: Set,
}

struct Marks(*mut *const Functions);

impl Marks {
    fn of(hwnd: Hwnd) -> Option<Self> {
        let mut store: *mut c_void = null_mut();
        // SAFETY: writes one pointer, which is ours to let go of.
        let done = unsafe { SHGetPropertyStoreForWindow(raw(hwnd), &STORE, &mut store) };
        (done >= 0 && !store.is_null()).then_some(Self(store.cast()))
    }

    fn app_id(&self) -> Option<String> {
        let mut value = PROPVARIANT::default();
        // SAFETY: the store is there as long as we are. The text is ours until it is cleared, and
        // ends in a zero.
        unsafe {
            let got = ((**self.0).get)(self.0.cast(), &APP_ID, &mut value);
            let inner = &value.Anonymous.Anonymous;
            let text = (got >= 0 && inner.vt == VT_LPWSTR).then(|| {
                let text = inner.Anonymous.pwszVal;
                let length = (0..).take_while(|at| *text.add(*at) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
            });
            PropVariantClear(&mut value);
            text
        }
    }
}

impl Drop for Marks {
    fn drop(&mut self) {
        // SAFETY: we have had it from Windows, and nobody uses it after this.
        unsafe { ((**self.0).release)(self.0.cast()) };
    }
}

/// The name of the app that this frame is round: `Microsoft.WindowsCalculator`, for
/// `Microsoft.WindowsCalculator_8wekyb3d8bbwe!App`.
pub(crate) fn inside(frame: Hwnd) -> Option<String> {
    let id = Marks::of(frame)?.app_id()?;
    let name = id.split(['_', '!']).next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::with_a_window_that_hangs;

    /// As a program marks its own window.
    fn mark(hwnd: Hwnd, id: &str) {
        let text: Vec<u16> = id.encode_utf16().chain([0]).collect();
        let mut value = PROPVARIANT::default();
        value.Anonymous.Anonymous.vt = VT_LPWSTR;
        value.Anonymous.Anonymous.Anonymous.pwszVal = text.as_ptr().cast_mut();
        let marks = Marks::of(hwnd).unwrap();
        // SAFETY: it copies the text.
        let done = unsafe { ((**marks.0).set)(marks.0.cast(), &APP_ID, &value) };
        assert!(done >= 0, "{done:#x}");
    }

    #[test]
    fn a_store_app_goes_by_its_own_name_and_is_not_waited_for() {
        let gone = with_a_window_that_hangs(|hwnd| {
            assert_eq!(inside(hwnd), None);
            for (id, name) in [
                (
                    "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                    "Microsoft.WindowsCalculator",
                ),
                ("Some.Program", "Some.Program"),
                ("_8wekyb3d8bbwe!App", ""),
            ] {
                mark(hwnd, id);
                assert_eq!(inside(hwnd).unwrap_or_default(), name, "{id}");
            }
        });
        assert_eq!(inside(gone), None);
    }
}
