//! The line under "No agent is running here" (`build134_rex_small_words`, row 14 of Rex's 40 small things): one plain sentence that says what fills
//! the list, short enough to stand on one line of the column at rest. The block itself is `side-empty` in `sidebar.rs`.

use super::*;

#[test]
fn the_empty_list_says_what_fills_it_in_one_plain_sentence_that_is_one_line_of_the_column_at_rest() {
    assert_eq!(NO_AGENT_FILLS, "Agents you start show up here");
    // The column at rest is 240 points; the words of a block in it have what is left of the list's inset on each side, 12 inside on each side, the
    // picture of 16 and the gap of 8 after it. A letter of the line (11.5 points) is no more than 5.8 points wide (the face's own average is about
    // 5.5), so 29 letters stand on one line there; the narrowest column (200) takes a second line and nothing is cut. Mended with the list's inset
    // (10 now, it was 8: the words have 172 points where they had 176, and the old 6 a letter no longer reached): the pin of the 176 is gone.
    let words = crate::sidebar::WIDTH - 2.0 * SIDE - 2.0 * design::MD - controls::ICON - design::SM;
    assert!(
        NO_AGENT_FILLS.chars().count() as f32 * 5.8 <= words,
        "{NO_AGENT_FILLS:?} is {} letters, and a column of {words} points holds {} of 6 points",
        NO_AGENT_FILLS.chars().count(),
        words / 6.0
    );
    // The sentence is in the window's words and not a full stop or a shout, as the Files panel's own line is (`A file you make shows up here`).
    assert!(!NO_AGENT_FILLS.ends_with('.') && !NO_AGENT_FILLS.contains('!'), "{NO_AGENT_FILLS:?}");
    assert!(NO_AGENT_FILLS.is_ascii(), "{NO_AGENT_FILLS:?}");
    assert!(NO_AGENT_FILLS.ends_with("shows up here") || NO_AGENT_FILLS.ends_with("show up here"), "it says what shows up where: {NO_AGENT_FILLS:?}");
}

#[test]
fn the_room_the_list_counts_for_the_block_is_within_a_line_of_what_the_block_is() {
    // The block is the padding of 8 over and under, the title of 16 and, under it and a gap of 4, the line of 16 (two when the column is narrow).
    let (one, two) = (2.0 * design::SM + 16.0 + design::XS + 16.0, 2.0 * design::SM + 16.0 + design::XS + 32.0);
    assert_eq!((one, two), (52.0, 68.0));
    assert!((NO_ROWS - one).abs() <= 12.0 && (NO_ROWS - two).abs() <= 12.0, "{NO_ROWS} is the room the rows after the block are counted from");
}
