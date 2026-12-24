//! Messages that wait, combined into one before they are sent and split apart again (`chat::Input::QueueJoin`, `QueueSplit`).
//!
//! The queue is the engine's (`Engine::queue`), so it is the engine that says yes or no. A window picks lines by the name that the queue gave each message when it came in
//! (`Saying::id`, told beside the rows as `chat::Event::QueueFacts`), and the engine looks the names up again when it is asked: a place moves and two messages can say the same
//! words, a name is one message's for as long as it waits and is never another's. What is asked is done whole or not at all: the lines are replaced by the one that they make, in
//! the place of the first, in one step, and a refusal (`chat::queue_join::Why`) leaves the queue as it was. Nothing here sends a message, stops a turn or takes the queue off its
//! pause: a combination waits as any message does, and is sent when its turn comes.
//!
//! A combination keeps the messages it was made of (`Saying::parts`, saved with it in the queue file), so that it can be split in its place with the names they had. What goes to the
//! agent is each of them in its own place (`Engine::prompt_of_parts`): the words of one, then its files, then the words of the next. Where the words of a combination were changed
//! after it was made (taken back, changed in the field, said again: `chat::Input::SayAgain`) it says so (`Saying::edited`), what goes to the agent is those words, and a split
//! asks first, for it would put the change away.

use super::*;
use crate::chat::queue_join::{line_sum, QueueFact, Why, Words, MOST_FACTS};

/// What one message was before it was combined with others: the name it had in the queue, its words and its files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) id: u64,
    pub(super) text: String,
    pub(super) files: Vec<String>,
}

/// A combination that its person took back to change its words (`Engine::unqueue`): what it was made of waits here, by its name, for the message that comes back (`chat::Input::SayAgain`).
#[derive(Debug)]
struct Taken {
    id: u64,
    parts: Vec<Part>,
}

/// What the engine told a window of one message that waits: its name, the sum of its words and files where it has no name, whether it is a combination, whether it was changed.
type Sign = (u64, u64, u32, bool);

/// The queue's own names, what a window was told of them last, and the combinations that were taken back to be changed.
#[derive(Debug, Default)]
pub(super) struct Names {
    /// The last name that was given: the next is one more, so that no name is given twice in the run of the program.
    last: u64,
    /// What a window was told of the queue last, so that it is told again only when that changes (`Engine::tell_queue_facts`).
    told: Option<Vec<Sign>>,
    taken: Vec<Taken>,
}

/// The most combinations that are kept for the message that comes back changed: a person changes one at a time.
const MOST_TAKEN: usize = 4;

/// The words that a combination of these messages says: theirs one after the other with an empty line between, the messages that have no words (a file alone) left out. The labels of
/// the pictures that stand in the words of a message count its own files from the first, and in the combination the files of the messages before it come first: they count on
/// (`inline_media::shifted`), so that the label of a picture is still the number of its file.
pub(super) fn joined_text(parts: &[Part]) -> String {
    let mut before = 0;
    let mut told = Vec::new();
    for part in parts {
        if !part.text.trim().is_empty() {
            told.push(crate::inline_media::shifted(&part.text, part.files.len(), before));
        }
        before += part.files.len();
    }
    told.join("\n\n")
}

/// The files that a combination of these messages carries: those of each in its own order, none left out, none said once that was said twice.
pub(super) fn joined_files(parts: &[Part]) -> Vec<String> {
    parts.iter().flat_map(|part| part.files.iter().cloned()).collect()
}

/// The words of a message as a window is told them: one of more than a piece is cut (`Telling::in_pieces`), and the brief of a restart is left off (`ChatLog::apply`).
fn told_text(text: &str) -> String {
    let shown = if too_long(text) { format!("{}\u{2026}", &text[..piece_at(text)]) } else { text.to_string() };
    crate::chat_restart::displayed_user_text(&shown).to_string()
}

/// Whether the words are a command of the agent or of its shell, as the first turn's note and the turn that was taken back leave them (`with_instructions_note`): they begin with `/` or `!`.
/// In the middle of other words a command is only words, and before them it would take the rest as its own, so a message like that is not combined.
fn is_command(text: &str) -> bool {
    let first = text.trim_start();
    first.starts_with('/') || first.starts_with('!')
}

impl Saying {
    /// Whether the words or the files of a combination are no longer what the messages it was made of say.
    pub(super) fn edited(&self) -> bool {
        !self.parts.is_empty() && (self.text != joined_text(&self.parts) || self.files != joined_files(&self.parts))
    }

    /// What a window is told of it beside its row.
    fn fact(&self) -> QueueFact {
        QueueFact { id: self.id, sum: line_sum(&told_text(&self.text), &self.files), parts: self.parts.len() as u32, edited: self.edited() }
    }

    /// What changes of it that a window must be told again: a message with a name never changes its words, so the name and the parts say it; one with none is told by its words.
    fn sign(&self) -> Sign {
        let sum = if self.id == 0 { line_sum(&told_text(&self.text), &self.files) } else { 0 };
        (self.id, sum, self.parts.len() as u32, self.edited())
    }
}

