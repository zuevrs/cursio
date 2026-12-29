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
fn replies_picked_for_a_question_go_before_it_and_the_card_shows_the_question_alone() {
    let replies = vec!["The lock is in `src/lock.rs`.".to_string(), "Second reply\n\n---\n\nwith a rule of its own.".to_string()];
    let context = picked_context(&replies);
    assert!(context.starts_with(PICKED_HEAD) && context.ends_with(PICKED_END), "{context:?}");
    assert!(context.contains("<reply>\nThe lock is in `src/lock.rs`.\n</reply>") && context.contains("with a rule of its own."), "{context:?}");
    let sent = format!("{context}and what holds it?");
    assert_eq!(displayed_user_text(&sent), "and what holds it?");
    // Replies that are all there is of the message show nothing; a rule inside a reply does not end them early.
    assert_eq!(displayed_user_text(&context), "");
}

#[test]
fn the_first_question_of_a_side_may_have_the_brief_and_the_picked_replies_both() {
    let context = picked_context(&["a newer reply".to_string()]);
    let sent = take_prelude(&mut Some(side_prelude(BRIEF)), &format!("{context}what changed?"));
    assert!(sent.starts_with(SIDE_PRELUDE_HEAD) && sent.contains("a newer reply"), "{sent:?}");
    assert_eq!(displayed_user_text(&sent), "what changed?");
    // A question that only quotes the head of the picked replies is the person's.
    let quoted = format!("why does it say {PICKED_HEAD} here?");
    assert_eq!(displayed_user_text(&quoted), quoted);
}

#[test]
fn the_head_of_a_restart_and_the_head_of_a_side_are_each_taken_off_and_nothing_else_is() {
    assert_eq!(displayed_user_text(&take_prelude(&mut Some(restart_prompt(BRIEF, None)), "again")), "again");
    // Words that only look like the head are the person's: the head must begin the text, and a rule must follow.
    let said = format!("see {SIDE_PRELUDE_HEAD}above\n\n---\n\nbelow");
    assert_eq!(displayed_user_text(&said), said);
    assert_eq!(displayed_user_text("A question is asked on the side, but there is no rule here"), "A question is asked on the side, but there is no rule here");
}
