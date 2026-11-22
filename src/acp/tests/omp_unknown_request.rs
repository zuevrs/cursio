//! A question that omp asks by a method this build does not name (backlog b3295, step 1). The decoder used to read nothing of such a line, so the program that reads omp's
//! output cancelled it by its id and the Thread said nothing: a person saw omp's turn go on with no word of why. Now the line is read as an ask of a method that is not
//! known, the bridge answers it with the same cancel at once (omp holds its turn until it is answered), and the Thread says in plain words that omp asked for something
//! this build cannot show yet. The first method that this stood in for, omp 19.1.0's `form`, is asked as a card now (`omp_form_tests.rs`, b3661), so these tests name a
//! method that no omp has and nothing of its fields.

use super::*;
use crate::acp::omp_rpc::{
    OmpRpcBridge, RpcEvent, RpcStdoutFrame, cancel_for_unread_dialog, parse_stdout_frame, translate_event_to_acp, translate_event_to_chat,
};
use crate::acp::wire::Message;

/// What the Thread says, as the bridge words it.
const WORDS: &str = "omp asked for something this build cannot show yet, so it was cancelled.";

/// A line with an id and a method that no part of this build names (a made-up one: omp 19.1.0's own `form` is read since b3661, `omp_form_tests.rs`).
const FUTURE: &str = r#"{"type":"extension_ui_request","id":"x1","method":"pick_files","title":"Deploy","fields":[{"name":"env","kind":"text"}]}"#;

/// What one line of omp's makes the bridge send back to omp, and what it tells the engine.
fn said_to_both(line: &str) -> (Vec<String>, Vec<Message>) {
    let (to_omp, to_engine, pending) = OmpRpcBridge::new().from_rpc_defer_host_tool(line);
    assert!(pending.is_none(), "{line}: no tool of the window is called");
    (to_omp, to_engine)
}

/// The same, with the update of each notice that the engine is told.
fn bridged(line: &str) -> (Vec<String>, Vec<Value>) {
    let (to_omp, to_engine) = said_to_both(line);
    let updates = to_engine
        .into_iter()
        .map(|message| match message {
            Message::Notice { method, params } => {
                assert_eq!(method, "session/update", "{line}");
                params["update"].clone()
            }
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        })
        .collect();
    (to_omp, updates)
}

fn notice(level: &str, message: &str) -> Value {
    json!({"sessionUpdate": "notice", "level": level, "message": message})
}

/// The notes that the window was told, in order, by whether they are an error.
fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad } => Some((text.clone(), *bad)), _ => None }).collect()
}

/// A line with the id `n1` and the fields of the method that `frame` names.
fn line_of(mut frame: Value) -> String {
    frame["type"] = json!("extension_ui_request");
    frame["id"] = json!("n1");
    frame.to_string()
}

#[test]
fn a_request_by_a_method_this_build_does_not_name_is_cancelled_at_once_and_the_thread_says_so() {
    // The line is read now, so the program that reads omp's output hands it to the bridge and no longer cancels it as a line that it could not read.
    assert!(matches!(parse_stdout_frame(FUTURE), Some(RpcStdoutFrame::Event(RpcEvent::ExtensionUiRequest(_)))), "the line is read as an ask");
    let (to_omp, updates) = bridged(FUTURE);
    let sent: Vec<Value> = to_omp.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect();
    assert_eq!(sent, [json!({"type": "extension_ui_response", "id": "x1", "cancelled": true})], "one cancel, by the id of the ask");
    assert_eq!(to_omp, [cancel_for_unread_dialog(FUTURE).expect("the program's own cancel")], "the line that the program gives to what it cannot read");
    assert_eq!(updates, [notice("warning", WORDS)], "and one note");
}

#[test]
fn the_plain_translations_of_the_line_say_nothing_because_only_the_bridge_answers_it() {
    let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(FUTURE) else { panic!("the line is read as an ask") };
    // A note of it with no cancel to go with it would tell a person of an ask that omp is still waiting on, so the note is made where the cancel is.
    assert!(translate_event_to_chat(&event, 1).is_empty(), "no row of the Thread is made of it alone");
    assert!(translate_event_to_acp("s1", &event, 1).is_empty(), "and no update of the engine");
}

