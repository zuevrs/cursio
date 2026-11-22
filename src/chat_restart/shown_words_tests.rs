//! The words of the first message after a restart, as a Thread shows them (`displayed_user_text`): the person's own, all of them from the first letter, whatever
//! a document that they pasted holds. The brief is put in front of them and ends at the first rule that stands alone; a rule that is in the words is theirs.

use super::*;

/// A brief as `Seed::brief` makes it for one turn that was kept: a heading, the first message quoted, and the files that it touched.
const BRIEF: &str = "# Handoff brief\n\n## Goal\n\n> fix the login form\n\n## Files touched\n\n- src/login.rs\n";

#[test]
fn words_that_hold_a_rule_of_their_own_are_shown_from_their_first_letter() {
    for said in ["notes of the call\n\n---\n\nwhat to do about them", "one\n\n---\n\ntwo\n\n---\n\nthree", "a table:\n\n---\n\n| a | b |\n|---|---|"] {
        let sent = restart_prompt(BRIEF, Some(said));
        assert!(sent.starts_with(PRELUDE_HEAD) && sent.ends_with(said), "{sent:?}");
        assert_eq!(displayed_user_text(&sent), said, "the part of the words before the rule is theirs too");
    }
}

#[test]
fn a_prelude_that_waited_for_the_next_message_comes_off_the_same_way() {
    let said = "the old text\n\n---\n\nand the new one";
    let mut prelude = Some(restart_prompt(BRIEF, None));
    let sent = take_prelude(&mut prelude, said);
    assert!(sent.contains("fix the login form"), "the brief went along: {sent:?}");
    assert_eq!(displayed_user_text(&sent), said);
}

#[test]
fn words_that_had_no_prelude_are_shown_as_they_are_rule_or_not() {
    for said in ["plain words", "above\n\n---\n\nbelow", "\n\n---\n\n"] {
        assert_eq!(displayed_user_text(said), said, "{said:?}");
    }
    // A text that begins as a prelude does, and has no rule to end it, is not cut either.
    let open = format!("{PRELUDE_HEAD}something that never ended");
    assert_eq!(displayed_user_text(&open), open);
}
