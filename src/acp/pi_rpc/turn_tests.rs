//! A turn through the bridge: the prompt, the run, the settle, a message into the run, and a Stop.

use super::stand_in::*;
use super::*;
use crate::acp::tests::{dones, prompts_sent};
use crate::chat::{self, How};
use crate::vendors::pi_rpc::STEER_METHOD;

/// The engine's request to take a message into the turn that runs, as the engine writes it.
fn steers(wire: &mut Wire, id: u64, words: &str) {
    wire.asks(id, STEER_METHOD, json!({"sessionId": "s", "prompt": [{"type": "text", "text": words}], "_meta": {"steering": {"idleBehavior": "promptRequired"}}}));
}

fn cancels(wire: &mut Wire, id: u64) {
    wire.asks(id, "session/cancel", json!({"sessionId": "s"}));
}

fn stop_of(result: Option<Result<Value, Failure>>) -> String {
    match result {
        Some(Ok(value)) => value["stopReason"].as_str().unwrap_or("(no reason)").to_string(),
        Some(Err(failure)) => format!("failed({}): {}", failure.code, failure.message),
        None => "(not answered)".to_string(),
    }
}

#[test]
fn a_prompt_always_says_what_to_do_where_pi_is_at_work() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.play(&a_run_saying("hi"));
    wire.prompts(4, "again");
    wire.play(&a_run_saying("hi again"));
    let prompts = wire.commands_of("prompt");
    assert_eq!(prompts.iter().map(|prompt| prompt["message"].as_str().unwrap_or_default()).collect::<Vec<_>>(), ["go", "again"]);
    // pi refuses a prompt that finds it at work unless the command says how it is taken, so none is sent without.
    assert!(prompts.iter().all(|prompt| prompt["streamingBehavior"] == "followUp"), "{prompts:?}");
    assert!(wire.wrote.iter().all(|command| command["id"].as_str().is_some()), "every command has an id of its own");
    let mut ids: Vec<&str> = wire.wrote.iter().filter_map(|command| command["id"].as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), wire.wrote.len(), "no two commands share an id");
}

#[test]
fn a_prompt_carries_its_pictures_and_names_its_files() {
    let mut wire = Wire::open();
    wire.asks(
        3,
        "session/prompt",
        json!({"sessionId": "s", "prompt": [
            {"type": "text", "text": "what is this"},
            {"type": "image", "data": "AAAA", "mimeType": "image/jpeg"},
            {"type": "resource_link", "uri": "file:///work/a.rs", "name": "a.rs"},
            {"type": "resource", "resource": {"uri": "file:///work/b.rs", "text": "fn b() {}"}},
        ]}),
    );
    let prompt = wire.commands_of("prompt").remove(0);
    assert_eq!(prompt["message"], "what is this\nAttached file: /work/a.rs\nAttached file /work/b.rs:\nfn b() {}");
    assert_eq!(prompt["images"], json!([{"type": "image", "data": "AAAA", "mimeType": "image/jpeg"}]));
}

/// The block that the engine writes for a text file of ten bytes at `path`, as `Engine::file_block` writes a file that goes as a link: the address that `wire::escaped_file_uri` gives the path, and the path in words where it
/// gives none. Nothing is opened; the paths are only text.
#[cfg(windows)]
fn engine_block(path: &str) -> Value {
    let name = path.rsplit('\\').next().unwrap_or(path);
    crate::acp::wire::link_block(path, crate::acp::wire::escaped_file_uri(std::path::Path::new(path)), name, 10, Some("text/plain"))
}

#[cfg(windows)]
#[test]
fn a_file_that_no_address_tells_reaches_pi_as_its_path_and_one_that_an_address_tells_as_it_did() {
    let mut wire = Wire::open();
    let volume = r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\work\a b.txt";
    wire.asks(3, "session/prompt", json!({"sessionId": "s", "prompt": [{"type": "text", "text": "read these"}, engine_block(volume), engine_block(r"C:\work\a b.txt")]}));
    let prompt = wire.commands_of("prompt").remove(0);
    // The path of the volume is not read back as a computer called `Volume{...}` (`//Volume{...}/work/a b.txt`), which is where its address led.
    assert_eq!(prompt["message"], format!("read these\nAttached file: {volume}\nAttached file: C:/work/a b.txt"));
}

