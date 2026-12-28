//! `omarchy-notification-send`.
//!
//! On Linux this is a D-Bus call to whoever shows notifications, which is
//! Omarchy's shell. Windows has no such bus, so the same call goes to the shell
//! as JSON, with the names and hints that D-Bus has for them.

use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::ipc::{self, CallError};
use crate::{Outcome, launch, out};

const USAGE: &str = "Usage: omarchy-notification-send [--app-name <app-name>] [-g <glyph>] [-u <low|normal|critical>] [-i <icon>] [-t <ms>] [-r <id>] [-p] [--transient] [--sticky] [--body-text <text>] [--image <path-or-uri>] <headline> [description] [--exec <program> [args...] | --action <label> <program> [words...]... [--with <args...>]]";

#[derive(Debug)]
struct Notification {
    app_name: String,
    replaces: u32,
    icon: String,
    headline: String,
    body: String,
    /// The body is text and not markup.
    plain_body: bool,
    glyph: String,
    image: String,
    urgency: String,
    /// Milliseconds, or -1 for the shell's own choice.
    expires: i32,
    transient: bool,
    sticky: bool,
    print_id: bool,
    /// What a click on the card runs.
    click: Vec<String>,
    /// The buttons, each with what it runs.
    buttons: Vec<(String, Vec<String>)>,
}

impl Default for Notification {
    fn default() -> Self {
        Self {
            app_name: "omarchy-action".into(),
            replaces: 0,
            icon: String::new(),
            headline: String::new(),
            body: String::new(),
            plain_body: false,
            glyph: String::new(),
            image: String::new(),
            urgency: "low".into(),
            expires: -1,
            transient: false,
            sticky: false,
            print_id: false,
            click: Vec::new(),
            buttons: Vec::new(),
        }
    }
}

/// The words that end the text and the options, and start a command.
const COMMANDS: [&str; 3] = ["--action", "--with", "--exec"];

/// As long as busctl waits, which Omarchy sends its cards with. The shell stands still for
/// seconds at times, mostly shortly after its start.
const ANSWER_WITHIN: Duration = Duration::from_secs(25);

