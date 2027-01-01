//! Who may read what a session keeps.
//!
//! Omarchy makes its private files private with `umask` and `chmod`. In the session's bash
//! both do nothing, because its folders are mounted without rights of their own: every file
//! takes those of its folder. So the folder itself has to be private.

use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_ALL, GENERIC_READ, GENERIC_WRITE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACL, ACL_REVISION, DACL_SECURITY_INFORMATION, GetAce, GetFileSecurityW,
    GetKernelObjectSecurity, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner,
    GetTokenInformation, InitializeAcl, LookupAccountSidW, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER, TokenUser, UNPROTECTED_DACL_SECURITY_INFORMATION,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, DELETE, FILE_APPEND_DATA, FILE_DELETE_CHILD, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_DATA, FILE_WRITE_DATA, READ_CONTROL, WRITE_DAC,
    WRITE_OWNER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::links;
use crate::wide;

/// Windows itself and its installer, this PC's administrators, and the two that stand for a
/// file's owner.
const FINE: [&str; 5] = [
    "S-1-5-18",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
    "S-1-5-32-544",
    "S-1-3-0",
    "S-1-3-4",
];
const EVERYONE: &str = "S-1-1-0";

/// Rights that let somebody change a file, or give themselves the right to.
pub const CHANGE: u32 = FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | FILE_DELETE_CHILD
    | DELETE
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_WRITE
    | GENERIC_ALL;
pub const READ: u32 = FILE_READ_DATA | GENERIC_READ | GENERIC_ALL;

fn error(code: u32) -> io::Error {
    io::Error::from_raw_os_error(code as i32)
}

/// Something Windows gave us, to be given back.
pub(crate) struct Lent(pub(crate) *mut std::ffi::c_void);

impl Drop for Lent {
    fn drop(&mut self) {
        // SAFETY: it came from a call whose result LocalFree takes.
        unsafe { LocalFree(self.0) };
    }
}

fn text(sid: PSID) -> Option<String> {
    let mut text = null_mut();
    // SAFETY: Windows checks the SID, and the text it gives ends in a zero.
    unsafe {
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return None;
        }
        let _lent = Lent(text.cast());
        let length = (0..).take_while(|at| *text.add(*at) != 0).count();
        String::from_utf16(std::slice::from_raw_parts(text, length)).ok()
    }
}

/// The user's own SID.
pub fn me() -> io::Result<String> {
    let mut token = null_mut();
    let mut buffer = [0u64; 32];
    let mut used = 0;
    // SAFETY: the buffer is aligned for a TOKEN_USER and longer than the longest, and the
    // token is closed once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let size = size_of_val(&buffer) as u32;
        let to = buffer.as_mut_ptr().cast();
        let got = GetTokenInformation(token, TokenUser, to, size, &mut used);
        let failed = io::Error::last_os_error();
        CloseHandle(token);
        if got == 0 {
            return Err(failed);
        }
        text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
    .ok_or_else(|| io::Error::other("this user has no SID"))
}

/// Full control for the user, Windows and administrators, and nothing from the folder above.
fn ours() -> io::Result<Lent> {
    let me = me()?;
    from_words(&format!(
        "D:PAI(A;OICI;FA;;;{me})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"
    ))
}

/// A security descriptor, as Windows writes one down.
pub(crate) fn from_words(words: &str) -> io::Result<Lent> {
    let mut rights: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: the text ends in a zero.
    let made = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(words).as_ptr(),
            SDDL_REVISION_1,
            &mut rights,
            null_mut(),
        )
    };
    if made == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Lent(rights))
}