#[test]
fn a_prompt_with_nothing_in_it_is_answered_and_not_sent() {
    let mut wire = Wire::open();
    wire.asks(3, "session/prompt", json!({"sessionId": "s", "prompt": [{"type": "text", "text": "  "}]}));
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
    assert!(wire.commands_of("prompt").is_empty());
}

#[test]
fn a_second_prompt_while_a_turn_is_open_is_refused_and_never_sent() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.prompts(4, "and this");
    assert_eq!(wire.commands_of("prompt").len(), 1, "the engine has one prompt open at a time");
    assert!(matches!(wire.answer(4), Some(Err(_))));
    assert!(wire.answer(3).is_none(), "the turn that is open is not touched");
}

#[test]
fn a_turn_is_answered_once_when_pi_settles_and_not_when_a_run_ends() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    // `agent_settled` is the word that the run will not go on, so a pi that says it is waited for: until it does, a run that ends is not the end of the turn.
    wire.play(&[agent_start(), text_delta("one"), agent_end("stop", None), agent_settled()]);
    assert_eq!(wire.answers(3), 1);
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
    wire.prompts(4, "two");
    let asked_before = wire.commands_of("get_state").len();
    wire.play(&[agent_start(), text_delta("two"), agent_end("stop", None)]);
    assert_eq!(wire.answers(4), 0, "a pi that says when it settles is not asked what it is doing");
    assert_eq!(wire.commands_of("get_state").len(), asked_before);
    wire.pi_says(agent_settled());
    assert_eq!((wire.answers(3), wire.answers(4)), (1, 1));
    assert_eq!(stop_of(wire.answer(4)), "end_turn");
}

#[test]
fn what_the_ring_of_the_context_shows_is_asked_when_the_run_is_over() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.take();
    wire.play(&a_run_saying("hi"));
    let updates = wire.updates();
    let usage = updates.iter().find(|update| update["sessionUpdate"] == "usage_update").expect("the figures are told");
    assert_eq!((usage["used"].as_u64(), usage["size"].as_u64()), (Some(1500), Some(200000)));
    assert_eq!(usage["cost"], json!({"amount": 0.0123, "currency": "USD"}));
}

#[test]
fn a_run_that_ends_with_a_message_waiting_goes_on_in_the_same_turn() {
    // A pi that has no word for settling: its state says whether it will go on, and a message that waits in its queue means that it will.
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi.pending = 1;
    wire.play(&[agent_start(), text_delta("first part"), agent_end("stop", None)]);
    assert_eq!(wire.answers(3), 0, "the message that waits is a run to come");
    wire.pi.pending = 0;
    wire.play(&[agent_start(), text_delta("second part"), agent_end("stop", None)]);
    assert_eq!(wire.answers(3), 1);
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
    wire.pi_says(agent_settled());
    assert_eq!(wire.answers(3), 1, "and it is answered once");
}

#[test]
fn a_run_that_pi_tries_again_is_one_turn() {
    let mut wire = Wire::open();
    // pi says that the run ended, then that it will try again; the answer of the state that was asked comes after both.
    wire.pi.ignores.insert("get_state".into());
    wire.prompts(3, "go");
    wire.play(&[
        agent_start(),
        agent_end("error", Some("529 overloaded")),
        json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 3, "delayMs": 1000, "errorMessage": "529 overloaded"}),
    ]);
    wire.answer_late("get_state");
    assert_eq!(wire.answers(3), 0, "a try that is to come is not the end");
    wire.play(&[json!({"type": "auto_retry_end", "success": true, "attempt": 1}), agent_start(), text_delta("ok"), agent_end("stop", None)]);
    assert_eq!(wire.answers(3), 1);
    assert_eq!(stop_of(wire.answer(3)), "end_turn", "the failure of the first call is taken back by the call that went well");
}

