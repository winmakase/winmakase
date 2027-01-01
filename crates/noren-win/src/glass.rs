//! How solid a window is, as Omarchy's rules have it.
//!
//! What we make see-through has a property that says so. Windows keeps that with the window, so
//! whoever comes after us when we are killed makes just those solid again.

use crate::sys::{self, Hwnd, raw};
use std::io;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_CLASSDC, CS_OWNDC, GCL_STYLE, GWL_EXSTYLE, GetClassLongPtrW, GetLayeredWindowAttributes,
    GetPropW, GetWindowLongPtrW, IsHungAppWindow, LWA_ALPHA, RemovePropW,
    SetLayeredWindowAttributes, SetPropW, SetWindowLongPtrW, WS_EX_LAYERED,
};
use windows_sys::core::{PCWSTR, w};

const SOLID: u8 = u8::MAX;
/// The keeper looks for it, too, to see that none is left behind.
const PROPERTY: PCWSTR = w!("noren-glass");
// Both marks mean that we changed the alpha. Only the second lets us remove
// the layered style: consoles, for example, can have it before we arrive.
const HAD_LAYER: usize = 1;
const ADDED_LAYER: usize = 2;
/// We end, and every window is to be solid from now on.
static OVER: Mutex<bool> = Mutex::new(false);

type Finished = fn(Hwnd, io::Result<()>);

/// A program can have a layered window of its own or have removed our layer.
pub(crate) fn faded(hwnd: Hwnd) -> bool {
    let w = raw(hwnd);
    let (mut alpha, mut flags) = (SOLID, 0);
    // SAFETY: the handle can have gone, and the two outputs are local.
    unsafe {
        !GetPropW(w, PROPERTY).is_null()
            && GetLayeredWindowAttributes(w, std::ptr::null_mut(), &mut alpha, &mut flags) != 0
            && flags & LWA_ALPHA != 0
            && alpha != SOLID
    }
}

/// Makes a window as solid as asked, 255 being solid. Returns before it is done: Windows waits for
/// the window's own program to take note the first time, and one that is starting up or stuck can
/// be long about it.
pub fn fade(hwnd: Hwnd, alpha: u8, finished: Finished) {
    static QUEUE: OnceLock<Sender<(Hwnd, u8, Finished)>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (send, inbox) = channel::<(_, _, Finished)>();
        std::thread::spawn(move || {
            for (hwnd, alpha, finished) in inbox {
                finished(hwnd, set(hwnd, alpha, &OVER));
            }
        });
        send
    });
    let _ = queue.send((hwnd, alpha, finished));
}

fn set(hwnd: Hwnd, alpha: u8, over: &Mutex<bool>) -> io::Result<()> {
    let window = raw(hwnd);
    // SAFETY: a handle that is no window makes any of these fail and nothing else, and the reads
    // write into live variables.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let layered = style & WS_EX_LAYERED as isize != 0;
        let mark = GetPropW(window, PROPERTY) as usize;
        if alpha == SOLID && mark == 0 {
            return Ok(());
        }
        if !layered && alpha == SOLID {
            // The program has already removed the style.
            RemovePropW(window, PROPERTY);
            return Ok(());
        }
        if layered && mark == 0 {
            // Some programs do their own transparency this way, and ours would break it. One that
            // only says it is solid has none to lose.
            let (mut key, mut now, mut flags) = (0, 0, 0);
            let read = GetLayeredWindowAttributes(window, &mut key, &mut now, &mut flags);
            if read == 0 || flags != LWA_ALPHA || now != SOLID {
                return Err(io::Error::other("it does its own transparency"));
            }
        }
        if !layered {
            let own = GetClassLongPtrW(window, GCL_STYLE) as u32 & (CS_OWNDC | CS_CLASSDC);
            if own != 0 {
                return Err(io::Error::other("Windows cannot see through how it draws"));
            }
            if IsHungAppWindow(window) != 0 {
                return Err(io::Error::other("its program does not answer"));
            }
        }
        // First, as we may be killed right after. Until it has been told how solid it is, a
        // window with this style is not drawn at all.
        let ownership = if !layered || mark == ADDED_LAYER {
            ADDED_LAYER
        } else {
            HAD_LAYER
        };
        if SetPropW(window, PROPERTY, ownership as _) == 0 {
            return Err(io::Error::last_os_error());
        }
        if !layered {
            SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_LAYERED as isize);
        }
        let over = over.lock().unwrap_or_else(|broken| broken.into_inner());
        let alpha = if *over { SOLID } else { alpha };
        let done = match SetLayeredWindowAttributes(window, 0, alpha, LWA_ALPHA) {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        };
        if done.is_err() || alpha == SOLID {
            RemovePropW(window, PROPERTY);
        }
        // Changing styles may wait for the window. Never hold up the way
        // out behind it. Preserve any other style changes since the fade.
        drop(over);
        if ownership == ADDED_LAYER && (alpha == SOLID || done.is_err()) {
            let current = GetWindowLongPtrW(window, GWL_EXSTYLE);
            if current & WS_EX_LAYERED as isize != 0 {
                SetWindowLongPtrW(window, GWL_EXSTYLE, current & !(WS_EX_LAYERED as isize));
            }
        }
        done
    }
}

