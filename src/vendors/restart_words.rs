//! What comes back of an agent's start line after a restart, by the rule that the person chose for that agent (`Rule`).
//!
//! The line that an agent was started with is kept whole (`SavedAgent::command`), and a restart used to type every word of it again: a flag that widens what the agent may do
//! (`--dangerously-skip-permissions`) came back with nothing said and nothing asked. The rule is applied when the line is typed and the saved line is never rewritten:
//! - `same`: every word, as the line was;
//! - `safe` (what an agent has until the person says another): the words that do not widen the agent (its model, its folder, a settings file, how its screen looks) and the words that only
//!   hold it back (plan mode, no tools, a sandbox that is on). A word that widens it, or that nothing here can tell, stays out, and the pane says which;
//! - `plain`: the session, and the words that hold the agent back (without them it would come back with more than it had).
//!
//! The facts are the card's (`VendorSpec::restart_words`): for each flag of the agent's own help, how many words it takes and which class it is of. A flag that the card does not name, and a
//! value that the card does not name for a flag that has values of its own, is a word that widens: the rule never keeps what it cannot tell. It only takes words away, so what it gives
//! back is made of the words it was given, and a flag keeps its value (`--model x`) or goes with it.

use super::VendorSpec;

mod antigravity;
mod claude;
mod codex;
mod cursor;
mod devin;
mod droid;
mod dsh;
mod gemini;
mod grok;
mod hermes;
mod omp;
mod opencode;
mod pi;

/// The facts of each card, by the card's own key (`VendorSpec::key`): each is the slice that its card names as `restart_words`.
pub use self::{
    antigravity::WORDS as ANTIGRAVITY, claude::WORDS as CLAUDE, codex::WORDS as CODEX, cursor::WORDS as CURSOR, devin::WORDS as DEVIN, droid::WORDS as DROID, dsh::WORDS as DSH,
    gemini::WORDS as GEMINI, grok::WORDS as GROK, hermes::WORDS as HERMES, omp::WORDS as OMP, opencode::WORDS as OPENCODE, pi::WORDS as PI,
};

/// What a word of an agent's start line is, for what a restart does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// It widens what the agent may do without asking (a bypass, a sandbox that is off, tools that are allowed with no question, code that is loaded), or nothing here can tell whether it
    /// does: `safe` leaves it out and says so.
    Power,
    /// It names a session. The line that goes back to one names its own, so a second one would only fight with it.
    Session,
    /// It neither widens nor narrows: a model, how much it thinks, a folder, a settings file, how the screen looks. `safe` keeps it.
    Neutral,
    /// It only holds the agent back (plan mode, no tools, a sandbox that is on). Without it the agent would come back with more than it had, so `safe` and `plain` keep it.
    Holds,
    /// It is the first message of the start, or a step of the first start alone (a new worktree): a line that goes back to a session does not say it again.
    First,
}

/// How many words follow a flag and belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// A switch (`--chrome`).
    Nothing,
    /// One word (`--model x`, or `--model=x`).
    One,
    /// One word that may be left out (`--debug [filter]`): taken only when it is not a flag.
    Optional,
    /// Every word up to the next flag (`--add-dir a b`).
    Many,
}

/// One row of the facts of a card: a flag, how many words it takes, and the class it is of, either for any value or, where `value` is given, for that value only. A value that is a setting
/// (`key=wanted`) is said by any word that sets the key to it, and `key=*` stands for any value of the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    pub flag: &'static str,
    pub takes: Takes,
    pub value: Option<&'static str>,
    pub class: Class,
}

/// A row for a flag whatever its value is.
pub const fn w(flag: &'static str, takes: Takes, class: Class) -> Word {
    Word { flag, takes, value: None, class }
}

/// A row for a flag given with this value.
pub const fn v(flag: &'static str, takes: Takes, value: &'static str, class: Class) -> Word {
    Word { flag, takes, value: Some(value), class }
}

/// How an agent comes back after a restart, as the person said it for that agent (`[agent_start.claude] resume`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    /// Every word of the line, as it was typed.
    Same,
    /// What does not widen the agent, and what holds it back. The rule that an agent has until the person says another.
    #[default]
    Safe,
    /// The session, and what holds the agent back.
    Plain,
}

impl Rule {
    /// The three, in the order that Settings lists them.
    pub const ALL: [Rule; 3] = [Rule::Same, Rule::Safe, Rule::Plain];

    /// The word that the settings file has for it. A key that has shipped never changes its name.
    pub const fn key(self) -> &'static str {
        match self {
            Rule::Same => "same",
            Rule::Safe => "safe",
            Rule::Plain => "plain",
        }
    }

    /// The rule that a word of the file names (any case, trimmed), none for a word that names none.
    pub fn from_key(word: &str) -> Option<Rule> {
        let word = word.trim().to_ascii_lowercase();
        Rule::ALL.into_iter().find(|rule| rule.key() == word)
    }
}

/// What a line comes back as: the words to type, and the flags that were left out for being able to widen the agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resumed {
    /// The words to resume with, in the order they stood, each as the shell reads it (quotes are the caller's to put back).
    pub words: Vec<String>,
    /// The flags that were left out for being able to widen the agent, as they were typed (`--dangerously-skip-permissions`), once each and never with a value. A flag that has no plain
    /// name is not listed.
    pub left_out: Vec<String>,
}

