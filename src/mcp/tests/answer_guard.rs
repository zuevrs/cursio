//! What an agent's MCP server tells the session server about who it runs for, and what an agent is told when the server refuses it a
//! helper's permission (the owner's `orch_power` A of 2026-10-24: an agent may answer a worker's questions and may not allow what a
//! helper asks to be allowed). The server's side of it is `server_answer_guard_tests.rs`; the whole way, from the tool to a helper's
//! screen, is `answer_guard_gui.sh`.

use super::*;

#[cfg(unix)]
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

#[test]
fn a_choice_that_found_nothing_asked_is_an_error_and_a_choice_that_was_pressed_is_not() {
    // Exit 1 of `answer` is "nothing is being asked": an answer to a read, but where an option was given no key was pressed, and the call
    // must not look like one that chose.
    let nothing = "cursio: nothing is being asked in pane 7 (what it shows is in `cursio read 7`)\n";
    for arguments in [json!({ "pane": 7, "option": 2 }), json!({ "pane": 7, "choice": "yes" })] {
        let fake = Fake::giving(move |_| outcome(1, "", nothing));
        let srv = server(&Options::default(), &fake);
        let answer = call_tool(&srv, "agent_answer", arguments.clone());
        assert_eq!(answer["result"]["isError"], true, "{arguments}: nothing was pressed: {answer}");
        assert!(text_of(&answer).starts_with("nothing is being asked in pane 7"), "{arguments}: {answer}");

        let fake = Fake::giving(|_| outcome(0, "chose 2. Reject\n", ""));
        let srv = server(&Options::default(), &fake);
        let answer = call_tool(&srv, "agent_answer", arguments.clone());
        assert_eq!(answer["result"]["isError"], false, "{arguments}: {answer}");
        assert_eq!(text_of(&answer), "chose 2. Reject", "{arguments}");
    }
}

#[test]
fn the_tools_say_that_an_agent_answers_a_helpers_questions_and_that_what_it_asks_to_be_allowed_is_the_users() {
    let tools = all_tools(&Options::default());
    let about = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name}")).about;
    let answer = about("agent_answer");
    assert!(answer.contains("answer a worker's questions") && answer.contains("the user's to allow"), "{answer}");
    assert!(answer.contains("the Board") && answer.contains("the worker's pane"), "where the user allows it: {answer}");
    assert!(!answer.contains("unless the user said otherwise"), "no word of the user's lets an agent allow it: {answer}");
    for name in ["pane_send", "pane_keys", "agent_prompt"] {
        let about = about(name);
        assert!(about.contains("the user's to allow"), "{name}: {about}");
    }
    assert!(!about("pane_keys").contains("To answer a menu (down, enter)"), "pane_keys no longer sends an agent to press keys at a menu");
    // The server tells it once more, in the briefing that its instructions begin with, which is the one for the surface that cannot tell which it is on (`pack_agents_one_briefing_1128`).
    // Mended to the new fact: the sentence that the paragraph under the briefing said in other words is gone, so the fact (`Who`) is counted once, and the tools (`agent_answer`,
    // `pane_send`, `pane_keys`, `agent_prompt`: above) say it where an agent reaches for them.
    let said = server(&Options::parse(&words(&["--panes"])).unwrap(), &Fake::saying("")).instructions();
    let who = crate::briefing::fact_words(crate::briefing::Fact::Who, crate::briefing::Surface::Either);
    assert_eq!(said.matches(&who).count(), 1, "{said}");
    assert!(!said.contains("to allow: tell the user"), "the paragraph says it a second time: {said}");
    let briefing = crate::briefing::briefing(crate::briefing::Surface::Either, &crate::briefing::Inputs::of_lines(crate::hint::Kept::TODAY)).text();
    assert!(said.starts_with(&briefing), "{said}");
    assert!(briefing.contains("the user's permission"), "the briefing says whose permission asks are: {briefing}");
}
