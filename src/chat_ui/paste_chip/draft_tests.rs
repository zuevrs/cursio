//! What a field holds as words and what a draft gives back of them are one limit: the field is never let hold more than the draft keeps, or the end of the words is gone at the next start.

use super::*;
use crate::scrollsave::DRAFT_MAX_BYTES;

#[test]
fn a_draft_keeps_as_many_bytes_as_a_field_takes_as_words_whichever_way_they_came() {
    const { assert!(DRAFT_MAX_BYTES >= FIELD_FOLD_BYTES, "a field of the size it is folded at is a draft of the same words") };
    const { assert!(DRAFT_MAX_BYTES >= MOST_BYTES_AS_TEXT, "so is the most that ⇧⌘V puts in it as text") };
}
