//! Every monitor there has been, and the one that only fills in for the others.
//!
//! While a KVM switch or a dock is elsewhere it can show Windows a screen that nobody sees,
//! and every window moves there. What tells it from a real one is not its name but when it
//! comes: alone, in the moment all the others go, and it goes when they are back, and nobody
//! has used the computer meanwhile. A laptop that is docked with its lid closed looks the
//! same, if nobody touches it. But no switch takes a laptop's own screen away.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// Whether to ask. Not yet: a notification has no buttons on Windows, and this question is
/// asked only once. When it does, docs/kvm-and-docks.md should say that we ask.
const ASKS: bool = false;
/// Monitors that are there for this long are not on their way in or out.
const SETTLED: Duration = Duration::from_secs(10);
/// A key or the mouse this close to a change had to do with the change.
const CHANGE: Duration = Duration::from_secs(5);

/// A monitor that is there.
#[derive(Clone, Debug)]
pub struct Shown {
    pub description: String,
    /// Make and model, or nothing if it does not say.
    pub name: String,
    /// The config switches it off.
    pub off: bool,
    /// A laptop's own.
    pub built_in: bool,
}

/// When something is looked at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// Since we started.
    pub at: Duration,
    /// When the keyboard or the mouse was last used, on the same clock.
    pub used: Duration,
    /// Seconds since 1970.
    pub date: u64,
}

#[derive(Clone, Debug, Default)]
struct Known {
    name: String,
    last: u64,
    /// It was there together with another one.
    beside: bool,
    asked: bool,
}

/// The time one monitor was there alone, instead of all the others.
struct Away {
    who: String,
    gone: Vec<String>,
    since: Duration,
    until: Option<Duration>,
    /// When somebody first used the keyboard or the mouse.
    used: Option<Duration>,
}

pub struct Met {
    file: Option<PathBuf>,
    known: BTreeMap<String, Known>,
    now: Vec<String>,
    /// One of them is a laptop's own.
    laptop: bool,
    since: Duration,
    away: Option<Away>,
    /// The one to ask about when things have settled.
    ask: Option<String>,
    pub asks: bool,
}