#[test]
fn a_compaction_that_brings_the_run_back_is_one_turn() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("get_state".into());
    wire.prompts(3, "go");
    wire.play(&[
        agent_start(),
        agent_end("error", Some("context length exceeded")),
        json!({"type": "compaction_start", "reason": "overflow"}),
        json!({"type": "compaction_end", "reason": "overflow", "result": {"summary": "s", "tokensBefore": 100}, "aborted": false, "willRetry": true}),
    ]);
    wire.answer_late("get_state");
    assert_eq!(wire.answers(3), 0, "pi goes on from the compaction");
    wire.play(&[agent_start(), text_delta("ok"), agent_end("stop", None)]);
    assert_eq!(wire.answers(3), 1);
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
}

#[test]
fn a_call_of_the_model_that_failed_fails_the_turn_in_pis_words() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.play(&[agent_start(), agent_end("error", Some("529 overloaded")), agent_settled()]);
    assert_eq!(stop_of(wire.answer(3)), "failed(-32603): 529 overloaded");
    // The next turn is not held by it.
    wire.prompts(4, "again");
    assert_eq!(wire.commands_of("prompt").len(), 2);
}

#[test]
fn a_call_that_says_there_is_no_key_asks_for_the_sign_in() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.play(&[agent_start(), agent_end("error", Some("No API key found for anthropic. Use /login or set ANTHROPIC_API_KEY.")), agent_settled()]);
    let Some(Err(failure)) = wire.answer(3) else { panic!("the turn failed") };
    assert_eq!(failure.code, AUTH_REQUIRED);
    let door = &failure.data.expect("the way to sign in")["authMethods"][0];
    assert_eq!(door["id"], "pi_terminal_login");
    assert_eq!(door["_meta"]["terminal-auth"]["command"], "pi", "the sign-in is pi's own screen, never `pi --mode rpc`");
}

#[test]
fn a_call_that_was_stopped_or_ran_out_of_room_is_told_so() {
    for (stop, expected) in [("aborted", "cancelled"), ("length", "max_tokens"), ("toolUse", "end_turn"), ("stop", "end_turn")] {
        let mut wire = Wire::open();
        wire.prompts(3, "go");
        wire.play(&[agent_start(), agent_end(stop, None), agent_settled()]);
        assert_eq!(stop_of(wire.answer(3)), expected, "{stop}");
    }
}

#[test]
fn a_later_call_that_went_well_takes_back_an_earlier_failure() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.play(&[
        agent_start(),
        json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "error", "errorMessage": "overloaded", "content": []}}),
        json!({"type": "message_end", "message": {"role": "user", "stopReason": "error", "errorMessage": "not the model's", "content": []}}),
        json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "stop", "content": []}}),
        agent_settled(),
    ]);
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
}

#[test]
fn a_retry_that_gave_up_fails_the_turn_with_the_last_error() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("get_state".into());
    wire.prompts(3, "go");
    wire.play(&[
        agent_start(),
        agent_end("error", Some("429 rate limit")),
        json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 1, "delayMs": 1000, "errorMessage": "429 rate limit"}),
    ]);
    wire.answer_late("get_state");
    assert_eq!(wire.answers(3), 0);
    wire.play(&[json!({"type": "auto_retry_end", "success": false, "attempt": 1, "finalError": "429 rate limit exceeded, try later"}), agent_settled()]);
    assert_eq!(stop_of(wire.answer(3)), "failed(-32603): 429 rate limit exceeded, try later");
}

// A pi that says no `agent_settled` is asked whether its run is over when the run ends (`get_state`), and that one answer may say that it is not: it is compacting or waiting to try again. The two tests
// below hold that such a pi is asked again when what held the run open ends, as nothing else of it would end the turn.
#[test]
fn a_compaction_that_ends_the_run_of_a_pi_that_does_not_say_it_settled_ends_the_turn_with_it() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    // pi begins to compact as its run ends, so its state says so when it is asked at `agent_end`.
    wire.pi.compacting = true;
    wire.play(&[agent_start(), text_delta("done"), agent_end("stop", None), json!({"type": "auto_compaction_start", "reason": "threshold"})]);
    assert_eq!(wire.answers(3), 0, "pi is compacting: the turn is not over");
    wire.play(&[json!({"type": "auto_compaction_end", "reason": "threshold", "result": {"summary": "s", "tokensBefore": 100}, "aborted": false, "willRetry": false})]);
    assert_eq!(stop_of(wire.answer(3)), "end_turn", "pi has nothing left to do, and nothing it says later ends the turn");
}

