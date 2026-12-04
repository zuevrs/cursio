//! omp's word on whether its session is settled (b4798). omp's own protocol says it in two frames of a prompt: `agent_end` says that the run YIELDED (`yielded`, and
//! `isTerminal` for a session that omits it) and, for an end that is not a yield, whether the only thing that could resume the agent is the result of a background job
//! (`awaitingAsyncWork`); `prompt_result` says whether the session is SETTLED (`sessionSettled`: nothing live, queued or running in the background that could wake it),
//! and a session that is not settled sends the frame `session_settled` once that is over (omp's `rpc-types.ts`). The bridge answered the prompt at `agent_end` and dropped the
//! flag, so a turn that ended with a job of omp's still running was told to the window as an end like any other. It now holds the answer of a yielded end for the frame or two
//! that follow and says the flag to the engine ahead of it (the update `omp_settle`); the engine tells the Done with one thing that could wake the session, and tells the Done
//! again, plain, when omp says the session is quiet. The bridge is fed frames by hand and by the recorded wire (`omp-18.13.3-rpc-pong`); no agent runs.

use super::async_tasks::{begin, end, quiet_thread};
use super::cassette::Cassette;
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

const WIRE: &str = "omp-18.13.3-rpc-pong";
const SESSION_SETTLED: &str = r#"{"type":"session_settled"}"#;
const NOTHING: [&str; 0] = [];

/// The bridge as `cursio acp` runs it, asked for a prompt (the request has the id 4) in the session `s1`.
fn asked() -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "s1".to_string();
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 4, "method": "session/prompt", "params": {"sessionId": "s1", "prompt": [{"type": "text", "text": "hello"}]}}).to_string());
    bridge
}

/// What the bridge says to the engine of the end of the prompt and of omp's word on the session, as words: `answer:end_turn` is the response of the prompt
/// (`answer:cancelled` for an abort), `failure:...` its failure, `settled=false` and `settled=true` the update `omp_settle`. Every other message is left out.
fn told_to_engine(messages: &[Message]) -> Vec<String> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Response { id, result: Ok(result) } => {
                assert_eq!(*id, json!(4), "the answer is to the request of the prompt");
                Some(format!("answer:{}", result["stopReason"].as_str().unwrap_or("?")))
            }
            Message::Response { result: Err(failure), .. } => Some(format!("failure:{}", failure.message)),
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "omp_settle" => Some(format!("settled={}", params["update"]["settled"])),
            _ => None,
        })
        .collect()
}

/// Gives a frame to the bridge, and says what it told the engine (`told_to_engine`).
fn feed(bridge: &mut OmpRpcBridge, frame: &str) -> Vec<String> {
    told_to_engine(&bridge.from_rpc(frame).1)
}

/// The frame `agent_end` of a run whose last message is a plain answer, with `extra` keys beside the messages (the text between the braces of an object).
fn agent_end(extra: &str) -> String {
    let comma = if extra.is_empty() { "" } else { "," };
    format!(r#"{{"type":"agent_end","messages":[{{"role":"assistant","stopReason":"stop"}}]{comma}{extra}}}"#)
}

/// The frame `prompt_result` of a prompt that completed, with `settled` said as the text of a JSON value (`true`, `false`), or left out where it is empty.
fn prompt_result(settled: &str) -> String {
    let flag = if settled.is_empty() { String::new() } else { format!(r#","sessionSettled":{settled}"#) };
    format!(r#"{{"type":"prompt_result","id":"rpc_7","agentInvoked":true,"status":"completed"{flag}}}"#)
}

/// A frame of the recorded wire by its kind: the first that the agent says, whose `type` is `kind`.
fn recorded(wire: &Cassette, kind: &str) -> String {
    let start = format!(r#"{{"type":"{kind}""#);
    wire.lines.iter().find(|line| line.d == '<' && line.text.starts_with(&start)).unwrap_or_else(|| panic!("the wire has a frame of the kind {kind}")).text.clone()
}

// ---- the bridge ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_recorded_end_of_a_yielded_run_waits_for_prompt_result_and_is_answered_there_once() {
    let wire = Cassette::load(WIRE);
    let (ended, result, settled) = (recorded(&wire, "agent_end"), recorded(&wire, "prompt_result"), recorded(&wire, "session_settled"));
    // What omp 18.13.3 says: the end has `isTerminal` and `yielded`, both true, and the prompt's result says that the session is settled.
    assert!(ended.contains(r#""isTerminal":true,"yielded":true"#) && result.contains(r#""sessionSettled":true"#), "{ended} {result}");
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &ended), NOTHING, "the answer waits for the word that follows the end");
    assert_eq!(feed(&mut bridge, &result), ["answer:end_turn"], "it is given with the word");
    assert_eq!(feed(&mut bridge, &settled), NOTHING, "a settled session has nothing left to say, and the prompt was answered once");
}

#[test]
fn a_session_that_is_not_settled_is_told_ahead_of_the_answer_and_told_again_when_it_is_quiet() {
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &agent_end(r#""isTerminal":true"#)), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("false")), ["settled=false", "answer:end_turn"], "the engine hears that something could wake the session before the turn ends");
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), ["settled=true"], "and that the session is quiet when omp says so");
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), NOTHING, "once");
}

#[test]
fn a_prompt_result_that_says_not_settled_with_no_end_before_it_is_told_ahead_of_the_answer_too() {
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &prompt_result("false")), ["settled=false", "answer:end_turn"]);
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), ["settled=true"]);
}

