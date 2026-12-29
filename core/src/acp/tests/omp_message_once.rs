//! A message of the person shows once, however it gets into omp (`fix170_omp_plan_twin_bubble_pinned_card`, b620). On 2026-11-01 at 14:44 a Thread of omp over rpc
//! showed `что думаешь` twice, though omp got it once: the first bubble was put in as it was said (the Thread was idle, while omp was at work on a turn that the
//! Thread had not begun), the prompt reached omp as a follow-up that it held, and the list of what omp held (`queue_update`) was taken for a message that came from
//! elsewhere and was shown again, waiting at the end, and then as sent. What the engine itself began is no news when omp lists it, and what is said twice is still
//! two messages: these tests say both, for each way into a turn that is at work (`prompt` with a `streamingBehavior`, `follow_up`, `steer`) and for a session that
//! is loaded, whose replay is history and whose held messages are shown once. A message that waits here for a turn of its own (held while omp compacts, or brought back from the
//! file) was never given to omp: what omp lists, a list of none included, takes none of it, and it goes once when its turn comes.

use super::hostile::{ends_turn, omp_says, thread_of};
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::testkit::scratch::Scratch;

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

/// What the compaction of omp's own says of itself: it began (`in_progress`) or is over.
fn omp_compacts(status: &str) -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": "c1", "status": status})
}

/// The rows of the person's words in the Thread, in order: the words, and `(waits)` after the rows that still wait for their turn.
fn rows(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } => Some(if *queued { format!("{text} (waits)") } else { text.clone() }),
            _ => None,
        })
        .collect()
}

/// Two messages wait here while omp compacts by itself: omp has no copy of either. The person presses Send now on the first, and a third is said while its turn goes on, so that omp is given that one
/// (`follow_up`) and lists it. None of what omp lists, nor a list of none, is a word on the message that waits here for the turn after the first: it stays, in the queue and in its row, and goes once when the
/// turn ends. What omp took up is told as begun where it stood, and the row that begins is that one.
#[test]
fn a_message_that_waits_here_for_a_turn_of_its_own_is_none_of_omps_queue_and_no_list_of_omp_takes_it_away() {
    let state = Scratch::new("omp-own-queue");
    let (mut talk, mut bridge, mut log) = omp_idle();
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.update(omp_compacts("in_progress"));
    for words in ["one", "two"] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(rows(&log), ["one (waits)", "two (waits)"], "{:?}", log.items);
    assert!(prompts_sent(&talk).is_empty(), "nothing goes while omp compacts: {:?}", talk.sent_methods());
    // The person's word: the first goes, once, and the second waits for the turn after it.
    talk.says(chat::Input::SendNow { at: 0, text: "one".into() });
    thread_of(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["one"], "{:?}", talk.sent_methods());
    assert_eq!(rows(&log), ["one", "two (waits)"], "{:?}", log.items);
    // omp lists nothing behind its turn: the second was never in its queue, so it is not what omp says it took up.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(talk.engine.queued_words(), ["two"], "a list of none takes away only what omp was given");
    assert_eq!(rows(&log), ["one", "two (waits)"], "and the row waits still: {:?}", log.items);
    // A third message said while the turn goes on is given to omp once, and stands behind the second.
    let from = talk.sent.len();
    talk.says(chat::Input::Say { text: "fresh".into(), files: vec![] });
    let asked = to_omp(&talk, &mut bridge, from);
    let given = asked.iter().filter(|command| command["type"] == "follow_up" && command["message"] == "fresh").count();
    assert_eq!(given, 1, "{asked:?}");
    omp_says(&mut talk, &mut bridge, &queue(&[], &["fresh"]));
    thread_of(&mut talk, &mut log);
    assert_eq!(talk.engine.queued_words(), ["two", "fresh"], "omp holds one of the two, and the second is the Thread's own");
    assert_eq!(rows(&log), ["one", "two (waits)", "fresh (waits)"], "{:?}", log.items);
    // omp takes the third up: it is told as begun in the place where it stood, and the second is the one that waits.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(talk.engine.queued_words(), ["two"], "only what omp took up leaves the queue");
    assert_eq!(rows(&log), ["one", "fresh", "two (waits)"], "the row that begins is the one that omp took up: {:?}", log.items);
    // The turn ends: the second goes, once, and the one that omp took up is not sent by this Thread.
    let turn = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64()).expect("the turn that is at work");
    ends_turn(&mut talk, turn);
    thread_of(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["one", "two"], "{:?}", talk.sent_methods());
    assert_eq!(rows(&log), ["one", "fresh", "two"], "{:?}", log.items);
    assert!(talk.engine.queued_words().is_empty());
}