impl Notification {
    /// Take one option off the front, if there is one there.
    fn option<'a>(&mut self, args: &'a [String]) -> Result<Option<&'a [String]>, String> {
        let Some(first) = args.first().map(String::as_str) else {
            return Ok(None);
        };
        let flag = match first {
            "-p" | "--print-id" => Some(&mut self.print_id),
            "--transient" => Some(&mut self.transient),
            "--sticky" => Some(&mut self.sticky),
            _ => None,
        };
        if let Some(flag) = flag {
            *flag = true;
            return Ok(Some(&args[1..]));
        }
        let (name, value, rest) = match first.split_once('=') {
            Some((name, value)) if name.starts_with("--") && name.len() > 2 => {
                (name, Some(value), &args[1..])
            }
            _ => (
                first,
                args.get(1).map(String::as_str),
                args.get(2..).unwrap_or(&[]),
            ),
        };
        let text = match name {
            "-g" | "--glyph" => &mut self.glyph,
            "-u" | "--urgency" => &mut self.urgency,
            "--app-name" => &mut self.app_name,
            "-i" | "--icon" => &mut self.icon,
            "--image" => &mut self.image,
            "--body-text" => &mut self.body,
            "-r" | "--replace-id" | "-t" | "--expire-time" => &mut String::new(),
            _ => return Ok(None),
        };
        let value = value.ok_or_else(|| format!("Missing value for {name}"))?;
        value.clone_into(text);
        match name {
            "--body-text" => self.plain_body = true,
            "-r" | "--replace-id" => {
                self.replaces = value
                    .parse()
                    .map_err(|_| format!("Invalid {name} value (numeric id expected): {value}"))?;
            }
            "-t" | "--expire-time" => {
                self.expires = value.parse().map_err(|_| {
                    format!("Invalid {name} value (milliseconds expected): {value}")
                })?;
            }
            _ => {}
        }
        Ok(Some(rest))
    }

    /// Everything from the first `--exec`, `--action` or `--with` on. The words
    /// were split by the caller's shell and are never split again, so what somebody
    /// else wrote can only ever be one argument.
    fn command<'a>(&mut self, args: &'a [String]) -> Result<&'a [String], String> {
        let one_string =
            |words: &[String]| words.len() == 1 && words[0].contains(char::is_whitespace);
        let (word, rest) = args.split_first().ok_or(USAGE)?;
        if word == "--exec" {
            if rest.first().is_none_or(String::is_empty) {
                return Err("--exec needs a command: --exec <program> [args...]".into());
            }
            if one_string(rest) {
                return Err(format!(
                    "--exec takes the command as separate words, not one quoted string.\nWrite:  --exec {}",
                    rest[0]
                ));
            }
            self.click = rest.to_vec();
            return Ok(&[]);
        }
        if word == "--with" {
            if self.buttons.is_empty() {
                return Err(
                    "--with gives arguments to --action; it needs at least one --action before it."
                        .into(),
                );
            }
            for (_, argv) in &mut self.buttons {
                argv.extend_from_slice(rest);
            }
            return Ok(&[]);
        }
        let (label, rest) = rest.split_first().unwrap_or((word, &[]));
        let end = rest
            .iter()
            .position(|word| COMMANDS.contains(&word.as_str()))
            .unwrap_or(rest.len());
        let (argv, rest) = rest.split_at(end);
        if label.is_empty() || argv.first().is_none_or(String::is_empty) {
            return Err(
                "--action needs a label and a command: --action <label> <program> [words...]"
                    .into(),
            );
        }
        if one_string(argv) {
            return Err(format!(
                "--action takes the command as separate words, not one quoted string.\nWrite:  --action \"{label}\" {}",
                argv[0]
            ));
        }
        self.buttons.push((label.clone(), argv.to_vec()));
        Ok(rest)
    }

    fn check(&self) -> Result<(), String> {
        if urgency(&self.urgency).is_none() {
            return Err(format!(
                "Unknown urgency: {} (use low, normal, or critical)",
                self.urgency
            ));
        }
        if !self.click.is_empty() && !self.buttons.is_empty() {
            return Err(
                "--exec and --action cannot be combined: the card click runs the first action."
                    .into(),
            );
        }
        if self.buttons.len() > 3 {
            return Err("A notification takes at most 3 actions.".into());
        }
        Ok(())
    }

    /// The arguments of D-Bus' `Notify`. Hints that are not used are left out, and
    /// the two that hold commands are text with JSON in it, as Omarchy sends them.
    fn call(&self) -> Value {
        let mut hints = Map::new();
        hints.insert("urgency".into(), urgency(&self.urgency).into());
        for (name, on) in [
            ("omarchy-plain-body", self.plain_body),
            ("omarchy-sticky", self.sticky),
            ("transient", self.transient),
        ] {
            if on {
                hints.insert(name.into(), true.into());
            }
        }
        for (name, text) in [("omarchy-glyph", &self.glyph), ("image-path", &self.image)] {
            if !text.is_empty() {
                hints.insert(name.into(), text.as_str().into());
            }
        }
        // A click on a card with buttons runs the first one.
        let click = self.buttons.first().map_or(&self.click, |(_, argv)| argv);
        if !click.is_empty() {
            hints.insert("omarchy-exec-argv".into(), json!(click).to_string().into());
        }
        if !self.buttons.is_empty() {
            let buttons: Vec<Value> = self
                .buttons
                .iter()
                .map(|(label, argv)| json!({ "label": label, "argv": argv }))
                .collect();
            hints.insert("omarchy-actions".into(), json!(buttons).to_string().into());
        }
        json!({
            "app_name": self.app_name,
            "replaces_id": self.replaces,
            "app_icon": self.icon,
            "summary": self.headline,
            "body": self.body,
            "expire_timeout": self.expires,
            "hints": hints,
        })
    }

    /// Show it, and return the id that changes it later.
    fn show(&self) -> Result<String, CallError> {
        let summary = format!("{}  {}", self.glyph, self.headline);
        if launch::dry_run(&format!("notify {} | {}", summary.trim_start(), self.body)) {
            return Ok("0".into());
        }
        let call = ascii(&self.call().to_string());
        match ipc::call_within(
            &["org.freedesktop.Notifications", "Notify", &call],
            ANSWER_WITHIN,
        ) {
            Ok(id) if id == "0" => Err(CallError::Refused(
                "omarchy-shell did not show the notification".into(),
            )),
            answer => answer,
        }
    }
}

fn urgency(name: &str) -> Option<u8> {
    ["low", "normal", "critical"]
        .iter()
        .position(|known| *known == name)
        .map(|level| level as u8)
}

