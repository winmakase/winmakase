//! The Windows settings a session borrows. Paths are relative to XDG_STATE_HOME.
//! The caller supplies the same atomic writer as for its other settings.

use std::path::Path;

pub mod accent;
pub mod mode;

pub type WriteWhole = fn(&Path, &[u8]) -> Result<(), String>;

#[derive(Default)]
pub struct Changes {
    pub mode: bool,
    pub accent: bool,
}

/// A previous stop or sign-out may have returned just one of the two settings.
pub fn pending(state: &Path) -> bool {
    mode::file(state).exists() || accent::file(state).exists()
}

/// Try both records even if one cannot be read. Windows announces the accent
/// change, so return it last, when apps can read the restored mode too.
pub fn give_back(state: &Path, changes: &mut Changes) -> Result<(), String> {
    let mode = mode::give_back(state, changes);
    let accent = accent::give_back(state, changes).map_err(String::from);
    mode.and(accent)
}