impl Names {
    /// The name of a message that comes into the queue.
    pub(super) fn give(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// A combination that was taken back to be changed: what it was made of is kept for the message that comes back under its name.
    pub(super) fn keep_taken(&mut self, id: u64, parts: Vec<Part>) {
        self.taken.retain(|taken| taken.id != id);
        self.taken.push(Taken { id, parts });
        if self.taken.len() > MOST_TAKEN {
            self.taken.remove(0);
        }
    }

    /// What the combination called `id` was made of, if it was taken back and is not yet said again: it is given once.
    fn take_back(&mut self, id: u64) -> Vec<Part> {
        match self.taken.iter().position(|taken| taken.id == id) {
            Some(at) if id != 0 => self.taken.remove(at).parts,
            _ => Vec::new(),
        }
    }
}

impl Engine {
    /// A message of the person that comes into the queue is given its name.
    pub(super) fn named(&mut self, mut message: Saying) -> Saying {
        message.id = self.names.give();
        message
    }

    /// Combines the messages that wait with these names into one, in the place of the first. All of it or none: see `plan_join`.
    pub(super) fn join_queued(&mut self, ids: &[u64], out: &mut Vec<Out>) {
        match self.plan_join(ids) {
            Err(why) => self.window(out, chat::Event::QueueRefused { split: false, why, id: 0 }),
            Ok((first, joined)) => {
                let joined = self.named(joined);
                self.replace_waiting(first, ids.len(), vec![joined], out);
            }
        }
    }

    /// Apply one replacement only after its file is safe. A failed write must leave the same rows,
    /// names and files in the window, the running Thread and the session restored after a restart.
    fn replace_waiting(&mut self, first: usize, count: usize, replacement: Vec<Saying>, out: &mut Vec<Out>) {
        let after = self.queue.iter().take(first).chain(replacement.iter()).chain(self.queue.iter().skip(first + count));
        if let Err(error) = self.write_waiting(after) {
            let text = tr_f!("Could not save the queue. No messages changed. {why}", why = crate::io_words::why(&error));
            self.window(out, chat::Event::Note { text, bad: true });
            return;
        }
        let at = self.queue.iter().take(first).filter(|waiting| !waiting.wake).count();
        let with = replacement.iter().map(|message| Words { text: message.text.clone(), files: message.files.clone() }).collect();
        self.queue.drain(first..first + count);
        for (n, message) in replacement.into_iter().enumerate() {
            self.queue.insert(first + n, message);
        }
        self.window(out, chat::Event::QueueReplaced { at, count, with });
    }

    /// What the combination of these names would be, and where it stands in the queue, or why it cannot be made. The queue is not touched: whatever is wrong with any of the lines,
    /// or with all of them together, is found before anything is changed, and every line is looked up again by its name now, not as the window saw it when it asked.
    fn plan_join(&self, ids: &[u64]) -> Result<(usize, Saying), Why> {
        if ids.len() < 2 {
            return Err(Why::Few);
        }
        let mut places = Vec::with_capacity(ids.len());
        for id in ids {
            let place = (*id != 0).then(|| self.queue.iter().position(|waiting| waiting.id == *id)).flatten();
            places.push(place.ok_or(Why::Gone)?);
        }
        let (first, last) = (places.iter().copied().min().unwrap_or(0), places.iter().copied().max().unwrap_or(0));
        if self.queue.iter().skip(first).take(last - first + 1).any(|waiting| waiting.wake) {
            return Err(Why::Wake);
        }
        // Next to each other and in the order of the queue, as they were named: a line that is left out or named twice is a gap.
        if places.iter().enumerate().any(|(at, place)| *place != first + at) {
            return Err(Why::Apart);
        }
        let mut parts: Vec<Part> = Vec::new();
        for place in first..=last {
            let waiting = &self.queue[place];
            if self.sending(place) {
                return Err(Why::Sending);
            }
            if waiting.owned || waiting.for_replacement != self.queue[first].for_replacement {
                return Err(Why::Provider);
            }
            if waiting.edited() {
                return Err(Why::Edited);
            }
            let as_parts = if waiting.parts.is_empty() { vec![Part { id: waiting.id, text: waiting.text.clone(), files: waiting.files.clone() }] } else { waiting.parts.clone() };
            if as_parts.iter().any(|part| is_command(&part.text)) {
                return Err(Why::Command);
            }
            parts.extend(as_parts);
        }
        // Words that a window could not be told whole (`too_long`) would come back to the field cut, for the person to change them: no message is made that cannot be taken back whole.
        let text = joined_text(&parts);
        let files = joined_files(&parts);
        if too_long(&text) {
            return Err(Why::TooLong);
        }
        if files.len() > chat::MOST_FILES_WITH_A_MESSAGE {
            return Err(Why::TooManyFiles);
        }
        // The files are looked at as they are now: one that was taken away since the messages were said, or that the agent cannot be given now, is no file to send in the place that it had.
        let (kept, left) = self.sendable(files.clone());
        if !left.is_empty() || kept.len() != files.len() || files.iter().any(|file| !std::path::Path::new(file).is_file()) {
            return Err(Why::FileGone);
        }
        // Split needs both the combined message and its originals on disk. Check the same JSON budget as
        // save_queue before replacing anything: otherwise combining two rows can evict an unrelated later draft.
        let joined = Saying { text, files, parts, for_replacement: self.queue[first].for_replacement, ..Saying::default() };
        let after = self.queue.iter().take(first).chain(std::iter::once(&joined)).chain(self.queue.iter().skip(last + 1));
        if !self.queue_fits(after) {
            return Err(Why::TooLong);
        }
        // Its name is given at the commit (`join_queued`), so that a refusal gives none.
        Ok((first, joined))
    }

