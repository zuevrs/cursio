//! The clause of a cold resume in the card of a row of the Sessions panel (`b1425`, `chat_states::cold`): a Claude session that has been quiet for an hour or
//! more says, last and dim, that going back to it reads the whole session again; any other row's card is what it was. The words under the facts of the card are
//! the pure `tip_of_row`; which sessions are cold is `chat_states::cold`'s own (its age and its agent); that every row has the card is `session_card_tests`.

use super::*;

const CLAUSE: &str = "Resuming reads the whole session again.";

/// b3371 mends the two pins that follow to the new fact: every row has a card, so the clause is no longer a tip of its own for a row that had none, and the folder is
/// a line of the facts and no more a part of the words under them. The three window tests that stood here said whether a row has a tip by its age and its agent
/// (`the_row_of_a_claude_session_of_half_an_hour_has_no_tip` and `the_row_of_another_agents_session_has_no_tip_whatever_its_age` said none): they are gone, since
/// a row of any age and any agent has the card now (`session_card_tests`), and the age and the agent that make a resume cold are pinned in `chat_states::cold`.
#[test]
fn a_cold_row_has_the_clause_last_in_the_line_under_the_facts_of_its_card() {
    // Nothing else to say: the line under the facts is the clause.
    assert_eq!(tip_of_row(false, "Fix".into(), "", true), ("Fix".into(), CLAUSE.into()));
    // With its recap: the clause stands after it.
    assert_eq!(tip_of_row(false, "Fix the loader".into(), "Recap.", true), ("Fix the loader".into(), format!("Recap. {CLAUSE}")));
    // A row that came back says why, and the clause follows it.
    let (label, hint) = tip_of_row(true, "Fix".into(), "", true);
    assert!(label == "Fix" && hint.starts_with(BACK_WORD) && hint.ends_with(CLAUSE), "{label}: {hint}");
}

#[test]
fn a_row_that_is_not_cold_has_the_line_it_had_in_every_case_of_the_table() {
    for back in [false, true] {
        assert_eq!(tip_of_row(back, "Fix".into(), "Recap.", false), row_tip(back, "Fix".into(), "Recap."), "back {back}");
    }
}