#[test]
fn an_end_that_omp_does_not_call_a_yield_is_answered_at_once_as_it_always_was() {
    // Mended to the new fact (omp 19.4.3's pause, below): an end that says BOTH flags false is held open until the run ends, so a lone flag is the cell that stays: it says too little to be called a pause.
    for (extra, why) in [
        ("", "omp says nothing of the run"),
        (r#""isTerminal":false"#, "omp says the run is not over and says nothing of a yield"),
        (r#""yielded":false"#, "omp says that it did not yield and says nothing of the run"),
        (r#""yielded":false,"isTerminal":true"#, "`yielded` is asked first"),
        (r#""yielded":"yes","isTerminal":1"#, "words of another type are no word"),
        (r#""isTerminal":"true""#, "a text is no word"),
        (r#""yielded":null"#, "null is no word"),
    ] {
        let mut bridge = asked();
        assert_eq!(feed(&mut bridge, &agent_end(extra)), ["answer:end_turn"], "{why}: {extra}");
        assert_eq!(feed(&mut bridge, &prompt_result("true")), NOTHING, "{why}: the prompt was answered once");
    }
}

#[test]
fn a_run_that_says_it_yielded_waits_whether_it_says_yielded_or_only_is_terminal() {
    for extra in [r#""yielded":true"#, r#""isTerminal":true"#, r#""yielded":true,"isTerminal":false"#, r#""yielded":true,"isTerminal":true,"awaitingAsyncWork":false"#] {
        let mut bridge = asked();
        assert_eq!(feed(&mut bridge, &agent_end(extra)), NOTHING, "{extra}");
        assert_eq!(feed(&mut bridge, &prompt_result("true")), ["answer:end_turn"], "{extra}");
    }
}

#[test]
fn an_end_that_only_a_background_job_could_resume_is_the_first_word_that_something_could_wake_the_session() {
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &agent_end(r#""isTerminal":false,"awaitingAsyncWork":true"#)), ["settled=false", "answer:end_turn"]);
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), ["settled=true"]);
    // A word of another type says nothing, and the end is still the end.
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &agent_end(r#""isTerminal":false,"awaitingAsyncWork":"soon""#)), ["answer:end_turn"]);
}

#[test]
fn a_held_answer_is_let_go_by_the_next_frame_that_is_not_omps_word_on_the_session() {
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &agent_end(r#""isTerminal":true"#)), NOTHING);
    assert_eq!(feed(&mut bridge, r#"{"type":"turn_start"}"#), ["answer:end_turn"], "omp went on: the wait is over");
    assert_eq!(feed(&mut bridge, &prompt_result("false")), NOTHING, "the words that come late find nothing to answer");
    // A frame that is omp's word on the session is not one that lets go of it: the answer comes with the word, and once.
    let mut bridge = asked();
    feed(&mut bridge, &agent_end(r#""isTerminal":true"#));
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), ["answer:end_turn"], "the frame that says it is quiet answers too");
}

#[test]
fn a_held_answer_is_let_go_by_a_second_answer_of_omp_to_what_the_bridge_asked() {
    let wire = Cassette::load(WIRE);
    let mut bridge = asked();
    let (to_omp, _) = bridge.from_rpc(&agent_end(r#""isTerminal":true"#));
    let asked_for_stats: Value = to_omp.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|line| line["type"] == "get_session_stats").expect("the bridge asks for the stats at the end");
    let recorded_answer = wire.lines.iter().find(|line| line.d == '<' && line.text.contains(r#""type":"response""#) && line.text.contains(r#""command":"get_session_stats""#)).expect("the wire has an answer to the stats");
    let mut answer: Value = serde_json::from_str(&recorded_answer.text).expect("a recorded answer");
    answer["id"] = asked_for_stats["id"].clone();
    let answer = answer.to_string();
    assert_eq!(feed(&mut bridge, &answer), NOTHING, "one answer is not the end of the wait: omp's word on the session is still to come");
    assert_eq!(feed(&mut bridge, &answer), ["answer:end_turn"], "two are: an omp that never says it is not waited for");
}

#[test]
fn a_held_end_that_failed_or_was_aborted_is_answered_as_it_would_have_been() {
    let mut bridge = asked();
    let failed = r#"{"type":"agent_end","isTerminal":true,"messages":[{"role":"assistant","stopReason":"error","errorMessage":"boom","errorStatus":500}]}"#;
    assert_eq!(feed(&mut bridge, failed), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["failure:boom"]);
    let mut bridge = asked();
    let aborted = r#"{"type":"agent_end","isTerminal":true,"messages":[{"role":"assistant","stopReason":"aborted"}]}"#;
    assert_eq!(feed(&mut bridge, aborted), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["answer:cancelled"]);
}

#[test]
fn omps_words_on_a_session_where_no_prompt_was_asked_tell_the_engine_nothing() {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "s1".to_string();
    assert_eq!(feed(&mut bridge, &agent_end(r#""isTerminal":true"#)), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("false")), NOTHING);
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), NOTHING);
    // Nor does a flood of them keep anything: a prompt that is asked after is answered at its own end.
    for _ in 0..1_000 {
        feed(&mut bridge, &agent_end(r#""isTerminal":true"#));
        feed(&mut bridge, &prompt_result("false"));
    }
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 4, "method": "session/prompt", "params": {"sessionId": "s1", "prompt": [{"type": "text", "text": "again"}]}}).to_string());
    assert_eq!(feed(&mut bridge, &agent_end("")), ["answer:end_turn"]);
}

// ---- a pause that the session goes on from by itself -------------------------------------------------------------------------------------

const AGENT_START: &str = r#"{"type":"agent_start"}"#;

/// The end that omp 19.4.3 writes when the model's loop stopped and the session goes on by itself: as the real wire has it (two todos open, the model answered with text only, a
/// reminder follows), `isTerminal` and `yielded` both false.
fn pause() -> String {
    agent_end(r#""isTerminal":false,"yielded":false"#)
}

/// The end that closes the run: it yields, and `prompt_result` follows it.
fn run_ends() -> String {
    agent_end(r#""isTerminal":true,"yielded":true"#)
}

/// What the person's Stop says to the bridge.
fn stop(bridge: &mut OmpRpcBridge) {
    bridge.from_engine(&json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": "s1"}}).to_string());
}

#[test]
fn a_pause_that_the_session_goes_on_from_by_itself_does_not_answer_the_prompt_and_the_end_that_yields_does() {
    // The order of the real wire of omp 19.4.3 with a todo reminder: agent_start, the loop, agent_end {isTerminal:false, yielded:false}, agent_start, the loop, agent_end
    // {isTerminal:true, yielded:true}, prompt_result {completed, sessionSettled:true}, session_settled. The first end is no end of the turn: the run goes on by itself.
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, AGENT_START), NOTHING);
    assert_eq!(feed(&mut bridge, &pause()), NOTHING, "the turn is not over");
    assert_eq!(feed(&mut bridge, AGENT_START), NOTHING);
    assert_eq!(feed(&mut bridge, &run_ends()), NOTHING, "the end that yields waits for omp's word on the session, as every one does");
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["answer:end_turn"], "the prompt is answered once, when the run ends");
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), NOTHING);
}

#[test]
fn a_run_that_pauses_again_and_again_is_answered_once_when_it_ends() {
    let mut bridge = asked();
    for _ in 0..3 {
        assert_eq!(feed(&mut bridge, AGENT_START), NOTHING);
        assert_eq!(feed(&mut bridge, &pause()), NOTHING);
    }
    assert_eq!(feed(&mut bridge, AGENT_START), NOTHING);
    assert_eq!(feed(&mut bridge, &run_ends()), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["answer:end_turn"]);
}

#[test]
fn a_pause_that_no_end_follows_is_answered_by_the_prompt_result_and_by_the_word_that_the_session_is_quiet() {
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &pause()), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["answer:end_turn"], "omp's own word that the prompt is over answers it");
    // And what omp says of a session that is not settled is told ahead of the answer, as for any prompt.
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &pause()), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("false")), ["settled=false", "answer:end_turn"]);
    // An omp whose `prompt_result` never comes is answered by the frame that says the session is quiet.
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, &pause()), NOTHING);
    assert_eq!(feed(&mut bridge, SESSION_SETTLED), ["answer:end_turn"]);
}

#[test]
fn a_loop_that_failed_and_that_omp_goes_on_from_is_not_the_failure_of_the_turn_and_the_end_of_the_run_decides() {
    let failed_pause = r#"{"type":"agent_end","isTerminal":false,"yielded":false,"messages":[{"role":"assistant","stopReason":"error","errorMessage":"overloaded","errorStatus":503}]}"#;
    let mut bridge = asked();
    assert_eq!(feed(&mut bridge, failed_pause), NOTHING, "omp tries again: the turn is not over");
    assert_eq!(feed(&mut bridge, AGENT_START), NOTHING);
    assert_eq!(feed(&mut bridge, &run_ends()), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["answer:end_turn"], "the second try went well, and the turn with it");
    // A run that ends in a failure of its own is the turn's failure, in its words and not in those of the pause.
    let mut bridge = asked();
    feed(&mut bridge, failed_pause);
    let failed_end = r#"{"type":"agent_end","isTerminal":true,"yielded":true,"messages":[{"role":"assistant","stopReason":"error","errorMessage":"boom","errorStatus":500}]}"#;
    assert_eq!(feed(&mut bridge, failed_end), NOTHING);
    assert_eq!(feed(&mut bridge, &prompt_result("true")), ["failure:boom"]);
}

#[test]
fn a_turn_that_the_person_stopped_is_answered_at_its_end_whatever_omp_calls_that_end() {
    let aborted_pause = r#"{"type":"agent_end","isTerminal":false,"yielded":false,"messages":[{"role":"assistant","stopReason":"aborted"}]}"#;
    let mut bridge = asked();
    stop(&mut bridge);
    assert_eq!(feed(&mut bridge, aborted_pause), ["answer:cancelled"], "Stop ends the turn, and nothing waits for a continuation that was stopped");
    // A Stop that was said before the next prompt is spent by it: a pause in that turn is a pause.
    let mut bridge = asked();
    stop(&mut bridge);
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 4, "method": "session/prompt", "params": {"sessionId": "s1", "prompt": [{"type": "text", "text": "again"}]}}).to_string());
    assert_eq!(feed(&mut bridge, &pause()), NOTHING);
    // And the run's next frame of `agent_start` spends it too.
    let mut bridge = asked();
    stop(&mut bridge);
    assert_eq!(feed(&mut bridge, AGENT_START), NOTHING);
    assert_eq!(feed(&mut bridge, &pause()), NOTHING);
}

