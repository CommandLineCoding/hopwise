//! What the IOS-style command lines of routers and switches share: matching what was typed
//! against a list of command patterns, and listing the words that can come next.
//!
//! A pattern is a list of words. A word in angle brackets, such as `<address>`, stands for an
//! argument. Any other word matches a typed word that is a prefix of it.

pub type Pattern<C> = (C, &'static [&'static str]);

fn is_arg(token: &str) -> bool {
    token.starts_with('<')
}

/// True when `word` is a prefix of the keyword, or the token is an argument.
fn fits(token: &str, word: &str) -> bool {
    is_arg(token) || token.starts_with(&word.to_lowercase())
}

pub enum Found<C> {
    /// The command, and the words typed where the pattern has arguments.
    Run(C, Vec<String>),
    Message(String),
    /// No command starts with what was typed. This is the index of the first word that is wrong.
    Invalid(usize),
}

/// What IOS prints for a word it does not know: a line with a ^ under the first wrong word, then the message.
/// `prompt` is the text before what was typed, and `line` is what was typed.
pub fn invalid_marker(prompt: &str, line: &str, word: usize) -> String {
    let mut column = 0;
    let mut seen = 0;
    let mut in_word = false;
    for (i, c) in line.char_indices() {
        if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            if seen == word {
                column = line[..i].chars().count();
                break;
            }
            seen += 1;
        }
    }
    format!(
        "{}^\r\n% Invalid input detected at '^' marker.",
        " ".repeat(prompt.chars().count() + column)
    )
}

pub fn find<C: Copy + PartialEq>(all: &[Pattern<C>], words: &[&str]) -> Found<C> {
    let matching: Vec<&Pattern<C>> = all
        .iter()
        .filter(|(_, toks)| {
            toks.len() >= words.len() && words.iter().zip(toks.iter()).all(|(w, t)| fits(t, w))
        })
        .collect();
    if matching.is_empty() {
        // The first word after which no command is left.
        let wrong = (1..=words.len())
            .find(|n| {
                !all.iter().any(|(_, toks)| {
                    toks.len() >= *n && words[..*n].iter().zip(toks.iter()).all(|(w, t)| fits(t, w))
                })
            })
            .map_or(0, |n| n - 1);
        return Found::Invalid(wrong);
    }
    let exact: Vec<&&Pattern<C>> = matching
        .iter()
        .filter(|(_, t)| t.len() == words.len())
        .collect();
    match exact.as_slice() {
        [] => Found::Message("% Incomplete command.".to_string()),
        [one] => {
            let args = words
                .iter()
                .zip(one.1.iter())
                .filter(|(_, t)| is_arg(t))
                .map(|(w, _)| w.to_string())
                .collect();
            Found::Run(one.0, args)
        }
        _ => {
            let same = exact.iter().all(|p| p.0 == exact[0].0);
            if same {
                Found::Run(exact[0].0, Vec::new())
            } else {
                Found::Message(format!("% Ambiguous command: \"{}\"", words.join(" ")))
            }
        }
    }
}

/// The words that can follow what has been typed, for `?`.
pub fn next_words<C>(all: &[Pattern<C>], typed: &[&str], partial: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, toks) in all {
        if toks.len() < typed.len() || !typed.iter().zip(toks.iter()).all(|(w, t)| fits(t, w)) {
            continue;
        }
        match toks.get(typed.len()) {
            Some(t) if is_arg(t) => {
                if partial.is_empty() {
                    out.push((*t).to_string());
                }
            }
            Some(t) if t.starts_with(&partial.to_lowercase()) => out.push((*t).to_string()),
            Some(_) => {}
            None if partial.is_empty() => out.push("<cr>".to_string()),
            None => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The longest text kept after a command such as `description`, as on IOS.
pub const TEXT_MAX: usize = 240;

/// When the first word starts the keyword (three letters at least) and text follows, the text,
/// with single spaces. A command such as `description` takes the rest of the line as its text.
pub fn trailing_text(words: &[&str], keyword: &str) -> Option<String> {
    let first = words.first()?.to_lowercase();
    if words.len() < 2 || first.len() < 3 || !keyword.starts_with(&first) {
        return None;
    }
    let mut text = words[1..].join(" ");
    if text.len() > TEXT_MAX {
        let mut end = TEXT_MAX;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    Some(text)
}
