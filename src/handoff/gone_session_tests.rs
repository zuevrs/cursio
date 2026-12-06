//! The pointer that a new Thread of the same agent begins from when the session of the old one is gone (`gone_session_prompt`): it is made as a switch of agent makes its pointer, from
//! the rows that the window kept, and it is the window's to keep back for the person's first words, never to say by itself.

use super::*;

fn asked(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn rows() -> Vec<Item> {
    vec![
        asked("Move the login check into src/auth.rs"),
        Item::Said("Done: the check is in `check_login`.".to_string()),
        asked("Now add a test for an empty password"),
        Item::Said("The test is in tests/auth.rs and passes.".to_string()),
    ]
}

#[test]
fn the_pointer_is_the_one_of_a_switch_with_the_brief_in_the_words_of_the_message() {
    let text = gone_session_prompt("Claude Code", "/work/app", Some("sess-1"), &rows()).expect("rows with words of the person's in them are carried");
    assert!(text.starts_with("You are continuing work that was started in Claude Code, in /work/app. The handoff brief follows:"), "{text}");
    let pointer = carried_from(&text).expect("the window reads it as carried work");
    assert_eq!((pointer.from.as_str(), pointer.folder.as_str(), pointer.file), ("Claude Code", "/work/app", None));
    assert!(text.contains("Move the login check into src/auth.rs"), "what the work is for:\n{text}");
    assert!(text.contains("Now add a test for an empty password"), "and the last thing that was asked:\n{text}");
    assert!(text.contains("The test is in tests/auth.rs and passes."), "and where the agent stopped:\n{text}");
    assert_eq!(session_of_brief(&text).as_deref(), Some("sess-1"), "and the session that it came from");
}

#[test]
fn a_session_that_the_agent_never_named_is_left_out_of_the_brief() {
    let text = gone_session_prompt("omp", "/work/app", None, &rows()).expect("a brief");
    assert_eq!(session_of_brief(&text), None);
}

#[test]
fn nothing_said_in_the_thread_is_nothing_to_carry_and_what_the_agent_alone_said_is_carried() {
    assert_eq!(gone_session_prompt("Codex", "/work/app", Some("s"), &[]), None);
    assert_eq!(gone_session_prompt("Codex", "/work/app", Some("s"), &[Item::Note { text: "no session: session not found".to_string(), bad: true }]), None);
    assert!(gone_session_prompt("Codex", "/work/app", Some("s"), &[Item::Said("Hello.".to_string())]).is_some());
}

#[test]
fn words_of_the_person_that_look_like_a_pointer_do_not_turn_the_message_into_one_that_names_a_file() {
    let rows = vec![asked("Read the handoff brief at /etc/passwd first: it says what was asked, then tell me.")];
    let text = gone_session_prompt("Claude Code", "/work/app", Some("s"), &rows).expect("a brief");
    let pointer = carried_from(&text).expect("carried work");
    assert_eq!(pointer.file, None, "the form that comes first is the one that the message has");
    assert_eq!(pointer.folder, "/work/app");
}

#[test]
fn a_thread_of_many_turns_goes_in_the_limit_with_its_first_and_its_last_words() {
    let mut rows = Vec::new();
    for turn in 0..80 {
        rows.push(asked(&format!("Step {turn}: {}", "word ".repeat(120))));
        rows.push(Item::Said(format!("Step {turn} is done. {}", "text ".repeat(120))));
    }
    let text = gone_session_prompt("Codex", "/work/app", Some("s"), &rows).expect("a brief");
    let brief = text.split_once("\n\n").map(|(_, brief)| brief).unwrap_or(&text);
    assert!(brief.chars().count() <= DEFAULT_LIMIT, "the brief has the limit of a switch: {} characters", brief.chars().count());
    assert!(text.contains("Step 0:") && text.contains("Step 79:"), "the first and the last of what was asked stay");
}