// ---- the engine ---------------------------------------------------------------------------------------------------------------------------

fn settle(settled: bool) -> Value {
    json!({"sessionUpdate": "omp_settle", "settled": settled})
}

/// The Dones that the window's server was told, each as how many things could wake the session (none for a plain Done).
fn dones(told: &[Told]) -> Vec<Option<u32>> {
    told.iter().filter(|told| told.state == Some(AgentState::Done)).map(|told| told.background).collect()
}

/// A Thread with one turn behind it, and nothing of it told again.
fn quiet() -> Talk {
    let mut talk = quiet_thread();
    talk.told.clear();
    talk
}

#[test]
fn a_turn_that_ends_with_the_session_not_settled_is_told_done_for_now_and_done_when_omp_says_it_is_quiet() {
    let mut talk = quiet();
    begin(&mut talk, "run the build in the background");
    talk.update(settle(false));
    end(&mut talk);
    assert_eq!(dones(&talk.told), [Some(1)], "something could wake the session: the Done is done for now");
    talk.update(settle(true));
    assert_eq!(dones(&talk.told), [Some(1), None], "nothing can: the Done that it is, told again");
    let both: Vec<&Told> = talk.told.iter().filter(|told| told.state == Some(AgentState::Done)).collect();
    assert_eq!(both[0].message, both[1].message, "with the answer that the turn gave");
    talk.update(settle(true));
    assert_eq!(dones(&talk.told), [Some(1), None], "said again, it says nothing again");
}

