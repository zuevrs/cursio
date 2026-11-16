//! What the closed line of a run says (b2039, the study `research105a`, R08), as words. The drawing is in `window_tests/closed_line_words.rs`.

use crate::activity::{self, Tally};

#[test]
fn the_closed_line_of_a_run_says_its_time_and_what_was_done_is_the_head_of_the_opened_one() {
    let tally = Tally::of_kinds(&["execute", "read", "execute"]);
    let time = || Some("Worked for 1s".to_string());
    assert_eq!(activity::closed_line(time(), &tally), "Worked for 1s", "the closed line is the time and no more");
    assert_eq!(activity::fold_line(time(), &tally), "Worked for 1s \u{b7} explored 1 file, ran 2 commands", "the opened one keeps what was done");
    assert_eq!(activity::closed_line(None, &tally), tally.words(), "a run with no time told says what it did: a line has to say something");
    assert_eq!(activity::closed_line(None, &tally), activity::fold_line(None, &tally));
}
