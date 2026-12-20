//! The number that a question has on the strip is that question's alone, in every share of the program.

use super::*;

/// Each share has a table of questions of its own, and a press of the person that was meant for a question of one share is answered by the share that is open when it arrives. The
/// first question of each share must not have the same number, or the late press would be a yes to the first question of the next.
#[test]
fn a_number_is_given_to_one_question_only_and_no_share_gets_one_that_an_earlier_share_had() {
    let (mut earlier, mut now) = (Asks::default(), Asks::default());
    let early = earlier.put("thread-1", "approval-1");
    let late = now.put("thread-1", "approval-1");
    assert!(early >= FIRST_ASK && late >= FIRST_ASK, "the numbers are the controller's, which no question of the strip's has");
    assert_ne!(early, late, "the same controller id in two shares is two questions");
    assert_eq!(now.take(early), None, "the number of the earlier share's question finds no question in this one");
    assert_eq!(now.take(late), Some(("thread-1".to_string(), "approval-1".to_string())));
}