#[test]
fn a_settled_word_that_follows_no_unsettled_one_tells_nothing() {
    let mut talk = quiet();
    begin(&mut talk, "run it");
    end(&mut talk);
    assert_eq!(dones(&talk.told), [None]);
    talk.update(settle(true));
    assert_eq!(dones(&talk.told), [None], "the Done was plain, and is not told twice");
}

#[test]
fn a_new_turn_forgets_what_was_said_of_the_session_before_it_began() {
    let mut talk = quiet();
    begin(&mut talk, "one");
    talk.update(settle(false));
    end(&mut talk);
    begin(&mut talk, "two");
    end(&mut talk);
    assert_eq!(dones(&talk.told), [Some(1), None], "omp says it again at the end of a turn if it is still so, and it did not");
    talk.update(settle(true));
    assert_eq!(dones(&talk.told), [Some(1), None], "what was said before the second turn is spent");
    // A word of not settled that comes between two turns changes nothing of the next.
    talk.update(settle(false));
    begin(&mut talk, "three");
    end(&mut talk);
    assert_eq!(dones(&talk.told), [Some(1), None, None]);
}

#[test]
fn a_settled_word_in_the_middle_of_a_turn_ends_the_wait_and_the_turn_ends_plain() {
    let mut talk = quiet();
    begin(&mut talk, "run it");
    talk.update(settle(false));
    talk.update(settle(true));
    end(&mut talk);
    assert_eq!(dones(&talk.told), [None]);
    // Nor is a Done told by a word that comes while another turn is at work.
    let mut talk = quiet();
    begin(&mut talk, "one");
    talk.update(settle(false));
    end(&mut talk);
    begin(&mut talk, "two");
    talk.update(settle(true));
    assert_eq!(dones(&talk.told), [Some(1)], "the second turn is at work: the Done is told when it ends, not now");
}

