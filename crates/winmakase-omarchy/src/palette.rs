//! Turning a theme's `colors.toml` into every colour Omarchy's templates ask for.
//!
//! A port of `omarchy-theme-color` and `omarchy-theme-set-templates`, which take
//! a couple of dozen processes for what is arithmetic on forty short strings.
//! The two sets of rounding rules are theirs, and are kept apart on purpose: a
//! theme must come out the same colour here as on Linux.

use std::collections::BTreeMap;

pub type Colors = BTreeMap<String, String>;

type Rgb = [u8; 3];

fn hex(value: &str) -> Option<Rgb> {
    let digits = value.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

fn written([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn allowed(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "#(),._+/% -".contains(c))
}

/// The pairs a `colors.toml` spells out. Anything a palette would not hold is
/// left out: these values are pasted into other programs' configuration.
pub fn parse(text: &str) -> Colors {
    let mut colors = Colors::new();
    for line in text.lines() {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        let key: String = key.chars().filter(|c| !"\"' ".contains(*c)).collect();
        if key.is_empty() || key.starts_with('#') {
            continue;
        }
        let value = match value.find(['"', '\'']) {
            Some(open) => {
                let inside = &value[open + 1..];
                &inside[..inside.find(['"', '\'']).unwrap_or(inside.len())]
            }
            None => value.trim(),
        };
        let named = key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if named && allowed(value) {
            colors.insert(key, value.to_owned());
        }
    }
    colors
}

/// Halfway house between two colours, in hundredths of a percent.
fn blend(start: &str, end: &str, amount: u32) -> String {
    let (start, end) = (hex(start).unwrap_or_default(), hex(end).unwrap_or_default());
    let mut mixed = [0; 3];
    for ((out, from), to) in mixed.iter_mut().zip(start).zip(end) {
        let sum = u32::from(from) * (10_000 - amount) + u32::from(to) * amount;
        *out = ((sum + 5_000) / 10_000) as u8;
    }
    written(mixed)
}

struct Palette(Colors);

impl Palette {
    fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    fn first(&self, keys: &[&str]) -> String {
        keys.iter()
            .map(|key| self.get(key))
            .find(|value| !value.is_empty())
            .unwrap_or("")
            .to_owned()
    }

    fn set(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }

    /// Give `key` the first of these that is set, unless it has a value.
    fn default(&mut self, key: &str, from: &[&str]) {
        if self.get(key).is_empty() {
            let value = self.first(from);
            self.set(key, value);
        }
    }

    fn shade(&mut self, key: &str, from: &str, toward: &str, amount: u32) {
        if self.get(key).is_empty() {
            let value = blend(self.get(from), toward, amount);
            self.set(key, value);
        }
    }
}

const SHORT_NAMES: [(&str, &str); 8] = [
    ("background", "bg"),
    ("dark_background", "dark_bg"),
    ("darker_background", "darker_bg"),
    ("lighter_background", "lighter_bg"),
    ("foreground", "fg"),
    ("dark_foreground", "dark_fg"),
    ("light_foreground", "light_fg"),
    ("bright_foreground", "bright_fg"),
];

const TERMINAL_NAMES: [(&str, &str); 16] = [
    ("color0", "background"),
    ("color1", "red"),
    ("color2", "green"),
    ("color3", "yellow"),
    ("color4", "blue"),
    ("color5", "magenta"),
    ("color6", "cyan"),
    ("color7", "foreground"),
    ("color8", "muted"),
    ("color9", "bright_red"),
    ("color10", "bright_green"),
    ("color11", "bright_yellow"),
    ("color12", "bright_blue"),
    ("color13", "bright_magenta"),
    ("color14", "bright_cyan"),
    ("color15", "bright_foreground"),
];

/// Fill in every name a template may use. `light_file` is whether the theme has
/// a `light.mode` file beside its colours.
pub fn resolve(colors: Colors, light_file: bool) -> Colors {
    let mut p = Palette(colors);
    for (name, short) in SHORT_NAMES {
        p.default(name, &[short]);
    }
    p.default("background", &["color0"]);
    p.default("foreground", &["color7"]);
    for (terminal, name) in [("color0", "background"), ("color7", "foreground")] {
        if !p.get(name).is_empty() {
            let value = p.first(&[name]);
            p.set(terminal, value);
        }
    }
    for (terminal, name) in TERMINAL_NAMES {
        if !matches!(terminal, "color0" | "color7" | "color8" | "color15") {
            p.default(name, &[terminal]);
        }
    }
    p.default("magenta", &["purple"]);
    p.default("bright_magenta", &["bright_purple"]);
    p.default("light_foreground", &["color7", "foreground"]);
    p.default("bright_foreground", &["color15", "foreground"]);
    let cursor = p.first(&["bright_foreground"]);
    p.set("cursor", cursor);
    p.default("lighter_background", &["color0", "background"]);
    p.default("dark_foreground", &["color8", "foreground"]);
    p.default("muted", &["color8", "dark_foreground"]);
    p.default(
        "selection",
        &["selection_background", "color8", "color0", "background"],
    );
    p.default("selection_background", &["selection"]);
    p.default("selection_foreground", &["bright_foreground"]);
    p.default("orange", &["yellow"]);
    p.shade("brown", "orange", "#000000", 5_000);
    p.shade("dark_background", "background", "#000000", 2_500);
    p.shade("darker_background", "background", "#000000", 5_000);
    for name in ["red", "yellow", "green", "cyan", "blue", "magenta"] {
        p.shade(&format!("bright_{name}"), name, "#ffffff", 2_000);
    }
    p.default("purple", &["magenta"]);
    p.default("bright_purple", &["bright_magenta"]);
    for (terminal, name) in TERMINAL_NAMES {
        p.default(terminal, &[name]);
    }
    p.default("accent", &["color4"]);
    for (name, short) in SHORT_NAMES {
        if !p.get(name).is_empty() {
            let value = p.first(&[name]);
            p.set(short, value);
        }
    }
    p.default("mode", &["theme_type"]);
    if p.get("mode").is_empty() {
        let bright = hex(p.get("background"))
            .is_some_and(|rgb| rgb.iter().map(|part| u32::from(*part)).sum::<u32>() > 382);
        p.set(
            "mode",
            if light_file || bright {
                "light"
            } else {
                "dark"
            }
            .into(),
        );
    }
    let mode = p.first(&["mode"]);
    p.set("theme_type", mode);
    p.0
}

/// `mix` in a template: `6%`, `0.06` and `6` all mean six percent.
fn mix(start: Rgb, end: Rgb, amount: &str) -> Option<Rgb> {
    let number: f64 = amount.trim_end_matches('%').parse().ok()?;
    let share = if amount.ends_with('%') || number > 1.0 {
        number / 100.0
    } else {
        number
    }
    .clamp(0.0, 1.0);
    let mut mixed = [0; 3];
    for ((out, from), to) in mixed.iter_mut().zip(start).zip(end) {
        *out = (f64::from(from) * (1.0 - share) + f64::from(to) * share + 0.5) as u8;
    }
    Some(mixed)
}

fn numbers([r, g, b]: Rgb) -> String {
    format!("{r},{g},{b}")
}

fn is_angle(word: &str) -> bool {
    word.strip_suffix("deg")
        .is_some_and(|number| !number.is_empty() && number.parse::<f64>().is_ok())
}

struct Gradient {
    spec: String,
    colors: Vec<String>,
    angle: Option<String>,
}

impl Gradient {
    fn read(colors: &Colors, key: &str, fallback: &str) -> Self {
        let named = |name: &str| colors.get(name).filter(|value| !value.is_empty()).cloned();
        let spec = named(key)
            .or_else(|| named(fallback))
            .unwrap_or_else(|| if fallback.is_empty() { key } else { fallback }.to_owned());
        let mut parts = Vec::new();
        let mut angle = None;
        for word in spec.split_whitespace() {
            if is_angle(word) {
                angle = word.strip_suffix("deg").map(str::to_owned);
            } else {
                parts.push(named(word).unwrap_or_else(|| word.to_owned()));
            }
        }
        Self {
            spec,
            colors: parts,
            angle,
        }
    }

    fn for_hyprland(&self) -> String {
        match self.colors.as_slice() {
            [] => format!("\"{}\"", self.spec),
            [only] => format!("\"{only}\""),
            many => {
                let list: Vec<String> = many.iter().map(|color| format!(" \"{color}\"")).collect();
                let angle = self
                    .angle
                    .as_ref()
                    .map_or(String::new(), |angle| format!(", angle = {angle}"));
                format!("{{ colors = {{{} }}{angle} }}", list.join(","))
            }
        }
    }

    fn for_shell(&self) -> String {
        if self.colors.is_empty() {
            return self.spec.clone();
        }
        let angle = self
            .angle
            .as_ref()
            .map_or(String::new(), |angle| format!(" {angle}deg"));
        self.colors.join(" ") + &angle
    }

    fn start(&self) -> String {
        plain_hex(self.colors.first().unwrap_or(&self.spec))
    }
}

/// `#rrggbb` for any way a border colour may be written.
fn plain_hex(color: &str) -> String {
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_hexdigit());
    if let Some(rest) = color.strip_prefix('#')
        && matches!(rest.len(), 6 | 8)
        && digits(rest)
    {
        return format!("#{}", &rest[..6]);
    }
    if let Some(rest) = color.strip_prefix("0x")
        && rest.len() == 8
        && digits(rest)
    {
        return format!("#{}", &rest[2..]);
    }
    let lower = color.to_ascii_lowercase();
    let inside = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'));
    if let Some(inside) = inside {
        if matches!(inside.len(), 6 | 8) && digits(inside) {
            let start = color.len() - 1 - inside.len();
            return format!("#{}", &color[start..start + 6]);
        }
        let parts: Vec<Option<u32>> = inside.split(',').take(3).map(|n| n.parse().ok()).collect();
        if let [Some(r), Some(g), Some(b)] = parts.as_slice() {
            let part = |n: &u32| (*n).min(255) as u8;
            return written([part(r), part(g), part(b)]);
        }
    }
    color.to_owned()
}

/// What stands in for one `{{ ... }}`, or nothing when it names no colour.
fn value(colors: &Colors, token: &str) -> Option<String> {
    let inside = token.strip_prefix("{{")?.strip_suffix("}}")?;
    let words: Vec<&str> = inside.split_whitespace().collect();
    match words.as_slice() {
        [name] if inside == format!(" {name} ") => {
            if let Some(color) = colors.get(*name) {
                return Some(color.clone());
            }
            if let Some(color) = name.strip_suffix("_strip").and_then(|key| colors.get(key)) {
                return Some(color.strip_prefix('#').unwrap_or(color).to_owned());
            }
            let color = colors.get(name.strip_suffix("_rgb")?)?;
            hex(color).map(numbers)
        }
        [
            function @ ("mix" | "mix_strip" | "mix_rgb"),
            start,
            end,
            amount,
        ] => {
            let named = |key: &str| colors.get(key).and_then(|color| hex(color));
            let mixed = mix(named(start)?, named(end)?, amount)?;
            Some(match *function {
                "mix_rgb" => numbers(mixed),
                "mix_strip" => written(mixed)[1..].to_owned(),
                _ => written(mixed),
            })
        }
        [function, key, fallback @ ..] => {
            let gradient = Gradient::read(colors, key, &fallback.join(" "));
            match *function {
                "hypr_gradient" => Some(gradient.for_hyprland()),
                "shell_gradient" => Some(gradient.for_shell()),
                "gradient_start" => Some(gradient.start()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Fill in one template.
pub fn render(template: &str, colors: &Colors) -> String {
    let mut out = String::with_capacity(template.len());
    for line in template.split_inclusive('\n') {
        let mut rest = line;
        while let Some(open) = rest.find("{{") {
            let Some(length) = rest[open + 2..].find("}}").map(|at| at + 4) else {
                break;
            };
            out.push_str(&rest[..open]);
            if let Some(value) = value(colors, &rest[open..open + length]) {
                out.push_str(&value);
                rest = &rest[open + length..];
            } else {
                out.push('{');
                rest = &rest[open + 1..];
            }
        }
        out.push_str(rest);
    }
    out
}

/// The name in a `[section]` line, comments and all.
fn section(line: &str) -> Option<&str> {
    let (name, after) = line.trim_start().strip_prefix('[')?.split_once(']')?;
    let after = after.trim_start();
    (!name.is_empty() && (after.is_empty() || after.starts_with('#'))).then_some(name)
}

/// Put a theme's own `shell.<section>.toml` in place of that section.
pub fn override_section(shell: &str, name: &str, body: &str) -> String {
    let own: String = body
        .lines()
        .filter(|line| section(line) != Some(name))
        .map(|line| format!("{line}\n"))
        .collect();
    let own = format!("[{name}]\n{own}");
    let mut out = String::new();
    let (mut inside, mut placed) = (false, false);
    for line in shell.lines() {
        if let Some(found) = section(line) {
            if inside && !placed {
                out.push_str(&own);
                placed = true;
            }
            inside = found == name;
        }
        if !inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !placed {
        if !shell.is_empty() {
            out.push('\n');
        }
        out.push_str(&own);
    }
    out
}

/// The colour in a line of an `alacritty.toml`: six hex digits, with `#` or `0x` before
/// them or neither, and with a comment behind them or not.
fn alacritty_color(value: &str) -> Option<String> {
    let quoted = value.strip_prefix(['"', '\'']);
    let digits = quoted.unwrap_or(value);
    let digits = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
        .or_else(|| quoted?.strip_prefix('#'))
        .unwrap_or(digits);
    let (color, rest) = digits.split_at_checked(6)?;
    let rest = if quoted.is_some() && !rest.is_empty() {
        rest.strip_prefix(['"', '\''])?
    } else {
        rest
    };
    let rest = rest.trim_start();
    let ends = rest.is_empty() || rest.starts_with('#');
    (ends && color.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("#{}", color.to_ascii_lowercase()))
}

/// The `colors.toml` in a theme's `alacritty.toml`, for themes from before Omarchy had
/// the first: the same as `omarchy-theme-colors-from-alacritty` writes.
pub fn from_alacritty(text: &str) -> Option<String> {
    // `normal.black` under `[colors]` is `black` under `[colors.normal]`, which counts
    // more. Of several the first one counts.
    let (mut direct, mut dotted) = (Colors::new(), Colors::new());
    let mut inside = "";
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix('[') {
            inside = rest
                .strip_suffix(']')
                .filter(|name| !name.contains(']'))
                .unwrap_or("");
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if inside.is_empty() || key.is_empty() || key.starts_with('#') {
            continue;
        }
        if let Some(color) = alacritty_color(value.trim()) {
            let colors = if inside == "colors" && key.contains('.') {
                &mut dotted
            } else {
                &mut direct
            };
            colors.entry(format!("{inside}.{key}")).or_insert(color);
        }
    }
    let get = |name: &str| {
        let name = format!("colors.{name}");
        direct.get(&name).or_else(|| dotted.get(&name)).cloned()
    };
    let names = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    let mut colors: Vec<String> = names
        .iter()
        .map(|name| get(&format!("normal.{name}")))
        .collect::<Option<_>>()?;
    for (at, name) in names.iter().enumerate() {
        colors.push(get(&format!("bright.{name}")).unwrap_or_else(|| colors[at].clone()));
    }
    colors[0] = get("primary.background").unwrap_or_else(|| colors[0].clone());
    colors[7] = get("primary.foreground").unwrap_or_else(|| colors[7].clone());
    let selection = get("selection.background").unwrap_or_else(|| colors[7].clone());
    let mut out = format!(
        "accent = \"{}\"\nselection = \"{selection}\"\n\nbackground = \"{}\"\nforeground = \"{}\"\n\n",
        colors[4], colors[0], colors[7]
    );
    for (at, color) in colors.iter().enumerate() {
        out.push_str(&format!("color{at} = \"{color}\"\n"));
    }
    Some(out)
}

/// Whether there is enough in a palette to make a desktop of it.
pub fn is_whole(colors: &Colors) -> bool {
    let known = |name: &str| colors.get(name).is_some_and(|color| hex(color).is_some());
    known("background") && known("foreground")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_theme_gets_the_palette_omarchys_script_would_write() {
        let text = r##"
            # x = "#111111"
            [colors]
            normal.black = '#0A0B0C'
            primary.foreground = "0xEEEEEE" # light
            bright.green = "#00FF0"
            [colors.normal]
            black = "#010203"
            red = 0xaa0000
            green = "00aa00"
            yellow = 'aaaa00
            blue = "#0000aa"  # blue
            magenta = "#aa00aa"
            cyan = "#00aaaa"
            white = "#aaaaaa"
            white = "#bbbbbb"
            [colors.bright] # no section to the script, which wants nothing behind it
            black = "#555555"
            [colors.primary]
            background = "#1a1b26""##;
        let ours = from_alacritty(text).unwrap();
        // What omarchy-theme-colors-from-alacritty made of the same file.
        for line in [
            "accent = \"#0000aa\"",
            "selection = \"#eeeeee\"",
            "background = \"#1a1b26\"",
            "color1 = \"#aa0000\"",
            "color3 = \"#aaaa00\"",
            "color7 = \"#eeeeee\"",
            "color8 = \"#010203\"",
            "color10 = \"#00aa00\"",
            "color15 = \"#aaaaaa\"",
        ] {
            assert!(ours.lines().any(|ours| ours == line), "{line}");
        }
        assert_eq!(from_alacritty("[colors.normal]\nblack = \"#000000\""), None);
    }

    #[test]
    fn a_value_that_could_be_more_than_a_colour_is_left_out() {
        let colors =
            parse("accent = \"#7aa2f7\" # blue\nbad = \"$(rm x)\"\n'mode' = light\n# note = 1\n");
        assert_eq!(colors.get("accent").map(String::as_str), Some("#7aa2f7"));
        assert_eq!(colors.get("mode").map(String::as_str), Some("light"));
        assert_eq!(colors.len(), 2);
    }

    #[test]
    fn an_unknown_token_is_left_for_whoever_wrote_it() {
        let colors = resolve(
            parse("background = \"#101010\"\nforeground = \"#f0f0f0\""),
            false,
        );
        assert_eq!(
            render(
                "{{ background }} {{nope}} {{ nope }} {{ background_rgb }}",
                &colors
            ),
            "#101010 {{nope}} {{ nope }} 16,16,16"
        );
    }
}