#[test]
fn a_retry_that_gave_up_ends_the_turn_of_a_pi_that_does_not_say_it_settled() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("get_state".into());
    wire.prompts(3, "go");
    wire.play(&[
        agent_start(),
        agent_end("error", Some("429 rate limit")),
        json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 1, "delayMs": 1000, "errorMessage": "429 rate limit"}),
    ]);
    wire.answer_late("get_state");
    assert_eq!(wire.answers(3), 0);
    wire.play(&[json!({"type": "auto_retry_end", "success": false, "attempt": 1, "finalError": "429 rate limit exceeded, try later"})]);
    assert_eq!(stop_of(wire.answer(3)), "failed(-32603): 429 rate limit exceeded, try later");
}

#[test]
fn a_prompt_that_pi_refuses_fails_the_turn_at_once_and_the_next_is_sent() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("prompt".into(), "Agent is already processing a prompt".into());
    wire.prompts(3, "go");
    assert_eq!(stop_of(wire.answer(3)), "failed(-32603): Agent is already processing a prompt");
    wire.pi.refuses.clear();
    wire.prompts(4, "again");
    assert_eq!(wire.commands_of("prompt").len(), 2, "the turn that failed is not left open");
    assert_eq!(wire.answers(4), 0);
}

#[test]
fn a_prompt_for_want_of_a_key_asks_for_the_sign_in() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("prompt".into(), "No API key found for anthropic. Use /login or set an API key.".into());
    wire.prompts(3, "go");
    let Some(Err(failure)) = wire.answer(3) else { panic!("the turn failed") };
    assert_eq!(failure.code, AUTH_REQUIRED);
    assert!(failure.data.is_some_and(|data| data["authMethods"][0]["id"] == "pi_terminal_login"));
}

#[test]
fn a_command_of_an_extension_that_pi_handles_ends_the_turn_at_once() {
    let mut wire = Wire::open();
    wire.pi.disposition = Some("handled");
    wire.prompts(3, "/stats");
    assert_eq!(stop_of(wire.answer(3)), "end_turn", "no run began, and there is none to wait for");
    assert!(wire.bridge.turn.is_none());
    wire.pi.disposition = Some("started");
    wire.prompts(4, "go");
    assert_eq!(wire.commands_of("prompt").len(), 2);
}

#[test]
fn a_prompt_that_pi_queues_or_does_not_describe_waits_for_the_run() {
    for disposition in [Some("queued"), Some("started"), None, Some("something new")] {
        let mut wire = Wire::open();
        wire.pi.disposition = disposition;
        wire.prompts(3, "go");
        assert_eq!(wire.answers(3), 0, "{disposition:?}");
        wire.play(&a_run_saying("done"));
        assert_eq!(stop_of(wire.answer(3)), "end_turn", "{disposition:?}");
    }
}

#[test]
fn compact_is_pis_compact_and_a_word_that_only_begins_like_it_is_a_prompt() {
    let mut wire = Wire::open();
    wire.prompts(3, "/compact keep the API notes");
    assert!(wire.commands_of("prompt").is_empty());
    let compacts = wire.commands_of("compact");
    assert_eq!(compacts.len(), 1);
    assert_eq!(compacts[0]["customInstructions"], "keep the API notes");
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
    let updates = wire.updates();
    let done = updates.iter().find(|update| update["sessionUpdate"] == "compaction_update").expect("the Thread is told");
    assert_eq!((done["status"].as_str(), done["tokensBefore"].as_u64(), done["summary"].as_str()), (Some("completed"), Some(61234), Some("Earlier work, in short.")));
    assert!(updates.iter().any(|update| update["sessionUpdate"] == "usage_update"), "the ring is asked for after it");

    wire.prompts(4, "/compact");
    assert!(wire.commands_of("compact")[1].get("customInstructions").is_none());
    wire.prompts(5, "/compacting the sources");
    assert_eq!(wire.commands_of("prompt").len(), 1);
    assert_eq!(wire.commands_of("prompt")[0]["message"], "/compacting the sources");
}

