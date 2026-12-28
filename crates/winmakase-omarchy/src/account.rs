//! Whose rights this program runs with, and whose a pipe is.

use std::fs;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION,
    TOKEN_ELEVATION_TYPE, TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TOKEN_USER, TokenElevationType,
    TokenElevationTypeFull, TokenUser, WinBuiltinAdministratorsSid,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// What Windows says of the account and the rights that this program runs with. Some of it
/// points into the buffer, which therefore has to stay where it is.
fn of_token(what: TOKEN_INFORMATION_CLASS, buffer: &mut [u64; 32]) -> io::Result<()> {
    // SAFETY: the buffer's size is passed on, and the token is closed.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut size = 0;
        let read = GetTokenInformation(
            token,
            what,
            buffer.as_mut_ptr().cast(),
            size_of_val(buffer) as u32,
            &mut size,
        );
        let failed = io::Error::last_os_error();
        CloseHandle(token);
        if read == 0 {
            return Err(failed);
        }
    }
    Ok(())
}

/// Whether this program has an administrator's rights that the session doesn't have, as in
/// a terminal that was opened as administrator. An account that always has them is no such
/// case.
pub fn is_raised() -> bool {
    let mut kind = [0; 32];
    of_token(TokenElevationType, &mut kind).is_ok()
        && kind[0] as TOKEN_ELEVATION_TYPE == TokenElevationTypeFull
}

/// Whether this account has made what is open here, as an administrator too: what such a
/// program makes belongs to all of them.
pub fn is_ours(open: &fs::File) -> io::Result<bool> {
    let mut this = [0; 32];
    of_token(TokenUser, &mut this)?;
    let (mut owner, mut found) = (null_mut(), null_mut());
    // SAFETY: the file is open, the buffer is aligned for a TOKEN_USER and has one with its
    // account, and what Windows allocates is freed after its use.
    unsafe {
        let error = GetSecurityInfo(
            open.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut found,
        );
        if error != 0 {
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        let user = &*this.as_ptr().cast::<TOKEN_USER>();
        let ours = EqualSid(owner, user.User.Sid) != 0
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0;
        LocalFree(found);
        Ok(ours)
    }
}
