//! What the bridge says of a start that has only the tools that read, and so of what a side of pi is held by: the one mode there is (`plan`), told for that start and for no other, a side that
//! begins in a clone of a session or in a session of its own, and the one command of the adapter that writes a file said not to. A stand-in of pi answers (`stand_in`); no real pi runs and no
//! folder of pi's is read.

use super::stand_in::*;
use super::*;
use crate::acp::tests::picked;
use crate::chat;
use crate::vendors::VendorId;

/// A session of pi's that the stand-in goes to: its file, so that the folder of the person's sessions is never looked in.
const SOURCE_FILE: &str = "/pi/sessions/--work--/2026-12-10T10-00-00_aaaaaaaa-1111-2222-3333-444444444444.jsonl";

/// The line that starts pi's own protocol with only the tools that look: the one that the card of pi gives a side.
const READING: [&str; 5] = ["pi", "--mode", "rpc", "--tools", "read,grep,find,ls"];

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// What a bridge started with `line` tells the engine of a session that begins: its options.
fn options_of(line: &str) -> Vec<Value> {
    let mut wire = Wire::new();
    wire.bridge = PiRpcBridge::for_command(&words(line));
    wire.asks(1, "initialize", json!({"protocolVersion": 1}));
    wire.asks(2, "session/new", json!({"cwd": "/work", "mcpServers": []}));
    let opened = wire.answer(2).expect("an answer").expect("a session");
    opened["configOptions"].as_array().expect("the options").clone()
}

fn the_mode(options: &[Value]) -> Option<Value> {
    options.iter().find(|option| option["id"] == "mode").cloned()
}

/// A bridge that is started with the tools that look, whose session is open and nothing of it unread.
fn reading_wire() -> Wire {
    let mut wire = Wire::new();
    wire.bridge = PiRpcBridge::for_command(&READING.map(String::from));
    wire.asks(1, "initialize", json!({"protocolVersion": 1}));
    wire.asks(2, "session/new", json!({"cwd": "/work", "mcpServers": []}));
    assert!(wire.answer(2).is_some_and(|result| result.is_ok()), "the session opens: {:?}", wire.kept);
    wire.heard.clear();
    wire.wrote.clear();
    wire.pi.received.clear();
    wire
}

#[test]
fn a_start_only_reads_where_every_list_of_tools_it_is_given_names_tools_that_look() {
    for (line, reads) in [
        ("pi --mode rpc --tools read,grep,find,ls", true),
        ("pi --mode rpc --tools=read,grep,find,ls", true),
        ("pi --mode rpc --tools read", true),
        ("pi --mode rpc --tools ls,find", true),
        ("pi --mode rpc --tools \"read,grep\"", true),
        ("pi --mode rpc --tools read,grep --tools find", true),
        ("pi --mode rpc --tools=read --tools ls", true),
        // No list is all of pi's own tools, and a list with one that writes, runs a program or is not a tool of pi's is more than looking.
        ("pi --mode rpc", false),
        ("pi --mode rpc --tools read,bash", false),
        ("pi --mode rpc --tools edit", false),
        ("pi --mode rpc --tools read,write", false),
        ("pi --mode rpc --tools read --tools bash", false),
        ("pi --mode rpc --tools=read,grep,find,ls,bash", false),
        ("pi --mode rpc --tools", false),
        ("pi --mode rpc --tools=", false),
        ("pi --mode rpc --tools ,", false),
        ("pi --mode rpc --tools read,,ls", false),
        ("pi --mode rpc --tools READ", false),
        ("pi --mode rpc --tools somethingelse", false),
        // A word that only looks like the flag is no list, and a start with no tools at all is not the one that the card names.
        ("pi --mode rpc --no-tools", false),
        ("pi --mode rpc --toolsx read", false),
        ("pi --mode rpc --tools-list read", false),
    ] {
        assert_eq!(reads_only(&words(line)), reads, "{line}");
    }
    assert!(!reads_only(&[]));
}

#[test]
fn a_session_of_a_pi_that_only_reads_tells_the_one_mode_there_is_in_the_words_of_the_card_and_any_other_tells_none() {
    let options = options_of(&READING.join(" "));
    let mode = the_mode(&options).expect("the mode is told");
    assert_eq!((mode["category"].as_str(), mode["currentValue"].as_str()), (Some("mode"), Some("plan")));
    let values: Vec<&str> = mode["options"].as_array().expect("the values").iter().filter_map(|choice| choice["value"].as_str()).collect();
    assert_eq!(values, ["plan"], "it is the only value there is");
    // The engine reads it as the setting that a side is held to, and its words are those that the card of pi says of it.
    let settings = crate::acp::learned_settings(&json!({"configOptions": options}));
    let setting = settings.iter().find(|setting| setting.id == "mode").expect("a setting of the mode");
    assert_eq!((setting.current.as_str(), setting.choices.len()), ("plan", 1));
    let way = VendorId::Pi.spec().side.expect("pi has a way to a side");
    assert_eq!((way.setting, way.value), ("mode", "plan"));
    assert_eq!(setting.choices[0].note, way.words);
    // What was told before is still told.
    assert!(options.iter().any(|option| option["id"] == "thought_level"), "the level is told as for a session that has more tools");
    // A start that has more than the tools that look tells no mode: a side of it is refused by the engine, and a Thread of it has no chip for it.
    for line in ["pi --mode rpc", "pi --mode rpc --tools read,bash", "pi --mode rpc --no-tools", "pi --mode rpc --tools"] {
        assert!(the_mode(&options_of(line)).is_none(), "{line}");
    }
    assert!(the_mode(&PiRpcBridge::new().config_options()).is_none(), "the bridge of a start that is not known has none");
}