/// Makes every window solid that one of us has made see-through, and says how many. Asks nothing
/// of their programs, so a stuck one holds up nobody.
pub fn all_solid() -> usize {
    solid(sys::stack())
}

/// The same for good, as we end.
pub fn no_more() {
    *OVER.lock().unwrap_or_else(|broken| broken.into_inner()) = true;
    all_solid();
}

fn solid(windows: Vec<Hwnd>) -> usize {
    let ours = |hwnd: &Hwnd| {
        let window = raw(*hwnd);
        // SAFETY: as above.
        unsafe {
            let ours = !GetPropW(window, PROPERTY).is_null();
            if ours {
                // Fails on one whose program was stuck until we died, which is solid as it is.
                SetLayeredWindowAttributes(window, 0, SOLID, LWA_ALPHA);
                RemovePropW(window, PROPERTY);
            }
            ours
        }
    };
    windows.into_iter().filter(ours).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WS_OVERLAPPEDWINDOW,
    };

    /// None when it is not of the kind that can be seen through.
    fn alpha(hwnd: Hwnd) -> Option<u8> {
        let (mut key, mut now, mut flags) = (0, 0, 0);
        // SAFETY: writes into live variables.
        let read = unsafe { GetLayeredWindowAttributes(raw(hwnd), &mut key, &mut now, &mut flags) };
        (read != 0).then_some(now)
    }

    /// Whoever comes after us has nothing but the windows themselves.
    #[test]
    fn what_we_made_see_through_is_solid_after_us_and_nothing_else_is_touched() {
        let window = || {
            let (class, none) = (w!("Static"), null_mut());
            let frame = WS_OVERLAPPEDWINDOW;
            // SAFETY: a hidden window of this thread, of a class that Windows has.
            unsafe {
                CreateWindowExW(
                    0,
                    class,
                    null(),
                    frame,
                    0,
                    0,
                    9,
                    9,
                    none,
                    none,
                    none,
                    null(),
                ) as Hwnd
            }
        };
        let [ours, its_own, plain] = [window(), window(), window()];
        // SAFETY: the window is ours.
        unsafe {
            SetWindowLongPtrW(raw(its_own), GWL_EXSTYLE, WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(raw(its_own), 0, 100, LWA_ALPHA);
        }
        let all = || vec![ours, its_own, plain];
        let (goes_on, over) = (Mutex::new(false), Mutex::new(true));
        // An opaque rule gives an ordinary window back its original drawing
        // style. A console that was already layered must keep its own.
        let layered =
            |hwnd| unsafe { GetWindowLongPtrW(raw(hwnd), GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0 };
        unsafe {
            SetWindowLongPtrW(raw(plain), GWL_EXSTYLE, WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(raw(plain), 0, SOLID, LWA_ALPHA);
        }
        for hwnd in [ours, plain] {
            for alpha in [251, 245, SOLID] {
                set(hwnd, alpha, &goes_on).unwrap();
            }
        }
        assert!(!layered(ours));
        assert!(layered(plain));
        assert_eq!(alpha(plain), Some(SOLID));
        set(plain, 245, &goes_on).unwrap();
        // The program removes its layer before the next rule takes effect.
        unsafe { SetWindowLongPtrW(raw(plain), GWL_EXSTYLE, 0) };
        set(plain, SOLID, &goes_on).unwrap();
        assert_eq!(solid(all()), 0);
        for _ in 0..2 {
            set(ours, 153, &goes_on).unwrap();
            assert!(set(its_own, 153, &goes_on).is_err());
            set(plain, SOLID, &goes_on).unwrap();
            assert_eq!(
                [ours, its_own, plain].map(alpha),
                [Some(153), Some(100), None]
            );
            // One of us was killed.
            assert_eq!(solid(all()), 1);
            assert_eq!(
                [ours, its_own, plain].map(alpha),
                [Some(SOLID), Some(100), None]
            );
            assert_eq!(solid(all()), 0);
        }
        // One of us died while the window's program was stuck.
        // SAFETY: the window is ours.
        unsafe { SetPropW(raw(plain), PROPERTY, 1 as _) };
        assert_eq!([solid(all()), solid(all())], [1, 0]);
        // Its turn comes when we have ended.
        set(plain, 153, &over).unwrap();
        assert!(!layered(plain));
        assert_eq!(solid(all()), 0);
        for hwnd in all() {
            // SAFETY: the window is ours.
            unsafe { DestroyWindow(raw(hwnd)) };
        }
    }
}