#[test]
fn a_compaction_that_pi_says_itself_is_told_once() {
    let mut wire = Wire::open();
    // A pi that says the start and the end of a manual compaction as it does the automatic one: the answer of `compact` does not say it a second time.
    wire.pi.ignores.insert("compact".into());
    wire.prompts(3, "/compact");
    wire.play(&[
        json!({"type": "compaction_start", "reason": "manual"}),
        json!({"type": "compaction_end", "reason": "manual", "result": {"summary": "short", "tokensBefore": 5}, "aborted": false, "willRetry": false}),
    ]);
    wire.answer_late("compact");
    let told = wire.updates().iter().filter(|update| update["sessionUpdate"] == "compaction_update" && update["status"] == "completed").count();
    assert_eq!(told, 1);
    assert_eq!(stop_of(wire.answer(3)), "end_turn");
}

#[test]
fn a_compaction_that_is_stopped_ends_as_a_stop() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("compact".into());
    wire.prompts(3, "/compact");
    wire.pi_says(json!({"type": "compaction_start", "reason": "manual"}));
    cancels(&mut wire, 4);
    assert_eq!(wire.commands_of("abort").len(), 1);
    assert_eq!(wire.commands_of("abort_compaction").len(), 1, "a compaction is ended by its own command");
    // pi answers the `compact` that was stopped with a failure.
    let id = wire.commands_of("compact")[0]["id"].clone();
    wire.pi_says(json!({"type": "response", "command": "compact", "success": false, "error": "Compaction cancelled", "id": id}));
    assert_eq!(stop_of(wire.answer(3)), "cancelled");
    assert_eq!(wire.answers(3), 1);
}

#[test]
fn send_now_goes_into_the_run_in_order_and_once() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    steers(&mut wire, 4, "also look at b.rs");
    steers(&mut wire, 5, "then c.rs");
    let sent: Vec<&str> = wire.wrote.iter().filter(|command| command["type"] == "steer").filter_map(|command| command["message"].as_str()).collect();
    assert_eq!(sent, ["also look at b.rs", "then c.rs"]);
    assert_eq!(wire.commands_of("prompt").len(), 1, "a message that is steered is never sent again as a prompt");
    for id in [4, 5] {
        assert_eq!(wire.answers(id), 1, "{id}");
        assert_eq!(wire.answer(id).and_then(Result::ok), Some(json!({"outcome": "injected"})), "{id}");
    }
}

#[test]
fn a_steered_message_carries_its_pictures() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.asks(4, STEER_METHOD, json!({"sessionId": "s", "prompt": [{"type": "text", "text": "this one"}, {"type": "image", "data": "BBBB", "mimeType": "image/png"}]}));
    let steer = wire.commands_of("steer").remove(0);
    assert_eq!(steer["message"], "this one");
    assert_eq!(steer["images"], json!([{"type": "image", "data": "BBBB", "mimeType": "image/png"}]));
}

#[test]
fn send_now_with_nothing_at_work_is_the_next_prompt_and_nothing_is_steered() {
    let mut wire = Wire::open();
    steers(&mut wire, 3, "nothing runs");
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({"outcome": "promptRequired"})));
    // A run that has settled is no run either.
    wire.prompts(4, "go");
    wire.play(&a_run_saying("hi"));
    steers(&mut wire, 5, "too late");
    assert_eq!(wire.answer(5).and_then(Result::ok), Some(json!({"outcome": "promptRequired"})));
    // Nor is one that is being stopped, and a message with nothing in it is none.
    wire.prompts(6, "again");
    wire.pi_says(agent_start());
    cancels(&mut wire, 7);
    steers(&mut wire, 8, "while it stops");
    assert_eq!(wire.answer(8).and_then(Result::ok), Some(json!({"outcome": "promptRequired"})));
    steers(&mut wire, 9, "   ");
    assert_eq!(wire.answer(9).and_then(Result::ok), Some(json!({"outcome": "promptRequired"})));
    assert!(wire.commands_of("steer").is_empty());
}