impl Met {
    /// With what the file says of earlier sessions.
    pub fn new(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().map(std::fs::read_to_string);
        let text = text.and_then(Result::ok).unwrap_or_default();
        let list: Value = serde_json::from_str(&text).unwrap_or_default();
        let known = list.as_object().into_iter().flatten();
        let known = known.map(|(who, said)| {
            let known = Known {
                name: said["name"].as_str().unwrap_or_default().to_owned(),
                last: said["lastSeen"].as_u64().unwrap_or_default(),
                beside: said["besideOthers"] == true,
                asked: said["asked"] == true,
            };
            (who.clone(), known)
        });
        Self {
            known: known.collect(),
            file,
            now: Vec::new(),
            laptop: false,
            since: Duration::ZERO,
            away: None,
            ask: None,
            asks: ASKS,
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let list = self.known.iter().map(|(who, known)| {
            let said = json!({
                "name": known.name,
                "lastSeen": known.last,
                "besideOthers": known.beside,
                "asked": known.asked,
            });
            (who.clone(), said)
        });
        let text = format!("{:#}\n", Value::Object(list.collect()));
        let new = file.with_extension("new");
        let write = || {
            std::fs::create_dir_all(file.parent().unwrap_or(file))?;
            std::fs::write(&new, text)?;
            std::fs::rename(&new, file)
        };
        if let Err(error) = write() {
            crate::log::warn(&format!("{}: {error}", file.display()));
        }
    }

    /// Takes in which monitors there are. Now and then that is one to ask about: it comes
    /// back once, when the person is in front of the others again.
    pub fn look(&mut self, shown: &[Shown], moment: Moment) -> Option<String> {
        let Moment { at, used, date } = moment;
        let mut now: Vec<String> = shown.iter().map(|m| m.description.clone()).collect();
        now.sort();
        // Windows between two sets of monitors.
        if now.is_empty() {
            return None;
        }
        if let Some(away) = &mut self.away
            && away.until.is_none()
            && used > away.since + CHANGE
        {
            away.used.get_or_insert(used);
        }
        let settled = at.saturating_sub(self.since) >= SETTLED;
        if now == self.now {
            return self.question(settled);
        }

        self.note(settled, date);
        for monitor in shown {
            let known = self.known.entry(monitor.description.clone()).or_default();
            known.name.clone_from(&monitor.name);
            known.last = date;
        }
        let before = std::mem::replace(&mut self.now, now);
        self.since = at;
        let laptop = shown.iter().any(|m| m.built_in);
        let lid = std::mem::replace(&mut self.laptop, laptop) || laptop;
        self.follow(before, shown, at, lid);
        self.save();
        None
    }

    /// They were there until now.
    fn note(&mut self, settled: bool, date: u64) {
        let together = settled && self.now.len() > 1;
        for who in &self.now {
            let known = self.known.entry(who.clone()).or_default();
            known.last = date;
            known.beside |= together;
        }
    }

    /// The session ends.
    pub fn close(&mut self, moment: Moment) {
        self.note(moment.at.saturating_sub(self.since) >= SETTLED, moment.date);
        self.save();
    }

    /// Whether this change begins or ends a time away. It begins none if it may be a lid.
    fn follow(&mut self, before: Vec<String>, shown: &[Shown], at: Duration, lid: bool) {
        let now = &self.now;
        if let Some(away) = &mut self.away {
            away.until.get_or_insert(at);
        }
        let away = self.away.take_if(|away| {
            !now.contains(&away.who) && away.gone.iter().all(|other| now.contains(other))
        });
        if let Some(away) = away {
            let until = away.until.unwrap_or(at);
            if away.used.is_none_or(|used| used + CHANGE >= until) {
                self.ask = Some(away.who);
            }
            return;
        }
        // The others may come back one at a time.
        let returning = |who: &String| self.away.as_ref().is_some_and(|a| a.gone.contains(who));
        if let [only] = shown
            && !lid
            && !only.off
            && !only.name.is_empty()
            && !before.is_empty()
            && !before.contains(&only.description)
            && !returning(&only.description)
        {
            self.away = Some(Away {
                who: only.description.clone(),
                gone: before,
                since: at,
                until: None,
                used: None,
            });
        }
    }

    fn question(&mut self, settled: bool) -> Option<String> {
        let who = self.ask.as_ref().filter(|_| settled && self.asks)?;
        if self.now.contains(who) {
            return None;
        }
        let who = self.ask.take()?;
        let known = self.known.get_mut(&who)?;
        if known.beside || known.asked {
            return None;
        }
        known.asked = true;
        self.save();
        Some(who)
    }

    pub fn was_asked_about(&self, who: &str) -> bool {
        self.known.get(who).is_some_and(|known| known.asked)
    }

    /// As much of a monitor's description as no other one begins with.
    pub fn short<'a>(&'a self, who: &'a str) -> &'a str {
        let name = self.known.get(who).map_or("", |known| &known.name);
        let mut others = self.known.keys().filter(|other| *other != who);
        let alone = !others.any(|other| other.starts_with(name));
        if alone && !name.is_empty() && who.starts_with(name) {
            name
        } else {
            who
        }
    }

    /// Monitors that were there once: description, make and model, and when it was.
    pub fn gone(&self) -> impl Iterator<Item = (&str, &str, u64)> {
        let gone = self.known.iter().filter(|(who, _)| !self.now.contains(who));
        gone.map(|(who, known)| (who.as_str(), known.name.as_str(), known.last))
    }
}

/// How long ago, for someone who wants to know which cable it was.
pub fn ago(seconds: u64) -> String {
    let (count, unit) = match seconds {
        0..60 => return "just now".into(),
        60..3600 => (seconds / 60, "minute"),
        3600..86_400 => (seconds / 3600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{s} ago")
}

/// The line that switches a monitor off, in Hyprland's own words. What a monitor says of
/// itself is anybody's text, so only plain characters stand for themselves.
pub fn line(short: &str) -> String {
    let mut text = String::new();
    for byte in short.bytes() {
        match byte {
            b' '..=b'~' if !b"\"\\".contains(&byte) => text.push(byte.into()),
            _ => text += &format!("\\{byte:03}"),
        }
    }
    format!("hl.monitor({{ output = \"desc:{text}\", disabled = true }})")
}

/// That line with a word on where it came from.
pub fn entry(short: &str, day: &str) -> String {
    let line = line(short);
    format!(
        "-- Winmakase added this on {day}, because you chose \"Ignore it\" for a screen that was
-- only there while your monitors were away, as a KVM switch or a dock shows one. Delete
-- the line to use that screen again.
{line}
"
    )
}

fn quoted(text: &str) -> String {
    let plain: String = text.chars().filter(|c| !c.is_control()).collect();
    format!("'{}'", plain.replace('\'', r"'\''"))
}

/// The question as one of Omarchy's scripts would ask it. A click beside the buttons is
/// the first of them, so that is the one that changes nothing.
pub fn question(short: &str, who: &str) -> String {
    let text = format!(
        "\"{short}\" was the only one while your monitors were away, and went when they came \
         back. KVM switches and docks do that. If you ignore it, your windows stay where they \
         are next time."
    );
    format!(
        "omarchy-notification-send --sticky -g 󰍹 --body-text {} 'Ignore this screen from now on?' \
         --action 'Keep it' hyprctl winmakase/placeholder keep \
         --action 'Ignore it' hyprctl winmakase/placeholder ignore --with {}",
        quoted(&text),
        quoted(who)
    )
}

/// For when the line cannot be written.
pub fn by_hand(short: &str, why: &str) -> String {
    let text = format!(
        "{why}. To ignore it, add this line to your Hyprland config: {}",
        line(short)
    );
    format!(
        "omarchy-notification-send --sticky -u normal -g 󰍹 --body-text {} 'That screen is not ignored yet'",
        quoted(&text)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    const NOBODY: Range<u64> = 0..0;
    const DELL: &str = "DEL Panel 0001 7MT0186418SE";
    const WIDE: &str = "GSM Panel 00002+ 16843009";
    const TALL: &str = "GSM Panel 03 16843009";
    const KVM: &str = "TXD HDMI 16843009";
    const PANEL: &str = "BOE 0x0A9D";

    struct Desk {
        met: Met,
        moment: Moment,
        asked: Vec<String>,
    }

    impl Desk {
        fn new() -> Self {
            let mut met = Met::new(None);
            met.asks = true;
            let moment = Moment::default();
            let asked = Vec::new();
            Self { met, moment, asked }
        }

        /// These monitors for so many seconds, looked at every two, with somebody typing
        /// during some of them.
        fn show(&mut self, monitors: &[&str], seconds: u64, typing: Range<u64>) -> &mut Self {
            let shown = monitors.iter().map(|who| Shown {
                description: (*who).into(),
                name: who.rsplit_once(' ').unwrap().0.into(),
                off: false,
                built_in: *who == PANEL,
            });
            let shown: Vec<Shown> = shown.collect();
            let start = self.moment.at;
            for second in (0..seconds).step_by(2) {
                self.moment.at = start + Duration::from_secs(second);
                if typing.start <= second && !typing.is_empty() {
                    let last = second.min(typing.end);
                    self.moment.used = start + Duration::from_secs(last);
                }
                self.asked.extend(self.met.look(&shown, self.moment));
            }
            self.moment.at = start + Duration::from_secs(seconds);
            self
        }
    }

    /// Eleven seconds, as recorded on a real desk on 2026-12-23.
    #[test]
    fn a_kvm_switch_and_back_asks_once() {
        let mut desk = Desk::new();
        let all = [WIDE, DELL, TALL];
        // He presses the switch, and moves the mouse a moment before the picture is back.
        desk.show(&all, 600, 0..600).show(&[KVM], 11, 8..11);
        assert_eq!(desk.asked, [""; 0]);
        desk.show(&all, 60, 0..60);
        assert_eq!(desk.asked, [KVM]);
        desk.show(&[KVM], 3600, NOBODY).show(&all, 60, 0..60);
        assert_eq!(desk.asked, [KVM]);
        assert_eq!(desk.met.short(KVM), "TXD HDMI");
    }

    #[test]
    fn real_monitors_are_not_asked_about() {
        // A second one is plugged in and out.
        let mut desk = Desk::new();
        desk.show(&[WIDE], 60, NOBODY)
            .show(&[WIDE, DELL], 60, NOBODY);
        desk.show(&[WIDE], 60, NOBODY);
        // The lid closes on a laptop with a monitor beside it.
        desk.show(&[PANEL, TALL], 60, NOBODY)
            .show(&[TALL], 60, NOBODY);
        desk.show(&[PANEL, TALL], 60, NOBODY);
        assert_eq!(desk.asked, [""; 0]);
        // The same laptop is closed first and docked then, twice, and nobody touches it.
        let mut desk = Desk::new();
        for _ in 0..2 {
            desk.show(&[PANEL], 60, NOBODY).show(&[TALL], 60, NOBODY);
        }
        desk.show(&[PANEL], 60, NOBODY);
        assert_eq!(desk.asked, [""; 0]);
        // A desk computer is moved to another monitor, and somebody works there.
        let mut desk = Desk::new();
        desk.show(&[WIDE], 60, NOBODY).show(&[TALL], 60, 0..60);
        desk.show(&[WIDE], 60, NOBODY);
        assert_eq!(desk.asked, [""; 0]);
        // The one that was there beside another counts as real when it is there alone.
        let mut desk = Desk::new();
        desk.show(&[WIDE, KVM], 60, NOBODY)
            .show(&[WIDE], 60, NOBODY);
        desk.show(&[KVM], 60, NOBODY).show(&[WIDE], 60, NOBODY);
        assert_eq!(desk.asked, [""; 0]);
    }

    #[test]
    fn a_monitors_own_words_stay_words() {
        assert_eq!(
            line("A\" }) os.exit() --\\é"),
            r#"hl.monitor({ output = "desc:A\034 }) os.exit() --\092\195\169", disabled = true })"#
        );
        assert_eq!(quoted("it's\n$(x)"), r"'it'\''s$(x)'");
    }
}
