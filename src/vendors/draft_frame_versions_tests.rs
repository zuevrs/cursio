//! The words that a person typed and did not send, read from two real screens of the newer programs: OpenCode 2.4.5 and pi 1.8.0 (taken on 2026-12-09, 110 columns, text only, words `draft check 4821` typed and
//! not sent). Both draw a box that has no mark, so the box is told by its shape and the words by the cursor, as the window carries them when a pane goes back to its Thread (`words_in_agents_box`: the screen, the
//! cursor at rest and `read_at`). The readers of the card are the ones of the older versions (`draft_frame_real_tests`), and what the new screens change in them is what these tests would find.

use super::draft_frame::{Cursor, Held, look, look_at};
use super::{opencode, pi};

/// OpenCode 2.4.5 at its start screen: the logo, a line that offers an update, the box of bars after a margin of eighteen columns with the words on its second row, and the folder with the keys under the edge.
const OPENCODE: &str = include_str!("real_screens/opencode-2.4.5_110x33_typed.txt");
/// pi 1.8.0: its header names `escape interrupt` among the keys, two rules as wide as the screen with the words between them, and the folder and the row of figures under.
const PI: &str = include_str!("real_screens/pi-1.8.0_110x33_typed.txt");

const WORDS: &str = "draft check 4821";

#[test]
fn the_words_typed_on_opencode_2_4_5_are_read_at_the_cursor_that_stands_where_they_end() {
    // Row 18 and column 37 (counted from 0): the margin of eighteen, the bar, two spaces, and the sixteen letters.
    let cursor = Cursor { row: 18, column: 37 };
    assert_eq!(look_at(&opencode::DRAFT_FRAME, OPENCODE, 110, Some(cursor)), Held::Words(WORDS.to_string()));
    // Its cursor is not hidden and the card is not `ghost`, so the text alone is read as well.
    assert_eq!(look(&opencode::DRAFT_FRAME, OPENCODE, 110), Held::Words(WORDS.to_string()));
}

#[test]
fn the_words_typed_on_pi_1_8_0_are_read_at_the_cursor_that_stands_where_they_end() {
    // Row 28 and column 16: the words stand from the first column between the two rules. The header's `escape interrupt` is a list of keys and does not say that the screen is at work.
    assert!(crate::agent_sense::seen(PI).is_none(), "the header of pi names its keys: the screen is not at work");
    let cursor = Cursor { row: 28, column: 16 };
    assert_eq!(look_at(&pi::DRAFT_FRAME, PI, 110, Some(cursor)), Held::Words(WORDS.to_string()));
    // The box of pi has no mark and is told by the cursor in it (`ghost`): a reading with no cursor is not made.
    assert_eq!(look(&pi::DRAFT_FRAME, PI, 110), Held::Unknown);
}