#[test]
fn a_steer_that_pi_refuses_is_refused_to_the_engine_in_pis_words() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.pi.refuses.insert("steer".into(), "Agent is not streaming".into());
    steers(&mut wire, 4, "late");
    assert_eq!(stop_of(wire.answer(4)), "failed(-32603): Agent is not streaming");
    assert_eq!(wire.answers(4), 1);
}

#[test]
fn a_stop_aborts_once_and_the_turn_is_cancelled_when_pi_ends_the_run() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.play(&[agent_start(), text_delta("working")]);
    cancels(&mut wire, 4);
    cancels(&mut wire, 5);
    wire.asks(6, "session/cancel", json!({"sessionId": "s"}));
    assert_eq!(wire.commands_of("abort").len(), 1, "a second Stop sends nothing");
    assert_eq!(wire.answers(3), 0, "the turn is answered when pi has ended the run, not when the Stop is pressed");
    wire.play(&[agent_end("aborted", None), agent_settled()]);
    assert_eq!(stop_of(wire.answer(3)), "cancelled");
    assert_eq!(wire.answers(3), 1);
    // The run is over, and a Stop now has nothing to stop.
    cancels(&mut wire, 7);
    assert_eq!(wire.commands_of("abort").len(), 1);
}

#[test]
fn a_stop_is_a_notice_as_well_as_a_request() {
    // The engine says `session/cancel` as a notice; a request is answered as well.
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    let line = json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": "s"}}).to_string();
    wire.engine_line(&line);
    wire.engine_line(&line);
    assert_eq!(wire.commands_of("abort").len(), 1);
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    assert_eq!(wire.answer(4).and_then(Result::ok), Some(json!({})));
}

#[test]
fn a_stop_of_a_run_that_had_already_ended_is_found_out_by_asking() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    // pi finished at the moment of the Stop and said nothing that the bridge read: its state says that it is idle.
    wire.pi.streaming = false;
    cancels(&mut wire, 4);
    assert_eq!(stop_of(wire.answer(3)), "cancelled", "the turn does not wait for a run that is not there");
    assert!(wire.bridge.turn.is_none());
}

#[test]
fn a_stop_that_pi_did_not_take_is_told_and_may_be_pressed_again() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.pi.refuses.insert("abort".into(), "nothing to abort".into());
    wire.take();
    cancels(&mut wire, 4);
    let updates = wire.updates();
    assert!(updates.iter().any(|update| update["sessionUpdate"] == "notice" && update["message"].as_str().is_some_and(|words| words.contains("nothing to abort"))), "{updates:?}");
    wire.pi.refuses.clear();
    cancels(&mut wire, 5);
    assert_eq!(wire.commands_of("abort").len(), 2);
}

#[test]
fn a_stop_after_a_steer_empties_pis_queue_first_and_says_what_pi_had_not_taken_in() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    steers(&mut wire, 4, "also look at b.rs");
    wire.take();
    // pi holds the steered line until the tool that is at work ends: the bridge does not wait for a list to say so, a steer that pi took in is a line in its queue.
    cancels(&mut wire, 5);
    let kinds = wire.kinds();
    let at = |kind: &str| kinds.iter().position(|found| found == kind).expect(kind);
    assert!(at("steer") < at("clear_queue") && at("clear_queue") < at("abort"), "{kinds:?}");
    let updates = wire.updates();
    assert!(
        updates.iter().any(|update| update["sessionUpdate"] == "notice" && update["message"].as_str().is_some_and(|words| words.contains("also look at b.rs") && words.contains("stopped"))),
        "the person is told which line never arrived, so that it can be said again: {updates:?}"
    );
    assert_eq!(wire.commands_of("clear_queue").len(), 1);
    wire.play(&[agent_end("aborted", None), agent_settled()]);
    assert_eq!(stop_of(wire.answer(3)), "cancelled");
    // A later Stop has nothing held to empty: the answer of `clear_queue` took the belief back.
    wire.prompts(6, "again");
    wire.pi_says(agent_start());
    cancels(&mut wire, 7);
    assert_eq!(wire.commands_of("clear_queue").len(), 1, "nothing was held the second time");
}

