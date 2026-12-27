//! Keep resident rows on the window thread and read saved messages on the background executor.
mod matches;
mod threads;
pub(crate) use threads::{numbered_title, sibling_numbers};
pub(super) use threads::{label_threads, merge_threads};
pub(crate) use matches::{combined, same_read};
pub(crate) mod saved;
use crate::chat::{Item, Rows, RowsMark};

const MAX_ROWS: usize = 4096;
const MAX_BYTES: usize = 512 * 1024;
const MAX_MESSAGE: usize = 32 * 1024;
const MAX_HITS: usize = 24;
const CONTEXT: usize = 144;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub(crate) pane: crate::layout::PaneId,
    pub(crate) binding: String,
    row: usize,
    mark: Option<RowsMark>,
    pub(crate) saved: Option<Box<saved::Place>>,
}

impl Target {
    pub(crate) fn resolve(&self, rows: &Rows) -> Option<usize> {
        if rows.is_filed() || rows.first_changed_since(self.mark?) <= self.row || self.row >= rows.len() {
            return None;
        }
        Some(self.row)
    }
}

#[derive(Clone)]
pub struct Hit {
    pub(crate) from_user: bool,
    pub snippet: String,
    pub target: Target,
}

pub(crate) struct Search<'a> {
    words: &'a [String],
    remaining: usize,
    bytes: usize,
    pub hits: Vec<Hit>,
}

/// Search the same visible user turn before and after the conversation is filed.
fn visible_user(text: &str) -> &str {
    let mut text = crate::chat_restart::displayed_user_text(text);
    while let Some(rest) = crate::acp::after_the_note(text) {
        text = crate::chat_restart::displayed_user_text(rest);
    }
    if crate::acp::begins_with_the_note(text) { "" } else { text }
}

impl<'a> Search<'a> {
    pub fn new(words: &'a [String]) -> Self {
        let valid = (1..=12).contains(&words.len()) && words.iter().all(|word| !word.is_empty() && word.len() <= 256);
        Self { words, remaining: if valid { MAX_ROWS } else { 0 }, bytes: MAX_BYTES, hits: Vec::new() }
    }

    pub fn done(&self) -> bool {
        self.remaining == 0 || self.bytes == 0 || self.hits.len() >= MAX_HITS
    }

    pub fn scan(&mut self, pane: crate::layout::PaneId, binding: &str, rows: &Rows) {
        if self.done() || rows.is_filed() {
            return;
        }
        for (at, item) in rows.iter().enumerate().rev() {
            if self.done() {
                break;
            }
            self.remaining -= 1;
            let text = match item {
                Item::User { text, queued: false, .. } | Item::Said(text) => text,
                _ => continue,
            };
            if text.len() > MAX_MESSAGE || text.len() > self.bytes {
                continue;
            }
            self.bytes -= text.len();
            let text = if matches!(item, Item::User { .. }) { visible_user(text) } else { text };
            let folded = crate::fold::lower(text);
            let Some(at_word) = matches::match_at(&folded, self.words) else { continue };
            self.hits.push(Hit {
                from_user: matches!(item, Item::User { .. }),
                snippet: snippet(text, &folded, at_word, &self.words[0]),
                target: Target { pane, binding: binding.to_owned(), row: at, mark: Some(rows.mark()), saved: None },
            });
        }
    }
}

fn snippet(original: &str, folded: &str, at: usize, word: &str) -> String {
    // Normalisation can move byte boundaries. Keep the original spelling when the match still lines up.
    let len = word.len();
    let text = match original.get(at..at + len) {
        Some(found) if crate::fold::lower(found) == word => original,
        _ => folded,
    };
    let before = crate::graphemes::tail(&text[..at], 16);
    let start = at - before.len();
    let part = crate::graphemes::head(&text[start..], CONTEXT.max(before.chars().count() + text[at..at + len].chars().count()));
    let left = if start > 0 { "…" } else { "" };
    let right = if start + part.len() < text.len() { "…" } else { "" };
    format!("{left}{}{right}", crate::graphemes::on_one_line(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_search_keeps_the_same_row_and_conversation() {
        let rows = Rows::new(vec![Item::Said("release".into())]);
        let words = ["release".to_string()];
        let find = |binding: &str| {
            let mut search = Search::new(&words);
            search.scan(1, binding, &rows);
            search.hits.pop().unwrap().target
        };
        let first = find("main");
        assert_ne!(first, find("other"));
        assert_eq!(first, find("main"));
        assert_eq!(first.resolve(&rows), Some(0));
    }

    #[test]
    fn only_sent_messages_and_replies_match_in_one_row() {
        let mut rows = Rows::new(vec![
            Item::User { text: "Alpha Beta".into(), queued: false, files: vec![] },
            Item::Thought("alpha beta".into()),
            Item::User { text: "alpha beta".into(), queued: true, files: vec![] },
            Item::Said("alpha".into()),
            Item::Said(format!("{}БЕТА Alpha", "x".repeat(800))),
        ]);
        let words = ["alpha".into(), "бета".into()];
        let mut search = Search::new(&words);
        search.scan(1, "a", &rows);
        assert_eq!(search.hits.len(), 1);
        assert!(!search.hits[0].from_user);
        let hit = &search.hits[0];
        assert!(hit.snippet.contains("БЕТА Alpha"));
        assert_eq!(hit.target.resolve(&rows), Some(4));
        rows.push(Item::Said("later".into()));
        assert_eq!(hit.target.resolve(&rows), Some(4));
        rows.remove(4);
        assert_eq!(hit.target.resolve(&rows), None);
    }

    #[test]
    fn separate_words_in_different_messages_and_private_work_do_not_match() {
        let rows = Rows::new(vec![
            Item::User { text: "one".into(), queued: false, files: vec![] },
            Item::Said("two".into()),
            Item::Thought("one two".into()),
            Item::User { text: "one two".into(), queued: true, files: vec![] },
            Item::Said(format!("one two {}", "a".repeat(MAX_MESSAGE))),
        ]);
        let words = ["one".into(), "two".into()];
        let mut search = Search::new(&words);
        search.scan(1, "a", &rows);
        assert!(search.hits.is_empty());
    }

    #[test]
    fn newest_first_and_one_budget_across_threads() {
        let rows = Rows::new((0..50).map(|i| Item::Said(format!("hit {i}"))).collect());
        let words = ["hit".into()];
        let mut search = Search::new(&words);
        search.scan(2, "a", &rows);
        search.scan(3, "b", &rows);
        assert_eq!(search.hits.len(), MAX_HITS);
        assert_eq!(search.hits[0].snippet, "hit 49");
        assert!(search.hits.iter().all(|hit| hit.target.pane == 2));
        assert!(Search::new(&[]).done());
    }
}
