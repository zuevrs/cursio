//! What a screen share would show of a person that the window has no need to say (`hide_private`): an email address, and the name of a model that is the person's own. A function here takes the
//! words and says what the window says in their place while it is shared; nothing is kept or sent from here, so a name that is hidden is still the name that a pick, the file and the agent have.
//! The switch is Settings, General, the last row of its card. These are the words only, with no window in them; the one thing the app keeps is `Hidden`, the word of the file as every drawing reads it.

use crate::chat_options::ModelControl;
use gpui_kit::{App, Global};
use std::borrow::Cow;

#[cfg(test)]
mod tests;

/// What stands where an address was: the shape of one, with nothing of it.
pub const EMAIL_MASK: &str = "\u{2022}\u{2022}\u{2022}@\u{2022}\u{2022}\u{2022}";

/// The families whose names the window knows what to call: its agents' own models, which say nothing that a person keeps to himself. A model whose id and name carry none of them is one
/// that the person added (a router's, a company's), and is hidden; a name that does carry one (a Claude model that a router serves) is shown.
const KNOWN: &[&str] = &["claude", "sonnet", "opus", "haiku", "fable", "mythos", "gpt", "codex", "gemini", "grok", "default"];

/// The word of the file, kept in the app so that every drawing reads the same one: `Shell::apply_config` puts it when it changes, and the app puts it when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hidden(pub bool);

impl Global for Hidden {}

/// Whether the window is to hide what is private now. False until the app has been told, as in a window of a test.
pub fn hidden(cx: &App) -> bool {
    cx.try_global::<Hidden>().is_some_and(|hidden| hidden.0)
}

/// What a model that is the person's own is called while it is hidden: a place in the line, never a hint of its name.
pub fn custom_word() -> &'static str {
    tr!("Custom model")
}

/// Whether a model is the person's own. Its id says so where it begins with `custom:` (the way Droid names the models of its own settings); otherwise it is one whose id and name,
/// both, say none of the families that `KNOWN` has.
pub fn custom(id: &str, name: &str) -> bool {
    let known = |words: &str| {
        let words = words.to_ascii_lowercase();
        KNOWN.iter().any(|family| words.contains(family))
    };
    id.trim_start().to_ascii_lowercase().starts_with("custom:") || !(known(id) || known(name))
}

/// The words with every email address in them taken out for `EMAIL_MASK`: `name@host.tld`, with the letters, digits and `. _ % + -` that an address has before the at-sign and the
/// letters, digits, dots and dashes after it, ending in a name of two letters or more. What is no address (`user@host` for a login, `@name`, a number with dots) stays as it was.
pub fn hide_emails(text: &str) -> Cow<'_, str> {
    if !text.contains('@') {
        return Cow::Borrowed(text);
    }
    let local = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-');
    let domain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-');
    let mut out = String::with_capacity(text.len());
    // `kept` is the start of what is not yet copied; `from` is where the search for the next at-sign goes on.
    let (mut kept, mut from) = (0, 0);
    while let Some(found) = text[from..].find('@') {
        let at = from + found;
        // Every byte that an address has is ASCII, so each of these cuts is between two characters. What was masked before is not the start of the next one.
        let start = (at - text[..at].bytes().rev().take_while(|byte| local(*byte)).count()).max(kept);
        let rest = &text[at + 1..];
        let host = rest[..rest.bytes().take_while(|byte| domain(*byte)).count()].trim_end_matches(['.', '-']);
        let ends_in_a_name = host.rsplit_once('.').is_some_and(|(head, last)| !head.is_empty() && last.len() >= 2 && last.bytes().all(|byte| byte.is_ascii_alphabetic()));
        if start < at && ends_in_a_name {
            out.push_str(&text[kept..start]);
            out.push_str(EMAIL_MASK);
            kept = at + 1 + host.len();
            from = kept;
        } else {
            from = at + 1;
        }
    }
    out.push_str(&text[kept..]);
    Cow::Owned(out)
}

/// A model's name as a window that hides what is private says it: the word for a model of the person's own (`custom`), and for any other the name with its addresses taken out. The name
/// as it is where nothing is hidden, and where it says nothing.
pub fn model_words<'a>(hide: bool, id: &str, name: &'a str) -> Cow<'a, str> {
    if !hide || name.trim().is_empty() {
        return Cow::Borrowed(name);
    }
    if custom(id, name) { Cow::Borrowed(custom_word()) } else { hide_emails(name) }
}

/// What the chip of a Thread's model says: `words` as they are, or as `model_words` says them for the model that is in use. An agent that lists no model has itself in its chip, and its own name
/// is no model's: only a control that has a model setting (it has an id) is touched.
pub fn chip_words(hide: bool, control: &ModelControl, words: String) -> String {
    if !hide || control.id.is_empty() {
        return words;
    }
    let value = control.rows.iter().find(|row| row.current).map_or("", |row| row.value.as_str());
    model_words(true, value, &words).into_owned()
}
