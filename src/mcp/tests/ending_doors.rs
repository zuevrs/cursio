use super::*;

/// What `ps --json` says: the caller (7) with two helpers that it started (8, a program runs in it; 10, an agent at work), a stranger's server (5), a stranger's agent at work (6) and a shell with
/// nothing in it (9).
const PANES: &str = r#"[
    {"pane": 5, "name": "dev", "program": "node", "state": null, "exited": null, "parent": null, "children": []},
    {"pane": 6, "name": "other", "program": "claude", "state": "working", "exited": null, "parent": null, "children": []},
    {"pane": 7, "name": "me", "program": "claude", "state": "working", "exited": null, "parent": null, "children": [8, 10]},
    {"pane": 8, "name": "helper", "program": "node", "state": null, "exited": null, "parent": 7, "children": []},
    {"pane": 9, "name": "idle", "program": "zsh", "state": null, "exited": null, "parent": null, "children": []},
    {"pane": 10, "name": "worker", "program": "claude", "state": "working", "exited": null, "parent": 7, "children": []}
]"#;
const TABS: &str = r#"[
    {"tab": 1, "name": "mine", "panes": [7, 8, 10], "folder": "/tmp"},
    {"tab": 2, "name": "theirs", "panes": [5], "folder": "/tmp"},
    {"tab": 3, "name": "quiet", "panes": [9], "folder": "/tmp"}
]"#;

fn listing() -> Arc<Fake> {
    Fake::giving(|call| match (call.argv.first().map(String::as_str), call.argv.get(1).map(String::as_str)) {
        (Some("ps"), _) => outcome(0, PANES, ""),
        (Some("tab"), Some("ls")) => outcome(0, TABS, ""),
        _ => outcome(0, "ok", ""),
    })
}

fn caller_7(fake: &Arc<Fake>) -> Server {
    Server::new(&Options::default(), Box::new(Arc::clone(fake))).in_pane(Some(7))
}

/// How many times the fake was asked to run the command that starts with `words`.
fn ran(fake: &Arc<Fake>, words: &[&str]) -> usize {
    fake.calls().iter().filter(|call| call.argv.len() >= words.len() && call.argv.iter().zip(words).all(|(given, word)| given == word)).count()
}

#[test]
fn a_pane_that_the_agent_did_not_start_is_not_closed_while_a_program_runs_in_it_or_an_agent_is_at_work() {
    let fake = listing();
    let server = caller_7(&fake);
    // By number, and by the name that only it has.
    for wanted in [json!(5), json!("dev")] {
        let answer = call_tool(&server, "pane_close", json!({ "pane": wanted }));
        assert_eq!(answer["result"]["isError"], true, "{wanted}");
        let said = text_of(&answer);
        assert!(said.starts_with("pane_close: pane 5 (dev) runs node, and you did not start it"), "{said}");
    }
    let agent = call_tool(&server, "pane_close", json!({ "pane": 6 }));
    assert_eq!(agent["result"]["isError"], true);
    assert!(text_of(&agent).starts_with("pane_close: an agent is at work in pane 6 (other), and you did not start it"), "{}", text_of(&agent));
    assert_eq!(ran(&fake, &["close"]), 0, "nothing was closed: {:?}", fake.calls());
}

#[test]
fn a_helper_that_the_agent_started_and_a_shell_with_nothing_in_it_are_closed_as_they_were() {
    let fake = listing();
    let server = caller_7(&fake);
    // A helper with a program in it and one that is at work are the agent's own to end: it started them.
    for wanted in [json!(8), json!("helper"), json!(10), json!(9)] {
        let answer = call_tool(&server, "pane_close", json!({ "pane": wanted }));
        assert_eq!(answer["result"]["isError"], false, "{wanted}: {}", text_of(&answer));
    }
    assert_eq!(ran(&fake, &["close"]), 4, "{:?}", fake.calls());
}

#[test]
fn a_tab_is_closed_only_when_it_holds_no_program_of_a_stranger_and_no_agent_at_work() {
    let fake = listing();
    let server = caller_7(&fake);
    // Tab 2 holds a server that the agent did not start.
    let answer = call_tool(&server, "tab_close", json!({ "tab": "theirs" }));
    assert_eq!(answer["result"]["isError"], true);
    assert!(text_of(&answer).starts_with("tab_close: pane 5 (dev) runs node, and you did not start it"), "{}", text_of(&answer));
    assert_eq!(ran(&fake, &["tab", "close"]), 0, "{:?}", fake.calls());
    // Tab 3 holds a shell that does nothing.
    let quiet = call_tool(&server, "tab_close", json!({ "tab": 3 }));
    assert_eq!(quiet["result"]["isError"], false, "{}", text_of(&quiet));
    assert_eq!(ran(&fake, &["tab", "close"]), 1);
}

#[test]
fn a_subtree_is_closed_with_the_panes_that_a_stranger_started_only_when_none_of_them_has_work() {
    let listed = r#"[
        {"pane": 5, "name": null, "program": "zsh", "state": null, "exited": null, "parent": null, "children": [6]},
        {"pane": 6, "name": null, "program": "node", "state": null, "exited": null, "parent": 5, "children": []}
    ]"#;
    let fake = Fake::giving(move |call| if call.argv.first().map(String::as_str) == Some("ps") { outcome(0, listed, "") } else { outcome(0, "ok", "") });
    let server = caller_7(&fake);
    let alone = call_tool(&server, "pane_close", json!({ "pane": 5 }));
    assert_eq!(alone["result"]["isError"], false, "the shell alone has nothing going on: {}", text_of(&alone));
    let whole = call_tool(&server, "pane_close", json!({ "pane": 5, "subtree": true }));
    assert_eq!(whole["result"]["isError"], true);
    assert!(text_of(&whole).starts_with("pane_close: pane 6 runs node, and you did not start it"), "{}", text_of(&whole));
}

#[test]
fn a_stop_is_not_held_back_because_the_pane_stays_and_what_waited_goes_back_to_the_field() {
    let fake = listing();
    let server = caller_7(&fake);
    let stopped = call_tool(&server, "agent_stop", json!({ "pane": 6 }));
    assert_eq!(stopped["result"]["isError"], false, "{}", text_of(&stopped));
    assert_eq!(ran(&fake, &["agent", "stop"]), 1);
}

#[test]
fn a_pane_of_another_computer_and_a_list_that_cannot_be_read_are_let_be() {
    let fake = listing();
    let server = caller_7(&fake);
    let there = call_tool(&server, "pane_close", json!({ "pane": 5, "machine": "devbox" }));
    assert_eq!(there["result"]["isError"], false, "{}", text_of(&there));
    // Where the panes cannot be listed the command says what it makes of the name.
    let blind = Fake::giving(|call| if call.argv.first().map(String::as_str) == Some("ps") { outcome(1, "", "no session server") } else { outcome(0, "ok", "") });
    let answer = call_tool(&caller_7(&blind), "pane_close", json!({ "pane": 5 }));
    assert_eq!(answer["result"]["isError"], false, "{}", text_of(&answer));
    // A server that runs in no pane has started none: a stranger's program is held back for it as well.
    let nowhere = server_of(&listing());
    let answer = call_tool(&nowhere, "pane_close", json!({ "pane": "dev" }));
    assert_eq!(answer["result"]["isError"], true);
}