    /// Whether the message at this place of the queue is on its way: it was pressed `Send now` (the first lines are those, `Hurry`), or its turn is held while the agent is begun again on
    /// another account (`hold_for_account` put it first, and `begin_held` starts whatever is first).
    fn sending(&self, place: usize) -> bool {
        place < self.hurry.hurried() || (place == 0 && self.held.is_some())
    }

    /// Splits the combination with this name into the messages it was made of, in its place. A combination whose words were changed is split only where `discard` says that the change is let go.
    pub(super) fn split_queued(&mut self, id: u64, discard: bool, out: &mut Vec<Out>) {
        let place = (id != 0).then(|| self.queue.iter().position(|waiting| waiting.id == id)).flatten();
        let refused = match place {
            None => Some(Why::Gone),
            Some(place) if self.queue[place].parts.is_empty() => Some(Why::Gone),
            Some(place) if self.sending(place) => Some(Why::Sending),
            Some(place) if self.queue[place].edited() && !discard => Some(Why::Edited),
            Some(_) => None,
        };
        let (Some(place), None) = (place, refused) else {
            let why = refused.unwrap_or(Why::Gone);
            self.window(out, chat::Event::QueueRefused { split: true, why, id });
            return;
        };
        let split = self.queue[place].parts.iter()
            .map(|part| Saying {
                text: part.text.clone(), files: part.files.clone(), id: part.id,
                for_replacement: self.queue[place].for_replacement, ..Saying::default()
            })
            .collect();
        self.replace_waiting(place, 1, split, out);
    }

    /// A combination that was taken back and comes back (`chat::Input::SayAgain`): said as any message is, with what it was made of, where the engine kept it.
    pub(super) fn said_again(&mut self, text: String, files: Vec<String>, was: u64, out: &mut Vec<Out>) {
        let parts = self.names.take_back(was);
        self.said_with(text, files, parts, out);
    }

    /// What a window is told of the queue, when it changes: the first lines by name, and how many wait (`chat::Event::QueueFacts`). It follows the events that say what changed, so a window
    /// that applies them in order has the rows that the facts are about.
    pub(super) fn tell_queue_facts(&mut self, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        let waiting = || self.queue.iter().filter(|waiting| !waiting.wake);
        let told = self.names.told.as_deref().unwrap_or(&[]);
        if told.len() == waiting().count() && told.iter().copied().eq(waiting().map(Saying::sign)) {
            return;
        }
        let signs: Vec<Sign> = waiting().map(Saying::sign).collect();
        let lines: Vec<QueueFact> = waiting().take(MOST_FACTS).map(Saying::fact).collect();
        let total = signs.len();
        let before = out.len();
        self.window(out, chat::Event::QueueFacts { lines, total });
        // A window that was not told (a session is being opened in its place) is told again by the next change, or by the telling of the Thread (`window_resend`).
        if out.len() > before {
            self.names.told = Some(signs);
        }
    }

    /// A window asks for the Thread again: it is told the queue by name again after it.
    pub(super) fn forget_told_facts(&mut self) {
        self.names.told = None;
    }

    /// What goes to the agent of a combination: each message in its own place, its words and then its files, as the message would have gone alone (`prompt_of`); the person's note,
    /// if there is one, goes first. The labels of the pictures count the files of the request and not those of their own message where the words go whole, so that the second message
    /// does not say `[Attachment 1]` of the file that the first one called that (`Engine::blocks_of`); an agent that keeps the order of the blocks is told no label.
    pub(super) fn prompt_of_parts(&self, message: &Saying) -> Value {
        let mut blocks = Vec::new();
        let mut before = 0;
        for (at, part) in message.parts.iter().enumerate() {
            let one = Saying { text: part.text.clone(), files: part.files.clone(), note: if at == 0 { message.note.clone() } else { String::new() }, ..Saying::default() };
            let (own, went) = self.blocks_of(&one, before);
            blocks.extend(own);
            before += went;
        }
        Value::Array(blocks)
    }
}

#[cfg(test)]
mod tests;
