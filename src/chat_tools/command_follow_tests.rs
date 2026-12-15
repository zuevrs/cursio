//! A command of several lines that is at work keeps its words for the card that its row opens to, whether or not the row says it in other words, so that the card can
//! follow the line that is being written (`chat_ui::command_follow`); a command of one line, and one that is over, are said as they were.

use super::*;

fn call(title: &str, state: ToolState) -> Tool {
    Tool { id: "1".into(), title: title.into(), kind: "execute".into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
}

const SCRIPT: &str = "for f in *.rs; do\n  echo \"$f\"\ndone";

/// The same behind a line that only sets it up. Mended to the new fact: the row says a script from the first line that does something (`script_title`), so with `set -e` over it the row
/// says it in other words than its own, and the words are kept in every state, as for any command that the row says in other words.
const SET_UP_SCRIPT: &str = "set -e\nfor f in *.rs; do\n  echo \"$f\"\ndone";

/// The same loop with no set-up line before it: the row says all of it, with its first line and an ellipsis.
const LOOP: &str = "for f in *.rs; do\n  echo \"$f\"\ndone";

#[test]
fn a_script_of_several_lines_at_work_keeps_its_words_and_one_that_is_over_does_not() {
    let going = said(&call(LOOP, ToolState::Running), ToolState::Running);
    assert_eq!(going.raw.as_deref(), Some(LOOP), "the card of the row that is at work has the lines to follow");
    assert_eq!(going.verb, "Running");
    for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        assert_eq!(said(&call(LOOP, state), state).raw, None, "a command that is over is said as it was, with the first line and an ellipsis on its row: {state:?}");
    }
}

// MENDED to the new fact: a script is titled by the line that does the work and not by its set-up lines (`activity::script_title`), so the row says it in other words and the card keeps
// all of its words in every state, over or not.
#[test]
fn a_script_with_set_up_lines_keeps_its_words_in_every_state_for_the_row_leaves_them_out() {
    for state in [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        assert_eq!(said(&call(SCRIPT, state), state).raw.as_deref(), Some(SCRIPT), "{state:?}");
    }
}

#[test]
fn a_command_of_one_line_at_work_has_nothing_to_keep_and_blank_lines_are_no_lines() {
    assert_eq!(said(&call("cargo test --release", ToolState::Running), ToolState::Running).raw, None);
    assert_eq!(said(&call("cargo test --release\n\n   \n", ToolState::Running), ToolState::Running).raw, None, "one line and the blank lines after it");
}

#[test]
fn a_command_that_the_row_says_in_other_words_keeps_its_words_as_it_did() {
    let wrapped = "/bin/zsh -lc 'cd /w && cargo test'";
    for state in [ToolState::Running, ToolState::Done] {
        assert_eq!(said(&call(wrapped, state), state).raw.as_deref(), Some(wrapped), "{state:?}");
    }
    for state in [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        assert_eq!(said(&call(SET_UP_SCRIPT, state), state).raw.as_deref(), Some(SET_UP_SCRIPT), "a script that sets itself up first is said from what it does, and keeps its own words: {state:?}");
    }
}
