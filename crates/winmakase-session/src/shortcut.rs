//! Entries in the Start menu.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface as _};

/// This user's own part of the menu.
pub fn menu() -> Result<PathBuf, String> {
    let roaming = std::env::var_os("APPDATA").ok_or("APPDATA is not set")?;
    Ok(PathBuf::from(roaming).join(r"Microsoft\Windows\Start Menu\Programs"))
}

pub fn make(file: &Path, program: &Path, argument: &str, about: &str) -> Result<(), String> {
    let make = || -> windows::core::Result<()> {
        // SAFETY: COM is started on this thread before it is used. That fails when it
        // has been started already, which is as good.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(program))?;
            link.SetArguments(&HSTRING::from(argument))?;
            link.SetDescription(&HSTRING::from(about))?;
            if let Some(folder) = program.parent() {
                link.SetWorkingDirectory(&HSTRING::from(folder))?;
            }
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(file), true)
        }
    };
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    make().map_err(|error| format!("{}: {error}", file.display()))
}