#[test]
fn the_note_is_a_row_that_a_person_reads_and_no_fault_and_no_quiet_line() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    for update in bridged(FUTURE).1 {
        talk.update(update);
    }
    let told = talk.heard();
    assert_eq!(notes(&told), [(WORDS.to_string(), false)], "{told:?}");
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let rows: Vec<&str> = log.items.iter().filter_map(|item| match item { chat::Item::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(rows, [WORDS], "a row of the Thread, which is not kept away as the facts of a program are");
    assert!(!crate::chat::quiet::is_machine_speech(WORDS), "plain words are no machine speech");
}

#[test]
fn the_words_name_omp_and_say_what_is_missing_without_a_word_of_the_workshop() {
    let [update] = <[Value; 1]>::try_from(bridged(FUTURE).1).expect("one note");
    let said = update["message"].as_str().expect("words").to_lowercase();
    assert!(said.contains("omp") && said.contains("cannot show"), "{said}");
    for word in ["request", "frame", "method", "protocol", "wire", "rpc", "json"] {
        assert!(!said.contains(word), "`{word}` is a word of the workshop, and a person is told: {said}");
    }
}

#[test]
fn a_line_with_no_id_to_answer_by_is_a_notification_and_gives_nothing() {
    for (what, frame) in [
        ("no id", json!({"type": "extension_ui_request", "method": "pick_files"})),
        ("an empty id", json!({"type": "extension_ui_request", "id": "", "method": "pick_files"})),
        ("an id that is no text", json!({"type": "extension_ui_request", "id": 7, "method": "pick_files"})),
    ] {
        let (to_omp, updates) = bridged(&frame.to_string());
        assert!(to_omp.is_empty() && updates.is_empty(), "{what}: nothing is sent back and nothing is said: {to_omp:?} {updates:?}");
    }
}

#[test]
fn a_known_notification_still_asks_for_no_answer_and_says_nothing_of_this_kind() {
    for (name, frame) in [
        ("notify", json!({"method": "notify", "message": "Saved", "notifyType": "info"})),
        ("setStatus", json!({"method": "setStatus", "statusKey": "build", "statusText": "running"})),
        ("setWidget", json!({"method": "setWidget", "widgetKey": "w", "widgetLines": ["a"]})),
        ("setTitle", json!({"method": "setTitle", "title": "A title"})),
        ("open_url", json!({"method": "open_url", "url": "https://example.com/"})),
        ("set_editor_text", json!({"method": "set_editor_text", "text": "a draft"})),
        ("cancel", json!({"method": "cancel", "targetId": "ui-1"})),
    ] {
        let (to_omp, updates) = bridged(&line_of(frame));
        assert!(to_omp.is_empty(), "{name}: it asks for no answer, and none goes back: {to_omp:?}");
        assert!(updates.iter().all(|update| update["message"] != json!(WORDS)), "{name}: it is not an ask that this build cannot show: {updates:?}");
    }
    // What two of them say stays word for word what it was.
    assert_eq!(bridged(&line_of(json!({"method": "notify", "message": "Saved", "notifyType": "info"}))).1, [notice("info", "Saved")]);
    assert_eq!(
        bridged(&line_of(json!({"method": "setTitle", "title": "A title"}))).1,
        [json!({"sessionUpdate": "session_info_update", "title": "A title"})]
    );
}

#[test]
fn a_known_question_is_still_put_to_the_person_and_not_cancelled() {
    let (to_omp, to_engine) = said_to_both(&line_of(json!({"method": "select", "title": "Pick one", "options": ["a", "b"]})));
    assert!(to_omp.is_empty(), "the question waits for the person: {to_omp:?}");
    assert_eq!(to_engine.len(), 1, "one card is asked of the window: {to_engine:?}");
    assert!(!format!("{to_engine:?}").contains(WORDS), "{to_engine:?}");
}

#[test]
fn the_id_that_comes_back_is_one_line_whatever_it_holds() {
    let hostile = "x\"}\r\n{\"type\":\"abort\"}\u{2028}";
    let line = json!({"type": "extension_ui_request", "id": hostile, "method": "pick_files"}).to_string();
    let (to_omp, _) = bridged(&line);
    let [reply] = <[String; 1]>::try_from(to_omp).expect("one reply");
    assert!(!reply.contains(['\n', '\r']), "{reply:?}: a second line would be a command that omp reads");
    let sent: Value = serde_json::from_str(&reply).expect("a line of JSON");
    assert_eq!((sent["id"].as_str(), sent["cancelled"].clone()), (Some(hostile), json!(true)));
}