#[test]
fn an_update_of_omp_settle_that_says_nothing_clear_means_settled_and_harms_nothing() {
    let mut talk = quiet();
    begin(&mut talk, "run it");
    for update in [json!({"sessionUpdate": "omp_settle"}), json!({"sessionUpdate": "omp_settle", "settled": "no"}), json!({"sessionUpdate": "omp_settle", "settled": null}), json!({"sessionUpdate": "omp_settle", "settled": 0})] {
        talk.update(update);
    }
    end(&mut talk);
    assert_eq!(dones(&talk.told), [None]);
    talk.update(json!({"sessionUpdate": "omp_settle"}));
    assert_eq!(dones(&talk.told), [None]);
}

#[test]
fn a_turn_that_failed_is_not_told_done_when_omp_says_the_session_is_quiet() {
    let mut talk = quiet();
    begin(&mut talk, "run it");
    talk.update(settle(false));
    let id = talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "boom"}}));
    talk.update(settle(true));
    assert_eq!(dones(&talk.told), Vec::<Option<u32>>::new(), "{:?}", talk.told);
}

// ---- the recorded wire --------------------------------------------------------------------------------------------------------------------

/// What the window's server was told of the turn of a wire, in order.
fn told_of(wire: &Cassette) -> Vec<Told> {
    let mut talk = wire.talk();
    wire.play(&mut talk);
    talk.told
}

#[test]
fn the_recorded_turn_of_omp_ends_settled_and_is_one_plain_done() {
    assert_eq!(dones(&told_of(&Cassette::load(WIRE))), [None]);
}

#[test]
fn the_recorded_turn_with_omps_word_changed_to_not_settled_is_done_for_now_and_then_done() {
    let wire = Cassette::load(WIRE).changed(r#""sessionSettled":true"#, r#""sessionSettled":false"#);
    assert_eq!(dones(&told_of(&wire)), [Some(1), None], "the frame `session_settled` that the wire has after the end is the word that it is quiet");
}

#[test]
fn the_recorded_turn_stays_done_for_now_where_the_frame_that_says_it_is_quiet_never_comes() {
    let mut wire = Cassette::load(WIRE).changed(r#""sessionSettled":true"#, r#""sessionSettled":false"#);
    wire.lines.retain(|line| line.text != SESSION_SETTLED);
    assert_eq!(dones(&told_of(&wire)), [Some(1)]);
}
