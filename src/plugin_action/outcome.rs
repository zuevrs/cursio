//! What a plugin's function answered, read as the words that it made and nothing else.
//!
//! The answer is a string (the words), or a table with `text` (the words) and `note` (one short line that the preview shows as the plugin's own: what it did, or why it did nothing), or nothing at all
//! (`nil`, an empty table: the plugin had nothing to make). It has no key for a place to put the words, for a file, for a program or for a message to send: where the words go is the manifest's word and the host's
//! (`plugin_host::actions::Target`), so an answer that names any other key is refused and not read as something else.
//!
//! The words are cleaned before anyone sees them: a character that shows nothing (a joiner that joins nothing, a mark that turns the text round, a hidden tag) or that is a control is left out and counted, so that
//! the preview shows exactly the words that will go and says how many were left out. Where an answer holds no letter that is seen, it is the same as none.

use serde_json::Value as Json;

/// The most bytes of words that an answer may hold, after cleaning. A longer answer is refused, not cut: words that were cut would be words that nobody wrote.
pub const MAX_TEXT: usize = 64 * 1024;

/// The most letters of the note, which is one line.
pub const MAX_NOTE_LETTERS: usize = 120;

/// The words that a plugin made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The words as they will go: cleaned, with line breaks as `\n`.
    pub text: String,
    /// The plugin's own line about what it did, cleaned and cut to one line; empty for none.
    pub note: String,
    /// How many characters were left out of the words in cleaning them.
    pub hidden: usize,
}

/// What a function came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Made(Made),
    /// The plugin had nothing to make. `note` is its line about that, empty for none.
    Nothing { note: String },
}

/// Why an answer is not taken. The words are the host's, for a person to read; the plugin's own are never put in them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The answer is not a string or a table.
    Shape,
    /// The table has a key that is none of `text` and `note`.
    Key(String),
    /// `text` or `note` is not a string.
    Kind(&'static str),
    /// The words are longer than `MAX_TEXT`.
    TooLong,
}

impl Refused {
    /// What is said of it to a person, short and plain.
    pub fn words(&self) -> String {
        match self {
            Refused::Shape => tr!("It answered with something that is not words").to_string(),
            Refused::Key(_) => tr!("It answered with more than words").to_string(),
            Refused::Kind(_) => tr!("It answered with something that is not words").to_string(),
            Refused::TooLong => tr_f!("It made more than {} KiB, which is too long", MAX_TEXT / 1024),
        }
    }
}

/// `words` with the characters that a person does not see, and the controls, left out, and how many went. A tab and a line break stay (`\r\n` and a lone `\r` are line breaks, and not counted as left out); a joiner
/// that joins two letters or emoji stays.
pub fn clean(words: &str) -> (String, usize) {
    let (without_tags, tags) = crate::graphemes::without_tags(words);
    let seen = crate::graphemes::without_unseen_keeping_joiners(&without_tags);
    let unseen = without_tags.chars().count().saturating_sub(seen.chars().count());
    let mut out = String::with_capacity(seen.len());
    let mut controls = 0;
    let mut chars = seen.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\n' | '\t' => out.push(ch),
            ch if ch.is_control() => controls += 1,
            ch => out.push(ch),
        }
    }
    (out, tags + unseen + controls)
}

/// The note, as one plain line: cleaned, its line breaks and tabs made blanks, cut to `MAX_NOTE_LETTERS` letters at a character.
fn note_of(words: &str) -> String {
    let (cleaned, _) = clean(words);
    let one_line = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&one_line, MAX_NOTE_LETTERS).to_string()
}

/// The words that an answer comes to, or why it is not taken.
pub fn read(answer: &Json) -> Result<Outcome, Refused> {
    match answer {
        Json::Null => Ok(Outcome::Nothing { note: String::new() }),
        Json::String(words) => made(words, ""),
        Json::Array(rows) if rows.is_empty() => Ok(Outcome::Nothing { note: String::new() }),
        Json::Object(table) => {
            if let Some(extra) = table.keys().find(|key| !matches!(key.as_str(), "text" | "note")) {
                return Err(Refused::Key(crate::graphemes::head(extra, 24).to_string()));
            }
            let note = match table.get("note") {
                None | Some(Json::Null) => String::new(),
                Some(Json::String(note)) => note_of(note),
                Some(_) => return Err(Refused::Kind("note")),
            };
            match table.get("text") {
                None | Some(Json::Null) => Ok(Outcome::Nothing { note }),
                Some(Json::String(words)) => made(words, &note),
                Some(_) => Err(Refused::Kind("text")),
            }
        }
        _ => Err(Refused::Shape),
    }
}

/// The words of an answer that has some: cleaned and measured, or none when nothing that is seen is left of them.
fn made(words: &str, note: &str) -> Result<Outcome, Refused> {
    if words.len() > MAX_TEXT * 2 {
        return Err(Refused::TooLong);
    }
    let (text, hidden) = clean(words);
    if text.len() > MAX_TEXT {
        return Err(Refused::TooLong);
    }
    if text.trim().is_empty() {
        return Ok(Outcome::Nothing { note: note.to_string() });
    }
    Ok(Outcome::Made(Made { text, note: note.to_string(), hidden }))
}
