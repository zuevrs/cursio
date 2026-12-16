//! What a Thread keeps of its turns when an agent's words come in an order or a shape that its recordings do not show: a call that a Stop cut and says its last words late, an answer to an earlier
//! prompt that comes again, the pieces of a message with and without their ids, a call told whole before it begins, an update that names no call or no session or a kind that nothing reads, and
//! a stop reason that is new. Each odd case stands beside the ordinary one, and what the odd one does not touch is as it was: the rows around it, and the turn that comes next. A stand-in agent
//! is a list of messages, never a real one.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::testkit::small::log_of;
use crate::vendors::VendorId;

/// The ids of the calls that began in `draws`.
fn began(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Began { id, .. } = draw { Some(id.as_str()) } else { None }).collect()
}

/// The ids of the calls that ended in `draws`.
fn ended(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Ended { id, .. } = draw { Some(id.as_str()) } else { None }).collect()
}

/// What the Thread shows of its calls: the id and how each stands, in order.
fn calls(log: &chat::ChatLog) -> Vec<(String, chat::ToolState)> {
    log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some((tool.id.clone(), tool.state)) } else { None }).collect()
}

/// The rows of the agent's words, in order.
fn said_rows(log: &chat::ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let chat::Item::Said(words) = item { Some(words.clone()) } else { None }).collect()
}

/// How each turn that the Thread shows ended.
fn footers(log: &chat::ChatLog) -> Vec<chat::How> {
    log.items.iter().filter_map(|item| if let chat::Item::Footer { how, .. } = item { Some(*how) } else { None }).collect()
}

/// How each turn that a window was told of ended.
fn endings(told: &[chat::Event]) -> Vec<chat::How> {
    dones(told).into_iter().map(|(how, _)| how).collect()
}

/// A piece of the agent's words, with the id of its message where it gives one.
fn piece(words: &str, message: Option<&str>) -> Value {
    let mut update = said(words);
    if let Some(id) = message {
        update["messageId"] = json!(id);
    }
    update
}

/// What a command says as it dies: its words, and no title, kind or input.
fn dying_words(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "failed", "content": [{"type": "content", "content": {"type": "text", "text": "terminated"}}]})
}

/// The agent's answer to the prompt that has the number `id`.
fn answer_to(talk: &mut Talk, id: u64, result: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": result}));
}

/// A transcript whose first turn made the command `c1` and was stopped while it ran, and whose next turn has begun.
fn next_turn_after_a_stop() -> Transcript {
    let mut transcript = Transcript::default();
    transcript.update(&call("c1", "Run sleep 60", "execute", "in_progress"));
    let cut = transcript.cancel_all_but(&[]);
    assert_eq!(ended(&cut), ["c1"], "the Stop ends the call that was at work");
    transcript.began_turn();
    transcript
}

#[test]
fn a_late_word_of_a_call_that_a_stop_cut_makes_no_card_in_the_turn_that_comes_next() {
    let mut transcript = next_turn_after_a_stop();
    for _ in 0..2 {
        let draws = transcript.update(&dying_words("c1"));
        assert!(draws.is_empty(), "the call is one of the turn before and the word names nothing of it: {draws:?}");
    }
    // The turn goes on as it would have: what it makes of its own is a call.
    let draws = transcript.update(&call("c2", "Run ls", "execute", "in_progress"));
    assert_eq!(began(&draws), ["c2"]);
}

#[test]
fn a_word_that_names_the_cut_call_or_a_call_that_begins_under_its_id_is_still_a_call_of_the_turn_that_says_it() {
    // An agent may number its calls afresh in each turn, and say a call of its own by an update that has what the call is in it.
    let names = [
        ("a title", json!({"title": "Run ls"})),
        ("a kind", json!({"kind": "execute"})),
        ("an input", json!({"rawInput": {"command": "ls"}})),
        ("a place", json!({"locations": [{"path": "a.txt"}]})),
        ("a name", json!({"name": "Bash"})),
    ];
    for (what, fields) in names {
        let mut transcript = next_turn_after_a_stop();
        let mut update = dying_words("c1");
        update.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
        let draws = transcript.update(&update);
        assert_eq!(began(&draws), ["c1"], "{what}: it says what the call is, so the call is made: {draws:?}");
    }
    let mut transcript = next_turn_after_a_stop();
    let draws = transcript.update(&call("c1", "Run ls", "execute", "in_progress"));
    assert_eq!(began(&draws), ["c1"], "a call that begins under the id is a call of its own");
    let draws = transcript.update(&dying_words("c1"));
    assert_eq!(ended(&draws), ["c1"], "and what is said of it after that is its own, as it is of any call at work");
}

