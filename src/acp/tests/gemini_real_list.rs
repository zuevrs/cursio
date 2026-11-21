//! The list of sessions that Gemini CLI 0.68.0 does not give, against the lister of the Sessions panel (`acp::list`): what the answer to `initialize` of a real run (2026-11-21, a private home, a local
//! router for the model) lets the lister do, and the error that the program answered when `session/list` was sent to it all the same. The lines are typed from what that run wrote down (the whole
//! answer to `initialize`, and the whole error), and nothing runs here.

use super::gemini_dialect::hello;
use super::*;
use crate::acp::list::{Lister, NO_LIST};

#[test]
fn the_list_of_sessions_is_not_asked_of_gemini_0_68_0_and_what_it_said_when_asked_all_the_same_is_an_error_that_says_so() {
    // The Sessions panel asks `initialize` and goes on to `session/list` only where the answer has `sessionCapabilities.list`. The answer of 0.68.0 has no
    // `sessionCapabilities` at all, so nothing more is said to it and the list is empty with the reason that is the same for every agent that has none.
    let mut lister = Lister::new(Path::new("/tmp/work"));
    lister.begin();
    let more = lister.hear(parse(&hello(1).to_string()).expect("a message"));
    assert!(more.is_empty() && lister.over(), "nothing is asked after `initialize`: {more:?}");
    let (sessions, why) = lister.finish();
    assert!(sessions.is_empty());
    assert_eq!(why.as_deref(), Some(NO_LIST));
    // What it answered when `session/list` was sent to it all the same (a probe did): the error -32601 with the method in `data`. Were a later version to list `sessionCapabilities.list`
    // and be as wrong, the panel would read it as an agent that would not list, and no more.
    let mut lister = Lister::new(Path::new("/tmp/work"));
    lister.begin();
    let mut says_it_lists = hello(1);
    says_it_lists["result"]["agentCapabilities"]["sessionCapabilities"] = json!({"list": {}});
    let asked = lister.hear(parse(&says_it_lists.to_string()).expect("a message"));
    let asked: Value = serde_json::from_str(&asked[0]).expect("a line of JSON");
    assert_eq!(asked["method"], "session/list");
    let error = json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "error": {"code": -32601, "message": "\"Method not found\": session/list", "data": {"method": "session/list"}}});
    lister.hear(parse(&error.to_string()).expect("a message"));
    assert_eq!(lister.finish().1.as_deref(), Some("it would not list its sessions: \"Method not found\": session/list"));
}
