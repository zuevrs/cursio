//! A run of a Thread's messages that a person picks to copy as Markdown (`export::range_markdown`): what is picked, where it stands now, and the document that is to be copied.
//!
//! A message is picked by its name (`Rows::id_of`), not by its number: while the agent writes, rows are put in before the messages of the person that wait, rows are taken out and the
//! Thread is cut back, and a number would then be another message. A name stays with its row, and a row that is gone is not found (`Gone`), so a range never turns into a different one
//! under the person's hand: the card says a message of it is gone and nothing is copied. The two ends may be picked in either order, and one message is a range of one.
//!
//! Nothing here reads a file, a window or the clipboard: the document is made of the rows in memory, and what it holds and leaves out is the whole Thread's document's own rule.

use super::export;
use super::filed_rows::{RowId, Rows};
use super::Item;

/// How many graphemes of a message's first words are kept to say where a range begins, once the message itself is gone.
const MOST_WORDS: usize = 60;

/// The most letters of the document that the card draws: a range of a very long Thread is drawn as far as this and says how many lines it did not draw. What is copied is all of it.
pub const MOST_SHOWN: usize = 120_000;

/// One end of a range: a message, by its name, with its first words so that the card can still say which it was after the message is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    id: RowId,
    words: String,
}

impl End {
    /// The end that the message at `at` is. None where `at` is no message of the rows (a row of what the agent did, a place that is not there): only a message can be an end.
    pub fn of(rows: &Rows, at: usize) -> Option<End> {
        let item = rows.get(at).filter(|item| export::is_message(item))?;
        Some(End { id: rows.id_of(at)?, words: opening_words(item) })
    }

    /// The first words of the message, in one line.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// Where the message stands now, or None where it is gone: taken out, cut away, the rows replaced, or no message any more.
    pub fn place(&self, rows: &Rows) -> Option<usize> {
        let at = rows.place_of(self.id)?;
        rows.get(at).filter(|item| export::is_message(item)).map(|_| at)
    }
}

/// The first line of the words of a message that has words, cut to `MOST_WORDS` graphemes with an ellipsis where it was cut. A message of files alone says so.
fn opening_words(item: &Item) -> String {
    let (text, files) = match item {
        Item::User { text, files, .. } => (text.as_str(), files.len()),
        Item::Said(text) => (text.as_str(), 0),
        _ => ("", 0),
    };
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    if line.is_empty() && files > 0 {
        return tr_n!(files, "{n} attached file", "{n} attached files");
    }
    let head = crate::graphemes::head(line, MOST_WORDS);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// A message of the range that is not there any more: the range is no range, and nothing of it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gone;

/// Where the two ends of a range stand now: the first row and the last, whichever end was picked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places {
    pub first: usize,
    pub last: usize,
}

/// Where the range between the ends `one` and `other` stands now, or `Gone` where either is not a message of the rows any more.
pub fn places(rows: &Rows, one: &End, other: &End) -> Result<Places, Gone> {
    let (one, other) = (one.place(rows).ok_or(Gone)?, other.place(rows).ok_or(Gone)?);
    Ok(Places { first: one.min(other), last: one.max(other) })
}

/// The document that a range is, and what the card says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub places: Places,
    /// The Markdown that is copied, whole.
    pub markdown: String,
    /// How many messages the range holds, the two ends among them.
    pub messages: usize,
    /// How many lines the document has.
    pub lines: usize,
    /// The agent is still writing a message of the range: what it says now is not what it will say.
    pub writing: bool,
}

/// The document of the range between the ends `one` and `other` of `rows`, under the name of the agent `who`. `writing` is the row that the agent is writing now (`ChatLog::writing_item`).
pub fn made(who: &str, rows: &Rows, one: &End, other: &End, writing: Option<usize>) -> Result<Made, Gone> {
    let places = places(rows, one, other)?;
    let markdown = export::range_markdown(who, rows, places.first, places.last);
    // The ends are messages by `places`, so a document that comes out empty means the rows are not what they were a moment ago: it is no range.
    if markdown.is_empty() {
        return Err(Gone);
    }
    let messages = rows[places.first..=places.last].iter().filter(|item| export::is_message(item)).count();
    let lines = markdown.lines().count();
    let writing = writing.is_some_and(|at| (places.first..=places.last).contains(&at));
    Ok(Made { places, markdown, messages, lines, writing })
}

/// The part of the document that the card draws, and how many lines it leaves undrawn: all of it up to `MOST_SHOWN` letters, cut after a whole line.
pub fn shown(markdown: &str) -> (&str, usize) {
    if markdown.len() <= MOST_SHOWN {
        return (markdown, 0);
    }
    let mut end = MOST_SHOWN;
    while !markdown.is_char_boundary(end) {
        end -= 1;
    }
    // Back to the end of a line, so that no line is drawn in part; a document whose first line is longer than the limit is drawn to the limit.
    let end = markdown[..end].rfind('\n').map_or(end, |at| at + 1);
    (&markdown[..end], markdown[end..].lines().count())
}