#[test]
fn what_a_stopped_command_says_as_it_dies_before_the_next_turn_is_told_once_to_the_row_that_the_stop_ended() {
    let mut transcript = Transcript::default();
    transcript.update(&call("c1", "Run sleep 60", "execute", "in_progress"));
    transcript.cancel_all_but(&[]);
    let first = transcript.update(&dying_words("c1"));
    assert_eq!((began(&first), ended(&first)), (Vec::<&str>::new(), vec!["c1"]), "{first:?}");
    let again = transcript.update(&dying_words("c1"));
    assert!(ended(&again).is_empty() && began(&again).is_empty(), "the words are told once: {again:?}");
}

#[test]
fn a_stop_and_the_late_words_of_what_it_cut_leave_the_next_turn_whole() {
    let mut talk = thread();
    talk.update(call("c1", "Run sleep 60", "execute", "in_progress"));
    talk.update(said("Waiting on it."));
    talk.says(chat::Input::Cancel);
    let first = last_prompt(&talk);
    answer_to(&mut talk, first, json!({"stopReason": "cancelled"}));
    let mut told = talk.heard();
    // A word with nothing in it comes before the person says anything else: the row that the Stop ended is as it was.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}));
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    // The last words of the command come once the next turn is at work, and are of the call of the turn before.
    talk.update(dying_words("c1"));
    talk.update(said("Here it is."));
    prompt_ends(&mut talk);
    told.extend(talk.heard());
    let log = log_of(told);
    assert_eq!(calls(&log), [("c1".to_string(), chat::ToolState::Stopped)], "{:?}", log.items);
    assert_eq!(said_rows(&log), ["Waiting on it.", "Here it is."]);
    assert_eq!(footers(&log), [chat::How::Stopped, chat::How::Fine]);
}

/// A Thread of `vendor` whose first turn ran the command `c1` and was stopped while it ran, and whose person has said something else since: the second turn is at work. What the window was told.
fn second_turn_after_a_stopped_command(vendor: VendorId) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    say(&mut talk, "run it");
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "sleep 60", "kind": "execute", "status": "in_progress", "rawInput": {"command": "sleep 60"}}));
    talk.says(chat::Input::Cancel);
    ends_turn(&mut talk, "cancelled");
    say(&mut talk, "and now?");
    let told = talk.heard();
    (talk, told)
}

#[test]
fn what_a_stopped_command_says_as_it_ends_once_the_next_message_is_at_work_draws_no_card_there() {
    // The two ways that agents say it: the code of the signal that ended the command, and the words that the agent's shell wrote.
    let words = "terminal result\n- **output:** [Command interrupted]\n- **exit_code:** 130";
    let cases = [
        (VendorId::Codex, json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed", "_meta": {"terminal_exit": {"exit_code": 143, "signal": null, "terminal_id": "c1"}}})),
        (VendorId::Hermes, json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})),
    ];
    for (vendor, word) in cases {
        let (mut talk, mut told) = second_turn_after_a_stopped_command(vendor);
        assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "and now?")), "{vendor:?}: the second turn is at work: {told:?}");
        talk.update(word);
        talk.update(said("Here is the rest."));
        prompt_ends(&mut talk);
        told.extend(talk.heard());
        let log = log_of(told);
        assert_eq!(calls(&log), [("c1".to_string(), chat::ToolState::Stopped)], "{vendor:?}: the call has the one row, stopped: {:?}", log.items);
        assert_eq!(said_rows(&log), ["Here is the rest."], "{vendor:?}");
        assert_eq!(footers(&log), [chat::How::Stopped, chat::How::Fine], "{vendor:?}");
    }
}

#[test]
fn a_second_copy_of_the_answer_to_an_earlier_prompt_does_not_end_the_turn_that_is_at_work() {
    let mut talk = thread();
    talk.update(said("First answer."));
    let first = last_prompt(&talk);
    answer_to(&mut talk, first, json!({"stopReason": "end_turn"}));
    assert_eq!(endings(&talk.heard()), [chat::How::Fine]);
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert_ne!(last_prompt(&talk), first, "the second turn has a prompt of its own");
    talk.heard();
    // The agent says its answer to the first prompt again, and an error for it as well: neither is for the turn that is at work.
    answer_to(&mut talk, first, json!({"stopReason": "end_turn"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "error": {"code": -32603, "message": "no such request"}}));
    let told = talk.heard();
    assert!(endings(&told).is_empty() && notes(&told).is_empty(), "the turn at work is as it was: {told:?}");
    talk.update(said("Second answer."));
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert_eq!(endings(&told), [chat::How::Fine], "the turn ends with its own answer, once");
    assert_eq!(said_rows(&log_of(told)), ["Second answer."]);
}

