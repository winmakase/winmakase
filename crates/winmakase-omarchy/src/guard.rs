//! Answering the menu's conditions without bash.
//!
//! A row may carry a condition such as `[[ $(omarchy-bar position) != "left" ]]`.
//! Omarchy hands all of them to one bash script every time the menu opens. Here
//! they are read once, whenever something they depend on changes, by this small
//! reader of the few forms they take. What it cannot read it says so about, and
//! the row stays hidden: a wrong answer would put up a row that does nothing.

use crate::{out, session};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(Vec<Part>),
    And,
    Or,
    Not,
    Open,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Output(String),
}

/// Runs one command and gives its exit code and output, or nothing when the
/// command is not one this program has.
pub type Runner<'a> = &'a dyn Fn(&str, &[String]) -> Option<(i32, String)>;

/// Whether a condition holds, or nothing when it cannot be told from here.
pub fn holds(condition: &str, run: Runner) -> Option<bool> {
    let tokens = tokens(condition)?;
    let mut reader = Reader {
        tokens: &tokens,
        run,
    };
    let answer = reader.list(None)?;
    reader.tokens.is_empty().then_some(answer)
}

/// The commands of this program, for answering conditions with.
pub fn ours(name: &str, args: &[String]) -> Option<(i32, String)> {
    let (command, args) = match args.split_first() {
        Some((own, rest)) if name == "winmakase-omarchy" => (crate::own_command(own)?, rest),
        _ => (crate::command(name)?, args),
    };
    let (outcome, text) = out::capture(|| command(args));
    Some((outcome.unwrap_or(1), text))
}

fn quoted(rest: &str, parts: &mut Vec<Part>) -> Option<usize> {
    let mut at = 0;
    loop {
        let tail = &rest[at..];
        let c = tail.chars().next()?;
        at += match c {
            '"' => return Some(at + 1),
            '$' => expansion(tail, parts)?,
            '\\' => {
                let next = tail[1..].chars().next()?;
                push(parts, &next.to_string());
                1 + next.len_utf8()
            }
            '`' => return None,
            other => {
                push(parts, &other.to_string());
                other.len_utf8()
            }
        };
    }
}

fn push(parts: &mut Vec<Part>, text: &str) {
    if let Some(Part::Text(last)) = parts.last_mut() {
        last.push_str(text);
    } else {
        parts.push(Part::Text(text.to_owned()));
    }
}

/// `$(command)`, `$HOME` or `$'text\n'`, and how much of `text` it took.
fn expansion(text: &str, parts: &mut Vec<Part>) -> Option<usize> {
    if let Some(inside) = text.strip_prefix("$(") {
        // Nothing the menu asks nests a second pair of parentheses.
        let end = inside.find(')')?;
        if inside[..end].contains('(') {
            return None;
        }
        parts.push(Part::Output(inside[..end].to_owned()));
        return Some(end + 3);
    }
    if let Some(after) = text.strip_prefix("$HOME") {
        if after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        push(parts, &session::home().to_string_lossy());
        return Some(5);
    }
    let inside = text.strip_prefix("$'")?;
    let mut letters = inside.char_indices();
    while let Some((at, c)) = letters.next() {
        match c {
            '\'' => return Some(at + 3),
            '\\' => match letters.next()?.1 {
                'n' => push(parts, "\n"),
                't' => push(parts, "\t"),
                other @ ('\'' | '"' | '\\') => push(parts, &other.to_string()),
                _ => return None,
            },
            other => push(parts, &other.to_string()),
        }
    }
    None
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let symbol = [
            ("&&", Token::And),
            ("||", Token::Or),
            ("[[ ", Token::Open),
            ("! ", Token::Not),
        ]
        .into_iter()
        .find(|(sign, _)| rest.starts_with(sign));
        if let Some((sign, token)) = symbol {
            tokens.push(token);
            rest = rest[sign.len()..].trim_start();
            continue;
        }
        if let Some(after) = rest.strip_prefix("]]") {
            tokens.push(Token::Close);
            rest = after.trim_start();
            continue;
        }
        let (word, length) = word(rest)?;
        tokens.push(Token::Word(word));
        rest = rest[length..].trim_start();
    }
    Some(tokens)
}

fn word(text: &str) -> Option<(Vec<Part>, usize)> {
    let mut parts = Vec::new();
    let mut at = 0;
    if text.starts_with("~/") {
        push(&mut parts, &session::home().to_string_lossy());
        at = 1;
    }
    while let Some(c) = text[at..].chars().next() {
        let tail = &text[at..];
        at += match c {
            ' ' | '\t' | '\n' => break,
            '"' => {
                // An empty pair of quotes is still a word.
                push(&mut parts, "");
                1 + quoted(&tail[1..], &mut parts)?
            }
            '\'' => {
                let end = tail[1..].find('\'')?;
                push(&mut parts, &tail[1..=end]);
                end + 2
            }
            '$' => expansion(tail, &mut parts)?,
            // Pipes, redirections, groups and patterns: not the simple forms.
            '|' | '&' | ';' | '<' | '>' | '(' | ')' | '{' | '}' | '*' | '?' | '`' | '\\' => {
                return None;
            }
            other => {
                push(&mut parts, &other.to_string());
                other.len_utf8()
            }
        };
    }
    Some((parts, at))
}

