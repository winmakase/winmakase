//! Which terminal and which editor, chosen by name in the menu.
//!
//! Omarchy keeps the two choices in files of its own, and they are the same here. A
//! choice made in the menu comes before the one in Winmakase's config, and the row for
//! that one takes it back. Omarchy installs what is chosen and missing. Here a program
//! has to be on the PC to be offered.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::apps::{App, Apps};
use crate::{Outcome, i18n, launch, menu, notify, out, session};

struct Program {
    /// What Omarchy's row asks for.
    id: &'static str,
    /// What Omarchy's file says then.
    kept: &'static str,
    name: &'static str,
    /// Its programs, for the `PATH`.
    programs: &'static [&'static str],
    /// Where its installer puts it, below the user's own programs or everybody's. A
    /// folder that ends in `*` has the version in its name.
    places: &'static [&'static str],
}

const TERMINALS: &[Program] = &[
    Program {
        id: "wt",
        kept: "wt.desktop",
        name: "Windows Terminal",
        programs: &["wt.exe"],
        places: &[],
    },
    Program {
        id: "powershell",
        kept: "powershell.desktop",
        name: "PowerShell",
        programs: &["pwsh.exe", "powershell.exe"],
        places: &[],
    },
    Program {
        id: "alacritty",
        kept: "Alacritty.desktop",
        name: "Alacritty",
        programs: &["alacritty.exe"],
        places: &["Alacritty/alacritty.exe"],
    },
    Program {
        id: "wezterm",
        kept: "org.wezfurlong.wezterm.desktop",
        name: "WezTerm",
        programs: &["wezterm-gui.exe"],
        places: &["WezTerm/wezterm-gui.exe"],
    },
];

const EDITORS: &[Program] = &[
    Program {
        id: "plain",
        kept: "plain",
        name: "Notepad",
        programs: &["notepad.exe"],
        places: &[],
    },
    Program {
        id: "code",
        kept: "code",
        name: "VSCode",
        programs: &["Code.exe"],
        places: &["Microsoft VS Code/Code.exe"],
    },
    Program {
        id: "cursor",
        kept: "cursor",
        name: "Cursor",
        programs: &["Cursor.exe"],
        places: &["cursor/Cursor.exe"],
    },
    Program {
        id: "zed",
        kept: "zeditor",
        name: "Zed",
        programs: &["zed.exe"],
        places: &["Zed/Zed.exe"],
    },
    Program {
        id: "sublime_text",
        kept: "subl",
        name: "Sublime Text",
        programs: &["sublime_text.exe"],
        places: &[
            "Sublime Text/sublime_text.exe",
            "Sublime Text 3/sublime_text.exe",
        ],
    },
    Program {
        id: "helix",
        kept: "helix",
        name: "Helix",
        programs: &["hx.exe"],
        places: &[],
    },
    Program {
        id: "vim",
        kept: "vim",
        name: "Vim",
        programs: &["vim.exe"],
        places: &["Vim/vim*/vim.exe"],
    },
    Program {
        id: "emacs",
        kept: "emacs",
        name: "Emacs",
        programs: &["runemacs.exe"],
        places: &["Emacs/emacs*/bin/runemacs.exe"],
    },
    Program {
        id: "nvim",
        kept: "nvim",
        name: "Neovim",
        programs: &["nvim.exe"],
        places: &["Neovim/bin/nvim.exe"],
    },
];

impl Program {
    fn find(&self) -> Option<PathBuf> {
        let on_path = self
            .programs
            .iter()
            .find_map(|name| launch::find_program(name));
        on_path.or_else(|| {
            let user = std::env::var_os("LOCALAPPDATA").map(|dir| Path::new(&dir).join("Programs"));
            let all = std::env::var_os("ProgramFiles").map(PathBuf::from);
            let roots: Vec<PathBuf> = user.into_iter().chain(all).collect();
            let mut places = self.places.iter();
            places.find_map(|place| roots.iter().find_map(|root| below(root, place)))
        })
    }

    fn app(&self) -> Option<App> {
        Some(App {
            program: self.find()?.to_string_lossy().into_owned(),
            args: Vec::new(),
            process: None,
        })
    }
}

/// The file at `place`, in the newest of the folders a `*` stands for.
fn below(root: &Path, place: &str) -> Option<PathBuf> {
    let Some((first, rest)) = place.split_once('/') else {
        return Some(root.join(place)).filter(|file| file.is_file());
    };
    let Some(start) = first.strip_suffix('*') else {
        return below(&root.join(first), rest);
    };
    let version = |folder: &PathBuf| {
        let name = folder.file_name()?.to_str()?.to_ascii_lowercase();
        let numbers = name
            .strip_prefix(start)?
            .split(|c: char| !c.is_ascii_digit());
        Some(
            numbers
                .filter_map(|part| part.parse().ok())
                .collect::<Vec<u32>>(),
        )
    };
    let entries = fs::read_dir(root).ok()?.flatten().map(|entry| entry.path());
    let mut folders: Vec<_> = entries
        .filter_map(|folder| Some((version(&folder)?, folder)))
        .collect();
    folders.sort();
    let mut newest = folders.iter().rev();
    newest.find_map(|(_, folder)| below(folder, rest))
}

/// One of the two choices.
struct Choice {
    role: &'static str,
    programs: &'static [Program],
    usage: &'static str,
    glyph: &'static str,
    said: &'static str,
}

const TERMINAL: Choice = Choice {
    role: "terminal",
    programs: TERMINALS,
    usage: "Usage: omarchy-default-terminal [--from|[--installed] <wt|powershell|alacritty|wezterm|config>]",
    glyph: "",
    said: "default.terminalSet",
};