#[test]
fn the_pieces_of_a_message_are_one_row_with_or_without_the_id_and_another_id_is_another_row() {
    let mut talk = thread();
    for (words, id) in [("Hel", Some("m1")), ("lo ", None), ("there", Some("m1")), ("Next", Some("m2"))] {
        talk.update(piece(words, id));
    }
    prompt_ends(&mut talk);
    assert_eq!(said_rows(&log_of(talk.heard())), ["Hello there", "Next"]);
}

#[test]
fn a_whole_message_that_comes_after_its_pieces_under_an_id_of_its_own_is_not_read_twice() {
    let mut talk = thread();
    for (words, id) in [("Found ", "m1"), ("it.", "m1"), ("Found it.", "m2")] {
        talk.update(piece(words, Some(id)));
    }
    prompt_ends(&mut talk);
    assert_eq!(said_rows(&log_of(talk.heard())), ["Found it."]);
    // Other words under another id are another message.
    let mut talk = thread();
    for (words, id) in [("Found ", "m1"), ("it.", "m1"), ("And more.", "m2")] {
        talk.update(piece(words, Some(id)));
    }
    prompt_ends(&mut talk);
    assert_eq!(said_rows(&log_of(talk.heard())), ["Found it.", "And more."]);
}

#[test]
fn the_same_telling_of_a_call_again_and_again_is_one_row_and_one_end() {
    let mut transcript = Transcript::default();
    let working = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": [{"type": "content", "content": {"type": "text", "text": "a.txt"}}]});
    let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "a.txt"}}]});
    let begins = call("c1", "Run ls", "execute", "in_progress");
    let mut all = Vec::new();
    for update in [&begins, &begins, &working, &working, &done, &done, &begins, &done] {
        all.extend(transcript.update(update));
    }
    assert_eq!(began(&all), ["c1"], "{all:?}");
    assert_eq!(ended(&all), ["c1"], "{all:?}");
}

#[test]
fn the_input_of_a_call_that_comes_in_pieces_is_one_call_and_another_input_under_the_same_id_is_another() {
    let mut transcript = Transcript::default();
    let with = |command: &str| json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": format!("Run {command}"), "kind": "execute", "status": "in_progress", "rawInput": {"command": command}});
    let mut all = transcript.update(&with("ls"));
    all.extend(transcript.update(&with("ls -la")));
    assert_eq!(began(&all), ["c1"], "an input that goes on from the one before is the same call");
    all.extend(transcript.update(&with("pwd")));
    assert_eq!(began(&all).len(), 2, "an input that disagrees with it is a call that began again under the id: {all:?}");
    assert_eq!(began(&all)[0], "c1");
}

#[test]
fn a_call_that_is_told_whole_before_it_begins_is_one_row_when_its_beginning_comes_after() {
    let mut transcript = Transcript::default();
    let whole = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "title": "Read a.txt", "kind": "read", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "hello"}}],
    });
    let mut all = transcript.update(&whole);
    all.extend(transcript.update(&call("c1", "Read a.txt", "read", "in_progress")));
    all.extend(transcript.update(&whole));
    assert_eq!(began(&all), ["c1"], "{all:?}");
    assert_eq!(ended(&all), ["c1"], "{all:?}");
}

#[test]
fn an_update_that_names_no_call_draws_nothing_and_the_calls_around_it_stand() {
    let mut transcript = Transcript::default();
    let mut all = transcript.update(&call("c1", "Read a.txt", "read", "in_progress"));
    for odd in [
        json!({"sessionUpdate": "tool_call_update", "status": "completed"}),
        json!({"sessionUpdate": "tool_call", "title": "Read b.txt", "kind": "read", "status": "in_progress"}),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": null, "status": "completed"}),
    ] {
        let draws = transcript.update(&odd);
        assert!(draws.is_empty(), "{odd}: {draws:?}");
    }
    all.extend(transcript.update(&call("c2", "Read b.txt", "read", "in_progress")));
    all.extend(transcript.update(&json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"})));
    assert_eq!(began(&all), ["c1", "c2"], "{all:?}");
    assert_eq!(ended(&all), ["c1"], "{all:?}");
}

#[test]
fn what_another_session_says_draws_no_row_and_what_names_no_session_is_this_threads_own() {
    let mut talk = thread();
    talk.update(piece("Hel", Some("m1")));
    let elsewhere = [
        said("from elsewhere"),
        json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "elsewhere"}}),
        call("x1", "Run ls", "execute", "in_progress"),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "completed"}),
        json!({"sessionUpdate": "plan", "entries": [{"content": "a step", "priority": "high", "status": "pending"}]}),
    ];
    for update in elsewhere {
        in_session(&mut talk, "someone-else", update);
    }
    // An update that names no session at all is of the session that is open.
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"update": piece("lo", Some("m1"))}}));
    prompt_ends(&mut talk);
    let log = log_of(talk.heard());
    assert_eq!(said_rows(&log), ["Hello"]);
    assert!(calls(&log).is_empty(), "{:?}", log.items);
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::Plan(_) | chat::Item::Thought(_))), "{:?}", log.items);
}

