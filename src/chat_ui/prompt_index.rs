//! The messages of the person in a Thread, as an index: which items they are, and the row of the list that each one begins at.
//!
//! The keys that walk from one message to the next and the line that names the message being answered ask the same thing of a Thread: which of the
//! person's messages lies before this place, and which after it. The strip at the side of the Thread (`history_rail`) keeps the items that are messages
//! for its ticks; what counts for a key is a little less. A message that the person carried over from another agent is a card with a brief in it and
//! not something they wrote (`carried::is_card`), and a message that is nothing but a quotation has none of their words in it. The queued ones
//! (not in the list yet), a prompt that repeats a failed try (it has no row of its own) and one with neither words nor files are no messages for the
//! strip either, and they come out of its list already. Notes, answers and the rest of what the agent and the window say are not `Item::User`.
//!
//! The index is data and nothing else: items and row numbers, no view and no drawing. It is made again only when the list or the log changed
//! (`Stamp`), so a key and a frame at rest read no item.
// The keys and the line that ask for it come in the next commits.
#![allow(dead_code)]

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// One message of the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Prompt {
    /// Its place among the items of the log.
    pub(super) item: usize,
    /// The first row of the list that it is drawn in. None where the Thread was built from a later item on (`ChatView.from`): the rows of the older
    /// ones are built when something goes to one of them (`ChatView::reveal`), and until then the message is above every row there is.
    pub(super) row: Option<usize>,
}

/// The person's messages of a Thread, in the order they were written.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct PromptIndex {
    prompts: Vec<Prompt>,
}

impl PromptIndex {
    /// The index of `items`. `marks` are the items that are messages for the strip (`ChatLog::listed` keeps them, and says by their address that
    /// nothing moved), so no item is read to find them again; `row_of` says where an item begins in the list (`ChatView::list_row_of`).
    pub(super) fn made_of(items: &[Item], marks: &[usize], row_of: impl Fn(usize) -> Option<usize>) -> Self {
        let prompts = marks
            .iter()
            .copied()
            .filter(|&ix| items.get(ix).is_some_and(|item| is_a_message(items, ix, item)))
            .map(|item| Prompt { item, row: row_of(item) })
            .collect();
        Self { prompts }
    }

    /// Every message, the oldest first.
    pub(super) fn all(&self) -> &[Prompt] {
        &self.prompts
    }
}

/// Whether the item `ix` of `items` is something the person wrote and that a key can walk to.
fn is_a_message(items: &[Item], ix: usize, item: &Item) -> bool {
    match item {
        // Files that went with the words are the person's own doing: a quotation sent with a file is a message.
        Item::User { text, files, queued: false } => !carried::is_card(items, ix) && (!files.is_empty() || !only_a_quote(text)),
        _ => false,
    }
}

/// Whether `text` is nothing but a quotation, as the Quote of the bar over a selection writes one: every line that has anything in it begins with `>`.
/// A line of the person's own, even one, makes it a message.
fn only_a_quote(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty()).peekable();
    lines.peek().is_some() && lines.all(|line| line.starts_with('>'))
}

/// What an index was made from. While none of it has changed the index is what it was.
pub(super) struct Stamp {
    /// How many times the list was changed (`MessageScrollerState::generation`): a row came, went or was built again, and the row numbers moved.
    pub(super) list: u64,
    /// The log's own list of the messages, which is the very same list while nothing was told about them (`ChatLog::listed`).
    pub(super) marks: Rc<Vec<usize>>,
    /// The first item that the Thread built.
    pub(super) from: usize,
}

impl Stamp {
    fn is(&self, other: &Stamp) -> bool {
        self.list == other.list && self.from == other.from && Rc::ptr_eq(&self.marks, &other.marks)
    }
}

/// The index that was made last, and what it was made from.
#[derive(Default)]
pub(super) struct PromptCache {
    made: Option<(Stamp, Rc<PromptIndex>)>,
    /// How many times an index was made, for a test to count.
    #[cfg(test)]
    pub(super) makes: usize,
}

impl PromptCache {
    /// The index for `stamp`: the one that was made if it was made from the same, else the one that `make` makes now.
    fn get(&mut self, stamp: Stamp, make: impl FnOnce() -> PromptIndex) -> Rc<PromptIndex> {
        if let Some((was, index)) = &self.made
            && was.is(&stamp)
        {
            return index.clone();
        }
        #[cfg(test)]
        {
            self.makes += 1;
        }
        let index = Rc::new(make());
        self.made = Some((stamp, index.clone()));
        index
    }
}

impl ChatView {
    /// The person's messages as of now, made again only when the list or the log changed since the last time.
    pub(super) fn prompts(&self, cx: &App) -> Rc<PromptIndex> {
        let Some(log) = self.terminal.read(cx).chat() else { return Rc::default() };
        let (marks, _) = log.listed(history_rail::lists_from);
        let stamp = Stamp { list: self.list.read(cx).generation(), marks: marks.clone(), from: self.from };
        self.prompt_cache.borrow_mut().get(stamp, || PromptIndex::made_of(&log.items, &marks, |ix| self.list_row_of(ix)))
    }

    /// How many indexes this Thread has made, for a test to count.
    #[cfg(test)]
    pub(super) fn prompt_makes(&self) -> usize {
        self.prompt_cache.borrow().makes
    }
}

/// The cache, as a Thread holds it.
pub(super) type Cache = RefCell<PromptCache>;