#[test]
fn a_stop_in_a_wait_for_a_retry_stops_the_wait_too() {
    let mut wire = Wire::open();
    // pi has not said that it settled, and its state would say that it is idle in the wait: the test holds its answer, as the wait does.
    wire.pi.ignores.insert("get_state".into());
    wire.prompts(3, "go");
    wire.play(&[agent_start(), agent_end("error", Some("429 rate limit")), json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 3, "delayMs": 2000, "errorMessage": "429 rate limit"})]);
    cancels(&mut wire, 4);
    assert_eq!((wire.commands_of("abort").len(), wire.commands_of("abort_retry").len()), (1, 1), "{:?}", wire.kinds());
    wire.play(&[json!({"type": "auto_retry_end", "success": false, "finalError": "Retry cancelled"}), agent_settled()]);
    assert_eq!(stop_of(wire.answer(3)), "cancelled", "a Stop is a stop, whatever the last call of the model said");
    assert_eq!(wire.answers(3), 1);
}

#[test]
fn a_stop_before_pi_begins_the_run_is_carried_out_when_it_does() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    // pi is still taking the prompt in: there is no run for the abort to reach, and the run would begin all the same.
    cancels(&mut wire, 4);
    assert_eq!(wire.commands_of("abort").len(), 1);
    assert_eq!(wire.answers(3), 0, "the turn waits for the run that is about to begin, and is not ended as if pi were idle");
    wire.pi_says(agent_start());
    assert_eq!(wire.commands_of("abort").len(), 2, "the abort is sent again once there is a run: {:?}", wire.kinds());
    wire.play(&[agent_end("aborted", None), agent_settled()]);
    assert_eq!(stop_of(wire.answer(3)), "cancelled");
    assert_eq!(wire.answers(3), 1);
    // And nothing is left over for the next turn.
    wire.prompts(5, "next");
    wire.pi_says(agent_start());
    assert_eq!(wire.commands_of("abort").len(), 2, "the next run is not aborted");
}

#[test]
fn a_stop_before_the_run_for_a_command_that_pi_handles_does_not_abort_a_later_run() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("prompt".into());
    wire.pi.disposition = Some("handled");
    wire.prompts(3, "/stats");
    cancels(&mut wire, 4);
    wire.answer_late("prompt");
    assert_eq!(stop_of(wire.answer(3)), "cancelled");
    wire.pi.disposition = Some("started");
    wire.prompts(5, "go");
    wire.pi_says(agent_start());
    assert_eq!(wire.commands_of("abort").len(), 1, "only the Stop that was pressed is carried out: {:?}", wire.kinds());
}

#[test]
fn a_stop_with_nothing_at_work_sends_nothing() {
    let mut wire = Wire::open();
    cancels(&mut wire, 3);
    wire.engine_line(&json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": "s"}}).to_string());
    assert!(wire.commands_of("abort").is_empty());
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({})));
}

// ---- the whole of it, with the engine of a Thread at the other end

#[test]
fn a_turn_through_the_engine_is_a_turn_of_the_thread() {
    let mut rig = Rig::new(Some("say hi"));
    rig.up();
    assert_eq!(rig.commands_of("prompt").len(), 1);
    rig.play(&[agent_start(), thinking_delta("let me think"), text_delta("Hel"), text_delta("lo"), agent_end("stop", None), agent_settled()]);
    let told = rig.talk.heard();
    let said: String = told.iter().filter_map(|event| if let chat::Event::Said { text, .. } = event { Some(text.as_str()) } else { None }).collect();
    assert_eq!(said, "Hello");
    assert_eq!(dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [How::Fine]);
    assert_eq!(rig.talk.told.last().and_then(|told| told.state), Some(AgentState::Done));
    // The next message begins the next turn, once.
    rig.talk.says(chat::Input::Say { text: "and again".into(), files: vec![] });
    rig.serve();
    assert_eq!(prompts_sent(&rig.talk), ["say hi", "and again"]);
    assert_eq!(rig.commands_of("prompt").len(), 2);
}

