//! The rows of a long answer are drawn from the entry that the Thread made when it was last told what changed. A draw
//! that read all of the answer again for each row that it drew (a hash of the text, to know that the entry is still
//! the answer's) read as many copies of it as there were rows in sight: an answer of five megabytes is some twenty
//! thousand rows, and the frames that drew the first of them were long. The Thread reads the text where it is told
//! (`ensure_said`, `ensure_split_said`); a draw takes the entry by what it was made for (`said_for_draw`) and reads
//! the text where there is none.

use super::*;

/// An answer of `n` paragraphs, each of them a block of its own.
fn answer_of(n: usize) -> String {
    (0..n).map(|at| format!("Paragraph number {at} of the answer.")).collect::<Vec<_>>().join("\n\n")
}

#[test]
fn a_draw_takes_the_entry_that_the_thread_made() {
    let cache = RefCell::new(HashMap::new());
    let text = answer_of(40);
    let made = ensure_said(&cache, 1, &text);
    let drawn = said_for_draw(&cache, 1, &text);
    assert!(
        Arc::ptr_eq(&made.blocks, &drawn.blocks),
        "the blocks that were made are the blocks that are drawn, not blocks made again"
    );
    assert_eq!(drawn.blocks.len(), 40);
}

#[test]
fn a_draw_makes_the_entry_where_there_is_none() {
    let cache = RefCell::new(HashMap::new());
    let text = answer_of(40);
    let drawn = said_for_draw(&cache, 1, &text);
    assert_eq!(drawn.blocks.len(), 40);
    let kept = ensure_said(&cache, 1, &text);
    assert!(Arc::ptr_eq(&drawn.blocks, &kept.blocks), "what the draw made is kept for the next one");
}

#[test]
fn a_draw_of_an_answer_that_has_grown_makes_it_again() {
    let cache = RefCell::new(HashMap::new());
    let made = ensure_said(&cache, 1, &answer_of(40));
    let drawn = said_for_draw(&cache, 1, &answer_of(41));
    assert_eq!(drawn.blocks.len(), 41);
    assert!(!Arc::ptr_eq(&made.blocks, &drawn.blocks));
}

#[test]
fn a_draw_after_the_answer_is_over_makes_it_again() {
    let cache = SaidCache::default();
    let text = answer_of(40);
    cache.set_writing(Some(1));
    let while_saying = ensure_said(&cache, 1, &text);
    cache.set_writing(None);
    let when_over = said_for_draw(&cache, 1, &text);
    assert!(
        !Arc::ptr_eq(&while_saying.blocks, &when_over.blocks),
        "an entry made for an answer that was being written is not the entry of one that is over"
    );
}

/// What a draw does not do: it does not read the words. An entry of this length in this state is the answer's,
/// whatever the words of the text that it is handed, and it is the Thread's telling of what changed that reads them
/// (a read that is asked for sees the change). This is the decision that the long frames came from.
#[test]
fn a_draw_does_not_read_the_words_of_the_answer() {
    let cache = RefCell::new(HashMap::new());
    let said = answer_of(40);
    let other = said.replace("Paragraph", "Sentence_");
    assert_eq!(said.len(), other.len());
    let made = ensure_said(&cache, 1, &said);
    let drawn = said_for_draw(&cache, 1, &other);
    assert!(Arc::ptr_eq(&made.blocks, &drawn.blocks));
    let read = ensure_said(&cache, 1, &other);
    assert!(!Arc::ptr_eq(&made.blocks, &read.blocks), "a read of the words sees that they are other");
}
