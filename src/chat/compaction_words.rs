//! The notes of a compaction that was done, read by their words, and the ONE row that two of them make.
//!
//! An agent tells one compaction in more than one way and the engine writes a note for each: the route that Codex takes says it twice, `Context compacted` (a report with no
//! size in it) and then `compacted: 36.6k → 7.7k tokens` (the same report with the sizes), omp says `compacted: 84k -> 22k`, an agent that only answers `/compact` with a sentence
//! says `Context compacted.`, and omp's own bridge adds what it was told in words in a bracket. The Thread draws a compaction as ONE row (`chat_ui::notes::compaction`), so the
//! words are read here, once, for the row and for the log, and the log keeps ONE note when the second says what the first said with the sizes in it (`ChatLog::joins_a_compaction`).

use super::{ChatLog, Item};

/// The sizes of the context that a note of a compaction says, as the agent wrote them (`84k`, `7.7k`), when it said them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sizes {
    pub before: Option<String>,
    pub after: Option<String>,
}

impl Sizes {
    /// Whether the note said a size at all.
    pub fn any(&self) -> bool {
        self.before.is_some() || self.after.is_some()
    }
}

/// What the words of a note say of a compaction that was done, or none for words that say anything else (an agent's own summary in place of numbers, a word of the person's, a
/// failure): the five spellings that the routes write are `Context compacted` (with or without its full stop, and `Compaction complete`, `compacted`), `compacted: 84k -> 22k` and
/// `compacted: 84k → 22k tokens` (the sizes before and after, or only the first, with omp's own words after them), and `compacted to 22k tokens` (only the second).
pub fn done_of(text: &str) -> Option<Sizes> {
    let text = text.trim();
    let bare = text.strip_suffix('.').unwrap_or(text);
    if matches!(bare, "Context compacted" | "Compaction complete" | "compacted") {
        return Some(Sizes::default());
    }
    if let Some(after) = text.strip_prefix("compacted to ") {
        let after = after.strip_suffix(" tokens")?.trim();
        return is_size(after).then(|| Sizes { before: None, after: Some(after.to_string()) });
    }
    let sizes = text.strip_prefix("compacted: ")?;
    // omp says in words after the sizes what it was told: its summary of the conversation after a dash (a typed `/compact`) or `(Compacted context from 84000 tokens)` (an automatic one).
    let sizes = sizes.split_once(" \u{2014} ").map_or(sizes, |(head, _)| head);
    let sizes = match sizes.split_once(" (Compacted context from ") {
        Some((head, tail)) if tail.ends_with(" tokens)") => head,
        _ => sizes,
    };
    let sizes = sizes.trim();
    let sizes = sizes.strip_suffix(" tokens").unwrap_or(sizes);
    let (before, after) = match sizes.split_once(" -> ").or_else(|| sizes.split_once(" \u{2192} ")) {
        Some((before, after)) => (before.trim(), Some(after.trim())),
        None => (sizes.trim(), None),
    };
    (is_size(before) && after.is_none_or(is_size)).then(|| Sizes { before: Some(before.to_string()), after: after.map(str::to_string) })
}

/// Whether some words are a count of tokens as `omp_rpc::compact_tokens` writes one: `900`, `84k`, `8.2k`, `1M`.
fn is_size(word: &str) -> bool {
    let digits = word.strip_suffix(['k', 'M']).unwrap_or(word);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
    let all_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    all_digits(whole) && all_digits(part)
}