/// A new folder that is private from its first moment.
fn create(folder: &Path) -> io::Result<()> {
    if let Some(above) = folder.parent() {
        std::fs::create_dir_all(above)?;
    }
    let rights = ours()?;
    let with = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: rights.0,
        bInheritHandle: 0,
    };
    // SAFETY: the name ends in a zero, and the rights outlive the call.
    if unsafe { CreateDirectoryW(wide(folder).as_ptr(), &with) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The rights of every path in turn. Nearly all have the same, so the last answer is kept.
struct Look {
    me: String,
    /// The rights that count.
    these: u32,
    last: Option<(Vec<u8>, String, Vec<String>)>,
    /// Aligned as a security descriptor has to be.
    buffer: Vec<u64>,
}

impl Look {
    fn new(these: u32) -> io::Result<Self> {
        Ok(Self {
            me: me()?,
            these,
            last: None,
            buffer: vec![0; 128],
        })
    }

    /// The SIDs of the others that have one of them, and of an owner who is somebody else:
    /// whoever owns a file can always give themselves the rest. Of a link its own, not those of
    /// what it leads to.
    fn strangers(&mut self, path: &Path, kind: Kind) -> io::Result<&[String]> {
        let link = if kind == Kind::Link {
            let mut open = std::fs::OpenOptions::new();
            open.access_mode(READ_CONTROL)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
            Some(open.open(path)?)
        } else {
            None
        };
        let path = wide(path);
        // SAFETY: the name ends in a zero, the buffer is aligned and as long as it says, and
        // the list lies in it and is as long as it says.
        unsafe {
            loop {
                let (size, mut needed) = ((self.buffer.len() * 8) as u32, 0);
                let to = self.buffer.as_mut_ptr().cast();
                let what = DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION;
                let read = match &link {
                    Some(link) => {
                        let link = link.as_raw_handle();
                        GetKernelObjectSecurity(link, what, to, size, &mut needed)
                    }
                    None => GetFileSecurityW(path.as_ptr(), what, to, size, &mut needed),
                };
                if read != 0 {
                    break;
                }
                let failed = io::Error::last_os_error();
                if needed <= size {
                    return Err(failed);
                }
                self.buffer.resize(needed.div_ceil(8) as usize, 0);
            }
            let (mut there, mut list, mut usual) = (0, null_mut(), 0);
            let rights = self.buffer.as_mut_ptr().cast();
            GetSecurityDescriptorDacl(rights, &mut there, &mut list, &mut usual);
            let mut owner = null_mut();
            GetSecurityDescriptorOwner(rights, &mut owner, &mut usual);
            let owner = if owner.is_null() { None } else { text(owner) };
            let owner = owner.unwrap_or_default();
            let bytes = if list.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(list.cast::<u8>(), usize::from((*list).AclSize))
            };
            let same = |(last, who, _): &(Vec<u8>, String, _)| last == bytes && *who == owner;
            if !self.last.as_ref().is_some_and(same) {
                let mut found = self.in_list(list);
                // A drive that keeps no rights has no owners either.
                if !owner.is_empty() && self.is_strange(&owner) && !found.contains(&owner) {
                    found.push(owner.clone());
                }
                self.last = Some((bytes.to_vec(), owner, found));
            }
        }
        Ok(self.last.as_ref().map_or(&[], |(_, _, found)| found))
    }

    /// Whose it is that was looked at last, if it is somebody else's.
    fn owner(&self) -> Option<String> {
        let (_, owner, _) = self.last.as_ref()?;
        (!owner.is_empty() && self.is_strange(owner)).then(|| name(owner))
    }

    fn is_strange(&self, sid: &str) -> bool {
        sid != self.me && !FINE.contains(&sid)
    }

    /// # Safety
    /// The list is null or a whole one.
    unsafe fn in_list(&self, list: *const ACL) -> Vec<String> {
        // No list at all, as on a drive that keeps none, means everybody.
        if list.is_null() {
            return vec![EVERYONE.into()];
        }
        let mut found = Vec::new();
        // SAFETY: every kind of entry begins with the header, and only the kind that has a
        // mask and a SID is read as that.
        unsafe {
            for at in 0..u32::from((*list).AceCount) {
                let mut entry = null_mut();
                if GetAce(list, at, &mut entry) == 0 {
                    continue;
                }
                let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
                const ALLOWED: u8 = 0;
                if (*entry).Header.AceType != ALLOWED || (*entry).Mask & self.these == 0 {
                    continue;
                }
                let sid = text((&raw mut (*entry).SidStart).cast()).unwrap_or_default();
                if self.is_strange(&sid) && !found.contains(&sid) {
                    found.push(sid);
                }
            }
        }
        found
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// One of Windows' own, or a file that MSYS reads as one.
    Link,
}

/// Calls `each` for the folder and everything in it, and doesn't follow links.
pub fn walk(folder: &Path, each: &mut dyn FnMut(&Path, Kind)) {
    each(folder, Kind::Folder);
    // What an entry is comes with it, without a look at each file.
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(facts) = entry.metadata() else {
            continue;
        };
        let path = entry.path();
        // A junction too. What OneDrive or a compressed drive keeps elsewhere is no link.
        if facts.file_type().is_symlink() {
            each(&path, Kind::Link);
        } else if facts.is_dir() {
            walk(&path, each);
        } else if links::is_marked(&path, &facts) {
            each(&path, Kind::Link);
        } else {
            each(&path, Kind::File);
        }
    }
}