/// The report that the end of a helper makes for this Thread, typed as the program that runs the helper types it.
fn helper_report(talk: &mut Talk) {
    let wake = chat::input_command(&chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 2,
        child_name: Some("alpha".into()),
        state: crate::wire::AgentState::Done,
        message: Some("done a".into()),
        ask: None,
        report: Some("[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"".into()),
        waited: false,
    }));
    talk.types(wake.as_bytes());
}

/// A report of a helper that waits here is in the queue and has no row in the Thread. It stands ahead of what omp took up, and the rows must still change as the queue does: the row that begins is the one that
/// omp took up, and the one that omp holds still, behind it, keeps waiting.
#[test]
fn what_omp_took_up_begins_in_its_own_row_when_a_report_of_a_helper_waits_ahead_of_it() {
    let state = Scratch::new("omp-own-queue-report");
    let (mut talk, mut bridge, mut log) = omp_idle();
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.update(omp_compacts("in_progress"));
    talk.says(chat::Input::Say { text: "one".into(), files: vec![] });
    helper_report(&mut talk);
    talk.says(chat::Input::Say { text: "two".into(), files: vec![] });
    assert!(prompts_sent(&talk).is_empty(), "nothing goes while omp compacts: {:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "one".into() });
    for words in ["fresh", "later"] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    }
    thread_of(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["one"], "{:?}", talk.sent_methods());
    assert_eq!(rows(&log), ["one", "two (waits)", "fresh (waits)", "later (waits)"], "the report has no row: {:?}", log.items);
    assert_eq!(talk.engine.queued_words().len(), 4, "the report, and the three that were said");
    // omp names both of the two that it was given (mended: a message is said to have begun only when omp had named it, and this one is named first, as omp names what it is given).
    omp_says(&mut talk, &mut bridge, &queue(&[], &["fresh", "later"]));
    thread_of(&mut talk, &mut log);
    assert_eq!(talk.engine.queued_words().len(), 4, "naming what it holds takes nothing up");
    assert_eq!(rows(&log), ["one", "two (waits)", "fresh (waits)", "later (waits)"], "{:?}", log.items);
    // omp lists the last of the two that it was given: the first of them was taken up, from behind the report and the second.
    omp_says(&mut talk, &mut bridge, &queue(&[], &["later"]));
    thread_of(&mut talk, &mut log);
    assert_eq!(talk.engine.queued_words()[1..].to_vec(), ["two", "later"], "what omp took up leaves, and what waits here stays");
    assert_eq!(rows(&log), ["one", "fresh", "two (waits)", "later (waits)"], "the row that begins is the one that omp took up: {:?}", log.items);
}

/// What omp took up while the turn that is at work goes on is a row of that turn, and the same words said again are a message of their own that waits behind the rest: the row that omp took up is
/// not made again as one that waits, and what waits in the Thread is what the queue holds.
#[test]
fn the_same_words_said_again_after_omp_took_a_message_up_are_a_message_of_their_own_that_waits() {
    let state = Scratch::new("omp-took-up-twin");
    let (mut talk, mut bridge, mut log) = omp_idle();
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.update(omp_compacts("in_progress"));
    for words in ["one", "two"] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    }
    talk.says(chat::Input::SendNow { at: 0, text: "one".into() });
    thread_of(&mut talk, &mut log);
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    let from = talk.sent.len();
    talk.says(chat::Input::Say { text: "fresh".into(), files: vec![] });
    to_omp(&talk, &mut bridge, from);
    omp_says(&mut talk, &mut bridge, &queue(&[], &["fresh"]));
    thread_of(&mut talk, &mut log);
    // omp takes it up while the turn goes on: it is told as begun, and the row that begins is that one.
    omp_says(&mut talk, &mut bridge, &queue(&[], &[]));
    thread_of(&mut talk, &mut log);
    assert_eq!(rows(&log), ["one", "fresh", "two (waits)"], "{:?}", log.items);
    assert_eq!(talk.engine.queued_words(), ["two"]);
    // The person says the same words once more: a message of its own, which waits behind the second, and the row that omp took up stays where it began.
    let from = talk.sent.len();
    talk.says(chat::Input::Say { text: "fresh".into(), files: vec![] });
    thread_of(&mut talk, &mut log);
    assert_eq!(rows(&log), ["one", "fresh", "two (waits)", "fresh (waits)"], "{:?}", log.items);
    assert_eq!(talk.engine.queued_words(), ["two", "fresh"]);
    let asked = to_omp(&talk, &mut bridge, from);
    let given = asked.iter().filter(|command| command["type"] == "follow_up" && command["message"] == "fresh").count();
    assert_eq!(given, 1, "omp is given the new message once: {asked:?}");
}