impl ChatLog {
    /// Whether the note `text` only says again a compaction that the note before it said, so that no row of its own is made: the last row that does not wait for its turn is a note
    /// of a compaction that was done, and one of the two says no size. Where the new one has the sizes and the old one had none, the old row takes the new words (it keeps its place
    /// and the moment it was seen at); where the new one says nothing more, the old row stands. Two notes that both have sizes are two compactions, and two rows.
    pub(super) fn joins_a_compaction(&mut self, text: &str) -> bool {
        let Some(new) = done_of(text) else { return false };
        let Some(at) = self.tail().checked_sub(1) else { return false };
        let Item::Note { text: before, bad: false } = &self.items[at] else { return false };
        let Some(old) = done_of(before) else { return false };
        match (old.any(), new.any()) {
            (true, true) => false,
            (false, true) => {
                self.touch(at);
                self.items[at] = Item::Note { text: text.to_string(), bad: false };
                true
            }
            (_, false) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Event;

    fn sizes(before: Option<&str>, after: Option<&str>) -> Option<Sizes> {
        Some(Sizes { before: before.map(str::to_string), after: after.map(str::to_string) })
    }

    /// The spellings that the routes write are read for what they say, with the sizes as the agent wrote them; words that only look like them are not.
    #[test]
    fn the_spellings_of_every_route_are_read_and_the_words_that_only_look_like_them_are_not() {
        assert_eq!(done_of("Context compacted"), sizes(None, None));
        assert_eq!(done_of("  Context compacted. \n"), sizes(None, None), "the full stop of an agent that answers in a sentence");
        assert_eq!(done_of("Compaction complete"), sizes(None, None), "omp's own bridge with no number");
        assert_eq!(done_of("compacted: 84k -> 22k"), sizes(Some("84k"), Some("22k")));
        assert_eq!(done_of("compacted: 36.6k \u{2192} 7.7k tokens"), sizes(Some("36.6k"), Some("7.7k")), "the report that carries the sizes (`air.rs`)");
        assert_eq!(done_of("compacted: 1.2M -> 120k"), sizes(Some("1.2M"), Some("120k")));
        assert_eq!(done_of("compacted: 84k"), sizes(Some("84k"), None));
        assert_eq!(done_of("compacted: 84k tokens"), sizes(Some("84k"), None));
        assert_eq!(done_of("compacted to 7.7k tokens"), sizes(None, Some("7.7k")));
        assert_eq!(
            done_of("compacted: 84k -> 22k (Compacted context from 84000 tokens)"),
            sizes(Some("84k"), Some("22k")),
            "omp's bridge says in words what it was told, after the sizes"
        );
        assert_eq!(
            done_of("compacted: 84k -> 22k \u{2014} Kept the plan and the open files."),
            sizes(Some("84k"), Some("22k")),
            "a typed `/compact` of omp says its summary after a dash: the sizes are the row, the sentence stays in the note"
        );
        for text in [
            "The conversation so far was about tests.",
            "compacted: the history",
            "compacted: 84k -> lots",
            "compacted: -> 22k",
            "compacted to lots tokens",
            "compacted to 22k",
            "Context compacted twice",
            "Compaction aborted",
            "Compaction skipped",
            "compacted: the history \u{2014} the summary the agent wrote",
            "",
        ] {
            assert_eq!(done_of(text), None, "{text:?}");
        }
    }

    fn note(text: &str) -> Event {
        Event::Note { text: text.into(), bad: false }
    }

    fn notes(log: &ChatLog) -> Vec<String> {
        log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
    }

    /// The two reports of one compaction, in either order, are ONE note with the sizes in it; two compactions that both have sizes are two notes, and a note that is not a
    /// compaction's is never taken in.
    #[test]
    fn two_reports_of_one_compaction_are_one_note_and_two_compactions_are_two() {
        let mut log = ChatLog::default();
        log.apply(note("Context compacted"));
        log.apply(note("compacted: 36.6k \u{2192} 7.7k tokens"));
        assert_eq!(notes(&log), ["compacted: 36.6k \u{2192} 7.7k tokens"], "the words, then the sizes: the row keeps its place and takes the sizes");

        let mut log = ChatLog::default();
        log.apply(note("compacted: 36.6k \u{2192} 7.7k tokens"));
        log.apply(note("Context compacted"));
        assert_eq!(notes(&log), ["compacted: 36.6k \u{2192} 7.7k tokens"], "the sizes, then the words: nothing more to say");

        let mut log = ChatLog::default();
        log.apply(note("Context compacted"));
        log.apply(note("Context compacted."));
        assert_eq!(notes(&log), ["Context compacted"], "the same words twice are one");

        let mut log = ChatLog::default();
        log.apply(note("compacted: 84k -> 22k"));
        log.apply(note("compacted: 22k -> 9k"));
        assert_eq!(notes(&log).len(), 2, "two compactions with their sizes are two rows");

        let mut log = ChatLog::default();
        log.apply(note("Context compacted"));
        log.apply(note("a note of something else"));
        log.apply(note("compacted: 84k -> 22k"));
        assert_eq!(notes(&log).len(), 3, "a note between them is the end of the first: nothing is joined across it");

        let mut log = ChatLog::default();
        log.apply(Event::Note { text: "Context compaction failed: too long".into(), bad: true });
        log.apply(note("Context compacted"));
        assert_eq!(notes(&log).len(), 2, "a failure is not a compaction that was done");
    }
}
