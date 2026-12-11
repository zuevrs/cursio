//! The row of a call of a kind that nothing of the Thread has a word for: where the call was given words it is the row of a tool of a server (the title, what it was given, what came of it), as the
//! row of a call of the kind `other` is; where it was given none it stays the plain row of its title. A kind with a look of its own, and a kind that the protocol names and the Thread draws apart,
//! are never taken for it.

use super::*;
use crate::chat::{Tool, ToolState};

fn call(kind: &str, title: &str, args: Option<&str>) -> Tool {
    Tool {
        id: "c1".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: args.map(str::to_string),
        purpose: None,
    }
}

#[test]
fn a_call_of_a_kind_that_nothing_knows_is_the_row_of_a_tool_of_a_server_where_it_was_given_words() {
    let given = Some("flux: 3, mode: fast");
    assert!(rich::is_server_row(&call("zork", "Zork the flux", given)));
    // The kind that the protocol calls `other` was the only one that had it before; it still has it.
    assert!(rich::is_server_row(&call("other", "Zork the flux", given)));
    // A title that names no server is read as it stands: the title, then what the call was given.
    assert!(matches!(rich::server_row("Zork the flux", given, ToolState::Done), rich::ServerRow::Title { .. }));
}

#[test]
fn a_call_that_was_given_no_words_or_whose_kind_has_a_look_of_its_own_is_not_taken_for_one() {
    assert!(!rich::is_server_row(&call("zork", "Zork bare", None)));
    for kind in ["read", "edit", "execute", "search", "fetch", "think", "switch_mode"] {
        assert!(!rich::is_server_row(&call(kind, "Whatever it is", Some("flux: 3"))), "{kind}");
    }
}