struct Reader<'a> {
    tokens: &'a [Token],
    run: Runner<'a>,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<&Token> {
        let (first, rest) = self.tokens.split_first()?;
        self.tokens = rest;
        Some(first)
    }

    /// Terms joined by `&&` and `||`, up to `end`. Every term is read, so that
    /// one nobody can answer is noticed whatever the others say.
    fn list(&mut self, end: Option<&Token>) -> Option<bool> {
        let mut answer = self.term(end.is_some())?;
        let mut mixed = (false, false);
        loop {
            match self.tokens.first() {
                Some(Token::And) => {
                    self.next();
                    answer &= self.term(end.is_some())?;
                    mixed.0 = true;
                }
                Some(Token::Or) => {
                    self.next();
                    answer |= self.term(end.is_some())?;
                    mixed.1 = true;
                }
                other => {
                    if end.is_some() {
                        // Inside brackets && binds tighter than ||.
                        if mixed == (true, true) || other != end {
                            return None;
                        }
                        self.next();
                    }
                    return Some(answer);
                }
            }
        }
    }

    fn term(&mut self, in_brackets: bool) -> Option<bool> {
        match self.tokens.first()? {
            Token::Not => {
                self.next();
                self.term(in_brackets).map(|answer| !answer)
            }
            Token::Open if !in_brackets => {
                self.next();
                self.list(Some(&Token::Close))
            }
            Token::Word(_) if in_brackets => self.test(),
            Token::Word(_) => {
                let words = self.words()?;
                let (name, args) = words.split_first()?;
                (self.run)(name, args).map(|(code, _)| code == 0)
            }
            _ => None,
        }
    }

    /// The words up to the next operator.
    fn words(&mut self) -> Option<Vec<String>> {
        let mut words = Vec::new();
        while let Some(Token::Word(parts)) = self.tokens.first() {
            words.push(self.text(parts)?);
            self.next();
        }
        Some(words)
    }

    fn test(&mut self) -> Option<bool> {
        let words = self.words()?;
        let path = |text: &str| session::to_windows(text);
        match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            [left, "==" | "=", right] => Some(left == right),
            [left, "!=", right] => Some(left != right),
            ["-f", file] => Some(path(file).is_file()),
            ["-d", dir] => Some(path(dir).is_dir()),
            ["-e", any] => Some(path(any).exists()),
            ["-n", text] => Some(!text.is_empty()),
            ["-z", text] => Some(text.is_empty()),
            _ => None,
        }
    }

    fn text(&self, parts: &[Part]) -> Option<String> {
        let mut text = String::new();
        for part in parts {
            match part {
                Part::Text(plain) => text.push_str(plain),
                Part::Output(command) => {
                    let words: Vec<&str> = command.split_whitespace().collect();
                    if command.contains(['"', '\'', '$', '|', '&', ';', '<', '>', '\\']) {
                        return None;
                    }
                    let (name, args) = words.split_first()?;
                    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
                    text.push_str(&(self.run)(name, &args)?.1);
                }
            }
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(condition: &str) -> Option<bool> {
        holds(condition, &|name, args| {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            match (name, args.as_slice()) {
                ("yes", []) => Some((0, String::new())),
                ("no", []) => Some((1, String::new())),
                ("side", []) => Some((0, "left".into())),
                ("format", ["clock"]) => Some((0, "HH\n—\nmm".into())),
                _ => None,
            }
        })
    }

    #[test]
    fn the_forms_omarchys_menu_uses() {
        for (condition, wanted) in [
            ("yes", true),
            ("! yes", false),
            ("! no && ! no", true),
            ("yes && no", false),
            ("no || yes", true),
            (r#"[[ $(side) == "left" ]]"#, true),
            (r#"[[ "$(side)" == "right" ]]"#, false),
            (r#"[[ $(side) != "left" && $(side) != "right" ]]"#, false),
            (r#"[[ $(side) == "left" || $(side) == "right" ]]"#, true),
            (r#"[[ $(side) != "left" ]] || yes"#, true),
            (r"[[ $(format clock) == $'HH\n—\nmm' ]]", true),
            ("[[ ! -f ~/no/such/file ]]", true),
        ] {
            assert_eq!(answer(condition), Some(wanted), "{condition}");
        }
    }

    #[test]
    fn a_condition_it_cannot_read_has_no_answer() {
        for condition in [
            "unknown-command",
            "yes && unknown-command",
            "no && unknown-command",
            "systemctl is-enabled --quiet sshd",
            r#"compgen -G "$HOME/.config/*/x""#,
            r#"[[ $(side | tr a b) == "left" ]]"#,
            "(( $(side) > 1 ))",
            "yes; no",
        ] {
            assert_eq!(answer(condition), None, "{condition}");
        }
    }
}