/// `None` when it was only asked for help.
fn parse(args: &[String]) -> Result<Option<Notification>, String> {
    let mut card = Notification::default();
    let mut rest = args;
    // Help is only asked for before the headline: after it, --help is text.
    loop {
        if matches!(rest.first().map(String::as_str), Some("-h" | "--help")) {
            return Ok(None);
        }
        match card.option(rest)? {
            Some(after) => rest = after,
            None => break,
        }
    }
    let (headline, after) = rest.split_first().ok_or(USAGE)?;
    headline.clone_into(&mut card.headline);
    rest = after;

    // The next word is the description even when it starts with a dash, unless
    // it is an option this command knows.
    if !card.plain_body
        && let Some((word, after)) = rest.split_first()
        && !matches!(word.as_str(), "--exec" | "--action")
        && Notification::default()
            .option(rest)
            .is_ok_and(|taken| taken.is_none())
    {
        word.clone_into(&mut card.body);
        rest = after;
    }
    while let Some(word) = rest.first() {
        rest = if COMMANDS.contains(&word.as_str()) {
            card.command(rest)?
        } else {
            card.option(rest)?
                .ok_or_else(|| format!("Unknown option: {word}\n{USAGE}"))?
        };
    }
    card.check()?;
    Ok(Some(card))
}

/// For a card that is due while the shell starts, which knows no cards at first.
pub fn send_when_it_can(args: &[String], limit: Duration) -> Result<(), String> {
    let card = parse(args)?.ok_or(USAGE)?;
    let until = Instant::now() + limit;
    loop {
        match card.show() {
            Ok(_) => return Ok(()),
            // It may well be there, and a second one would be too much.
            Err(error @ CallError::NotResponding) => return Err(error.to_string()),
            Err(error) if Instant::now() > until => return Err(error.to_string()),
            Err(_) => thread::sleep(Duration::from_millis(500)),
        }
    }
}

pub fn send(args: &[String]) -> Outcome {
    let Some(card) = parse(args)? else {
        out::say(USAGE);
        return Ok(0);
    };
    deliver_card(&card)
}

fn deliver_card(card: &Notification) -> Outcome {
    let id = card.show().map_err(|error| error.to_string())?;
    if card.print_id {
        // The card may well be there, so asking again could show a second one.
        if id.is_empty() {
            return Err("omarchy-shell did not say which id the notification has".into());
        }
        out::say(id);
    }
    Ok(0)
}

/// `notify-send [options] <summary> [body]`, as libnotify has it. Our cards run a command
/// and give no answer, so nobody waits for one: it ends as if the card had been closed.
fn from_notify_send(args: &[String]) -> Result<Notification, String> {
    let mut card = Notification {
        app_name: "notify-send".into(),
        urgency: "normal".into(),
        ..Notification::default()
    };
    let mut words = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let is_long = arg.starts_with("--");
        // `--urgency=low` and `-ulow`
        let (name, joined) = match arg.split_once('=') {
            Some((name, value)) if is_long => (name, Some(value)),
            _ if arg.starts_with('-') && !is_long && arg.len() > 2 => {
                (arg.get(..2).unwrap_or(arg), arg.get(2..))
            }
            _ => (&**arg, None),
        };
        let mut value = || {
            let next = joined.map(str::to_owned).or_else(|| rest.next().cloned());
            next.ok_or_else(|| format!("Missing value for {name}"))
        };
        let number = |value: String| {
            let number = value.parse::<u32>();
            number.map_err(|_| format!("Invalid {name} value (number expected): {value}"))
        };
        match name {
            "-u" | "--urgency" => card.urgency = value()?,
            "-i" | "--icon" | "-n" | "--app-icon" => card.icon = value()?,
            "-a" | "--app-name" => card.app_name = value()?,
            "-t" | "--expire-time" => {
                card.expires = number(value()?)?.try_into().unwrap_or(i32::MAX);
            }
            "-r" | "--replace-id" => card.replaces = number(value()?)?,
            "-h" | "--hint" => {
                let hint = value()?;
                if let [_, "image-path", image] = hint.splitn(3, ':').collect::<Vec<_>>()[..] {
                    image.clone_into(&mut card.image);
                }
            }
            "-c" | "--category" | "-A" | "--action" => drop(value()?),
            "-p" | "--print-id" => card.print_id = true,
            "-e" | "--transient" => card.transient = true,
            "-w" | "--wait" => {}
            "--" => words.extend(rest.by_ref()),
            _ if arg.len() > 1 && arg.starts_with('-') => {
                return Err(format!("Unknown option {arg}"));
            }
            _ => words.push(arg),
        }
    }
    match words[..] {
        [headline] => headline.clone_into(&mut card.headline),
        [headline, body] => {
            headline.clone_into(&mut card.headline);
            card.body = body.replace("\\n", "\n");
        }
        [] => return Err("No summary specified.".into()),
        _ => return Err("Invalid number of options.".into()),
    }
    card.check()?;
    Ok(card)
}