/// Everybody but the user, Windows and administrators who has one of `these` rights on
/// something in there, by name.
pub fn others(folder: &Path, these: u32) -> io::Result<Vec<String>> {
    let mut look = Look::new(these)?;
    let mut found = Vec::new();
    let mut failed = None;
    walk(folder, &mut |path, kind| match look.strangers(path, kind) {
        Ok(more) => {
            for sid in more {
                if !found.contains(sid) {
                    found.push(sid.clone());
                }
            }
        }
        // Gone since, but for the folder itself.
        Err(error) if path == folder => failed = Some(error),
        Err(_) => {}
    });
    if let Some(error) = failed {
        return Err(error);
    }
    Ok(found.iter().map(|sid| name(sid)).collect())
}

/// The same for one place, without what is in it.
pub fn others_at(path: &Path, these: u32) -> io::Result<Vec<String>> {
    let mut look = Look::new(these)?;
    let found = look.strangers(path, Kind::File)?;
    Ok(found.iter().map(|sid| name(sid)).collect())
}

/// Whose a file or folder is, if it is somebody else's.
pub fn other_owner(path: &Path) -> io::Result<Option<String>> {
    let mut look = Look::new(CHANGE)?;
    look.strangers(path, Kind::File)?;
    Ok(look.owner())
}

/// As Windows writes it. An account that is gone has only its number.
fn name(sid: &str) -> String {
    let words = format!("O:{sid}");
    let (mut rights, mut owner, mut kind) = (null_mut(), null_mut(), 0);
    let (mut name, mut domain) = ([0u16; 257], [0u16; 257]);
    let (mut long, mut wide_domain) = (name.len() as u32, domain.len() as u32);
    // SAFETY: the texts end in a zero, the buffers are as long as they say, and the owner
    // lies in `rights`, which outlives its use.
    let found = unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(&words).as_ptr(),
            SDDL_REVISION_1,
            &mut rights,
            null_mut(),
        ) == 0
        {
            return sid.to_owned();
        }
        let _lent = Lent(rights);
        GetSecurityDescriptorOwner(rights, &mut owner, &mut 0);
        LookupAccountSidW(
            null(),
            owner,
            name.as_mut_ptr(),
            &mut long,
            domain.as_mut_ptr(),
            &mut wide_domain,
            &mut kind,
        ) != 0
    };
    if found {
        String::from_utf16_lossy(&name[..long as usize])
    } else {
        sid.to_owned()
    }
}

/// What to do with something that another account has put there: where it is, what it is, and
/// whose. What it holds is theirs, whoever may change it from now on, so it can't stay.
pub type Theirs<'a> = &'a mut dyn FnMut(&Path, Kind, &str) -> io::Result<()>;

/// Makes a folder private, with everything in it, or a new one that is. Who could get at it
/// until now is the answer.
pub fn make_private(folder: &Path, theirs: Theirs) -> io::Result<Vec<String>> {
    if !folder.exists() {
        return create(folder).map(|()| Vec::new());
    }
    let could = others(folder, READ | CHANGE)?;
    let rights = ours()?;
    let (mut there, mut list, mut usual) = (0, null_mut(), 0);
    // SAFETY: the rights are a whole descriptor and outlive the list in them.
    unsafe {
        GetSecurityDescriptorDacl(rights.0, &mut there, &mut list, &mut usual);
    }
    // Always: today's folder above may give rights to nobody else, and tomorrow's to many.
    const OURS: u32 = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    set(folder, OURS, list)?;
    // What still has rights of its own takes the folder's instead, from the top down.
    let mut none = [0u64; 2];
    let none = none.as_mut_ptr().cast::<ACL>();
    // SAFETY: the buffer is aligned and has room for a list without entries.
    unsafe { InitializeAcl(none, 16, ACL_REVISION) };
    const ABOVE: u32 = DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION;
    let mut look = Look::new(READ | CHANGE)?;
    let mut failed = None;
    walk(folder, &mut |path, kind| {
        if !look
            .strangers(path, kind)
            .is_ok_and(|others| !others.is_empty())
        {
            return;
        }
        let done = match look.owner() {
            Some(owner) => theirs(path, kind, &owner),
            None if path == folder => Ok(()),
            None => set(path, ABOVE, none),
        };
        if let Err(error) = done {
            let said = format!("{}: {error}", path.display());
            failed.get_or_insert(io::Error::new(error.kind(), said));
        }
    });
    failed.map_or(Ok(could), Err)
}

