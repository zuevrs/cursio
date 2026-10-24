//! The one line that the report of a conversation has once its agent is ready (fix43_e2e_waits_second, b13): `ready: yes`, for a script that
//! starts a stand-in agent and waits for it (`wait_for chat 30000 ready: yes`) and not for the 2.5 or 3.5 s that a plain stand-in takes on
//! a quiet machine and may not take on a loaded one.
use super::*;

#[test]
fn an_agent_that_is_ready_says_so_in_a_line_of_its_own() {
    let head = chat_head(true, "Claude Code", "/work", true);
    assert!(head.lines().any(|line| line == "ready: yes"), "{head}");
    assert!(head.starts_with("view: chat\nagent: Claude Code in /work\n"), "the lines that were there stay where they were: {head}");
    assert!(!head.contains("(starting)"), "{head}");
}

#[test]
fn an_agent_that_is_starting_has_no_such_line() {
    assert_eq!(chat_head(false, "Claude Code", "/work", false), "view: screen\nagent: Claude Code in /work (starting)\n");
}

/// The words `agent: WHO in CWD` are in the head of both states, so no script could tell the two apart by them: that is why there is a line.
#[test]
fn the_agent_line_alone_does_not_tell_ready_from_starting() {
    let (ready, starting) = (chat_head(true, "A", "/w", true), chat_head(true, "A", "/w", false));
    assert!(ready.contains("agent: A in /w") && starting.contains("agent: A in /w"));
    assert!(ready.contains("ready: yes") && !starting.contains("ready: yes"));
}
