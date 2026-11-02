//! A message of the person shows once, however it gets into omp (`fix170_omp_plan_twin_bubble_pinned_card`, b620). On 2026-11-01 at 14:44 a Thread of omp over rpc
//! showed `что думаешь` twice, though omp got it once: the first bubble was put in as it was said (the Thread was idle, while omp was at work on a turn that the
//! Thread had not begun), the prompt reached omp as a follow-up that it held, and the list of what omp held (`queue_update`) was taken for a message that came from
//! elsewhere and was shown again, waiting at the end, and then as sent. What the engine itself began is no news when omp lists it, and what is said twice is still
//! two messages: these tests say both, for each way into a turn that is at work (`prompt` with a `streamingBehavior`, `follow_up`, `steer`) and for a session that
//! is loaded, whose replay is history and whose held messages are shown once.

use super::hostile::{omp_says, thread_of};
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

const WORDS: &str = "что думаешь";

/// A Thread of omp over rpc, up and idle, with a bridge that has heard nothing yet.
fn omp_idle() -> (Talk, OmpRpcBridge, chat::ChatLog) {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    talk.up();
    talk.heard();
    (talk, OmpRpcBridge::new(), chat::ChatLog::default())
}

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

fn say(talk: &mut Talk) {
    talk.says(chat::Input::Say { text: WORDS.into(), files: vec![] });
}

/// The bubbles of the words in the Thread, in order, each as whether it still waits for its turn.
fn bubbles(log: &chat::ChatLog) -> Vec<bool> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } if text == WORDS => Some(*queued),
            _ => None,
        })
        .collect()
}

#[test]
fn words_said_while_omp_is_at_work_on_a_turn_of_its_own_are_one_bubble_when_omp_lists_them_as_held() {
    let (mut talk, mut bridge, mut log) = omp_idle();
    // omp is at work on a turn that this Thread did not begin (a goal that goes on by itself, a compaction): the engine is idle and omp is streaming.
    omp_says(&mut talk, &mut bridge, r#"{"type":"agent_start"}"#);
    let from = talk.sent.len();
    say(&mut talk);
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "it is shown at once, as it is said: {:?}", log.items);
    // It reaches omp as a prompt that omp is to hold behind its turn.
    let asked = to_omp(&talk, &mut bridge, from);
    assert!(asked.iter().any(|command| command["type"] == "prompt" && command["message"] == WORDS && command["streamingBehavior"] == "followUp"), "{asked:?}");
    // omp says what it holds: the same words, which are no second message.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[WORDS]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "what omp holds for the Thread is the message that is shown: {:?}", log.items);
    // omp takes them up, and the turn that it was at work on ends.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    omp_says(&mut talk, &mut bridge, r#"{"type":"agent_end","messages":[]}"#);
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "{:?}", log.items);
}

#[test]
fn the_same_words_said_twice_are_two_bubbles_and_said_once_are_one() {
    let (mut talk, mut bridge, mut log) = omp_idle();
    omp_says(&mut talk, &mut bridge, r#"{"type":"agent_start"}"#);
    let from = talk.sent.len();
    // The first begins a turn that omp holds behind its own; the second finds that turn at work and waits for it, and omp is given it as a follow-up.
    say(&mut talk);
    say(&mut talk);
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false, true], "{:?}", log.items);
    to_omp(&talk, &mut bridge, from);
    omp_says(&mut talk, &mut bridge, &queue(&[], &[WORDS, WORDS]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false, true], "omp holds both: they are the two that were said, and no third: {:?}", log.items);
    // omp takes up the first, and then the second.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[WORDS]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false, true], "the second still waits: {:?}", log.items);
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false, false], "{:?}", log.items);
}

#[test]
fn a_message_said_in_a_turn_of_the_thread_is_one_bubble_that_waits_and_then_stands() {
    let (mut talk, mut bridge, mut log) = omp_at_work();
    let from = talk.sent.len();
    say(&mut talk);
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [true], "{:?}", log.items);
    let asked = to_omp(&talk, &mut bridge, from);
    assert!(asked.iter().any(|command| command["type"] == "follow_up" && command["message"] == WORDS), "{asked:?}");
    omp_says(&mut talk, &mut bridge, &queue(&[], &[WORDS]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [true], "omp holding it changes nothing: {:?}", log.items);
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "omp took it up: it stands, once: {:?}", log.items);
}

#[test]
fn a_message_that_is_steered_into_the_turn_is_one_bubble() {
    let (mut talk, mut bridge, mut log) = omp_at_work();
    say(&mut talk);
    let from = talk.sent.len();
    talk.says(chat::Input::SendNow { at: 0, text: WORDS.into() });
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "it was moved into the turn that is at work: {:?}", log.items);
    let asked = to_omp(&talk, &mut bridge, from);
    assert!(asked.iter().any(|command| command["type"] == "promote_queued_message"), "{asked:?}");
    omp_says(&mut talk, &mut bridge, &queue(&[WORDS], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "omp holds it as a steer: {:?}", log.items);
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false], "{:?}", log.items);
}

#[test]
fn a_session_that_is_loaded_shows_each_message_it_had_and_what_omp_holds_for_it_once() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), omp_rpc: true, ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    // The history says the same words twice in a row: they are two messages of the person.
    for n in 0..2 {
        in_session(&mut talk, "sess-9", user_said(&format!("m{n}"), WORDS));
        in_session(&mut talk, "sess-9", said(&format!("answer {n}")));
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let mut log = chat::ChatLog::default();
    thread_of(&mut talk, &mut log);
    assert_eq!(bubbles(&log), [false, false], "a replay is history, each of its messages once: {:?}", log.items);
    // omp holds a message of the old session that this Thread never said: it is news, once, and again it is the same one.
    let held = json!({"sessionUpdate": "queue_update", "steering": [], "followUp": ["held from before"]});
    in_session(&mut talk, "sess-9", held.clone());
    in_session(&mut talk, "sess-9", held);
    thread_of(&mut talk, &mut log);
    let waiting = log.items.iter().filter(|item| matches!(item, chat::Item::User { text, queued: true, .. } if text == "held from before")).count();
    assert_eq!(waiting, 1, "{:?}", log.items);
    assert_eq!(bubbles(&log), [false, false], "{:?}", log.items);
}
