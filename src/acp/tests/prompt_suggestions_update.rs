//! The update that a newer ACP draft calls `prompt_suggestions_update` (`{"sessionUpdate": "prompt_suggestions_update", "suggestions": [{"prompt": [{"type": "text", "text": "..."}]}]}`), which
//! an agent sends only to a client that said `clientCapabilities.session.promptSuggestions` in `initialize`. Cursio says no such capability: its grey prediction of what the person writes
//! next is read from `_meta.promptSuggestions` of `session_info_update` alone (`acp::air::suggestion_of`). An agent that sends the update anyway reaches the engine and is let go: no event
//! for the window, no row in the Thread, no error, nothing sent back, and the prediction that the window holds is the one it held. A stand-in agent is a list of messages, never a real one.

use super::*;

const CLAUDE: &str = "claude-agent-acp";

fn up() -> Talk {
    let mut talk = Talk::new(Options { command: vec![CLAUDE.into()], ..chatty() });
    talk.up();
    talk
}

fn update() -> Value {
    json!({"sessionUpdate": "prompt_suggestions_update", "suggestions": [{"prompt": [{"type": "text", "text": "run the tests again"}]}, {"prompt": [{"type": "text", "text": "and then commit"}]}]})
}

/// What a window that comes now is told of the prediction: none, or the words it holds.
fn held(talk: &mut Talk) -> Option<Option<String>> {
    talk.says(chat::Input::Resend);
    talk.heard().iter().rev().find_map(|event| match event {
        chat::Event::Suggestion { text } => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn an_update_of_prompt_suggestions_is_let_go_and_leaves_the_grey_prediction_as_it_was() {
    // The initialize that Cursio sends names no capability of prompt suggestions, in the client's own keys or under the extensions.
    let mut talk = up();
    let initialize = talk.sent[0].to_string();
    assert!(!initialize.contains("promptSuggestions"), "the capability is not advertised: {initialize}");
    talk.heard();

    // With no prediction held: the update is no event of the window, no row, no error, no line to the agent and no text on the screen.
    let (sent, screen) = (talk.sent.len(), talk.screen.clone());
    talk.update(update());
    let told = talk.heard();
    assert!(told.is_empty(), "nothing is told for it: {told:?}");
    assert_eq!(talk.sent.len(), sent, "nothing is sent for it: {:?}", &talk.sent[sent..]);
    assert_eq!(talk.screen, screen, "nothing is printed for it");
    assert_eq!(talk.exit, None);
    assert_eq!(held(&mut talk), None, "and no prediction is made of it");

    // With a prediction held (the one that an agent sends in `session_info_update`): the update does not change it, whatever its own words are.
    talk.update(json!({"sessionUpdate": "session_info_update", "_meta": {"promptSuggestions": {"suggestions": [{"text": "commit it"}]}}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Suggestion { text: Some(text) } if text == "commit it")));
    talk.update(update());
    let told = talk.heard();
    assert!(told.is_empty(), "nothing is told for it: {told:?}");
    assert_eq!(held(&mut talk), Some(Some("commit it".to_string())), "the prediction is the one it was");

    // The same update with its list empty, or made of what is not a suggestion, is let go of as well.
    for odd in [json!({"sessionUpdate": "prompt_suggestions_update", "suggestions": []}), json!({"sessionUpdate": "prompt_suggestions_update", "suggestions": [3, null, {"prompt": "x"}]}), json!({"sessionUpdate": "prompt_suggestions_update"})] {
        talk.update(odd.clone());
        let told = talk.heard();
        assert!(told.is_empty(), "{odd}: {told:?}");
    }
    assert_eq!(held(&mut talk), Some(Some("commit it".to_string())));
    assert_eq!(talk.exit, None);
}
