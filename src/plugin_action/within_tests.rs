//! The words selected over a drawn list are the message's own words, whatever markers the list has in its Markdown.

use super::within::{bare, lies_in};

/// A message as `chat_msgs::plain_of` gives it: the marks of emphasis and of code are off, and a list keeps its markers.
const PLAN: &str = "Plan: fix the cache\n1. Add a test that fails\n2. Fix lookup\n3. Run the suite\n\n- [ ] Ship it\n  - then tell the team\n\u{2022} A bullet of another kind\n";

#[test]
fn steps_selected_across_a_drawn_list_lie_in_the_message_whose_markdown_has_the_markers() {
    assert!(lies_in(PLAN, "Add a test that fails\nFix lookup\nRun the suite"), "the steps of a numbered list, without their numbers");
    assert!(lies_in(PLAN, "Fix lookup\n\nRun the suite"), "and with a blank line where the drag crossed from one step to the next");
    assert!(lies_in(PLAN, "Ship it\nthen tell the team\nA bullet of another kind"), "a box, a step in a step and a bullet of the window");
    assert!(lies_in(PLAN, "1. Add a test that fails\n2. Fix lookup"), "a selection that kept the numbers lies in it as well");
    assert!(lies_in(PLAN, "\u{2022} Fix lookup\n\u{2022} Run the suite"), "and one that carries the bullets that the window drew");
    assert!(lies_in(PLAN, "Plan: fix the cache\nAdd a test that fails"), "a line in front of the list, and the first step");
}

#[test]
fn words_that_are_not_in_the_message_do_not_lie_in_it_whatever_their_markers() {
    assert!(!lies_in(PLAN, "Add a test that fails\nFix the lookup"), "one word that the message does not have");
    assert!(!lies_in(PLAN, "Run the suite\nAnd then the next message begins"), "a drag that reached into the row beside it");
    assert!(!lies_in(PLAN, "Run the suite\nAdd a test that fails"), "steps in another order are not a stretch of the message");
    assert!(!lies_in(PLAN, ""), "nothing selected");
    assert!(!lies_in(PLAN, "  \n 1.\n - \n"), "markers and blanks only");
}

#[test]
fn a_mark_that_is_a_part_of_a_word_is_no_marker_and_is_kept() {
    assert_eq!(bare("-5 degrees"), "-5 degrees");
    assert_eq!(bare("*bold* word"), "*bold* word");
    assert_eq!(bare("2024.5 was a year"), "2024.5 was a year");
    assert_eq!(bare("--- \n***"), "--- ***", "a rule is no marker");
    assert_eq!(bare("[link](x) and [y]"), "[link](x) and [y]", "a bracket that is no box");
    assert_eq!(bare("1234567890. ten digits"), "1234567890. ten digits", "a number of ten digits is no number of a list");
}

#[test]
fn a_line_with_only_a_marker_is_nothing_and_markers_in_a_row_are_all_taken_off() {
    assert_eq!(bare("1.\nAdd a test\n\u{2022}\nFix it"), "Add a test Fix it");
    assert_eq!(bare("- [ ] one\n  * [x] two\n3) three"), "one two three");
    assert_eq!(bare("  \r\n\tfour   \r\n"), "four");
}

#[test]
fn the_words_of_any_language_are_compared_as_they_are() {
    let plan = "1. \u{414}\u{43e}\u{431}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{442}\u{435}\u{441}\u{442}\n2. \u{43a}\u{44d}\u{448} \u{6771}\u{4eac} \u{1f600}\n";
    assert!(lies_in(plan, "\u{414}\u{43e}\u{431}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{442}\u{435}\u{441}\u{442}\n\u{43a}\u{44d}\u{448} \u{6771}\u{4eac}"));
    assert!(!lies_in(plan, "\u{43a}\u{44d}\u{448} \u{6771}\u{4eac}\n\u{414}\u{43e}\u{431}\u{430}\u{432}\u{438}\u{442}\u{44c}"));
}
