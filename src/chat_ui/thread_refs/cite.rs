//! A passage of the Thread that is open, picked with the bar over a selection and commented on: where it is found, what its chip says and how it is kept.
//!
//! What is picked is the words as they are drawn (the selection's own), kept whole in the chip's file and told to the agent as the person saw them (`crate::cited`). Where they stand
//! is the paragraph that holds their beginning, by the same anchor that the passages of an earlier Thread have (`passages::Anchor`): a paragraph that is said twice is told apart by
//! how many of the same come before it and by the one that stood before it, so a chip of the second goes back to the second. No passage store of its own is made: the anchor and the
//! record beside the words are the passages' (`quote::Record`), and a chip that was carried into another Thread goes back to the Thread it was picked in as a quote does.
//!
//! A selection is of ONE message: the words must stand whole in the message that the pointer was let go in. Which of two places that say the same it is, in that message, is
//! told by how far down the message the pointer was (`estimate`, as the reading aloud tells it).

use super::passages::{self, Place, Voice};
use super::quote::{self, Record};
use crate::chat::Item;
use crate::cited::{Cited, Whose};
use crate::project::threads::day_of;
use std::collections::HashMap;
use std::time::SystemTime;

/// How long the name of a chip is, in letters.
const LABEL_MOST: usize = 48;
/// How much of a comment the second line of a chip says, in letters.
const UNDER_MOST: usize = 60;
/// How much of a comment the tip of a chip says.
const TIP_COMMENT: usize = 800;
/// How long the name of the Thread in a record is.
const NAME_MOST: usize = 60;

/// The letters and digits of `text`, in small letters: what a selection and a paragraph are told apart by, so that the marks of Markdown, a bullet that is drawn and is no word of the
/// text, the break of a line and the white space round a word do not make one differ from the other.
pub fn squash(text: &str) -> String {
    text.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Where a selection was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub item: usize,
    /// The paragraph of the item that holds the beginning of the words.
    pub part: usize,
    pub whose: Whose,
    /// The words as they were selected: no more of them is touched than the control letters that no text has (`passages::clean`).
    pub text: String,
}

/// Where the words `selected` stand in the item `release` of a Thread that is shown, which is the one that the pointer was let go in. Only an answer of the agent and a message of the person
/// that was told (not one that waits) hold a passage. None where the words do not stand whole in it (a selection over two messages is two passages, and the window quotes it as it always did),
/// where they hold no letter, or where the item is something else. `estimate` is how far down the item the pointer was, from 0 to 1, where it is known: of two places that say the same, it is the
/// one nearer to it; with none, the first.
pub fn locate(items: &[Item], release: usize, selected: &str, estimate: Option<f32>) -> Option<Located> {
    let want = squash(selected);
    if want.is_empty() {
        return None;
    }
    let (whose, seen) = squashed_parts(items.get(release)?)?;
    let (mut starts, mut joined) = (Vec::with_capacity(seen.len()), String::new());
    for part in &seen {
        starts.push(joined.len());
        joined.push_str(part);
    }
    let mut places: Vec<usize> = Vec::new();
    let mut from = 0;
    while let Some(found) = joined[from..].find(&want) {
        places.push(from + found);
        // One letter on, so that a place that overlaps another is found too: a paragraph that says a word twice has two places.
        from += found + joined[from + found..].chars().next().map_or(1, char::len_utf8);
    }
    let at = match estimate {
        Some(fraction) if places.len() > 1 => {
            let total = joined.len().max(1) as f32;
            *places.iter().min_by(|one, other| ((**one as f32 / total) - fraction).abs().total_cmp(&((**other as f32 / total) - fraction).abs()))?
        }
        _ => *places.first()?,
    };
    // The last paragraph that begins at or before the place: a paragraph with no letters in it begins where the next one does.
    let part = starts.partition_point(|begin| *begin <= at).saturating_sub(1);
    Some(Located { item: release, part, whose, text: passages::clean(selected) })
}

/// Whose an item is, if it holds a passage, and the letters of each of its paragraphs as they are drawn (`squash`): the agent's words as Markdown draws them, the person's as they typed them.
fn squashed_parts(item: &Item) -> Option<(Whose, Vec<String>)> {
    match item {
        Item::Said(text) => Some((Whose::Reply, passages::paragraphs(text).iter().map(|part| squash(&crate::chat_msgs::plain_seen(part))).collect())),
        Item::User { text, queued: false, .. } => Some((Whose::You, passages::paragraphs(text).iter().map(|part| squash(part)).collect())),
        _ => None,
    }
}

/// Whose a passage is, by the voice that its anchor was made with.
fn voice_of(whose: Whose) -> Voice {
    if whose == Whose::You { Voice::Person } else { Voice::Agent }
}

/// What the window knows of the Thread that a passage is picked in, for the record that goes beside it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Who {
    /// The agent's key (`Product::key`), or none for an agent that is no product.
    pub agent: String,
    pub session: String,
    pub name: String,
    /// The agent as it is called.
    pub by: String,
}

