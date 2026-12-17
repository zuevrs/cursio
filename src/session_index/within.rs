//! What one Thread says of some words, for a caller that already knows which Thread it means (the tasks of assistants name theirs). It counts and cuts as `Index::search_beyond` does,
//! over the messages of that Thread alone, so a hit that is found here is the very hit the one search would give, and is gone to in the same way (`ChatView::show_hit`).
//!
//! Nothing here copies what was said: a message is lent as it is kept, and the sentence of a hit is cut from it when it is shown. A query is read against the vocabulary once, and then a
//! Thread is passed over by one binary search for each word before any of its messages is looked at.

use super::*;

/// The words of a query as numbers into the vocabulary of one index: a message is tested by them, and no text is read.
pub(crate) struct Looking {
    spans: Vec<Span>,
}

/// One message of a Thread that says all the words.
pub(crate) struct Match<'a> {
    /// Its place among the messages of the Thread, from 0: what the hit of the message is made by (`Hit::new`), so that the tasks of assistants say the same of a message as the one search.
    pub message: usize,
    pub who: Who,
    pub text: &'a str,
    /// How many of the words are the very words of the query and not only words that begin with them: what ranks a message above another.
    pub exact: usize,
    /// How many messages before it say the words too, as the Thread counts them to find it again.
    pub nth: usize,
}

impl Index {
    /// The words as this index has them, none where a word is in no message of any Thread (nothing here can say them all) or where there is none.
    pub(crate) fn looking(&self, words: &Words) -> Option<Looking> {
        let mut spans: Vec<Span> = words.words.iter().map(|word| span(&self.vocab, word)).collect();
        if spans.is_empty() || spans.iter().any(|span| span.lo >= span.hi) {
            return None;
        }
        // The rarest word first: most messages are done with at the first test.
        spans.sort_by_key(|span| span.hi - span.lo);
        Some(Looking { spans })
    }

    /// Where each of these Threads (by agent and id) is among the sessions of the index, none where it has no session of one: one pass over all of them, however many are asked for.
    pub(crate) fn places(&self, wanted: &[(Product, &str)]) -> Vec<Option<usize>> {
        let mut slots: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
        for (slot, (product, id)) in wanted.iter().enumerate() {
            slots.entry((product.key(), *id)).or_default().push(slot);
        }
        let mut found = vec![None; wanted.len()];
        for (place, record) in self.records.iter().enumerate() {
            if let Some(asked) = slots.get(&(record.product.key(), record.id.as_str())) {
                for &slot in asked {
                    found[slot] = Some(place);
                }
            }
        }
        found
    }

    /// The session at `place` (from `places`).
    pub(crate) fn record_at(&self, place: usize) -> &Record {
        &self.records[place]
    }

    /// Whether the Thread at `place` has every word somewhere in its messages: where it has not, none of its messages is looked at.
    pub(crate) fn may_say(&self, place: usize, looking: &Looking) -> bool {
        passes(&self.held[place], &looking.spans)
    }

    /// The best message of the Thread at `place` from the message `first` on that says all the words: the first that has the most of them themselves. The messages that were tested are
    /// added to `looked`, which is what a limit on a look is made of.
    pub(crate) fn best_in(&self, place: usize, first: usize, looking: &Looking, looked: &mut usize) -> Option<Match<'_>> {
        let record = &self.records[place];
        let base = self.starts[place] as usize;
        let tokens = &self.tokens[base..base + record.messages.len()];
        let (exact, message) = best_until_all_themselves(tokens, first, &looking.spans, looked)?;
        let nth = (0..message).filter(|&earlier| looking.spans.iter().all(|span| holds(&tokens[earlier], span).is_some())).count();
        let said = &record.messages[message];
        Some(Match { message, who: said.who, text: &said.text, exact, nth })
    }
}

/// `best_message`, but ending at the first message that says every word itself: no later one can say more of them, and the first of the best is the one that counts. The messages of a Thread that
/// is long and says the words at its start are then not all gone through.
fn best_until_all_themselves(messages: &[Box<[u32]>], first: usize, spans: &[Span], looked: &mut usize) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for (place, message) in messages.iter().enumerate().skip(first) {
        *looked += 1;
        let mut exact = 0;
        let mut all = true;
        for span in spans {
            match holds(message, span) {
                Some(itself) => exact += usize::from(itself),
                None => {
                    all = false;
                    break;
                }
            }
        }
        if all && best.is_none_or(|(top, _)| exact > top) {
            best = Some((exact, place));
            if exact == spans.len() {
                break;
            }
        }
    }
    best
}

/// How many of `words` the text says themselves, when it says them all, in any order (a word of three letters or more that begins another counts, as it does in the index): none where it does
/// not say them all. What `best_in` does for a message that is in the index, for words that are not in it (what a task's record says).
pub(crate) fn tally(words: &Words, text: &str) -> Option<usize> {
    let mut seen = vec![false; words.words.len()];
    let mut itself = vec![false; words.words.len()];
    tokens(text, |token, _, _| {
        for (at, word) in words.words.iter().enumerate() {
            if word.is_in(token) {
                seen[at] = true;
                itself[at] |= token == word.text;
            }
        }
    });
    seen.iter().all(|seen| *seen).then(|| itself.iter().filter(|itself| **itself).count())
}

/// The sentence of `text` that says the words as one line, and the places in it (in letters) that are the words: what a row shows of a hit.
pub(crate) fn sentence(words: &Words, text: &str) -> (String, Vec<usize>) {
    excerpt(text, words)
}
