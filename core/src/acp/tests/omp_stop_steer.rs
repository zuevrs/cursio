//! A Stop of a turn of omp over rpc, and the words that Send now moved into that turn. omp's `abort` leaves a steer in its queue, and what is left there can begin a run of its own
//! once the stopped one has settled: the words that the Stop was to stop would be sent after it. The Stop takes the steers that omp still holds out of its queue before it aborts and
//! gives them back to the field with the messages that waited; a steer that omp took into the turn is part of the turn and stays. Stand-in frames only: the engine and the bridge run
//! in one process and no omp is started.

use super::hostile::{omp_says, thread_of};
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

const WORDS: &str = "read the file instead";
const LATER: &str = "then run the tests";

/// A Thread of omp over rpc whose first turn (`go`) is at work.
fn omp_at_work() -> (Talk, OmpRpcBridge, chat::ChatLog) {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    let mut bridge = OmpRpcBridge::new();
    talk.up();
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    bridge.from_engine(&talk.sent.last().unwrap().to_string());
    talk.heard();
    (talk, bridge, chat::ChatLog::default())
}

/// What the engine sent after `from` lines, as omp is given it: each line that the bridge makes of it, as JSON.
fn to_omp(talk: &Talk, bridge: &mut OmpRpcBridge, from: usize) -> Vec<Value> {
    talk.sent[from..]
        .iter()
        .flat_map(|line| bridge.from_engine(&line.to_string()).0)
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect()
}

/// The frame with which omp says what it holds behind the turn that runs.
fn queue(steering: &[&str], follow_up: &[&str]) -> String {
    json!({"type": "queue_update", "steering": steering, "followUp": follow_up}).to_string()
}

fn say(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: vec![] });
}

/// omp is at work on `go`; the person said each of `words` and moved the first into the turn with Send now; omp lists what it holds.
fn steered(words: &[&str], steering: &[&str], follow_up: &[&str]) -> (Talk, OmpRpcBridge, chat::ChatLog) {
    let (mut talk, mut bridge, mut log) = omp_at_work();
    let from = talk.sent.len();
    for text in words {
        say(&mut talk, text);
    }
    talk.says(chat::Input::SendNow { at: 0, text: words[0].into() });
    to_omp(&talk, &mut bridge, from);
    omp_says(&mut talk, &mut bridge, &queue(steering, follow_up));
    thread_of(&mut talk, &mut log);
    (talk, bridge, log)
}

/// The words that a Stop gave back to the field, in the order they were given.
fn given_back(log: &chat::ChatLog) -> Vec<String> {
    log.dropped_queue.iter().flat_map(|(_, held)| held.iter().map(|message| message.text.clone())).collect()
}

/// Where each command of a type stands among the ones that omp was given.
fn places(asked: &[Value], kind: &str) -> Vec<usize> {
    asked.iter().enumerate().filter(|(_, command)| command["type"] == kind).map(|(at, _)| at).collect()
}

#[test]
fn a_stop_takes_the_words_that_send_now_moved_into_the_turn_out_of_omps_queue_before_it_aborts() {
    let (mut talk, mut bridge, mut log) = steered(&[WORDS], &[WORDS], &[]);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    thread_of(&mut talk, &mut log);
    // The engine asks for the steer to be taken out first and for the turn to be stopped after it.
    let methods: Vec<&str> = talk.sent[from..].iter().filter_map(|line| line["method"].as_str()).collect();
    let taken = methods.iter().position(|method| *method == "omp/remove_queued_message");
    let stopped = methods.iter().position(|method| *method == "session/cancel");
    assert!(taken.is_some() && stopped.is_some() && taken < stopped, "{methods:?}");
    // omp is told to drop the words from its steering queue, and only then to abort.
    let asked = to_omp(&talk, &mut bridge, from);
    let removal = asked.iter().position(|command| command["type"] == "remove_queued_message" && command["queue"] == "steering" && command["message"] == WORDS);
    let abort = places(&asked, "abort").first().copied();
    assert!(removal.is_some() && abort.is_some() && removal < abort, "{asked:?}");
    assert_eq!(given_back(&log), [WORDS], "the words are back in the field, once: {:?}", log.dropped_queue);
}

#[test]
fn a_steer_that_omp_took_into_the_turn_is_part_of_it_and_a_stop_leaves_it_there() {
    let (mut talk, mut bridge, mut log) = steered(&[WORDS], &[WORDS], &[]);
    // omp took the steer in: it no longer lists it.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    thread_of(&mut talk, &mut log);
    let asked = to_omp(&talk, &mut bridge, from);
    assert!(places(&asked, "remove_queued_message").is_empty(), "nothing is taken out of a queue that holds nothing: {asked:?}");
    assert!(!places(&asked, "abort").is_empty(), "{asked:?}");
    assert!(given_back(&log).is_empty(), "words that are in the turn are not put in the field again: {:?}", log.dropped_queue);
}

#[test]
fn a_stop_gives_back_the_steer_and_the_message_that_waited_each_once_and_takes_both_out_of_omp_before_it_aborts() {
    let (mut talk, mut bridge, mut log) = steered(&[WORDS, LATER], &[WORDS], &[LATER]);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    thread_of(&mut talk, &mut log);
    let asked = to_omp(&talk, &mut bridge, from);
    let removed = |words: &str, which: &str| asked.iter().position(|command| command["type"] == "remove_queued_message" && command["message"] == words && command["queue"] == which);
    let (steer, waiting) = (removed(WORDS, "steering"), removed(LATER, "followUp"));
    let abort = places(&asked, "abort").first().copied();
    assert!(steer.is_some() && waiting.is_some() && abort.is_some(), "{asked:?}");
    let last = places(&asked, "remove_queued_message").last().copied();
    assert!(last < abort, "every removal comes before the abort: {asked:?}");
    assert_eq!(given_back(&log), [WORDS, LATER], "the steer, which was first, and then what waited: {:?}", log.dropped_queue);
}
