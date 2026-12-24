//! Waiting messages that are combined into one before they are sent, and split apart again.
//!
//! The program (`acp::engine`) owns the queue, so it alone says whether a few of its messages may be combined: a window picks the lines by the name that the program gave each
//! of them (`QueueFact::id`), never by the place a row has or by what it says, for a place moves under a hand and two messages can say the same words. What the program tells
//! of its queue is `Event::QueueFacts`; what it did is told as the one change that it is (`Event::QueueReplaced`); what it would not do is told as one `Why`
//! (`Event::QueueRefused`). A window asks with `Input::QueueJoin` and `Input::QueueSplit` and changes nothing of its own before the program has said that it did.

use super::{ChatLog, Item};
use serde::{Deserialize, Serialize};

/// A note from a version that found a queue with no agent or account recorded. Keep the
/// location and contents off the wire. The window can reveal the file on this computer.
pub(crate) const EARLIER: &str = tr_const!("Earlier messages kept separately. Their agent or account is unknown.");

pub(crate) fn earlier_note(number: u64) -> String {
    let text = format!("{EARLIER} · {number:016x}");
    debug_assert!(earlier_file(&text).is_some());
    text
}

pub(crate) fn earlier_file(note: &str) -> Option<&str> {
    let number = note.strip_prefix(EARLIER)?.strip_prefix(" · ")?;
    (number.len() == 16 && number.bytes().all(|b| b.is_ascii_hexdigit())).then_some(number)
}

/// How many of the first lines of the queue one `Event::QueueFacts` names: it is one event, and a window takes an event of the size that it holds.
pub const MOST_FACTS: usize = 64;

/// What the program knows of one message that waits, told beside the row that the window draws for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueFact {
    /// The name that the queue gave the message when it came in: 0 where it has none a window can use (words that the agent's own queue gave it). It stays with the message while
    /// it waits (a move, a `Send now` of another, a start of the agent again do not change it) and is never another message's in the run of the program.
    pub id: u64,
    /// A number made of the words and the files as the window is told them (`line_sum`), so that a window can see that the row at a place is the one that this fact is about.
    pub sum: u64,
    /// Of how many messages this one is a combination, else 0.
    #[serde(default, skip_serializing_if = "no_parts")]
    pub parts: u32,
    /// The words of a combination were changed after it was made: splitting it would put the change away.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
}

fn no_parts(parts: &u32) -> bool {
    *parts == 0
}

/// The words and the files of one message, as a row of the queue holds them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Words {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// Why the program did not combine the lines it was asked to, or did not split the one: the window says it in its own words, in the language of the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Fewer than two lines were named: there is nothing to combine.
    Few,
    /// A name is of no message that waits: it was sent, taken back, or was never one of this queue's.
    Gone,
    /// The lines do not stand next to each other in the queue: one that is not named stands between them.
    Apart,
    /// A line that the agent's own wake made stands among them.
    Wake,
    /// One of them is on its way: it was pressed `Send now`, or its turn is held while the agent is begun again on another account.
    Sending,
    /// The agent keeps a copy of one of them in a queue of its own, and the two would no longer be the same.
    Provider,
    /// One of them begins with `/` or `!`: it is a command, and in the middle of other words it would be words.
    Command,
    /// One of them is a combination whose words were changed: it is split first.
    Edited,
    /// All the words together are longer than a message may be.
    TooLong,
    /// All the files together are more than go with one message.
    TooManyFiles,
    /// A file of one of them is not there any more, or is no file that the agent can be given now.
    FileGone,
}

/// A number made of the words and the files of a message, in a form that two programs of different builds make the same (FNV-1a over the bytes, with a byte between the pieces that
/// no text of UTF-8 has). It says that a row and a fact are of the same message; it is no secret and no proof.
pub fn line_sum(text: &str, files: &[String]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut eat = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    eat(text.as_bytes());
    for file in files {
        eat(&[0xff]);
        eat(file.as_bytes());
    }
    hash
}

