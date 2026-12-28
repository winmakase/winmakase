//! Which build this is. A program bakes it in from its build script, because nothing
//! can tell a debug build from a release by looking at it later, and a timing from
//! a debug build is no speed at all.

use std::path::{Path, PathBuf};

/// What a program was built from. [`crate::build!`] fills it in.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    pub version: &'static str,
    /// The commit, with `-dirty` behind it when the source had changes.
    pub commit: &'static str,
    /// `release`, `dev` for a dev build that is optimised, or `debug`.
    pub profile: &'static str,
}

/// What [`bake`] put into the program that names this macro.
#[macro_export]
macro_rules! build {
    () => {
        $crate::Build {
            version: env!("CARGO_PKG_VERSION"),
            commit: env!("WINMAKASE_COMMIT"),
            profile: env!("WINMAKASE_BUILD"),
        }
    };
}

fn git(root: &Path, arguments: &[&str]) -> Option<String> {
    let output = winmakase_start::quiet("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

pub(crate) fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

pub(crate) fn is_release() -> bool {
    variable("PROFILE") == "release"
}

/// The commit a build script runs at, with `-dirty` behind it when the source has changes. The
/// script runs again when that changes.
pub(crate) fn source_commit() -> String {
    const SOURCE: [&str; 3] = ["crates", "Cargo.toml", "Cargo.lock"];
    let root = PathBuf::from(variable("CARGO_MANIFEST_DIR")).join("../..");
    // Any change to the source can make it dirty or clean; a commit moves the reflog.
    for path in SOURCE {
        println!("cargo:rerun-if-changed={}", root.join(path).display());
    }
    for name in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&root, &["rev-parse", "--git-path", name]) {
            println!("cargo:rerun-if-changed={}", root.join(path).display());
        }
    }
    let mut changes = vec!["status", "--porcelain", "--"];
    changes.extend(SOURCE);
    let dirty = git(&root, &changes).is_none_or(|changes| !changes.is_empty());
    git(&root, &["rev-parse", "--short=12", "HEAD"]).map_or("unknown".to_owned(), |commit| {
        format!("{commit}{}", if dirty { "-dirty" } else { "" })
    })
}

/// Call from a program's build script, in a crate two folders below the workspace.
pub fn bake() {
    let profile = match variable("OPT_LEVEL").as_str() {
        _ if is_release() => "release",
        "0" => "debug",
        _ => "dev",
    };
    println!("cargo:rustc-env=WINMAKASE_COMMIT={}", source_commit());
    println!("cargo:rustc-env=WINMAKASE_BUILD={profile}");
}
