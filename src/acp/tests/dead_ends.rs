use super::*;

#[test]
fn the_note_of_an_agent_without_tools_is_a_whole_sentence() {
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "s1"}}));

    assert!(
        talk.plain().contains("Fake Agent 1.2 does not take tools, so this thread has none of Cursio's tools"),
        "expected whole sentence in screen output, got: {}",
        talk.plain()
    );
    let told = talk.heard();
    let note = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Note { text, bad: false } if text.contains("does not take tools") => Some(text.as_str()),
            _ => None,
        })
        .expect("note event is emitted");
    assert_eq!(note, "Fake Agent 1.2 does not take tools, so this thread has none of Cursio's tools");
}