pub fn notify_send(args: &[String]) -> Outcome {
    deliver_card(&from_notify_send(args)?)
}

/// `omarchy-notification-dismiss <summary>`
pub fn dismiss(args: &[String]) -> Outcome {
    let summary = args
        .first()
        .ok_or("Usage: omarchy-notification-dismiss <summary>")?;
    ipc::call_quietly(&["notifications", "dismiss", summary]);
    Ok(0)
}

/// A notification from one of our own commands.
pub fn deliver(glyph: &str, headline: &str, body: &str, urgency: &str) -> Result<(), CallError> {
    let card = Notification {
        glyph: glyph.into(),
        headline: headline.into(),
        body: body.into(),
        urgency: urgency.into(),
        ..Notification::default()
    };
    card.show().map(drop)
}

/// Say that something didn't work, the way Omarchy's scripts do.
pub fn failure(headline: &str, body: &str) {
    let card = Notification {
        urgency: "critical".into(),
        headline: headline.into(),
        body: body.into(),
        ..Notification::default()
    };
    let _ = card.show();
}

/// The same JSON in plain ASCII. It gets to the shell as an argument of `qs`, which
/// reads those in Windows' old code page and turns the rest into question marks.
fn ascii(json: &str) -> String {
    let mut plain = String::with_capacity(json.len());
    for letter in json.chars() {
        if letter.is_ascii() {
            plain.push(letter);
        } else {
            for unit in letter.encode_utf16(&mut [0; 2]) {
                plain.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    plain
}

/// Say that something is set in Windows' own settings. A click opens that page.
/// Asking again replaces the card instead of adding another.
pub fn point_to_settings(
    glyph: &str,
    headline: &str,
    body: &str,
    page: &str,
) -> Result<(), CallError> {
    ipc::call_quietly(&["notifications", "dismiss", headline]);
    let card = Notification {
        glyph: glyph.into(),
        headline: headline.into(),
        body: body.into(),
        transient: true,
        click: vec!["xdg-open".into(), page.into()],
        ..Notification::default()
    };
    card.show().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_sends_options_are_read_in_every_way_they_are_written() {
        let card = |words: &[&str]| {
            let args: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            from_notify_send(&args)
        };
        let plain = card(&["Done", r"one\ntwo"]).unwrap();
        assert_eq!(
            (&*plain.app_name, &*plain.urgency),
            ("notify-send", "normal")
        );
        assert_eq!((&*plain.headline, &*plain.body), ("Done", "one\ntwo"));
        let full = card(&[
            "Backup",
            "-u",
            "critical",
            "-t5000",
            "--app-name=Kopia",
            "-h",
            "string:image-path:/a:b",
            "-h",
            "int:value:5",
            "-A",
            "open=Open",
            "--",
            "-5 files",
        ]);
        let full = full.unwrap();
        assert_eq!((&*full.app_name, &*full.urgency), ("Kopia", "critical"));
        assert_eq!((full.expires, &*full.image), (5000, "/a:b"));
        assert_eq!((&*full.headline, &*full.body), ("Backup", "-5 files"));
        assert!(card(&["-u"]).is_err());
        assert!(card(&["-é", "x"]).is_err());
        assert!(card(&[]).is_err());
    }

    fn card(words: &[&str]) -> Result<Notification, String> {
        let args: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        Ok(parse(&args)?.expect("not a question for help"))
    }

    #[test]
    fn letters_and_icons_get_through_an_old_code_page() {
        let card = card(&["-g", "󰍹", "Größe", "日本"]).unwrap();
        let sent = ascii(&card.call().to_string());
        assert!(sent.is_ascii());
        assert_eq!(serde_json::from_str::<Value>(&sent).unwrap(), card.call());
    }

    #[test]
    fn the_shell_gets_what_omarchys_script_would_send() {
        // Recorded from the script itself, with a `busctl` that wrote down its arguments.
        let recorded = [
            (
                &[
                    "--sticky",
                    "-g",
                    "G",
                    "--body-text",
                    "a <b> & \"c\"",
                    "New monitor",
                    "--action",
                    "Keep it",
                    "hyprctl",
                    "winmakase/placeholder",
                    "keep",
                    "--action",
                    "Ignore it",
                    "hyprctl",
                    "winmakase/placeholder",
                    "ignore",
                    "--with",
                    "Panel 00002+",
                ][..],
                r#"{"app_name":"omarchy-action","replaces_id":0,"app_icon":"","summary":"New monitor","body":"a <b> & \"c\"","expire_timeout":-1,"hints":{"urgency":0,"omarchy-plain-body":true,"omarchy-glyph":"G","omarchy-sticky":true,"omarchy-actions":"[{\"label\":\"Keep it\",\"argv\":[\"hyprctl\",\"winmakase/placeholder\",\"keep\",\"Panel 00002+\"]},{\"label\":\"Ignore it\",\"argv\":[\"hyprctl\",\"winmakase/placeholder\",\"ignore\",\"Panel 00002+\"]}]","omarchy-exec-argv":"[\"hyprctl\",\"winmakase/placeholder\",\"keep\",\"Panel 00002+\"]"}}"#,
            ),
            (
                &[
                    "-u",
                    "critical",
                    "-t",
                    "30000",
                    "--transient",
                    "--image",
                    "/t/a b.png",
                    "-r",
                    "7",
                    "Saved",
                    "-50% off",
                    "--exec",
                    "omarchy-agent",
                    "--agent",
                    "pi",
                    "--with",
                ][..],
                r#"{"app_name":"omarchy-action","replaces_id":7,"app_icon":"","summary":"Saved","body":"-50% off","expire_timeout":30000,"hints":{"urgency":2,"image-path":"/t/a b.png","transient":true,"omarchy-exec-argv":"[\"omarchy-agent\",\"--agent\",\"pi\",\"--with\"]"}}"#,
            ),
            (
                &[
                    "Reminder",
                    "5 minutes",
                    "-g",
                    "G",
                    "--app-name",
                    "Taildrop",
                    "-i",
                    "battery-caution",
                ][..],
                r#"{"app_name":"Taildrop","replaces_id":0,"app_icon":"battery-caution","summary":"Reminder","body":"5 minutes","expire_timeout":-1,"hints":{"urgency":0,"omarchy-glyph":"G"}}"#,
            ),
        ];
        for (words, expected) in recorded {
            // The order of the names inside the text of a hint means nothing.
            let read = |mut call: Value| {
                for hint in ["omarchy-actions", "omarchy-exec-argv"] {
                    if let Some(text) = call["hints"][hint].as_str() {
                        call["hints"][hint] = serde_json::from_str(text).unwrap();
                    }
                }
                call
            };
            let sent = card(words).unwrap().call();
            assert_eq!(read(sent), read(serde_json::from_str(expected).unwrap()));
        }
    }

    #[test]
    fn text_that_looks_like_an_option_is_still_text() {
        let body = |words: &[&str]| card(words).unwrap().body;
        assert_eq!(body(&["Sale", "-50% off"]), "-50% off");
        assert_eq!(body(&["Oven", "--help"]), "--help");
        assert_eq!(body(&["Head", "--with"]), "--with");
        assert_eq!(body(&["Head", "--exec", "omarchy-menu"]), "");
        assert_eq!(body(&["Head", "--sticky"]), "");
        assert!(card(&["--body-text", "", "Head", "more"]).is_err());
    }

    #[test]
    fn a_command_that_is_not_one_is_refused() {
        for words in [
            &["Head", "--exec"][..],
            &["Head", "--exec", "rm file"],
            &["Head", "--action", "A"],
            &["Head", "--action", "A", "rm file"],
            &["Head", "--action", "A", "x", "--exec", "y"],
            &["Head", "body", "--with", "x"],
            &[
                "Head", "--action", "A", "x", "--action", "B", "x", "--action", "C", "x",
                "--action", "D", "x",
            ],
        ] {
            assert!(card(words).is_err(), "{words:?}");
        }
    }
}
