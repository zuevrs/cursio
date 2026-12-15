//! What `pane_close` and `tab_close` refuse: a program, or an agent at work, in a pane that the caller did not start (`ending.rs`).

use super::ending::{Going, going_in, guards, refusal};
use serde_json::{Value, json};

/// One row of `ps --json`.
fn row(pane: u64, program: &str, state: Option<&str>, parent: Option<u64>, children: &[u64]) -> Value {
    json!({ "pane": pane, "name": null, "program": program, "state": state, "exited": null, "parent": parent, "children": children })
}

#[test]
fn what_goes_on_in_a_pane_is_a_program_an_agent_at_work_or_one_that_waits_and_nothing_else() {
    let going = |program: &str, state: Option<&str>| going_in(&row(5, program, state, None, &[]));
    assert_eq!(going("node", None), Some(Going::Program("node".into())));
    assert_eq!(going("claude", Some("working")), Some(Going::Working));
    assert_eq!(going("zsh", Some("waiting")), Some(Going::Waiting));
    // A shell at its prompt, a login shell, a Thread with no turn going and an agent that is done or has failed have nothing going on.
    for quiet in ["zsh", "-zsh", "bash", "cursio", ""] {
        assert_eq!(going(quiet, None), None, "{quiet:?}");
    }
    assert_eq!(going("claude", Some("done")), None);
    assert_eq!(going("claude", Some("error")), None);
    // A program that has ended is gone, whatever it said before, and a row that says nothing says nothing is going.
    assert_eq!(going_in(&json!({ "pane": 5, "program": "node", "state": "working", "exited": 0 })), None);
    assert_eq!(going_in(&json!({ "pane": 5 })), None);
}

#[test]
fn the_panes_that_the_caller_started_are_its_own_to_end_and_every_other_is_not() {
    // 7 is the caller; 8 it started and 9 that one started; 5 and 6 are nobody of it (6 says it was started by a pane that is not listed).
    let panes = json!([
        row(5, "node", None, None, &[]),
        row(6, "claude", Some("working"), Some(4), &[]),
        row(7, "claude", Some("working"), None, &[8]),
        row(8, "node", None, Some(7), &[9]),
        row(9, "claude", Some("working"), Some(8), &[]),
    ]);
    let refused = |wanted: &[u64], own: Option<u64>| refusal(&panes, wanted, false, own);
    assert_eq!(refused(&[8], Some(7)), None, "a helper that it started");
    assert_eq!(refused(&[9], Some(7)), None, "a helper of a helper");
    let program = refused(&[5], Some(7)).expect("a program of a stranger");
    assert!(program.starts_with("pane 5 runs node, and you did not start it"), "{program}");
    let agent = refused(&[6], Some(7)).expect("an agent of a stranger");
    assert!(agent.starts_with("an agent is at work in pane 6, and you did not start it"), "{agent}");
    // A caller that runs in no pane has started none.
    assert!(refused(&[8], None).is_some());
}

#[test]
fn what_a_stranger_started_goes_with_it_only_when_the_whole_tree_is_ended() {
    let panes = json!([row(5, "zsh", None, None, &[6]), row(6, "node", None, Some(5), &[])]);
    assert_eq!(refusal(&panes, &[5], false, Some(7)), None, "the shell alone has nothing going on");
    let line = refusal(&panes, &[5], true, Some(7)).expect("its helper runs a program");
    assert!(line.starts_with("pane 6 runs node"), "{line}");
}

#[test]
fn a_list_that_goes_round_in_a_circle_ends_the_walk_and_still_holds_back_what_goes_on() {
    let panes = json!([row(5, "zsh", None, Some(6), &[6]), row(6, "node", None, Some(5), &[5])]);
    assert!(refusal(&panes, &[5], true, Some(7)).is_some());
    assert_eq!(refusal(&panes, &[5], false, Some(7)), None);
}

#[test]
fn the_line_names_the_pane_and_says_how_to_go_on() {
    let named = json!([{ "pane": 5, "name": "dev server", "program": "node", "state": null, "exited": null, "parent": null, "children": [] }]);
    let line = refusal(&named, &[5], false, Some(7)).unwrap();
    assert!(line.starts_with("pane 5 (dev server) runs node"), "{line}");
    assert!(line.contains("closing it ends that"), "{line}");
    // A program may be ended on the person's word: the way is said, one step at a time.
    assert!(line.contains("`pane_keys` with `ctrl-c`") && line.contains("close the pane once it has ended"), "{line}");
    // An agent that waits, or is at work, is for the person alone.
    let waits = json!([{ "pane": 6, "name": "", "program": "claude", "state": "waiting", "exited": null, "parent": null, "children": [] }]);
    let line = refusal(&waits, &[6], false, None).unwrap();
    assert!(line.starts_with("an agent in pane 6 waits for the person"), "{line}");
    assert!(line.ends_with("It is for the person to answer or stop: ask them."), "{line}");
}

#[test]
fn only_the_two_tools_that_close_are_held_back() {
    for tool in ["pane_close", "tab_close"] {
        assert!(guards(tool), "{tool}");
    }
    // A stop keeps the pane, and what waited behind the turn goes back to the field (`drop_queue_to_composer`): it is no close.
    for tool in ["agent_stop", "agent_prompt", "agent_start", "pane_send", "pane_keys", "pane_read", "pane_split"] {
        assert!(!guards(tool), "{tool}");
    }
}

#[test]
fn a_list_that_is_no_list_refuses_nothing() {
    assert_eq!(refusal(&json!("no panes"), &[5], false, Some(7)), None);
    assert_eq!(refusal(&json!([]), &[5], true, Some(7)), None);
}
