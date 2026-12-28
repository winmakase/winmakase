// To add at the end of the rig's guest/screens.rs. A program with the C runtime inside asks for no vcruntime140.dll, so
// winmakase-hypr and winmakase-session would no longer load this library. Both ask for wtsapi32.dll, and for these two
// functions of it only. So the same file goes beside them a second time, as wtsapi32.dll. The shell keeps the old way.
unsafe extern "system" { fn LoadLibraryExA(name: *const u8, none: Handle, how: u32) -> Handle; }
fn real_wts(name: &std::ffi::CStr) -> Handle {
    const SYSTEM32: u32 = 0x800;
    // Windows takes a loaded library of that name for the one asked for, unless the whole path is given.
    unsafe { GetProcAddress(LoadLibraryExA(c"C:\\Windows\\System32\\wtsapi32.dll".as_ptr().cast(), null_mut(), SYSTEM32), name.as_ptr().cast()) }
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn WTSFreeMemory(memory: Handle) {
    let real: Option<unsafe extern "system" fn(Handle)> = unsafe { std::mem::transmute(real_wts(c"WTSFreeMemory")) };
    if let Some(f) = real { unsafe { f(memory) } }
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn WTSQuerySessionInformationW(server: Handle, session: u32, what: i32, out: *mut *mut u16, bytes: *mut u32) -> i32 {
    let real: Option<unsafe extern "system" fn(Handle, u32, i32, *mut *mut u16, *mut u32) -> i32> = unsafe { std::mem::transmute(real_wts(c"WTSQuerySessionInformationW")) };
    real.map_or(0, |f| unsafe { f(server, session, what, out, bytes) })
}
