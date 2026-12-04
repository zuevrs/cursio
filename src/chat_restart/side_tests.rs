//! What the first question of a side that has no fork carries (`side_prelude`): the brief of the Thread goes once with the words of the question, and the card, like any Thread, shows only the words.

use super::*;

const BRIEF: &str = "# Handoff brief\n\n## Goal\n\n> fix the login form\n\n## Files touched\n\n- src/login.rs\n";

#[test]
fn the_first_question_carries_the_brief_and_the_card_shows_the_question_alone() {
    let mut prelude = Some(side_prelude(BRIEF));
    let sent = take_prelude(&mut prelude, "which file holds the form?");
    assert!(sent.starts_with(SIDE_PRELUDE_HEAD) && sent.contains("fix the login form") && sent.ends_with("which file holds the form?"), "{sent:?}");
    assert!(sent.contains("Change nothing and run nothing"), "the agent is told what the side is for: {sent:?}");
    assert_eq!(displayed_user_text(&sent), "which file holds the form?");
    // It goes once: the second question has none of it.
    assert_eq!(prelude, None);
    assert_eq!(take_prelude(&mut prelude, "and the test?"), "and the test?");
}

#[test]
fn a_question_that_holds_a_rule_of_its_own_is_shown_from_its_first_letter() {
    for said in ["notes\n\n---\n\nwhat do they mean?", "one\n\n---\n\ntwo\n\n---\n\nthree"] {
        let sent = take_prelude(&mut Some(side_prelude(BRIEF)), said);
        assert_eq!(displayed_user_text(&sent), said, "{sent:?}");
    }
}

#[test]
fn the_head_of_a_restart_and_the_head_of_a_side_are_each_taken_off_and_nothing_else_is() {
    assert_eq!(displayed_user_text(&take_prelude(&mut Some(restart_prompt(BRIEF, None)), "again")), "again");
    // Words that only look like the head are the person's: the head must begin the text, and a rule must follow.
    let said = format!("see {SIDE_PRELUDE_HEAD}above\n\n---\n\nbelow");
    assert_eq!(displayed_user_text(&said), said);
    assert_eq!(displayed_user_text("A question is asked on the side, but there is no rule here"), "A question is asked on the side, but there is no rule here");
}
