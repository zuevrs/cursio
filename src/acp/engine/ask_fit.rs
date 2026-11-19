//! What a window is told of an ask is cut to what it can take (the audit `night_ask_cards_all_agents`).
//!
//! A window takes an event of at most `osc::REPORT_LIMIT` bytes and drops a longer one whole, telling nobody: the card never came, and the agent
//! waited for an answer to it for good. An agent may offer as many choices, and ask a question as long, as a message can hold (a list of three
//! thousand rows with a line under each is more than a window takes; so is a question of a hundred thousand letters). The card, for its part, holds
//! no more than `chat::MOST_OFFERS` rows. So what is told is the first part of the ask that fits, a row never cut in the middle of a letter, and what
//! was left out is said in a row of the Thread (`said`), once, where the card is first drawn. The answer of a row that is told is the answer of the
//! row of the same place in what the agent offered, whatever was left after it, as the pending ask holds all of them.

use super::*;

/// The most bytes of the question that are told: what the card clamps its question to (`ask_card::MOST_QUESTION` letters), as bytes.
const MOST_QUESTION_BYTES: usize = 20_000;
/// The least that is told of a question, however long its rows are: a few paragraphs.
const LEAST_QUESTION_BYTES: usize = 1_000;
/// The most bytes of the words of one row, of what is said under it, and of the heading over the question: a row is a line or two, not a page.
const MOST_WORDS_BYTES: usize = 2_000;

/// How many bytes an event is as the JSON that a window is told.
fn size(event: &chat::Event) -> usize {
    serde_json::to_string(event).map_or(usize::MAX, |json| json.len())
}

/// The words, or the start of them that has `most` bytes, ending in an ellipsis where it was cut (it is the card's own sign of a cut line).
fn cut_words(words: &mut String, most: usize) {
    if words.len() > most {
        let kept = crate::graphemes::head_bytes(words, most.saturating_sub('\u{2026}'.len_utf8())).len();
        words.truncate(kept);
        words.push('\u{2026}');
    }
}

/// The ask as a window is told of it: the rows and the words cut to what it takes. An event that is no ask is told as it is.
pub(super) fn fit(mut event: chat::Event) -> chat::Event {
    let mut rows = chat::MOST_OFFERS;
    let mut question = MOST_QUESTION_BYTES;
    loop {
        if let chat::Event::Ask { title, offers, shape, .. } = &mut event {
            cut_words(title, question);
            if offers.len() > rows {
                offers.truncate(rows);
            }
            for words in offers.iter_mut().chain(shape.notes.iter_mut()) {
                cut_words(words, MOST_WORDS_BYTES);
            }
            shape.notes.truncate(rows);
            shape.ways.truncate(rows);
            shape.picked.retain(|at| *at < rows);
            shape.pick = shape.pick.filter(|at| *at < rows);
            for words in shape.head.iter_mut().chain(shape.typed.iter_mut()).chain(shape.free.iter_mut()) {
                cut_words(words, MOST_WORDS_BYTES);
            }
        } else {
            return event;
        }
        if size(&event) <= MOST_JSON {
            return event;
        }
        // Still more than a window takes: the rows go first, by halves, as they are what the bytes are; then the question; then what a picture of
        // the ask carries inline, which is no part of what was said.
        if rows > 1 {
            rows = rows.div_ceil(2);
        } else if question > LEAST_QUESTION_BYTES {
            question = (question / 2).max(LEAST_QUESTION_BYTES);
        } else if let chat::Event::Ask { shape, .. } = &mut event
            && shape.pictures.iter().any(|picture| picture.data_uri.is_some())
        {
            shape.pictures.iter_mut().for_each(|picture| picture.data_uri = None);
        } else {
            return event;
        }
    }
}

/// What the Thread says where the card was told in part: how many choices the agent offered and how many the card has, and how long its question
/// was. `whole` is what the pending ask holds, as the number of its offers and the letters of its question; `told` is what the window was told.
pub(super) fn said(whole: (usize, usize), told: &chat::Event) -> Option<String> {
    let chat::Event::Ask { title, offers, .. } = told else {
        return None;
    };
    let mut said = Vec::new();
    if offers.len() < whole.0 {
        said.push(format!("The agent offered {} choices; the card has the first {}", crate::diff::thousands(whole.0), crate::diff::thousands(offers.len())));
    }
    let letters = title.chars().count();
    if letters < whole.1 {
        said.push(format!("The question is {} letters long; the card has the first {}", crate::diff::thousands(whole.1), crate::diff::thousands(letters.saturating_sub(1))));
    }
    (!said.is_empty()).then(|| said.join(". "))
}
