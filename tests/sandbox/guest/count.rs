//! Says how many monitors Windows tells it of. Built twice: with the C runtime inside, and asking for vcruntime140.dll.
use std::ffi::c_void;
use std::ptr::null_mut;
type Handle = *mut c_void;
#[link(name = "user32")]
unsafe extern "system" { fn EnumDisplayMonitors(dc: Handle, clip: Handle, each: extern "system" fn(Handle, Handle, Handle, *mut u32) -> i32, data: *mut u32) -> i32; }
#[link(name = "wtsapi32")]
unsafe extern "system" { fn WTSQuerySessionInformationW(server: Handle, session: u32, what: i32, out: *mut *mut u16, bytes: *mut u32) -> i32; fn WTSFreeMemory(memory: Handle); }
extern "system" fn each(_: Handle, _: Handle, _: Handle, n: *mut u32) -> i32 { unsafe { *n += 1 }; 1 }
fn main() {
    let (mut n, mut state, mut bytes) = (0, null_mut(), 0);
    let asked = unsafe {
        EnumDisplayMonitors(null_mut(), null_mut(), each, &mut n);
        let asked = WTSQuerySessionInformationW(null_mut(), u32::MAX, 8, &mut state, &mut bytes); // this session, whether it is connected
        WTSFreeMemory(state.cast()); asked
    };
    println!("{n} monitors, the real wtsapi32 answers {}", asked != 0 && bytes == 4);
}