#[test]
fn send_now_through_the_engine_steers_and_the_waiting_message_goes_after() {
    let mut rig = Rig::new(Some("first"));
    rig.up();
    rig.talk.heard();
    rig.play(&[agent_start(), tool_start("t1", "read", json!({"path": "Cargo.lock"}))]);
    rig.talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    rig.talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    rig.serve();
    rig.talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    rig.serve();
    let steered: Vec<String> = rig.commands_of("steer").iter().map(|command| command["message"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(steered, ["also check Cargo.toml"], "{:?}", rig.kinds());
    assert!(rig.commands_of("abort").is_empty(), "the run is not ended by it");
    assert_eq!(rig.talk.engine.waiting(), ["later"]);
    // The run goes on and ends; the message that waited begins the next turn, and the one that was steered is not sent again.
    rig.play(&[tool_end("t1", "read", "done", false), text_delta("ok"), agent_end("stop", None), agent_settled()]);
    rig.serve();
    let messages: Vec<String> = rig.commands_of("prompt").iter().map(|command| command["message"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(messages, ["first", "later"]);
}

#[test]
fn send_now_while_a_command_runs_stops_the_run_and_the_message_goes_as_the_next_turn() {
    // pi delivers a steered message after the tool that is at work, so one that is a long command would hold the message for its whole time: the engine stops and sends, as it does for
    // an agent whose steer sits behind a command (`steer_moves_command_to_background` is no for this card).
    let mut rig = Rig::new(Some("first"));
    rig.up();
    rig.talk.heard();
    rig.play(&[agent_start(), tool_start("t1", "bash", json!({"command": "sleep 30"}))]);
    rig.talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    rig.serve();
    rig.talk.says(chat::Input::SendNow { at: 0, text: "also check Cargo.toml".into() });
    rig.serve();
    assert!(rig.commands_of("steer").is_empty(), "{:?}", rig.kinds());
    assert_eq!(rig.commands_of("abort").len(), 1);
    rig.play(&[tool_end("t1", "bash", "", true), agent_end("aborted", None), agent_settled()]);
    rig.serve();
    let messages: Vec<String> = rig.commands_of("prompt").iter().map(|command| command["message"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(messages, ["first", "also check Cargo.toml"], "the message begins the next turn, once");
}

#[test]
fn a_stop_through_the_engine_ends_the_run_and_leaves_the_thread_idle() {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.talk.heard();
    rig.play(&[agent_start(), text_delta("working")]);
    rig.talk.says(chat::Input::Cancel);
    rig.serve();
    rig.talk.says(chat::Input::Cancel);
    rig.serve();
    assert_eq!(rig.commands_of("abort").len(), 1, "a second Stop does nothing");
    rig.play(&[agent_end("aborted", None), agent_settled()]);
    let told = rig.talk.heard();
    assert_eq!(dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [How::Stopped]);
    assert_eq!(rig.talk.told.last().and_then(|told| told.state), Some(AgentState::Done));
    // It can be spoken to again, and the message is a prompt of its own.
    rig.talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    rig.serve();
    assert_eq!(rig.commands_of("prompt").len(), 2);
}

#[test]
fn the_end_of_the_turn_is_the_end_of_what_waited_for_an_answer() {
    // A dialog that pi asked and nobody answered is taken back when the run is over, so that no card is left that pi no longer waits for.
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.pi_says(json!({"type": "extension_ui_request", "id": "u1", "method": "confirm", "title": "Run it?", "message": "rm -rf build"}));
    let asked = wire.take();
    assert!(asked.iter().any(|message| matches!(message, Message::Request { method, .. } if method == "elicitation/create")));
    wire.play(&[agent_end("aborted", None), agent_settled()]);
    let after = wire.take();
    assert!(after.iter().any(|message| matches!(message, Message::Notice { method, .. } if method == "$/cancel_request")), "{after:?}");
}
