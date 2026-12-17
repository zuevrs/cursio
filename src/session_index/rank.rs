//! What a query asks of one Thread (`Index::search_beyond`), in numbers only: the words that a Thread holds and the words of each of its messages, as numbers into the
//! vocabulary. A query of one word is settled by the words that the Thread holds, without a look at any message of it: the Thread has a message that says the word, and
//! ranks by whether the word itself is among them. Only the Threads that are shown are then read for the message that they show, so that a beginning that most Threads
//! have (`con`) costs a look at the messages of the few Threads of the page and not of all of them. `looked` counts the messages that were looked at: it is what a test
//! says a query costs, for a count does not change with the machine as a time does.

/// The numbers a word stands for in the vocabulary: a word that is only a beginning stands for a range of them.
pub(super) struct Span {
    pub lo: u32,
    pub hi: u32,
    /// The word itself is a word of the vocabulary (its number is `lo`).
    pub exact: bool,
}

/// Whether the message holds a word in the span, and whether it is the word itself and not one that begins with it.
pub(super) fn holds(message: &[u32], span: &Span) -> Option<bool> {
    let at = message.partition_point(|&token| token < span.lo);
    match message.get(at) {
        Some(&token) if token < span.hi => Some(span.exact && token == span.lo),
        _ => None,
    }
}

/// Whether a Thread holds every word of the query somewhere in its messages (`held`: the numbers of the words that any message of it holds). A Thread that holds none of one of the words has
/// no message that holds them all, and is passed over without a look at its messages.
pub(super) fn passes(held: &[u32], spans: &[Span]) -> bool {
    spans.iter().all(|span| holds(held, span).is_some())
}

/// The message of a Thread that a query finds, from the message `first` on: the first that holds every word and has the most of them themselves, and not only words that begin
/// with them. The number of the words themselves and the place of the message. Each message that is tested is counted into `looked`. A message that `allowed` says no to (the author
/// and the period that the person narrowed to) is not tested.
pub(super) fn best_message(messages: &[Box<[u32]>], first: usize, spans: &[Span], looked: &mut usize, allowed: &dyn Fn(usize) -> bool) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for (place, message) in messages.iter().enumerate().skip(first) {
        if !allowed(place) {
            continue;
        }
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
        }
    }
    best
}

/// How a Thread stands to the query: None where no message of it says all the words, else how many of the words are themselves in its best message and, where the messages were
/// looked at, the place of that message. A query of one word is settled with no look at the messages (`first` is 0 where no message is left out): the Thread has a message with
/// the word, and the word itself in one when the first number that it holds in the span is the word's own. The place of the message is then found by `best_message`, for the Threads that are shown.
pub(super) fn standing(held: &[u32], messages: &[Box<[u32]>], first: usize, spans: &[Span], looked: &mut usize) -> Option<(usize, Option<usize>)> {
    if !passes(held, spans) {
        return None;
    }
    if let ([span], 0) = (spans, first) {
        return Some((usize::from(holds(held, span) == Some(true)), None));
    }
    best_message(messages, first, spans, looked, &|_| true).map(|(exact, place)| (exact, Some(place)))
}