#[test]
fn the_one_mode_is_taken_where_it_is_the_mode_already_and_is_no_setting_of_a_pi_that_has_more() {
    let mut wire = reading_wire();
    wire.asks(3, "session/set_config_option", json!({"sessionId": "s", "configId": "mode", "value": "plan"}));
    let taken = wire.answer(3).expect("an answer").expect("it is taken");
    assert!(the_mode(taken["configOptions"].as_array().expect("the options")).is_some(), "{taken}");
    assert!(wire.wrote.is_empty(), "nothing is asked of pi to keep the mode that it is in: {:?}", wire.kinds());
    // A value that is none of pi's is refused, and so is the mode of a pi that has all its tools.
    wire.asks(4, "session/set_config_option", json!({"sessionId": "s", "configId": "mode", "value": "default"}));
    assert_eq!(wire.answer(4).expect("an answer").expect_err("refused").message, "pi has no setting mode");
    let mut wire = Wire::new();
    wire.asks(5, "session/set_config_option", json!({"sessionId": "s", "configId": "mode", "value": "plan"}));
    assert_eq!(wire.answer(5).expect("an answer").expect_err("refused").message, "pi has no setting mode");
}

#[test]
fn a_side_of_pi_that_only_reads_begins_in_a_clone_of_the_session_in_the_one_mode_and_is_told_none_of_what_was_said_before() {
    let mut rig = Rig::side(Some(SOURCE_FILE), &READING);
    rig.pi.history = vec![json!({"role": "user", "content": "list the files"}), json!({"role": "assistant", "content": [{"type": "text", "text": "Two files."}]})];
    rig.up();
    let kinds = rig.kinds();
    assert_eq!(kinds[..2], ["switch_session", "clone"], "the side is made of the session it was asked beside: {kinds:?}");
    assert!(!kinds.iter().any(|kind| kind == "get_messages"), "a side is not shown what was said in the session that it was made of: {kinds:?}");
    let told = rig.talk.heard();
    assert_eq!(picked(&told, "mode"), "plan", "the mode that only reads is the one it begins in: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over | chat::Event::Note { bad: true, .. })), "the side is up: {told:?}");
    let hello = told.iter().find_map(|event| match event {
        chat::Event::Hello { session, .. } => session.clone(),
        _ => None,
    });
    assert_eq!(hello.as_deref(), Some(CLONED), "the side goes on in the session that pi made, and the Thread's own session is left as it was");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. })), "none of what was said in the Thread is told again: {told:?}");
    assert!(!rig.talk.sent_methods().iter().any(|method| method == "session/set_config_option"), "the mode was the one it began in: {:?}", rig.talk.sent_methods());
    assert!(rig.pi.received.iter().all(|command| command["type"] != "prompt"), "a side begins with nothing to say");
}

#[test]
fn a_review_of_pi_begins_in_a_session_of_its_own_in_the_one_mode_and_no_session_of_the_person_is_gone_to() {
    let mut rig = Rig::side(None, &READING);
    rig.up();
    let told = rig.talk.heard();
    assert_eq!(picked(&told, "mode"), "plan", "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over | chat::Event::Note { bad: true, .. })), "{told:?}");
    let kinds = rig.kinds();
    assert!(!kinds.iter().any(|kind| matches!(kind.as_str(), "clone" | "switch_session" | "new_session")), "no session is made or gone to: {kinds:?}");
}

#[test]
fn a_side_of_a_pi_that_has_more_than_the_tools_that_look_is_refused_in_words_and_nothing_is_said_to_it() {
    for line in [&["pi", "--mode", "rpc"][..], &["pi", "--mode", "rpc", "--tools", "read,bash"], &["pi", "--mode", "rpc", "--no-tools"]] {
        let mut rig = Rig::side(Some(SOURCE_FILE), line);
        rig.up();
        let told = rig.talk.heard();
        let said = told.iter().find_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        });
        let said = said.unwrap_or_else(|| panic!("{line:?}: the reason is said: {told:?}"));
        assert!(said.contains("says no such setting, and not `plan` for its `mode`: it cannot be asked on the side, which only reads"), "{line:?}: {said}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Over)), "{line:?}: the side is over: {told:?}");
        assert!(rig.pi.received.iter().all(|command| command["type"] != "prompt"), "{line:?}: nothing was said to pi");
    }
}

#[test]
fn a_session_that_only_reads_writes_no_file_for_export_and_says_so_where_every_other_command_goes_on() {
    let mut wire = reading_wire();
    wire.pi.message_count = 3;
    wire.prompts(3, "/export");
    assert!(wire.kinds().is_empty(), "nothing is asked of pi, and no file is written: {:?}", wire.kinds());
    let said: String = wire.updates().iter().filter(|update| update["sessionUpdate"] == "agent_message_chunk").filter_map(|update| update["content"]["text"].as_str().map(str::to_string)).collect();
    assert_eq!(said, "This session only reads, so it writes no file.");
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({"stopReason": "end_turn"})));
    assert!(wire.bridge.turn.is_none(), "the turn is over");
    // The other commands of the adapter write nothing in the folder, and are what they were.
    wire.prompts(4, "/session");
    assert_eq!(wire.kinds(), ["get_session_stats"]);
    // A pi that has all its tools exports as it did.
    let mut wire = Wire::open();
    wire.pi.message_count = 3;
    wire.prompts(3, "/export");
    assert_eq!(wire.kinds(), ["get_state", "export_html"]);
}