/// What the Thread is called here, from the first words the person said in it: the line a tab would be called by, cut.
pub fn name_of(items: &[Item]) -> String {
    let first = items.iter().find_map(|item| match item {
        Item::User { text, queued: false, .. } => Some(text.as_str()),
        _ => None,
    });
    first.map(|text| passages::line_of(text, NAME_MOST)).unwrap_or_default()
}

/// A passage that was picked: its words and comment, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub cited: Cited,
    pub record: Record,
}

/// The chip of `located`, with no comment yet: the record of the place is the one an earlier Thread's passage has, made of the anchor of its paragraph. None where the item has no such paragraph.
pub fn made(items: &[Item], located: &Located, who: &Who, now: SystemTime) -> Option<Made> {
    let anchor = passages::anchor_of(items, located.item, located.part)?;
    let record = Record {
        agent: who.agent.clone(),
        session: who.session.clone(),
        name: who.name.clone(),
        by: who.by.clone(),
        day: day_of(now),
        voice: voice_of(located.whose),
        label: passages::line_of(&located.text, LABEL_MOST),
        anchor,
    };
    Some(Made { cited: Cited { whose: located.whose, text: located.text.clone(), comment: String::new() }, record })
}

impl Made {
    /// The words of the file under the chip: the passage and the comment, and the record of the place beside them.
    pub fn file_text(&self) -> String {
        let place = serde_json::from_str(&self.record.to_json()).unwrap_or(serde_json::Value::Null);
        self.cited.file_text(place)
    }

    /// The same chip with another comment.
    pub fn commented(&self, comment: &str) -> Made {
        Made { cited: self.cited.with_comment(comment), record: self.record.clone() }
    }

    /// What the chip says: its name, what stands under it and what it says when it is rested on.
    pub fn words(&self) -> Words {
        words_of(&self.record, &self.cited)
    }
}

/// What a chip of a citation says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub label: String,
    /// The first words of the comment, or none where there is none.
    pub under: String,
    pub tip: String,
}

fn words_of(record: &Record, cited: &Cited) -> Words {
    let comment = crate::graphemes::head(cited.comment.trim(), TIP_COMMENT);
    let mut tip = quote::tip_of(record, &cited.text);
    if !comment.is_empty() {
        tip.push_str(&format!("\n\n{}\n{comment}", tr!("Your comment")));
    }
    Words { label: record.label.clone(), under: passages::line_of(&cited.comment, UNDER_MOST), tip }
}

/// What the words of a file under a chip are: the passage and comment, and the record of the place; none where they are not a citation's, or have lost their record (the chip says its words
/// then, and nothing else).
pub fn made_of(text: &str) -> Option<Made> {
    Some(Made { cited: Cited::from_file_text(text)?, record: Record::from_json(text)? })
}

/// What a file under a chip holds (`made_of`), read within a bound.
pub fn read(path: &str) -> Option<Made> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(1 << 20).read_to_end(&mut bytes).ok()?;
    made_of(std::str::from_utf8(&bytes).ok()?)
}

thread_local! {
    /// What the chip of a citation that was SENT says, by its file, so that a frame never reads a file twice.
    static HEARD: std::cell::RefCell<HashMap<String, Option<Words>>> = Default::default();
}

/// What the chip of a citation says once it was sent (its file never changes after that), read once.
pub fn sent_words(path: &str) -> Option<Words> {
    if let Some(known) = HEARD.with(|heard| heard.borrow().get(path).cloned()) {
        return known;
    }
    let made = read(path).map(|made| made.words());
    HEARD.with(|heard| {
        let mut heard = heard.borrow_mut();
        if heard.len() >= 256 {
            heard.clear();
        }
        heard.insert(path.to_string(), made.clone());
    });
    made
}

/// Where a passage stands in the Thread now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It is where it was picked, and says what it said.
    There { item: usize, part: usize },
    /// The paragraph is where it was, and says something else now.
    Changed { item: usize, part: usize },
    /// The words are in the Thread, but not where they were.
    Moved,
    /// They are not in the Thread.
    Gone,
}

/// Where the passage of `record` stands in the Thread that shows `items`, and whether its words are still the words that were picked. The words that were picked stand whole in the message that
/// holds their paragraph, as they stood when they were picked (`locate`).
pub fn standing(items: &[Item], record: &Record, cited: &Cited) -> Standing {
    match passages::place_in(items, &record.anchor) {
        Place::Moved => Standing::Moved,
        Place::Gone => Standing::Gone,
        Place::At { item, part, .. } => {
            let want = squash(&cited.text);
            let holds = items.get(item).and_then(squashed_parts).is_some_and(|(_, seen)| seen.concat().contains(&want));
            if holds { Standing::There { item, part } } else { Standing::Changed { item, part } }
        }
    }
}

#[cfg(test)]
mod tests;
