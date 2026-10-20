use super::*;

#[test]
fn the_reason_of_an_agent_without_tools_is_a_whole_sentence_in_the_footers_word_and_the_screen_says_it_too() {
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "s1"}}));

    // Thread has its capital (fix6_thread_capital).
    assert!(
        talk.plain().contains("Fake Agent 1.2 does not take tools, so this Thread has none of Cursio's tools"),
        "expected whole sentence in screen output, got: {}",
        talk.plain()
    );
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "the conversation has no note of it: {told:?}");
    let quiet = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(quiet) } => Some(quiet),
            _ => None,
        })
        .expect("the word is told");
    assert_eq!(quiet.word, "No tools");
    assert_eq!(quiet.reason, "Fake Agent 1.2 does not take tools from other programs, so this Thread has none of Cursio's.");
    assert_eq!(quiet.what_to_do, "Nothing to do: this is how this agent works.");
}
