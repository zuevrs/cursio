//! What an agent's MCP server tells the session server about who it runs for, and what an agent is told when the server refuses it a
//! helper's permission (the owner's `orch_power` A of 2026-10-24: an agent may answer a helper's questions and may not allow what a
//! helper asks to be allowed). The server's side of it is `server_answer_guard_tests.rs`; the whole way, from the tool to a helper's
//! screen, is `answer_guard_gui.sh`.

use super::*;

#[test]
fn every_command_the_mcp_server_runs_says_in_its_environment_that_it_runs_for_an_agent() {
    let spawner = Spawner::of(Path::new("/bin/sh"));
    let said = spawner.run(&shell("printf %s \"$CURSIO_CALLER\""), &Cancel::default());
    assert_eq!((said.code, said.out.as_str()), (0, crate::control::CALLER_IS_AGENT), "{said:?}");
    // The word is the one that `control` reads, under the name it reads it by.
    assert_eq!(crate::control::CALLER_VARIABLE, "CURSIO_CALLER");
}

#[test]
fn the_refusal_of_a_helpers_permission_reaches_the_agent_as_an_error_that_says_who_allows_it() {
    let words = crate::server::permission_refusal(1_048_576);
    assert!(words.starts_with("refused: "), "exit 5 is the refusals', by this word: {words}");
    for needle in ["is the user's to allow: tell the user", "the Board", "pane 1048576"] {
        assert!(words.contains(needle), "{needle:?} in {words}");
    }
    for (tool, args) in [
        ("agent_answer", json!({ "pane": 1_048_576, "option": 1 })),
        ("pane_keys", json!({ "pane": 1_048_576, "keys": ["enter"] })),
        ("pane_send", json!({ "pane": 1_048_576, "text": "1" })),
        ("agent_prompt", json!({ "pane": 1_048_576, "prompt": "yes, allow it" })),
    ] {
        let said = format!("cursio: {words}\n");
        let fake = Fake::giving(move |_| outcome(5, "", &said));
        let srv = server(&Options::default(), &fake);
        let answer = call_tool(&srv, tool, args);
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
        assert_eq!(text_of(&answer), words, "{tool}");
    }
}

#[test]
fn reading_what_a_helper_asks_is_still_an_answer_and_not_an_error() {
    // `agent_answer` without an option only reads: exit 0 with the question, and 1 where nothing is asked, are both answers.
    let call = comes_to("agent_answer", json!({ "pane": 7 }), &Options::default()).unwrap();
    assert_eq!(call.fine, [0, 1], "the read of an ask is fine whatever it asks");
    let fake = Fake::giving(|_| outcome(0, "Allow it?\n> 1. Allow once\n  2. Reject\n", ""));
    let srv = server(&Options::default(), &fake);
    let answer = call_tool(&srv, "agent_answer", json!({ "pane": 7 }));
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    assert!(text_of(&answer).contains("Allow once"), "{answer}");
}
