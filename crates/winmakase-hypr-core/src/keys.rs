//! Key chords as Omarchy's config writes them, and what the keyboard hook looks
//! them up in. No Windows calls here, only its numbers for keys.

use std::collections::HashMap;

pub const SHIFT: u32 = 1;
pub const CTRL: u32 = 4;
pub const ALT: u32 = 8;
pub const SUPER: u32 = 64;

/// Windows' numbers for the buttons of the mouse, as for keys.
pub const LEFT_BUTTON: u16 = 0x01;
pub const RIGHT_BUTTON: u16 = 0x02;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A Windows virtual-key code: the letter, wherever the layout has it.
    Virtual(u16),
    /// A place on the keyboard, whatever the layout prints there.
    Scan(u16),
    /// The wheel, turned towards the hand or away from it.
    Wheel { down: bool },
}

impl Key {
    pub fn is_mouse(self) -> bool {
        matches!(
            self,
            Self::Wheel { .. } | Self::Virtual(LEFT_BUTTON | RIGHT_BUTTON)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub mods: u32,
    /// The key as the config wrote it.
    pub name: String,
    /// None for what our hooks do not see or do nothing with: lid switches, brightness
    /// keys, the other buttons of the mouse.
    pub key: Option<Key>,
}

impl Chord {
    /// That of the key at this place, as a config would write it.
    pub fn at(mods: u32, scan: u16) -> Self {
        Self {
            mods,
            name: format!("code:{}", scan + 8),
            key: Some(Key::Scan(scan)),
        }
    }

    /// As it reads on the keyboard: `SUPER+SHIFT+2`, where the config has code:11.
    pub fn label(&self) -> String {
        const MODS: [(u32, &str); 4] = [
            (SUPER, "SUPER"),
            (CTRL, "CTRL"),
            (ALT, "ALT"),
            (SHIFT, "SHIFT"),
        ];
        let key = match self.key {
            Some(Key::Scan(scan)) if self.name.starts_with("code:") => match scan {
                2..=11 => ((scan - 1) % 10).to_string(),
                12 => "minus".into(),
                13 => "equal".into(),
                _ => self.name.clone(),
            },
            _ => self.name.clone(),
        };
        let mods = MODS.iter().filter(|(mask, _)| self.mods & mask != 0);
        let mut parts: Vec<&str> = mods.map(|(_, name)| *name).collect();
        parts.push(&key);
        parts.join("+")
    }
}

/// X11's number for a key is Linux's plus eight, and Linux's are a PC keyboard's
/// scan codes up to 88.
fn by_code(code: u16) -> Option<Key> {
    match code.checked_sub(8)? {
        scan @ 1..=88 => Some(Key::Scan(scan)),
        // The Copilot key sends Shift+Win+F23.
        193 => Some(Key::Virtual(0x86)),
        _ => None,
    }
}

fn by_name(name: &str) -> Option<Key> {
    let lower = name.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    if let [only] = bytes
        && only.is_ascii_alphanumeric()
    {
        return Some(Key::Virtual(u16::from(only.to_ascii_uppercase())));
    }
    if let Some(number) = lower.strip_prefix('f').and_then(|n| n.parse::<u16>().ok())
        && (1..=24).contains(&number)
    {
        return Some(Key::Virtual(0x6F + number));
    }
    if let Some(digit) = lower
        .strip_prefix("kp_")
        .and_then(|n| n.parse::<u16>().ok())
        && digit <= 9
    {
        return Some(Key::Virtual(0x60 + digit));
    }
    if let "mouse_down" | "mouse_up" = lower.as_str() {
        let down = lower == "mouse_down";
        return Some(Key::Wheel { down });
    }
    let code = match lower.as_str() {
        // Linux' number for the left button of the mouse. Windows has it among the keys.
        "mouse:272" => LEFT_BUTTON,
        "mouse:273" => RIGHT_BUTTON,
        "return" | "enter" | "kp_enter" => 0x0D,
        "space" => 0x20,
        "tab" | "iso_left_tab" => 0x09,
        "escape" | "esc" => 0x1B,
        "backspace" => 0x08,
        "delete" => 0x2E,
        "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "prior" | "page_up" | "pageup" => 0x21,
        "next" | "page_down" | "pagedown" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "print" => 0x2C,
        "pause" => 0x13,
        "scroll_lock" => 0x91,
        "caps_lock" => 0x14,
        "menu" => 0x5D,
        "semicolon" => 0xBA,
        "equal" => 0xBB,
        "comma" => 0xBC,
        "minus" => 0xBD,
        "period" => 0xBE,
        "slash" => 0xBF,
        "grave" => 0xC0,
        "bracketleft" => 0xDB,
        "backslash" => 0xDC,
        "bracketright" => 0xDD,
        "apostrophe" => 0xDE,
        "kp_multiply" => 0x6A,
        "kp_add" => 0x6B,
        "kp_subtract" => 0x6D,
        "kp_decimal" => 0x6E,
        "kp_divide" => 0x6F,
        "alt_r" | "iso_level3_shift" => 0xA5,
        "alt_l" => 0xA4,
        "shift_l" => 0xA0,
        "shift_r" => 0xA1,
        "control_l" => 0xA2,
        "control_r" => 0xA3,
        "xf86audiomute" => 0xAD,
        "xf86audiolowervolume" => 0xAE,
        "xf86audioraisevolume" => 0xAF,
        "xf86audionext" => 0xB0,
        "xf86audioprev" => 0xB1,
        "xf86audiostop" => 0xB2,
        // Windows has one key for both.
        "xf86audioplay" | "xf86audiopause" => 0xB3,
        "xf86calculator" => 0xB7,
        _ => return None,
    };
    Some(Key::Virtual(code))
}

/// Reads `SUPER + SHIFT + code:11`. Names of modifiers may also be run together
/// with spaces, as Hyprland's older syntax had them.
pub fn parse(text: &str) -> Chord {
    let (mut mods, mut name) = (0, String::new());
    // "switch:on:Lid Switch" has a space of its own.
    let parts: Vec<&str> = if text.trim_start().starts_with("switch:") {
        vec![text]
    } else {
        text.split(['+', ',', ' ']).collect()
    };
    for part in parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        match part.to_ascii_uppercase().as_str() {
            "SUPER" | "WIN" | "LOGO" | "MOD4" => mods |= SUPER,
            "SHIFT" => mods |= SHIFT,
            "CTRL" | "CONTROL" => mods |= CTRL,
            "ALT" | "MOD1" => mods |= ALT,
            _ => part.clone_into(&mut name),
        }
    }
    let key = match name.strip_prefix("code:") {
        Some(code) => code.parse().ok().and_then(by_code),
        None => by_name(&name),
    };
    Chord { mods, name, key }
}

impl Chord {
    /// The same keys, however each was written.
    pub fn same(&self, other: &Self) -> bool {
        self.mods == other.mods
            && if self.key.is_some() {
                self.key == other.key
            } else {
                self.name.eq_ignore_ascii_case(&other.name)
            }
    }