/// The words of `words` (the agent's own flags of the line it was started with, without its program, wrapper or session) that come back under `rule`.
pub fn resume_words(card: &VendorSpec, rule: Rule, words: &[String]) -> Resumed {
    if rule == Rule::Same {
        return Resumed { words: words.to_vec(), left_out: Vec::new() };
    }
    let mut out = Resumed::default();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].as_str();
        at += 1;
        // The words after `--` are the first message, and a word that is no flag is a message or a path: a line that goes back to a session says neither again.
        if word == "--" {
            break;
        }
        let Some((flag, inline)) = as_flag(word) else { continue };
        let rows: Vec<&Word> = card.restart_words.iter().filter(|row| row.flag == flag).collect();
        let Some(takes) = rows.first().map(|row| row.takes) else {
            // A flag that the card does not name: nothing says what it does.
            left_out(&mut out, flag);
            continue;
        };
        let mut taken: Vec<&str> = Vec::new();
        let mut shape_known = true;
        match (takes, inline) {
            (Takes::Nothing, Some(_)) => shape_known = false,
            (Takes::Nothing, None) => {}
            (Takes::One, None) => match words.get(at).filter(|next| !is_a_flag(next)) {
                Some(next) => {
                    taken.push(next);
                    at += 1;
                }
                None => shape_known = false,
            },
            (Takes::Optional, None) => {
                if let Some(next) = words.get(at).filter(|next| !is_a_flag(next)) {
                    taken.push(next);
                    at += 1;
                }
            }
            (Takes::One | Takes::Optional, Some(_)) => {}
            (Takes::Many, _) => {
                while let Some(next) = words.get(at).filter(|next| !is_a_flag(next)) {
                    taken.push(next);
                    at += 1;
                }
                // A variadic flag that has nothing after it is no way of telling what it was given.
                shape_known = inline.is_some() || !taken.is_empty();
            }
        }
        let class = if shape_known { class_of(&rows, inline.or(taken.first().copied())) } else { Class::Power };
        let kept = match rule {
            Rule::Same => true,
            Rule::Safe => matches!(class, Class::Neutral | Class::Holds),
            Rule::Plain => class == Class::Holds,
        };
        if kept {
            out.words.push(word.to_string());
            out.words.extend(taken.iter().map(|word| word.to_string()));
        } else if class == Class::Power {
            left_out(&mut out, flag);
        }
    }
    out
}

/// The flag of a word and the value that is joined to it by `=`, none for a word that is no flag (a message, a path, a value).
fn as_flag(word: &str) -> Option<(&str, Option<&str>)> {
    if word.len() < 2 || !word.starts_with('-') || word == "--" {
        return None;
    }
    match word.split_once('=') {
        Some((flag, value)) if flag.len() > 1 => Some((flag, Some(value))),
        _ => Some((word, None)),
    }
}

/// Whether a word is a flag of the line and not the value of one before it.
fn is_a_flag(word: &str) -> bool {
    as_flag(word).is_some()
}

/// The class of a flag that was given this value: the row for the value, else the row for any value, else a word that widens (a value that the card does not name).
fn class_of(rows: &[&Word], value: Option<&str>) -> Class {
    if let Some(given) = value
        && let Some(row) = rows.iter().find(|row| row.value.is_some_and(|wanted| value_is(given, wanted)))
    {
        return row.class;
    }
    rows.iter().find(|row| row.value.is_none()).map_or(Class::Power, |row| row.class)
}

/// Whether the value that a flag was given is the one a row names: the same word, or a setting that is set to it (`power::says`), or, for `key=*`, a setting of that key.
fn value_is(given: &str, wanted: &str) -> bool {
    match wanted.strip_suffix("=*") {
        Some(key) => given.split_once('=').is_some_and(|(name, _)| name.trim() == key),
        None => super::power::says(given, wanted),
    }
}

/// Notes that a flag was left out for being able to widen the agent: once, by the name it was typed with, and only a name that is a plain flag (never a word that could be a secret or
/// a message).
fn left_out(out: &mut Resumed, flag: &str) {
    let plain = flag.len() <= 48
        && flag.trim_start_matches('-').chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && flag.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'));
    if plain && !out.left_out.iter().any(|known| known == flag) {
        out.left_out.push(flag.to_string());
    }
}

/// A line cut into the words a shell reads from it: quotes and backslashes taken out, and a quoted part that has spaces is one word. None where a quote is opened and not closed, so that
/// the caller reads the line the way it did before. On Windows a backslash outside the quotes is a character of a path and nothing else.
pub fn shell_words(line: &str) -> Option<Vec<String>> {
    shell_words_on(line, cfg!(windows))
}

/// `shell_words` for a system that is said (a test says it, whatever machine it runs on).
pub(crate) fn shell_words_on(line: &str, windows: bool) -> Option<Vec<String>> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            ch if ch.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut current));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(inside) => current.push(inside),
                        None => return None,
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.peek().copied() {
                            Some(escaped @ ('"' | '\\')) => {
                                chars.next();
                                current.push(escaped);
                            }
                            Some(escaped @ ('$' | '`')) if !windows => {
                                chars.next();
                                current.push(escaped);
                            }
                            _ => current.push('\\'),
                        },
                        Some(inside) => current.push(inside),
                        None => return None,
                    }
                }
            }
            '\\' if !windows => {
                in_word = true;
                // A backslash at the end of a line is only a backslash.
                current.push(chars.next().unwrap_or('\\'));
            }
            other => {
                in_word = true;
                current.push(other);
            }
        }
    }
    if in_word {
        words.push(current);
    }
    Some(words)
}
