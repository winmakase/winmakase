//! Reads a profile log and says which chords are slow.

use std::collections::HashMap;
use std::fmt::Write;
use winmakase_profile::{Record, read};

/// A chord's steps in order, and what the time up to each one went to.
const STEPS: [(&str, &str); 6] = [
    ("matched", "hook"),
    ("picked", "waiting for the loop"),
    ("asked", "config, before it asked"),
    ("done", "window manager"),
    ("ran", "rest of the bind"),
    ("told", "looking again and telling"),
];

struct Press<'a> {
    time: &'a str,
    cause: &'a str,
    /// From key down to the last thing the shell was told, or to the end of the bind
    /// when it was told nothing.
    took: i64,
    told: bool,
    /// The step that took longest, and how long.
    slowest: (&'a str, i64),
}

fn press<'a>(time: &'a str, record: &Record<'a>) -> Press<'a> {
    let mut slowest = ("", 0);
    let mut before = 0;
    for (step, what) in STEPS {
        // A chord can tell the shell something before its bind is over.
        let Some(at) = record.number(step).filter(|at| *at > before) else {
            continue;
        };
        if at - before > slowest.1 {
            slowest = (what, at - before);
        }
        before = at;
    }
    let told = record.number("told");
    let whole = || record.number("ran").or_else(|| record.number("us"));
    Press {
        time,
        cause: record.field("cause").unwrap_or("?"),
        took: told.or_else(whole).unwrap_or(0),
        told: told.is_some(),
        slowest,
    }
}

fn median(sorted: &[Press]) -> i64 {
    sorted[(sorted.len() - 1) / 2].took
}

/// One line per chord, the slowest worst time first.
pub fn summarise(log: &str) -> String {
    let mut out = String::new();
    let mut chords: HashMap<&str, Vec<Press>> = HashMap::new();
    let mut hook = 0;
    for line in log.lines() {
        let Some(record) = read(line) else { continue };
        match record.event {
            "start" => {
                let field = |name: &str| record.field(name).unwrap_or("?");
                let build = field("build");
                let _ = writeln!(
                    out,
                    "{} {}, commit {}, {build} build{}",
                    record.piece,
                    field("version"),
                    field("commit"),
                    match build {
                        "release" => "",
                        "dev" => ": slower than a release",
                        _ => ": these times are no speeds",
                    }
                );
            }
            "minute" if record.field("event") == Some("hook") => {
                hook = hook.max(record.number("worst").unwrap_or(0));
            }
            "chord" => {
                let name = record.field("name").unwrap_or("?");
                let time = line.split(' ').next().unwrap_or("");
                let all = chords.entry(name).or_default();
                all.push(press(time, &record));
            }
            _ => {}
        }
    }
    if chords.is_empty() {
        out += "no chords in this log\n";
        return out;
    }
    let mut chords: Vec<_> = chords.into_iter().collect();
    for (_, presses) in &mut chords {
        presses.sort_by_key(|press| press.took);
    }
    chords.sort_by_key(|(name, presses)| (-presses[presses.len() - 1].took, *name));
    let ms = |us: i64| us as f64 / 1000.0;
    let _ = writeln!(
        out,
        "\nFrom key down to shell told, in ms\n\n{:<24} {:>5} {:>8} {:>8}  the worst one",
        "chord", "times", "median", "worst"
    );
    for (name, presses) in &chords {
        let worst = &presses[presses.len() - 1];
        let untold = presses.iter().filter(|press| !press.told).count();
        let _ = write!(
            out,
            "{name:<24} {:>5} {:>8.1} {:>8.1}  {} at {}, {:.1} of it {}",
            presses.len(),
            ms(median(presses)),
            ms(worst.took),
            worst.cause,
            worst.time.split('T').nth(1).unwrap_or(worst.time),
            ms(worst.slowest.1),
            worst.slowest.0,
        );
        if untold > 0 {
            let _ = write!(
                out,
                " ({untold} told the shell nothing: to the end of the bind)"
            );
        }
        out.push('\n');
    }
    if hook > 0 {
        let _ = writeln!(
            out,
            "\nThe hook held a key up for {:.2} ms at worst.",
            ms(hook)
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_chord_stands_out() {
        let log = "\
2026-12-22T17:40:00.000 1000 hypr start version=0.1.18 commit=abc build=dev pid=7
2026-12-22T17:40:01.000 1001000 hypr chord name=SUPER+2 cause=k1 us=9100 matched=50 picked=100 asked=1000 done=6000 ran=6100 told=9000 calls=1
2026-12-22T17:40:02.000 2001000 hypr look name=key cause=k2 us=5200
2026-12-22T17:40:02.000 2001000 hypr chord name=SUPER+2 cause=k2 us=700100 matched=50 picked=100 asked=1000 done=690000 ran=690100 told=700000 calls=1
2026-12-22T17:40:03.000 3001000 hypr chord name=SUPER+2 cause=k3 us=8100 matched=50 picked=100 asked=1000 done=6000 ran=6100 told=8000 calls=1
2026-12-22T17:40:04.000 4001000 hypr chord name=SUPER+RETURN cause=k4 us=45000 matched=50 picked=100 ran=44000 calls=0
2026-12-22T17:40:00.500 501000 hypr minute event=hook median=9 p95=40 worst=310
2026-12-22T17:40:05.0";
        let said = summarise(log);
        let lines: Vec<&str> = said.lines().collect();
        assert!(lines[0].ends_with("dev build: slower than a release"));
        let two = "SUPER+2                      3      9.0    700.0  k2 at 17:40:02.000, 689.0 of it window manager";
        assert_eq!(lines[5], two);
        assert!(lines[6].starts_with("SUPER+RETURN                 1     44.0     44.0  k4 at"));
        assert!(lines[6].contains("1 told the shell nothing"));
        assert!(said.ends_with("0.31 ms at worst.\n"));
    }
}