    /// As [`same`](Self::same), or both read as the same on a keyboard: Omarchy has the 2 as
    /// code:11.
    pub fn reads_as(&self, other: &Self) -> bool {
        self.same(other) || self.label().eq_ignore_ascii_case(&other.label())
    }

    /// X11's number for a `code:` key, and 0 for a named one.
    pub fn code(&self) -> u32 {
        let code = self.name.strip_prefix("code:");
        code.and_then(|code| code.parse().ok()).unwrap_or(0)
    }
}

/// The key to press for a name, for sending keys to a window.
pub fn virtual_key(name: &str) -> Option<Key> {
    parse(name).key
}

/// One bind, as the hook needs it.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub id: i64,
    pub mods: u32,
    pub ignore_mods: bool,
    /// Runs when the key comes up, not when it goes down.
    pub on_release: bool,
    /// Wants to hear of the key coming up as well.
    pub both: bool,
    pub repeating: bool,
    /// Lets the key through to the window too.
    pub passes: bool,
}

/// Every enabled bind, by key.
#[derive(Clone, Debug, Default)]
pub struct Table {
    keys: HashMap<Key, Vec<Entry>>,
    pub actions: HashMap<i64, String>,
    /// How long after a turn of the wheel the next one is for no bind, in milliseconds.
    pub scroll_delay: u32,
}

impl Table {
    pub fn add(&mut self, key: Key, entry: Entry) {
        self.keys.entry(key).or_default().push(entry);
    }

    /// The binds a key press concerns, matched on place and on meaning.
    pub fn matching(&self, scan: u16, code: u16, mods: u32) -> impl Iterator<Item = &Entry> {
        let keys = [Key::Virtual(code), Key::Scan(scan)].into_iter();
        keys.flat_map(move |key| self.on(key, mods))
    }

    /// The binds that are on this one.
    pub fn on(&self, key: Key, mods: u32) -> impl Iterator<Item = &Entry> {
        let its = self.keys.get(&key).into_iter().flatten();
        its.filter(move |entry| entry.ignore_mods || entry.mods == mods)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_read_as_omarchy_writes_them() {
        let two = parse("SUPER + SHIFT + code:11");
        assert_eq!((two.mods, two.key), (SUPER | SHIFT, Some(Key::Scan(3))));
        assert_eq!(two.label(), "SUPER+SHIFT+2");
        assert_eq!(Chord::at(SUPER | SHIFT, 3), two);
        assert_eq!(parse("SUPER + comma").key, Some(Key::Virtual(0xBC)));
        assert_eq!(parse("SUPER + PERIOD").key, parse("super + period").key);
        assert_eq!(
            parse("SUPER + SHIFT + code:201").key,
            Some(Key::Virtual(0x86))
        );
        assert_eq!(parse("ALT + Alt_R").mods, ALT);
        assert_eq!(parse("switch:on:Lid Switch").key, None);
        // Hyprland's names for them, of which "down" is towards the hand.
        for (name, down) in [("mouse_down", true), ("mouse_up", false)] {
            let wheel = parse(&format!("SUPER + {name}"));
            assert_eq!(wheel.key, Some(Key::Wheel { down }));
        }
        assert_eq!(parse("SUPER + mouse:272").key, Some(Key::Virtual(1)));
        assert_eq!(parse("SUPER + mouse:273").key, Some(Key::Virtual(2)));
        assert!(parse("SUPER SHIFT, A").same(&parse("SUPER + SHIFT + a")));
        assert!(!parse("XF86WebCam").same(&parse("XF86Display")));
    }

    #[test]
    fn a_chord_needs_exactly_its_modifiers() {
        let mut table = Table::default();
        let entry = |id, mods, ignore_mods| Entry {
            id,
            mods,
            ignore_mods,
            on_release: false,
            both: false,
            repeating: false,
            passes: false,
        };
        table.add(Key::Scan(3), entry(1, SUPER, false));
        table.add(Key::Virtual(0xA5), entry(2, ALT, true));
        let ids = |scan, code, mods| -> Vec<i64> {
            table
                .matching(scan, code, mods)
                .map(|entry| entry.id)
                .collect()
        };
        assert_eq!(ids(3, 0x32, SUPER), [1]);
        assert!(ids(3, 0x32, SUPER | SHIFT).is_empty());
        assert_eq!(ids(0x38, 0xA5, 0), [2]);
    }
}