const EDITOR: Choice = Choice {
    role: "editor",
    programs: EDITORS,
    usage: "Usage: omarchy-default-editor [--from|[--installed] <plain|code|cursor|zed|sublime_text|helix|vim|emacs|nvim|config>]",
    glyph: "",
    said: "default.editorSet",
};

impl Choice {
    fn file(&self) -> PathBuf {
        if self.role == "terminal" {
            session::home().join(".config/xdg-terminals.list")
        } else {
            session::state_dir().join("defaults/editor")
        }
    }

    /// What was chosen in the menu, if it is still on the PC.
    fn picked(&self) -> Option<(&'static Program, App)> {
        let text = fs::read_to_string(self.file()).ok()?;
        let program = named(self.programs, &text)?;
        Some((program, program.app()?))
    }

    fn command(&self, args: &[String]) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let apps = Apps::load();
        let in_config = apps.chosen(self.role).is_some();
        match args[..] {
            [] => out::say(self.current(&apps)),
            ["--from"] => out::say(match self.picked() {
                Some(_) => "menu",
                None if in_config => "config",
                None => "windows",
            }),
            ["--installed", "config"] => return Ok(i32::from(!in_config)),
            ["--installed", id] => {
                return Ok(i32::from(self.program(id)?.find().is_none()));
            }
            ["config"] if in_config => {
                match fs::remove_file(self.file()) {
                    Err(error) if error.kind() != ErrorKind::NotFound => {
                        return Err(format!("{}: {error}", self.file().display()));
                    }
                    _ => {}
                }
                self.say(&self.current(&Apps::load()));
            }
            [id] => {
                let program = self.program(id)?;
                if program.find().is_none() {
                    let text = format!("{} is not installed", program.name);
                    notify::failure(&text, "Install it and choose it again.");
                    return Err(text);
                }
                let kept = format!("{}\n", program.kept);
                session::write_whole(&self.file(), kept.as_bytes())?;
                self.say(program.name);
            }
            _ => return Err(self.usage.into()),
        }
        Ok(0)
    }

    fn program(&self, id: &str) -> Result<&'static Program, String> {
        let mut programs = self.programs.iter();
        let found = programs.find(|program| program.id == id || program.kept == id);
        found.ok_or_else(|| self.usage.into())
    }

    /// What opens now, by Omarchy's name for it where it has one.
    fn current(&self, apps: &Apps) -> String {
        let terminal = self.role == "terminal";
        let its_name = |program: &Program| if terminal { program.id } else { program.kept };
        if let Some((program, _)) = self.picked() {
            return its_name(program).into();
        }
        let app = if terminal {
            apps.terminal()
        } else {
            apps.editor()
        };
        let stem = app.stem();
        let is_it = |name: &&str| name.trim_end_matches(".exe").eq_ignore_ascii_case(&stem);
        let mut programs = self.programs.iter();
        let known = programs.find(|program| program.programs.iter().any(is_it));
        known.map_or(stem.clone(), |program| its_name(program).into())
    }

    fn say(&self, name: &str) {
        menu::refresh();
        let text = i18n::text(self.said, &[name]);
        let _ = notify::deliver(self.glyph, &text, "", "normal");
    }
}

/// The first of Omarchy's lines that says something decides.
fn named<'a>(programs: &'a [Program], text: &str) -> Option<&'a Program> {
    let mut lines = text.lines().map(str::trim);
    let line = lines.find(|line| !line.is_empty() && !line.starts_with('#'))?;
    programs
        .iter()
        .find(|program| line.eq_ignore_ascii_case(program.kept) || line == program.id)
}

pub fn picked_terminal() -> Option<App> {
    TERMINAL.picked().map(|(_, app)| app)
}

pub fn picked_editor() -> Option<App> {
    EDITOR.picked().map(|(_, app)| app)
}

/// `omarchy-default-terminal [--from|[--installed] <name>]`
pub fn terminal(args: &[String]) -> Outcome {
    TERMINAL.command(args)
}

/// `omarchy-default-editor [--from|[--installed] <name>]`
pub fn editor(args: &[String]) -> Outcome {
    EDITOR.command(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omarchys_own_files_are_understood() {
        // As omarchy-default-terminal and omarchy-default-editor write them.
        let list = "# Terminal emulator preference order for xdg-terminal-exec\n# The first found and valid terminal will be used\nAlacritty.desktop\n";
        assert_eq!(named(TERMINALS, list).map(|p| p.id), Some("alacritty"));
        assert_eq!(named(TERMINALS, "kitty.desktop\n").map(|p| p.id), None);
        assert_eq!(named(EDITORS, "zeditor\n").map(|p| p.id), Some("zed"));
        assert_eq!(
            named(EDITORS, "sublime_text\n").map(|p| p.id),
            Some("sublime_text")
        );
    }

    #[test]
    fn the_newest_of_several_versions_is_taken() {
        let root = std::env::temp_dir().join(format!("winmakase-defaults-{}", std::process::id()));
        for folder in ["emacs-9.4", "emacs-29.4", "emacs-30.1", "other"] {
            fs::create_dir_all(root.join("Emacs").join(folder).join("bin")).unwrap();
        }
        // 30.1 has been uninstalled and left its folder.
        for folder in ["emacs-9.4", "emacs-29.4", "other"] {
            let bin = root.join("Emacs").join(folder).join("bin");
            fs::write(bin.join("runemacs.exe"), "").unwrap();
        }
        let found = below(&root, "Emacs/emacs*/bin/runemacs.exe");
        fs::remove_dir_all(&root).unwrap();
        let wanted = root.join("Emacs").join("emacs-29.4").join("bin");
        assert_eq!(found, Some(wanted.join("runemacs.exe")));
    }
}