impl ChatLog {
    /// The rows that wait, as places in `items`: the messages told as queued, the oldest first.
    fn waiting_rows(&self) -> Vec<usize> {
        self.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: true, .. })).map(|(row, _)| row).collect()
    }

    /// The fact of each row that waits, in the order of the rows, where the facts that the program told are those of THESE rows: the same number of them, and the words and files of each
    /// row sum to what its fact says. Where they are not (a row moved or went here before the program said so, a message came that its facts do not name yet) no row has a fact, so that
    /// nothing is picked by a name that may be another message's; the next telling of the facts, which follows each change of the queue, puts them right.
    pub fn queue_facts_by_row(&self) -> Vec<Option<&QueueFact>> {
        let rows = self.waiting_rows();
        let covered = rows.len().min(MOST_FACTS);
        let same = rows.len() == self.queue_total
            && self.queue_facts.len() == covered
            && rows.iter().zip(&self.queue_facts).all(|(row, fact)| match &self.items[*row] {
                Item::User { text, files, .. } => line_sum(text, files) == fact.sum,
                _ => false,
            });
        rows.iter().enumerate().map(|(at, _)| if same { self.queue_facts.get(at) } else { None }).collect()
    }

    /// What the program said it did of its queue (`Event::QueueFacts`): the first lines of it by name, and how many lines it has.
    pub(super) fn told_queue_facts(&mut self, lines: Vec<QueueFact>, total: usize) {
        self.queue_facts = lines;
        self.queue_total = total;
    }

    /// The program combined or split lines (`Event::QueueReplaced`): `count` rows that wait, from place `at` among them, are one row each of `with`, in their place. A change that
    /// does not fit the rows that wait (the window was not told of one of them) changes nothing: what the program sends is the queue, and the rows that follow will say so.
    pub(super) fn replaced_in_queue(&mut self, at: usize, count: usize, with: Vec<Words>) {
        let rows = self.waiting_rows();
        let Some(end) = at.checked_add(count).filter(|end| *end <= rows.len() && count > 0) else { return };
        let (first, last) = (rows[at], rows[end - 1]);
        if last - first + 1 != count {
            return;
        }
        let new = with.len();
        // Words that were said into a call are still those words in a line that is combined with another or split: the rows that come in their place are said by the call too.
        let spoken = (first..=last).any(|row| self.is_spoken_row(row));
        self.touch(first);
        for _ in 0..count {
            self.items.remove(first);
        }
        for (n, words) in with.into_iter().enumerate() {
            let text = crate::chat_restart::displayed_user_text(&words.text).to_string();
            self.items.insert(first + n, Item::User { text, queued: true, files: words.files });
        }
        if spoken {
            for n in 0..new {
                self.mark_spoken_row(first + n);
            }
        }
        // What the window told the program meanwhile is counted from where the places stand after this: the places past the lines that were replaced move by how many lines more or fewer
        // there are now.
        let moved = |place: &mut usize| {
            if *place >= end {
                *place = *place + new - count;
            }
        };
        self.optimistic_unqueues.iter_mut().for_each(moved);
        for (from, to) in &mut self.optimistic_swaps {
            moved(from);
            moved(to);
        }
    }

    /// The program would not combine or split (`Event::QueueRefused`), and why: the Thread says it once, in the window's words (`ChatLog::queue_refusal`).
    pub(super) fn told_queue_refusal(&mut self, split: bool, why: Why, id: u64) {
        self.queue_refused = Some((self.told, split, why, id));
    }

    /// The refusal that the program told last, with the number of the telling, whether it was of a split, and the name of the combination that was to be split, for a window to say it once.
    pub fn queue_refusal(&self) -> Option<(u64, bool, Why, u64)> {
        self.queue_refused
    }
}

/// What the program tells of the names of its lines that wait, as a test expects to hear it: each line's name and the sum of its words, no files, none of them a combination.
#[cfg(test)]
pub fn names_of(lines: &[(u64, &str)]) -> super::Event {
    super::Event::QueueFacts { lines: lines.iter().map(|(id, text)| QueueFact { id: *id, sum: line_sum(text, &[]), parts: 0, edited: false }).collect(), total: lines.len() }
}
