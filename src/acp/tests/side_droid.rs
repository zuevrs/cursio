//! A side of Droid (`--fork ID --side autonomy_level=spec`): the real program's session start (`fixtures::droid`, Droid 1.25.0) holds its modes twice, as the option `autonomy_level` and as the older `modes`
//! list, and a side asks for `spec` the way its card says: through the option, by the id `autonomy_level`, once, and nothing is said to the agent until it has taken it. The card names `autonomy_level` and
//! not `mode` because the engine keeps only the option where an option of the category `mode` is there, so a side that asked for `mode` of Droid would find no such setting.

use super::*;
use crate::chat_options::fixtures;

fn side_of_droid() -> Options {
    Options { fork: Some("sess-9".into()), side: Some(("autonomy_level".into(), "spec".into())), ..chatty() }
}

/// What Droid says in `initialize` that it can do (its real answer): it forks, lists, goes back to and closes sessions.
fn droid_can() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"list": {}, "resume": {}, "close": {}, "fork": {}}})
}

/// What `session/fork` answers with: the keys of its session start, under the id of the new session.
fn forked() -> Value {
    let mut start = fixtures::droid();
    start["sessionId"] = json!("sess-10");
    start
}

/// A side whose agent has forked the session; the change of the mode is the last thing that was sent.
fn forked_side(options: Options, result: Value) -> Talk {
    let mut talk = Talk::new(options);
    up_with(&mut talk, droid_can());
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"]);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": result}));
    talk
}

fn bad(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

/// What Droid answers to a change of its option when it takes it: the options as they stand now, with `spec` the current one.
fn taken() -> Value {
    let mut start = fixtures::droid();
    start["configOptions"][0]["currentValue"] = json!("spec");
    json!({"configOptions": start["configOptions"].clone()})
}

#[test]
fn a_side_of_droid_forks_the_session_and_asks_for_spec_through_the_option_and_not_the_older_list() {
    let mut talk = forked_side(side_of_droid(), forked());
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/set_config_option"], "the older `modes` of the same answer are not what is asked");
    assert_eq!(talk.sent[2]["params"], json!({"sessionId": "sess-10", "configId": "autonomy_level", "value": "spec"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(bad(&told).is_empty(), "{told:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn nothing_is_said_to_droid_on_the_side_until_it_has_taken_spec_and_then_the_brief_goes_to_the_fork() {
    let mut talk = forked_side(side_of_droid(), forked());
    talk.heard();
    talk.says(chat::Input::Say { text: "What does main do?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "nothing is said to Droid while it is in the mode that runs commands");
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": taken()}));
    assert_eq!(prompts_sent(&talk), ["What does main do?"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-10");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_droid_that_refuses_spec_ends_the_side_and_the_brief_is_never_said_to_it() {
    let mut talk = forked_side(side_of_droid(), forked());
    talk.heard();
    talk.says(chat::Input::Say { text: "delete the build folder".into(), files: vec![] });
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "error": {"code": -32602, "message": "Invalid autonomy level: spec"}}));
    assert_eq!(talk.exit, Some(1));
    let told = talk.heard();
    assert!(bad(&told).iter().any(|words| words.contains("did not take `spec`") && words.contains("`autonomy_level`") && words.contains("only reads")), "{told:?}");
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "a side that could edit was told what to do: {:?}", talk.sent_methods());
}

#[test]
fn a_side_that_asked_for_mode_of_droid_would_find_no_such_setting_and_end_before_it_is_asked_anything() {
    let options = Options { side: Some(("mode".into(), "spec".into())), ..side_of_droid() };
    let mut talk = forked_side(options, forked());
    assert_eq!(talk.exit, Some(1));
    let told = talk.heard();
    assert!(bad(&told).iter().any(|words| words.contains("says no such setting") && words.contains("`mode`")), "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "nothing was asked of it, not even the change");
}

#[test]
fn a_droid_that_is_in_spec_already_is_asked_nothing_and_goes_on_at_once() {
    let mut start = forked();
    start["configOptions"][0]["currentValue"] = json!("spec");
    let mut talk = forked_side(side_of_droid(), start);
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "there is no change to ask");
    talk.says(chat::Input::Say { text: "what is here?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["what is here?"]);
    assert_eq!(talk.exit, None);
}
