//! `omarchy theme install <address>`: what people type, and what the page of every theme
//! and plugin tells them to.
//!
//! Omarchy's script of that name runs the file beside itself. That would be the Linux
//! one of every command that is answered here.

use std::fs;
use std::path::Path;

use crate::{Outcome, launch, session, trusted};

/// The names a command goes by besides its file's, from the comments at its top.
fn is_alias(script: &str, words: &str) -> bool {
    script
        .lines()
        .take(80)
        .filter_map(|line| {
            let line = line.strip_prefix("# omarchy:alias")?;
            line.strip_prefix("es").unwrap_or(line).strip_prefix('=')
        })
        .flat_map(|aliases| aliases.split('|'))
        .any(|alias| alias.trim().strip_prefix("omarchy ") == Some(words))
}

fn aliased(bin: &Path, words: &str) -> Option<String> {
    let entries = fs::read_dir(bin).ok()?.flatten();
    let mut found = entries.filter(|entry| {
        fs::read_to_string(entry.path()).is_ok_and(|script| is_alias(&script, words))
    });
    Some(found.next()?.file_name().to_string_lossy().into_owned())
}

/// The command that the first words name, and how many of them that takes.
fn resolve(bin: &Path, args: &[String]) -> Option<(String, usize)> {
    let is_word = |word: &&String| {
        let mut letters = word.chars();
        letters.next().is_some_and(|c| c.is_ascii_alphanumeric())
            && letters.all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let words = args.iter().take(5).take_while(is_word).count();
    let named = (1..=words).rev().find_map(|count| {
        let name = format!("omarchy-{}", args[..count].join("-"));
        bin.join(&name).is_file().then_some((name, count))
    });
    named.or_else(|| {
        (1..=words)
            .rev()
            .find_map(|count| Some((aliased(bin, &args[..count].join(" "))?, count)))
    })
}

/// `omarchy <words> [arguments]`. Help and lists are Omarchy's own.
pub fn run(args: &[String]) -> Outcome {
    let mut args = args.to_vec();
    if let ["suspend" | "hibernate" | "logout" | "reboot" | "shutdown"] =
        args.iter().map(String::as_str).collect::<Vec<_>>()[..]
    {
        args.insert(0, "system".into());
    }
    let asks_for_help = args.iter().any(|arg| arg == "--help" || arg == "-h");
    // Ours. Omarchy trusts every theme that isn't a clone.
    if let [theme, trust, rest @ ..] = &args[..]
        && (&**theme, &**trust) == ("theme", "trust")
    {
        return trusted::command(rest);
    }
    let bin = session::omarchy_dir()
        .ok_or("OMARCHY_PATH is not set")?
        .join("bin");
    let Some((name, taken)) = resolve(&bin, &args).filter(|_| !asks_for_help) else {
        return launch::original("omarchy", &args);
    };
    let rest = &args[taken..];
    crate::command(&name).map_or_else(|| launch::original(&name, rest), |run| run(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_name_is_meant_and_then_an_alias() {
        let bin = crate::git::made_up::folder("dispatch");
        for (name, text) in [
            ("omarchy-theme-bg-set", ""),
            ("omarchy-theme-bg", ""),
            (
                "omarchy-plugin-add",
                "#!/bin/bash\n\n# omarchy:alias=omarchy plugin install\n",
            ),
            (
                "omarchy-plugin-remove",
                "# omarchy:aliases=omarchy plugin rm | omarchy plugin drop\n",
            ),
        ] {
            fs::write(bin.join(name), text).unwrap();
        }
        let find = |typed: &str| {
            let args: Vec<String> = typed.split(' ').map(str::to_owned).collect();
            resolve(&bin, &args)
        };
        let is = |name: &str, taken| Some((name.to_owned(), taken));
        assert_eq!(find("theme bg set a.png"), is("omarchy-theme-bg-set", 3));
        assert_eq!(find("theme bg ../set"), is("omarchy-theme-bg", 2));
        assert_eq!(
            find("plugin install https://x/y"),
            is("omarchy-plugin-add", 2)
        );
        assert_eq!(find("plugin drop a.b"), is("omarchy-plugin-remove", 2));
        assert_eq!(find("plugin"), None);
        crate::git::discard(&bin);
    }
}