#[test]
fn an_update_of_a_kind_that_nothing_reads_or_a_field_that_nothing_knows_leaves_the_message_whole() {
    let mut talk = thread();
    talk.update(piece("Hel", Some("m1")));
    // What a session says to another is named by the protocol and drawn by nothing; a kind that is new is counted, and drawn by nothing either.
    talk.update(json!({"sessionUpdate": "session_message", "messageId": "m7", "senderSessionId": "s1", "recipientSessionId": "s2", "content": [{"type": "text", "text": "to a helper"}]}));
    talk.update(json!({"sessionUpdate": "session_message_chunk", "messageId": "m8", "content": {"type": "text", "text": "more to a helper"}}));
    talk.update(json!({"sessionUpdate": "a_kind_from_the_future", "messageId": "m9", "content": {"type": "text", "text": "not for the Thread"}, "extra": {"deep": [1, 2, 3]}}));
    // A piece of the message with fields that nobody here has a name for.
    let mut known = piece("l", Some("m1"));
    known["fromTheFuture"] = json!({"a": [1, {"b": null}]});
    known["content"]["annotations"] = json!({"audience": ["user"]});
    known["_meta"] = json!({"newAgent": {"trace": "t-1"}});
    talk.update(known);
    talk.update(piece("o", Some("m1")));
    prompt_ends(&mut talk);
    let log = log_of(talk.heard());
    assert_eq!(said_rows(&log), ["Hello"]);
    assert_eq!(talk.engine.unheard_kinds(), [("a_kind_from_the_future".to_string(), 1)], "the two kinds that the protocol names are known, and only the new one is counted");
}

#[test]
fn a_field_that_nothing_knows_in_the_words_of_a_call_at_work_leaves_its_rows_as_they_were() {
    let block = |text: &str| json!([{"type": "content", "content": {"type": "text", "text": text}}]);
    let words = [
        call("c1", "Run ls", "execute", "in_progress"),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": block("a.txt")}),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": block("a.txt\nb.txt")}),
        said("Two files."),
    ];
    let shown = |extra: bool| {
        let mut talk = thread();
        for mut word in words.clone() {
            if extra {
                word["zzLater"] = json!({"list": [1, null, "x"]});
            }
            talk.update(word);
        }
        prompt_ends(&mut talk);
        let log = log_of(talk.heard());
        (calls(&log), said_rows(&log), footers(&log))
    };
    assert_eq!(shown(true), shown(false));
    assert_eq!(shown(false).0, [("c1".to_string(), chat::ToolState::Done)]);
}

#[test]
fn a_result_with_no_stop_reason_or_a_new_one_ends_its_turn_and_the_next_turn_goes_on() {
    let cases = [
        (json!({}), chat::How::Fine),
        (json!({"stopReason": null}), chat::How::Fine),
        (json!({"stopReason": 7}), chat::How::Fine),
        (json!({"stopReason": ""}), chat::How::Fine),
        (json!({"stopReason": "  "}), chat::How::Fine),
        (json!({"stopReason": "pause_turn"}), chat::How::Stopped),
        (json!({"stopReason": "a_reason_from_the_future", "extra": {"x": [1]}}), chat::How::Stopped),
    ];
    for (result, how) in cases {
        let mut talk = thread();
        talk.update(said("First."));
        let first = last_prompt(&talk);
        answer_to(&mut talk, first, result.clone());
        assert_eq!(endings(&talk.heard()), [how], "{result}");
        talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
        assert_eq!(prompts_sent(&talk), ["go", "again"], "{result}: the next message goes to the agent");
        talk.update(said("Second."));
        prompt_ends(&mut talk);
        let told = talk.heard();
        assert_eq!(endings(&told), [chat::How::Fine], "{result}: the turn after it ends well");
        assert_eq!(said_rows(&log_of(told)), ["Second."], "{result}");
    }
}
