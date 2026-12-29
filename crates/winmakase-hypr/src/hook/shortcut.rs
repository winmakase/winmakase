//! Opt-in timing records. Decide whether a shortcut is safe to name before
//! deriving any label. Never translate input through the user's layout.
use super::*;

fn masks(bits: u8) -> u32 {
    MODIFIERS
        .iter()
        .enumerate()
        .filter(|(i, _)| bits & (1 << i) != 0)
        .fold(0, |mods, (_, (mask, _))| mods | mask)
}

fn states(bits: u8) -> String {
    // Left and right, in the order in MODIFIERS.
    let pair = |i: u32| ["-", "L", "R", "LR"][((bits >> i) & 3) as usize];
    format!(
        "ctrl:{},alt:{},shift:{},win:{}",
        pair(2),
        pair(4),
        pair(0),
        pair(6)
    )
}

fn name(code: u16) -> String {
    match code {
        0x30..=0x39 | 0x41..=0x5A => char::from(code as u8).to_string(),
        VK_F1..=VK_F24 => format!("F{}", code - VK_F1 + 1),
        VK_NUMPAD0..=VK_NUMPAD9 => format!("KP{}", code - VK_NUMPAD0),
        VK_TAB => "TAB".into(),
        VK_ESCAPE => "ESC".into(),
        VK_RETURN => "RETURN".into(),
        VK_SPACE => "SPACE".into(),
        VK_BACK => "BACKSPACE".into(),
        VK_INSERT => "INSERT".into(),
        VK_DELETE => "DELETE".into(),
        VK_HOME => "HOME".into(),
        VK_END => "END".into(),
        VK_PRIOR => "PAGEUP".into(),
        VK_NEXT => "PAGEDOWN".into(),
        VK_LEFT => "LEFT".into(),
        VK_RIGHT => "RIGHT".into(),
        VK_UP => "UP".into(),
        VK_DOWN => "DOWN".into(),
        VK_OEM_2 => "SLASH".into(),
        _ => format!("VK{code:02X}"),
    }
}

impl Hook {
    // Treat either source reporting AltGr as a veto, including an Alt and
    // a Ctrl seen by different sources.
    pub(super) fn private_input(&self, key: &KBDLLHOOKSTRUCT, windows: u8) -> bool {
        let either = self.says.held.load(Ordering::SeqCst) | windows;
        // Alt+0169 and similar sequences type a character. With Num Lock
        // off, the keypad can report navigation keys at the same positions.
        let digit = matches!(key.vkCode as u16, VK_NUMPAD0..=VK_NUMPAD9)
            || key.flags & LLKHF_EXTENDED == 0
                && matches!(key.scanCode, 0x47..=0x49 | 0x4b..=0x4d | 0x4f..=0x52);
        either & Held::bits(|code| code == VK_RMENU) != 0
            || masks(either) & (CTRL | ALT) == CTRL | ALT
            || digit && masks(either) & ALT != 0
    }

    pub(super) fn shortcut(
        &self,
        key: &KBDLLHOOKSTRUCT,
        windows: u8,
        sent: bool,
        kept: bool,
        first: bool,
    ) {
        let code = key.vkCode as u16;
        if matches!(code, CLAIM..=0x9f | VK_PACKET | VK_PROCESSKEY) {
            return;
        }
        let held = self.says.held.load(Ordering::SeqCst);
        let participating = if sent {
            windows
        } else {
            let down = (windows & !self.says.typing()) | self.says.lifted();
            let wins = Held::bits(|c| WINS.contains(&c));
            (down & !wins) | (held & wins)
        };
        let mods = masks(participating);
        // A lost Super release must not turn the rest of a sentence into
        // shortcuts. A lifted modifier on its own isn't evidence of one either.
        if mods & (CTRL | ALT | SUPER) == 0
            || mods & SUPER == 0 && masks(windows) & (CTRL | ALT) == 0
            || !sent && !kept && !first && mods & SUPER != 0
        {
            return;
        }
        let mut actions = Vec::new();
        if !sent {
            for entry in self.table.matching(place(key), code, mods) {
                if let Some(action) = self.table.actions.get(&entry.id) {
                    actions.push(action.as_str());
                }
            }
        }
        let result = match (sent, actions.is_empty(), kept) {
            (true, _, _) => "sent",
            (_, false, true) => "bound",
            (_, false, false) => "bound+passed",
            (_, true, true) => "swallowed",
            (_, true, false) => "passed",
        };
        let label = Chord {
            mods,
            name: name(code),
            key: Some(Key::Virtual(code)),
        }
        .label();
        let mut line = Span::new("shortcut").name(&label).always().uncounted();
        line.set("result", result);
        if !actions.is_empty() {
            line.set("action", actions.join(","));
        }
        line.set("held", states(held));
        // How long at least one modifier of this chord was already down. Use the
        // input timestamps, even if the hook was late. Never time our own injection.
        if !sent {
            let keys = self.modifiers.iter().chain(&self.held);
            let ages = keys
                .filter(|key| participating & Held::bits(|code| code == key.code) != 0)
                .filter_map(|key| key.pressed)
                .map(|pressed| key.time.wrapping_sub(pressed));
            if let Some(ms) = ages.max() {
                line.set("held_ms", ms);
            }
        }
        line.set("windows", states(windows));
        let class = (self.keyboard.front)()
            .map(native::window_class)
            .unwrap_or_default();
        line.set("class", if class.is_empty() { "none" } else { &class });
    }
}