fn set(path: &Path, what: u32, list: *const ACL) -> io::Result<()> {
    // SAFETY: the name ends in a zero, and the list outlives the call.
    let status = unsafe {
        SetNamedSecurityInfoW(
            wide(path).as_ptr(),
            SE_FILE_OBJECT,
            what,
            null_mut(),
            null_mut(),
            list,
            null(),
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(error(status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Windows' own word on a path's rights, in its short form.
    fn icacls(path: &Path, more: &[&str]) -> String {
        let ran = winmakase_start::quiet(r"C:\Windows\System32\icacls.exe")
            .arg(path)
            .args(more)
            .output()
            .unwrap();
        String::from_utf8_lossy(&ran.stdout).into_owned()
    }

    #[test]
    fn a_folder_that_many_could_read_is_private_and_what_a_link_leads_to_is_left_alone() {
        let all = std::env::temp_dir().join(format!("winmakase-rights-{}", std::process::id()));
        let _ = fs::remove_dir_all(&all);
        let (home, else_where) = (all.join("home"), all.join("elsewhere"));
        fs::create_dir_all(home.join("deep")).unwrap();
        fs::create_dir_all(&else_where).unwrap();
        // Users may read all of it, as below D:\, and one file has that in its own right.
        icacls(&all, &["/grant", "*S-1-5-32-545:(OI)(CI)M"]);
        let (old, own) = (home.join("deep").join("old.json"), home.join("own.json"));
        fs::write(&old, "").unwrap();
        fs::write(&own, "").unwrap();
        icacls(&own, &["/grant", "*S-1-5-32-545:R"]);
        fs::write(else_where.join("theirs"), "").unwrap();
        let link = home.join("link");
        let made = winmakase_start::quiet("cmd")
            .args(["/d", "/c", "mklink", "/j"])
            .args([&link, &else_where])
            .output()
            .unwrap();
        assert!(made.status.success());
        let theirs = icacls(&else_where.join("theirs"), &[]);

        let mut nobody = |path: &Path, _: Kind, _: &str| panic!("{}", path.display());
        let could = make_private(&home, &mut nobody).unwrap();
        assert!(!could.is_empty());
        let fresh = home.join("deep").join("new.json");
        fs::write(&fresh, "").unwrap();
        // Nothing but the three, by Windows' own tool.
        for path in [&home, &old, &own, &fresh] {
            let said = icacls(path, &[]);
            let entries = said.lines().filter(|line| line.contains(":(")).count();
            assert_eq!(entries, 3, "{said}");
            assert!(said.contains("(F)"), "{said}");
        }
        assert_eq!(others(&home, READ | CHANGE).unwrap(), Vec::<String>::new());
        assert_eq!(icacls(&else_where.join("theirs"), &[]), theirs);
        assert_eq!(
            make_private(&home, &mut nobody).unwrap(),
            Vec::<String>::new()
        );

        // And one that is made private from the start, below a folder that isn't.
        let new = all.join("new");
        assert_eq!(
            make_private(&new, &mut nobody).unwrap(),
            Vec::<String>::new()
        );
        fs::write(new.join("a"), "").unwrap();
        assert_eq!(others(&new, READ | CHANGE).unwrap(), Vec::<String>::new());
        assert!(!others(&all, CHANGE).unwrap().is_empty());
        fs::remove_dir(&link).unwrap();
        fs::remove_dir_all(&all).unwrap();
    }
}
