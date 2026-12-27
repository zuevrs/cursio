//! What an assistant is called, and what else of it is typed words: how a name is cleaned, and the one key by which two names are one.
//!
//! A name is for a person to read and to say (`@Reviewer`), so it is held to what a person can tell apart: one line, single spaces, in the one Unicode form (NFC), with nothing in it
//! that takes no room (zero-width and direction marks, the hidden tag characters; a joiner between two letters or two pictures is kept) and no `@`, which begins a mention. Two names are the same name when they have the same key
//! (`key`): the one form, made small, so that `Café` typed with an accent as one letter and as two is one name, and `Reviewer` and `reviewer` are. A name is never made up by a cut:
//! one that is too long is refused and the person says another, so that two long names are not made one by a cut at the same place.

use super::Fault;
use crate::graphemes;

/// The most letters (clusters of them, as a person counts) in a name.
pub const MOST_NAME: usize = 40;
/// The most letters in a role, a model's name, an agent's key or the name of a Computer.
pub const MOST_WORD: usize = 120;
/// The most bytes of a name that are looked at at all, and of the other words: what is longer is refused whole, so that words of any size that are handed in cost no more than these to refuse.
const MOST_NAME_BYTES: usize = 1024;
const MOST_WORD_BYTES: usize = 4096;

/// What is wrong with a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameFault {
    /// There is nothing in it.
    Empty,
    /// It is longer than `most` letters.
    TooLong { most: usize },
    /// A line break, a tab or another control character is in it.
    Control,
    /// Something that takes no room, or turns the text round, is in it: it would pass for another name.
    Hidden,
    /// An `@` is in it.
    At,
}

impl std::fmt::Display for NameFault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NameFault::Empty => out.write_str("an assistant needs a name"),
            NameFault::TooLong { most } => write!(out, "the name has more than {most} letters"),
            NameFault::Control => out.write_str("the name has to be on one line, with no tab in it"),
            NameFault::Hidden => out.write_str("the name has a character in it that cannot be seen"),
            NameFault::At => out.write_str("the name cannot have an @ in it: that is how a mention begins"),
        }
    }
}

/// The words of `raw` joined by one space each, in the one form: the white space at the ends goes and a run of it inside is one space (a no-break space is a space).
fn spaced(raw: &str) -> String {
    let form = crate::fold::form(raw.trim());
    let mut out = String::with_capacity(form.len());
    let mut gap = false;
    for ch in form.chars() {
        if ch.is_whitespace() && !ch.is_control() {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(ch);
    }
    out
}

/// Whether `text` has a character in it that is not for the eye: one that takes no room or turns the text round (`graphemes::is_unseen`), a soft hyphen, or a tag (`graphemes::is_tag`).
/// A joiner that holds two letters or two pictures together is none of these: it is how Persian and a family of emoji are written, and a name without it would read as another.
fn has_hidden(text: &str) -> bool {
    text.contains('\u{ad}') || graphemes::without_tags(text).1 > 0 || graphemes::without_unseen_keeping_joiners(text) != text
}

/// The key by which two names are one name: the name in the one form and made small (`fold::lower`), so that `Reviewer` and `reviewer`, `İstanbul` and `istanbul`, and `Café`
/// written with its accent as one letter or as two are each one name.
pub fn key(name: &str) -> String {
    crate::fold::lower(name)
}

/// The key of words that a person typed where a name is meant (after an `@`): spaced and put in the one form as `clean` does it, and then `key`. The words are not cleaned any
/// further: a hidden character that is in them stays in the key, so that they are the name of no assistant.
pub fn typed_key(raw: &str) -> String {
    key(&spaced(raw))
}

/// `raw` as a name that may be kept, or what is wrong with it.
pub fn clean(raw: &str) -> Result<String, NameFault> {
    if raw.len() > MOST_NAME_BYTES {
        return Err(NameFault::TooLong { most: MOST_NAME });
    }
    let name = spaced(raw);
    if name.is_empty() {
        return Err(NameFault::Empty);
    }
    if name.chars().any(char::is_control) {
        return Err(NameFault::Control);
    }
    if has_hidden(&name) {
        return Err(NameFault::Hidden);
    }
    if name.contains('@') {
        return Err(NameFault::At);
    }
    if graphemes::clusters(&name).count() > MOST_NAME {
        return Err(NameFault::TooLong { most: MOST_NAME });
    }
    Ok(name)
}

/// A line of words that is none of a name's rules apply to and may be empty (a role), or not (an agent's key): `raw` trimmed and in the one form, or why it cannot be kept. `what` says
/// which words these are, for the person who reads the fault.
pub fn line(raw: &str, what: &'static str, may_be_empty: bool) -> Result<String, Fault> {
    line_up_to(raw, what, may_be_empty, MOST_WORD)
}

/// A person can give several instructions on one line. The same byte bound as the other fields still applies.
pub(super) fn conversation_rules(raw: &str) -> Result<String, Fault> {
    line_up_to(raw, "assistant instruction", true, 600)
}

fn line_up_to(raw: &str, what: &'static str, may_be_empty: bool, limit: usize) -> Result<String, Fault> {
    if raw.len() > MOST_WORD_BYTES {
        return Err(Fault::Text(format!("the {what} has more than {limit} letters")));
    }
    let text = crate::fold::form(raw.trim()).into_owned();
    if text.is_empty() && !may_be_empty {
        return Err(Fault::Text(format!("the {what} is empty")));
    }
    if text.chars().any(char::is_control) || text.contains(['\u{2028}', '\u{2029}']) {
        return Err(Fault::Text(format!("the {what} has to be on one line")));
    }
    if has_hidden(&text) {
        return Err(Fault::Text(format!("the {what} has a character in it that cannot be seen")));
    }
    if graphemes::clusters(&text).count() > limit {
        return Err(Fault::Text(format!("the {what} has more than {limit} letters")));
    }
    Ok(text)
}
