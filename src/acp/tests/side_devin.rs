//! A side of Devin (`--side mode=ask`, no `--fork`: Devin says no `fork` among its `sessionCapabilities`, so the side is a session of its own that is new). The session start of the real
//! program (`fixtures::devin`) holds the option `mode` AND the older `modes` list together, `ask` in both, and the side must ask for the mode the way its card says: through the option, once, and
//! never through the older call, with nothing said to the agent until it has taken it, and the chat ended where it does not or has no such mode.

use super::*;
use crate::chat_options::fixtures;

fn side_of_devin() -> Options {
    Options { side: Some(("mode".into(), "ask".into())), ..chatty() }
}

/// A side whose agent has made its new session out of `start`; the change of the mode is the last thing that was sent.
fn begun(start: Value) -> Talk {
    let mut talk = Talk::new(side_of_devin());
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "no fork and no going back: a session of its own");
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": start}));
    talk
}

fn bad(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

/// What Devin answers to a change of the mode when it takes it: the options as they stand now, with `ask` the current one.
fn taken() -> Value {
    let mut start = fixtures::devin();
    start["configOptions"][0]["currentValue"] = json!("ask");
    json!({"configOptions": start["configOptions"].clone()})
}

#[test]
fn a_side_of_devin_asks_for_ask_through_the_option_and_not_the_older_list_and_the_brief_waits_for_it() {
    let mut talk = begun(fixtures::devin());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/set_config_option"], "the older `modes` of the same start are not what is asked");
    assert_eq!(talk.sent[2]["params"], json!({"sessionId": "devin-s1", "configId": "mode", "value": "ask"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "devin-s1")), "{told:?}");
    assert!(bad(&told).is_empty(), "{told:?}");
    // The window sends the brief the moment the side says it is ready: it is held, shown waiting, and Devin is told nothing of it.
    talk.says(chat::Input::Say { text: "What does main do?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "nothing is said to Devin while it is in the mode that edits");
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": taken()}));
    assert_eq!(prompts_sent(&talk), ["What does main do?"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "devin-s1");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_devin_that_refuses_ask_ends_the_side_and_the_brief_is_never_said_to_it() {
    let mut talk = begun(fixtures::devin());
    talk.heard();
    talk.says(chat::Input::Say { text: "What does main do?".into(), files: vec![] });
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "error": {"code": -32602, "message": "Invalid mode: ask"}}));
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("did not take `ask`") && words.contains("only reads")));
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "a side that could edit was told what to do: {:?}", talk.sent_methods());
}

#[test]
fn a_devin_whose_modes_leave_out_ask_ends_the_side_before_it_is_asked_anything() {
    // Its own page says a mode may be withheld by the organization's policy; a start that lists no `ask` is a side that cannot be held to reading.
    let mut start = fixtures::devin();
    start["configOptions"][0]["options"].as_array_mut().expect("the options of the mode").retain(|mode| mode["value"] != "ask");
    let mut talk = begun(start);
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("and not `ask` for its `mode`")), "{:?}", talk.screen);
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()));
    assert!(!talk.sent_methods().contains(&"session/set_config_option".to_string()), "no change is asked for a value the agent does not list");
}
