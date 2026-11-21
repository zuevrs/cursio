//! A call that never ran is no work of its turn (b2250): `count_tool` counts none of them, whether the agent says so in the result of the call or in the whole that it was made from, nor the
//! reply to a slash command, and it counts the same call when it ran. The rule is `is_tool_that_ran`, which the list of the chat asks as well (`list_slots::works_with` is given such calls
//! in `chat_ui/tests/never_ran_calls.rs`).

use super::*;
use crate::acp::Detail;
use crate::chat::{Tool, ToolState};

/// What omp says in the result of a call that the abort of the run came before.
const NEVER_RAN: &str = "Tool was not executed because the run was aborted: Interrupted by user.";

/// A call of `kind` that read a file, with what it says in its result and in the whole that it was made from.
fn call(kind: &str, details: Vec<Detail>, whole: Vec<Detail>) -> Tool {
    Tool { id: "a".into(), title: "Read src/a.rs".into(), kind: kind.into(), state: ToolState::Done, details, whole, parent: None, agent: None, args: None, purpose: None }
}

#[test]
fn a_call_that_never_ran_is_counted_by_no_count_of_a_turn_and_the_same_call_that_ran_is() {
    let never = || vec![Detail::Output(NEVER_RAN.into())];
    let ran = || vec![Detail::File("src/a.rs".into())];
    let calls: [(&str, Tool, bool); 5] = [
        ("a call that ran", call("read", ran(), Vec::new()), true),
        ("a call that ran, in a whole that ran", call("read", ran(), ran()), true),
        ("a call that says in its own result that it never ran", call("read", never(), Vec::new()), false),
        ("a call that says it in the whole that it was made from", call("read", ran(), never()), false),
        ("the reply to a slash command", call(SLASH, ran(), Vec::new()), false),
    ];
    for (name, call, counted) in calls {
        let mut tally = Tally::default();
        count_tool(&mut tally, &call);
        assert_eq!(tally != Tally::default(), counted, "{name}: {tally:?}");
        assert_eq!(is_tool_that_ran(&call), counted, "{name}: the rule that the list of the chat asks as well");
    }
}
