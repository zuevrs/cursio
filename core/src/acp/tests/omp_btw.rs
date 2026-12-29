//! Side questions of omp over its RPC (`btw`, `btw_cancel`, `get_btw_history` and the frames `btw_record` and `btw_delta` of omp 18.6.3 and after, b2395): what the bridge sends and what
//! it tells the engine, what the engine tells the window (a question at a time, bounded, never a row of the Thread), and the whole way, window to omp and back, with a stand-in
//! omp that answers them as its `rpc-mode.ts` of 19.1.0 does (read, not run). The wire shapes of the commands and of the frames are pinned in `omp_wire_18_13.rs`.

use super::omp_standin::{FakeOmp, Wired, omp_rpc_options, work_folder};
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;
use crate::chat::btw::Status;
use crate::testkit::small::log_of;

/// MENDED to the new fact: the sentence said 18.13, the release that the first reading of omp's source named. The published wire has `btw` from 18.6.3 (the test below keeps the two together).
const OLD_OMP: &str = "This omp has no side questions. They came with omp 18.6.3.";
const NOT_OMP: &str = "omp's side questions are not available in this Thread.";

fn command(line: &str) -> Value {
    serde_json::from_str(line).expect("a line of JSON")
}

fn notice(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

/// The updates of the kind `kind` that the bridge made.
fn updates(told: &[Message], kind: &str) -> Vec<Value> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == kind => Some(params["update"].clone()),
            _ => None,
        })
        .collect()
}

/// A record as omp writes it: the opening question and its answer, with the questions that went on from it.
fn record(id: &str, question: &str, answer: &str, status: &str, follow_ups: Vec<Value>) -> Value {
    let mut record = json!({"id": id, "leafId": "leaf-1", "question": question, "answer": answer, "status": status, "createdAt": 1_700_000_000_123u64, "updatedAt": 1_700_000_000_456u64});
    if !follow_ups.is_empty() {
        record["followUps"] = json!(follow_ups);
    }
    record
}

/// The turns that the window was told, as (topic, number, question, answer, status, why, when it began).
type Turns = Vec<(String, usize, String, String, Status, Option<String>, Option<u64>)>;

fn turns_told(told: &[chat::Event]) -> Turns {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::BtwTurn { topic, turn, question, answer, status, why, at } => Some((topic.clone(), *turn, question.clone(), answer.clone(), *status, why.clone(), *at)),
            _ => None,
        })
        .collect()
}

fn history_told(told: &[chat::Event]) -> Option<(Vec<String>, Option<String>)> {
    told.iter().find_map(|event| match event {
        chat::Event::BtwHistory { order, why, .. } => Some((order.clone(), why.clone())),
        _ => None,
    })
}

/// Whether each list of topics that the window was told says, by its own word, that the Thread has no side questions at all, in the order told.
fn lists_lasting(told: &[chat::Event]) -> Vec<bool> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::BtwHistory { lasting, .. } => Some(*lasting),
            _ => None,
        })
        .collect()
}

fn refusals_told(told: &[chat::Event]) -> Vec<(Option<String>, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::BtwRefused { topic, why, .. } => Some((topic.clone(), why.clone())),
            _ => None,
        })
        .collect()
}

/// Whether each refusal that the window was told is one that asking the same program again does not change, in the order told.
fn lasting_told(told: &[chat::Event]) -> Vec<bool> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::BtwRefused { lasting, .. } => Some(*lasting),
            _ => None,
        })
        .collect()
}

// ---- the bridge: what a window asks goes to omp as omp's own commands ----

#[test]
fn a_side_question_goes_to_omp_with_the_topic_it_goes_on_from_and_a_blank_one_goes_nowhere() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&notice("omp/btw", json!({"question": "why?", "recordId": null})));
    assert!(told.is_empty(), "{told:?}");
    let asked = command(&sent[0]);
    assert_eq!((asked["type"].as_str(), asked["question"].as_str()), (Some("btw"), Some("why?")));
    assert!(asked.get("recordId").is_none(), "a question that begins a topic names none: {asked}");
    let (sent, _) = bridge.from_engine(&notice("omp/btw", json!({"question": "and then?", "recordId": "t1"})));
    assert_eq!(command(&sent[0])["recordId"], "t1");
    let (sent, told) = bridge.from_engine(&notice("omp/btw", json!({"question": "   ", "recordId": "t1"})));
    assert!(sent.is_empty() && told.is_empty(), "nothing is asked of omp that has no words: {sent:?}");
}

#[test]
fn a_stop_and_the_reading_of_the_topics_go_to_omp_as_its_own_commands() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&notice("omp/btw_cancel", json!({"recordId": null})));
    let stop = command(&sent[0]);
    assert_eq!(stop["type"], "btw_cancel");
    assert!(stop.get("recordId").is_none(), "no topic named: omp stops the one at work");
    let (sent, _) = bridge.from_engine(&notice("omp/btw_cancel", json!({"recordId": "t1"})));
    assert_eq!(command(&sent[0])["recordId"], "t1");
    let (sent, _) = bridge.from_engine(&notice("omp/btw_history", json!({})));
    assert_eq!(command(&sent[0])["type"], "get_btw_history");
}

// ---- the bridge: what omp answers is told to the engine ----

#[test]
fn the_answer_that_ends_a_side_question_is_its_record_and_a_refusal_is_told_with_the_topic_it_was_for() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&notice("omp/btw", json!({"question": "q", "recordId": "t1"})));
    let id = command(&sent[0])["id"].clone();
    let done = record("t1", "q0", "a0", "complete", vec![json!({"question": "q", "answer": "a", "status": "complete"})]);
    let ok = json!({"id": id, "type": "response", "command": "btw", "success": true, "data": {"record": done}}).to_string();
    let (to_omp, told) = bridge.from_rpc(&ok);
    assert!(to_omp.is_empty(), "{to_omp:?}");
    let records = updates(&told, "btw_record");
    assert_eq!(records.len(), 1, "{told:?}");
    assert_eq!(records[0]["record"], done);

    let (sent, _) = bridge.from_engine(&notice("omp/btw", json!({"question": "again", "recordId": "t1"})));
    let id = command(&sent[0])["id"].clone();
    let refused = json!({"id": id, "type": "response", "command": "btw", "success": false, "error": "Unknown command: btw"}).to_string();
    let (_, told) = bridge.from_rpc(&refused);
    let said = updates(&told, "omp_btw_refused");
    assert_eq!(said.len(), 1, "{told:?}");
    assert_eq!((said[0]["recordId"].as_str(), said[0]["error"].as_str()), (Some("t1"), Some("Unknown command: btw")), "the refusal says which topic it was a question of");
    // An answer to a question that this bridge did not send (it was told over again, or the id is another's) names no topic.
    let stranger = json!({"id": "rpc_99", "type": "response", "command": "btw", "success": false, "error": "no"}).to_string();
    let (_, told) = OmpRpcBridge::new().from_rpc(&stranger);
    assert!(updates(&told, "omp_btw_refused")[0]["recordId"].is_null());
}

#[test]
fn the_topics_omp_keeps_are_told_whole_and_an_omp_without_the_command_is_told_with_its_reason() {
    let two = json!([record("b", "second", "x", "complete", Vec::new()), record("a", "first", "y", "complete", Vec::new())]);
    let list = json!({"id": "rpc_5", "type": "response", "command": "get_btw_history", "success": true, "data": {"records": two}}).to_string();
    let (to_omp, told) = OmpRpcBridge::new().from_rpc(&list);
    assert!(to_omp.is_empty());
    let said = updates(&told, "omp_btw_history");
    assert_eq!(said.len(), 1);
    assert_eq!(said[0]["records"], two);
    assert!(said[0].get("error").is_none());
    let failed = json!({"id": "rpc_6", "type": "response", "command": "get_btw_history", "success": false, "error": "Unknown command: get_btw_history"}).to_string();
    let (_, told) = OmpRpcBridge::new().from_rpc(&failed);
    let said = updates(&told, "omp_btw_history");
    assert_eq!((said[0]["records"].as_array().map(Vec::len), said[0]["error"].as_str()), (Some(0), Some("Unknown command: get_btw_history")));
    // The answer to a stop says nothing: the answer was stopped, or was over already.
    let stopped = json!({"id": "rpc_7", "type": "response", "command": "btw_cancel", "success": true, "data": {"cancelled": true}}).to_string();
    let (to_omp, told) = OmpRpcBridge::new().from_rpc(&stopped);
    assert!(to_omp.is_empty() && told.is_empty());
}

// ---- the engine: the window asks ----

#[test]
fn a_question_from_the_window_has_omp_asked_and_the_thread_is_told_nothing() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::Btw { question: "why is it slow?".into(), topic: None });
    assert_eq!(talk.sent.len(), before + 1);
    let asked = talk.sent.last().expect("the engine tells omp's bridge");
    assert_eq!((asked["method"].as_str(), asked["params"]["question"].as_str()), (Some("omp/btw"), Some("why is it slow?")));
    assert!(asked["params"]["recordId"].is_null());
    talk.says(chat::Input::Btw { question: "  and then?  ".into(), topic: Some("t-1".into()) });
    let asked = talk.sent.last().unwrap();
    assert_eq!((asked["params"]["question"].as_str(), asked["params"]["recordId"].as_str()), (Some("and then?"), Some("t-1")), "the words are trimmed, and the topic is omp's own id");
    talk.says(chat::Input::BtwCancel { topic: Some("t-1".into()) });
    assert_eq!((talk.sent.last().unwrap()["method"].as_str(), talk.sent.last().unwrap()["params"]["recordId"].as_str()), (Some("omp/btw_cancel"), Some("t-1")));
    talk.says(chat::Input::ReadBtw);
    assert_eq!(talk.sent.last().unwrap()["method"], "omp/btw_history");
    assert!(talk.heard().is_empty(), "no row of the Thread is made of a side question, and the window is told nothing before omp answers");
}

#[test]
fn what_is_not_an_id_of_omp_is_never_sent_and_a_blank_question_is_not_asked() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    for topic in ["", "has space", "../../etc/passwd", "a\u{1b}[31m", "-leading", &"x".repeat(129), "t1; rm -rf /"] {
        talk.says(chat::Input::Btw { question: "why?".into(), topic: Some(topic.to_string()) });
    }
    assert_eq!(talk.sent.len(), before, "not one of them reached omp: {:?}", talk.sent.last());
    let told = talk.heard();
    assert_eq!(refusals_told(&told).len(), 7);
    assert!(refusals_told(&told).iter().all(|(topic, why)| topic.is_none() && why == "That topic is gone."), "{told:?}");
    talk.says(chat::Input::Btw { question: " \n ".into(), topic: None });
    assert_eq!(talk.sent.len(), before);
    assert!(talk.heard().is_empty());
    // A stop names a topic only when it is an id; any other word is dropped and omp stops the one that is at work.
    talk.says(chat::Input::BtwCancel { topic: Some("bad id".into()) });
    assert_eq!(talk.sent.len(), before + 1);
    assert!(talk.sent.last().unwrap()["params"]["recordId"].is_null());
}

#[test]
fn a_thread_that_is_not_omps_own_protocol_refuses_in_words_and_sends_nothing() {
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.heard();
    let before = plain.sent.len();
    plain.says(chat::Input::Btw { question: "why?".into(), topic: None });
    plain.says(chat::Input::BtwCancel { topic: None });
    plain.says(chat::Input::ReadBtw);
    assert_eq!(plain.sent.len(), before, "{:?}", plain.sent.last());
    let told = plain.heard();
    assert_eq!(refusals_told(&told), [(None, NOT_OMP.to_string())]);
    // MENDED to the new fact: this refusal lasts. The Thread's omp was started over ACP (it fell back before the session began) and cannot take a side question later, so `Try again` would be
    // refused the same way, again and again; the way on is a new Thread.
    assert_eq!(lasting_told(&told), [true], "asking again in this Thread is refused the same way");
    assert_eq!(history_told(&told), Some((Vec::new(), Some(NOT_OMP.to_string()))), "the panel that opens is told why it has no topics");
    // And by a word of its own, which is what a window that lost the refusal of a question goes by: it never compares the sentence, which is worded in this program's language.
    assert_eq!(lists_lasting(&told), [true], "the list of a Thread that has no side questions at all says so");
}

// ---- the engine: what omp says reaches the window as it can take it ----

#[test]
fn the_record_of_a_topic_reaches_the_window_one_question_at_a_time_and_the_words_as_they_come() {
    let mut talk = omp_thread();
    let follow = json!({"question": "and now?", "answer": "Fixed.", "status": "error", "error": "the model is gone"});
    talk.update(json!({"sessionUpdate": "btw_record", "record": record("r-1", "why is it slow?", "Because of the lock.", "complete", vec![follow])}));
    let told = talk.heard();
    assert_eq!(
        turns_told(&told),
        [
            ("r-1".to_string(), 0, "why is it slow?".to_string(), "Because of the lock.".to_string(), Status::Complete, None, Some(1_700_000_000_123)),
            ("r-1".to_string(), 1, "and now?".to_string(), "Fixed.".to_string(), Status::Error, Some("the model is gone".to_string()), None),
        ]
    );
    assert_eq!(told.len(), 2, "nothing else is told: a side question is no row of the Thread: {told:?}");
    talk.update(json!({"sessionUpdate": "btw_delta", "recordId": "r-1", "delta": "more"}));
    let told = talk.heard();
    assert!(matches!(told.as_slice(), [chat::Event::BtwDelta { topic, text }] if topic == "r-1" && text == "more"), "{told:?}");
    // A word of status that omp has added since is an answer that ended, so that nothing is said to be at work for ever.
    talk.update(json!({"sessionUpdate": "btw_record", "record": record("r-2", "q", "a", "paused", Vec::new())}));
    assert_eq!(turns_told(&talk.heard())[0].4, Status::Complete);
}

#[test]
fn what_omp_writes_is_bounded_and_cleaned_before_the_window_is_told_it() {
    let mut talk = omp_thread();
    // An id that is empty, has a space or a slash in it, is too long, is not ASCII or does not begin with a letter or a digit is not omp's pattern: the record and the words that carry it
    // are let go of.
    for id in ["", "has space", "../../etc", &"x".repeat(129), "-leading", "t1; rm -rf /", "th\u{e8}me"] {
        talk.update(json!({"sessionUpdate": "btw_record", "record": record(id, "q", "a", "complete", Vec::new())}));
        let told = talk.heard();
        assert!(told.is_empty(), "a record with the id {id:?}, which is not omp's, is let go of: {told:?}");
        talk.update(json!({"sessionUpdate": "btw_delta", "recordId": id, "delta": "words"}));
        let told = talk.heard();
        assert!(told.is_empty(), "words for the topic {id:?}, which is not omp's, are let go of: {told:?}");
    }
    // The wire takes the escape sequences and the controls out of everything an agent says before the engine reads it (`wire::parse`), so what moves a cursor is gone when the engine reads
    // the words; what the wire leaves, the marks that turn a line of text round, the panel's own cleaning takes out.
    talk.update(json!({"sessionUpdate": "btw_record", "record": record("r-1", "q\u{1b}[2J?", "a\u{1b}]0;title\u{7}b\u{202e}c", "complete", Vec::new())}));
    let turns = turns_told(&talk.heard());
    assert_eq!((turns[0].2.as_str(), turns[0].3.as_str()), ("q?", "abc"), "what moves a cursor or turns the text round is gone, the lines stay");
    talk.update(json!({"sessionUpdate": "btw_record", "record": record("r-3", &"q".repeat(9_000), &"x".repeat(40_000), "complete", Vec::new())}));
    let turns = turns_told(&talk.heard());
    assert!(turns[0].2.len() <= crate::chat::btw::MOST_QUESTION && turns[0].2.ends_with('\u{2026}'), "the question is cut with a sign that it was");
    assert!(turns[0].3.len() <= crate::chat::btw::MOST_ANSWER && turns[0].3.ends_with('\u{2026}'), "so is the answer");
    // A topic of many questions is told by its newest.
    let many: Vec<Value> = (1..=30).map(|n| json!({"question": format!("q{n}"), "answer": "a", "status": "complete"})).collect();
    talk.update(json!({"sessionUpdate": "btw_record", "record": record("r-4", "q0", "a", "complete", many)}));
    let numbers: Vec<usize> = turns_told(&talk.heard()).iter().map(|turn| turn.1).collect();
    assert_eq!(numbers, (19..=30).collect::<Vec<_>>(), "the newest twelve, each with its own number");
}

#[test]
fn the_list_of_topics_is_told_as_its_records_and_then_the_order_and_an_old_omp_is_not_an_error() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_btw_history", "records": [record("b", "second", "x", "complete", Vec::new()), record("a", "first", "y", "running", Vec::new())]}));
    let told = talk.heard();
    assert_eq!(turns_told(&told).iter().map(|turn| turn.0.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(history_told(&told), Some((vec!["b".to_string(), "a".to_string()], None)));
    let many: Vec<Value> = (0..40).map(|n| record(&format!("t{n}"), "q", "a", "complete", Vec::new())).collect();
    talk.update(json!({"sessionUpdate": "omp_btw_history", "records": many}));
    let told = talk.heard();
    assert_eq!(history_told(&told).map(|(order, _)| order.len()), Some(crate::chat::btw::MOST_TOPICS), "no more topics than the window keeps");
    talk.update(json!({"sessionUpdate": "omp_btw_history", "records": [], "error": "Unknown command: get_btw_history"}));
    assert_eq!(history_told(&talk.heard()), Some((Vec::new(), None)), "an omp that has none lists none, and that is no failure to say");
    talk.update(json!({"sessionUpdate": "omp_btw_history", "records": [], "error": "disk is full"}));
    assert_eq!(history_told(&talk.heard()), Some((Vec::new(), Some("disk is full".to_string()))));
}

#[test]
fn a_question_that_omp_did_not_take_is_worded_for_a_person() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_btw_refused", "recordId": "t1", "error": "Unknown command: btw"}));
    let told = talk.heard();
    assert_eq!(refusals_told(&told), [(Some("t1".to_string()), OLD_OMP.to_string())], "an omp before 18.6.3 is told in a sentence of its own");
    assert_eq!(lasting_told(&told), [true], "and as one that lasts: that program answers a command it has not got, so it answers the same question the same way again");
    talk.update(json!({"sessionUpdate": "omp_btw_refused", "recordId": null, "error": "rate limited"}));
    let told = talk.heard();
    assert_eq!(refusals_told(&told), [(None, "omp did not take the question: rate limited".to_string())]);
    assert_eq!(lasting_told(&told), [false], "a reason that a second asking may get past is no lasting one");
    talk.update(json!({"sessionUpdate": "omp_btw_refused", "recordId": "bad id"}));
    let told = talk.heard();
    assert_eq!(refusals_told(&told), [(None, "omp did not take the question.".to_string())]);
    assert_eq!(lasting_told(&told), [false]);
}

/// The release that the sentence names is the first one whose published wire has `btw`: the header of `omp_wire_frames.txt` says it, by a bisection of the schemas of the releases (nothing
/// was run), so a person on an older omp is told the release that fixes it, and a list that moves it is a red here.
#[test]
fn the_sentence_for_an_omp_without_side_questions_names_the_release_that_brought_them() {
    let brought = include_str!("../../vendors/fixtures/omp_wire_frames.txt")
        .lines()
        .filter_map(|line| line.strip_prefix('#'))
        .find_map(|line| {
            let mut words = line.split_whitespace();
            // A line of the header that names a release: `18.6.3  command abort_and_restore_queue, btw, btw_cancel, ...; notification btw_delta, btw_record`.
            let release = words.next().filter(|word| word.starts_with(|first: char| first.is_ascii_digit()))?;
            words.flat_map(|word| word.split([',', ';'])).any(|name| name == "btw").then_some(release)
        })
        .expect("the header of the list names the release whose schema first has `btw`");
    assert_eq!(OLD_OMP, format!("This omp has no side questions. They came with omp {brought}."));
}

// ---- the whole way: engine, bridge, a stand-in omp, bridge, engine ----

fn no_thread_row(told: &[chat::Event]) -> bool {
    told.iter().all(|event| matches!(event, chat::Event::BtwTurn { .. } | chat::Event::BtwDelta { .. } | chat::Event::BtwHistory { .. } | chat::Event::BtwRefused { .. }))
}

#[test]
fn a_question_goes_the_whole_way_and_comes_back_as_a_topic_that_is_gone_on_from_stopped_and_listed() {
    let folder = work_folder("btw-whole-way");
    let mut wired = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    wired.heard();
    wired.talk.says(chat::Input::Btw { question: "why is it slow?".into(), topic: None });
    wired.run();
    let told = wired.heard();
    assert!(no_thread_row(&told), "a side question makes no row of the Thread: {told:?}");
    let log = log_of(told);
    assert_eq!(log.btw.topics.len(), 1);
    let topic = &log.btw.topics[0];
    assert_eq!((topic.turns.len(), topic.turns[0].question.as_str(), topic.turns[0].answer.as_str(), topic.turns[0].status), (1, "why is it slow?", "Because of the lock.", Status::Complete));
    assert_eq!(topic.at, 1_700_000_000_001, "when it began is what omp said");
    let id = topic.id.clone();
    assert_eq!(wired.omp.types().iter().filter(|kind| *kind == "btw").count(), 1);

    // A question that goes on from the topic names it, and the topic then has both.
    wired.talk.says(chat::Input::Btw { question: "and then?".into(), topic: Some(id.clone()) });
    wired.run();
    assert_eq!(wired.omp.got.iter().rfind(|frame| frame["type"] == "btw").map(|frame| frame["recordId"].clone()), Some(json!(id)));
    let mut log = log;
    for event in wired.heard() {
        log.apply(event);
    }
    let topic = log.btw.topic(&id).expect("the topic is still the one");
    assert_eq!(topic.turns.iter().map(|turn| turn.question.as_str()).collect::<Vec<_>>(), ["why is it slow?", "and then?"]);
    assert_eq!(log.btw.topics.len(), 1, "no second topic was made");

    // The stop names the topic.
    wired.talk.says(chat::Input::BtwCancel { topic: Some(id.clone()) });
    wired.run();
    assert_eq!(wired.omp.btw.stops, [Some(id.clone())]);

    // The panel opens: the topics that omp keeps are listed.
    wired.talk.says(chat::Input::ReadBtw);
    wired.run();
    let told = wired.heard();
    assert_eq!(history_told(&told), Some((vec![id], None)));
}

/// What the panel's word that a question was lost to a broken link stands on: omp serves its commands in the order it reads them, so the list that is asked for after a question has its
/// topic and the one asked for before it has not. The engine and the bridge keep the commands in the order the window said them, and that order is all the window can know of what omp had.
#[test]
fn the_list_that_is_asked_for_after_a_question_has_its_topic_and_the_one_asked_for_before_it_has_not() {
    let folder = work_folder("btw-list-order");
    let mut wired = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    wired.heard();
    wired.talk.says(chat::Input::ReadBtw);
    wired.talk.says(chat::Input::Btw { question: "why is it slow?".into(), topic: None });
    wired.talk.says(chat::Input::ReadBtw);
    wired.run();
    let told = wired.heard();
    let lists: Vec<Vec<String>> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::BtwHistory { order, .. } => Some(order.clone()),
            _ => None,
        })
        .collect();
    let log = log_of(told);
    assert_eq!(log.btw.topics.len(), 1);
    assert_eq!(lists, [Vec::new(), vec![log.btw.topics[0].id.clone()]], "the list asked for first was read before the question, the one asked for last after it");
    assert_eq!(wired.omp.types().iter().filter(|kind| *kind == "btw").count(), 1, "the question went to omp once");
}

#[test]
fn an_omp_before_18_6_3_refuses_in_a_sentence_and_lists_nothing_without_an_error() {
    let folder = work_folder("btw-old-omp");
    let mut wired = Wired::start_with(omp_rpc_options(&folder, None), Vec::new(), |omp: &mut FakeOmp| omp.btw.old = true);
    wired.heard();
    wired.talk.says(chat::Input::Btw { question: "why?".into(), topic: None });
    wired.run();
    let told = wired.heard();
    assert_eq!(refusals_told(&told), [(None, OLD_OMP.to_string())]);
    assert_eq!(lasting_told(&told), [true]);
    wired.talk.says(chat::Input::ReadBtw);
    wired.run();
    let told = wired.heard();
    assert_eq!(history_told(&told), Some((Vec::new(), None)));
    // An omp that has no list is not a Thread without side questions by the word of the list: the refusal of its own `btw` is what says it, as one that lasts.
    assert_eq!(lists_lasting(&told), [false]);
}

/// The two sessions of one Thread's day: one that was started before omp was updated, and one that is started on the omp that is installed now. What decides is what the program
/// that was started says (the stand-in answers as the old one does, and as 19.x does), never the version of another copy of omp on the disk: the old process is still the old
/// process after the file is replaced. Nothing is said to the model by either, and the question is no row of the Thread's.
#[test]
fn an_old_session_refuses_for_good_and_a_new_session_on_the_current_omp_takes_the_same_question() {
    let folder = work_folder("btw-old-then-new");
    let mut old = Wired::start_with(omp_rpc_options(&folder, None), Vec::new(), |omp: &mut FakeOmp| omp.btw.old = true);
    old.heard();
    for _ in 0..2 {
        old.talk.says(chat::Input::Btw { question: "why is it slow?".into(), topic: None });
        old.run();
        let told = old.heard();
        assert_eq!((refusals_told(&told), lasting_told(&told)), (vec![(None, OLD_OMP.to_string())], vec![true]), "each asking is refused by the program itself, as one that lasts");
        assert!(no_thread_row(&told), "the refusal is no row of the Thread: {told:?}");
    }
    assert_eq!(old.omp.types().iter().filter(|kind| *kind == "btw").count(), 2, "the old omp was asked, and said so itself, each time");
    assert!(!old.omp.types().iter().any(|kind| kind == "prompt"), "the question was never said to the model of the Thread: {:?}", old.omp.types());

    let mut new = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    new.heard();
    new.talk.says(chat::Input::Btw { question: "why is it slow?".into(), topic: None });
    new.run();
    let told = new.heard();
    assert!(refusals_told(&told).is_empty(), "the omp that is installed now takes it: {told:?}");
    assert!(no_thread_row(&told), "{told:?}");
    let log = log_of(told);
    assert_eq!(log.btw.topics.len(), 1);
    assert_eq!((log.btw.topics[0].turns[0].question.as_str(), log.btw.topics[0].turns[0].answer.as_str(), log.btw.topics[0].turns[0].status), ("why is it slow?", "Because of the lock.", Status::Complete));
    assert!(!new.omp.types().iter().any(|kind| kind == "prompt"), "and it is no message of the Thread either: {:?}", new.omp.types());
}

/// Two copies of omp on the disk that are programs, as a person has them when an update went to a folder that the PATH finds second: the one that comes first is what a Thread runs, and
/// its refusal is its own, over a real pipe, whatever omp the person has in a terminal. When the order is mended and a Thread is begun, the fresh copy answers, and the topic that it lists
/// when the panel asks again is the one that it answered: the window has it once, and the Thread has none of it. Only the three commands of side questions go to the programs; the rest of
/// omp's talk, its start and its state, is still the stand-in's.
#[cfg(unix)]
#[test]
fn the_copy_of_omp_that_the_path_finds_first_decides_whether_a_thread_has_side_questions() {
    use super::omp_btw_programs::{BEFORE_SIDE_QUESTIONS, Program, WITH_SIDE_QUESTIONS, folder_with_omp};
    let root = super::warm::scratch("btw-two-copies", "folders");
    let (stale, fresh) = (folder_with_omp(&root.join("stale"), BEFORE_SIDE_QUESTIONS), folder_with_omp(&root.join("fresh"), WITH_SIDE_QUESTIONS));
    let folder = work_folder("btw-two-copies");
    let ask = |wired: &mut Wired| {
        wired.talk.says(chat::Input::Btw { question: "why is it slow?".into(), topic: None });
        wired.run();
        wired.heard()
    };

    // The stale folder is first: that copy runs, and each question is refused by the program itself, as one that lasts.
    let first = crate::os_exec::find_in("omp", &[stale.clone(), fresh.clone()]).expect("a copy of omp");
    assert_eq!(first, stale.join("omp"), "the first folder that has the program is the copy that runs");
    let mut old = Wired::start_with(omp_rpc_options(&folder, None), Vec::new(), |omp: &mut FakeOmp| omp.btw.program = Some(Program::run(&first)));
    old.heard();
    for _ in 0..2 {
        let told = ask(&mut old);
        assert_eq!((refusals_told(&told), lasting_told(&told)), (vec![(None, OLD_OMP.to_string())], vec![true]), "{told:?}");
        assert!(no_thread_row(&told), "{told:?}");
    }
    assert_eq!(old.omp.types().iter().filter(|kind| *kind == "btw").count(), 2, "the old copy was asked each time and said so itself");

    // The order is mended and a Thread is begun: the same question is taken and answered, and listing the topics again gives the window nothing it had not.
    let first = crate::os_exec::find_in("omp", &[fresh.clone(), stale.clone()]).expect("a copy of omp");
    assert_eq!(first, fresh.join("omp"));
    let mut new = Wired::start_with(omp_rpc_options(&folder, None), Vec::new(), |omp: &mut FakeOmp| omp.btw.program = Some(Program::run(&first)));
    new.heard();
    let mut told = ask(&mut new);
    assert!(refusals_told(&told).is_empty(), "the fresh copy takes it: {told:?}");
    // The copy writes the response to the command before the pieces of the answer, with the record as it was then: the window is told the topic as begun, and the record that ends it is the last word.
    let statuses: Vec<Status> = turns_told(&told).iter().map(|turn| turn.4).collect();
    assert_eq!((statuses.first(), statuses.last()), (Some(&Status::Running), Some(&Status::Complete)), "{told:?}");
    new.talk.says(chat::Input::ReadBtw);
    new.run();
    told.extend(new.heard());
    assert_eq!(history_told(&told), Some((vec!["btw-1".to_string()], None)), "{told:?}");
    assert!(no_thread_row(&told), "{told:?}");
    let log = log_of(told);
    assert_eq!(log.btw.topics.len(), 1, "one topic, however often it was told");
    let turn = &log.btw.topics[0].turns[0];
    assert_eq!((turn.question.as_str(), turn.answer.as_str(), turn.status), ("why is it slow?", "Because of the lock.", Status::Complete));
    assert_eq!(new.omp.types().iter().filter(|kind| *kind == "btw").count(), 1, "the question went to omp once: {:?}", new.omp.types());
    assert!(!new.omp.types().iter().any(|kind| kind == "prompt"), "and it is no message of the Thread: {:?}", new.omp.types());

    // The Thread that was begun before the order was mended is still on the old copy: it is not told otherwise by the other one's answer.
    let told = ask(&mut old);
    assert_eq!((refusals_told(&told), lasting_told(&told)), (vec![(None, OLD_OMP.to_string())], vec![true]), "{told:?}");
    let _ = std::fs::remove_dir_all(&root);
}

// ---- the stand-in: omp answering side questions as 19.1.0 does ----

/// What the stand-in omp does when it is asked a side question (`rpc-mode.ts` of omp 19.1.0, read and not run): the question is a record that is told as `btw_record` when it
/// begins, as `btw_delta` for each piece of the answer and as `btw_record` when it ends, and the reply to the command is the record; a question that names a record goes on from it
/// (the record's `followUps`); `get_btw_history` lists the records newest first. An omp before 18.6.3 answers each of the three with an unknown command.
#[derive(Default)]
pub(super) struct SideQuestions {
    /// The pieces of an answer, as the frames of it come; when none is said, two.
    pub(super) words: Vec<String>,
    /// An omp before 18.6.3.
    pub(super) old: bool,
    /// The records it keeps, in the order they were made.
    records: Vec<Value>,
    made: u32,
    /// Every stop that reached it, by the record named (none for the one that runs).
    pub(super) stops: Vec<Option<String>>,
    /// A copy of omp that is a process, in the place of the stand-in's own answers: the three commands go to it over a pipe (`omp_btw_programs.rs`).
    #[cfg(unix)]
    pub(super) program: Option<super::omp_btw_programs::Program>,
}

fn reply(id: &Value, kind: &str, data: Value) -> String {
    json!({"id": id, "type": "response", "command": kind, "success": true, "data": data}).to_string()
}

/// The newest question of a record: the record itself, or the last that went on from it.
fn newest(record: &mut Value) -> &mut Value {
    let has_follow_ups = record["followUps"].as_array().is_some_and(|ups| !ups.is_empty());
    if has_follow_ups { record["followUps"].as_array_mut().and_then(|ups| ups.last_mut()).expect("a follow-up") } else { record }
}

impl FakeOmp {
    /// The answer to `btw`, `btw_cancel` or `get_btw_history`: the lines omp writes for it, in order.
    pub(super) fn side_question(&mut self, kind: &str, frame: &Value, id: &Value) -> Vec<String> {
        #[cfg(unix)]
        {
            if let Some(program) = self.btw.program.as_mut() {
                return program.ask(&frame.to_string());
            }
        }
        if self.btw.old {
            return vec![json!({"id": id, "type": "response", "command": kind, "success": false, "error": format!("Unknown command: {kind}")}).to_string()];
        }
        match kind {
            "btw" => {
                let question = frame["question"].as_str().unwrap_or_default();
                let words = if self.btw.words.is_empty() { vec!["Because ".to_string(), "of the lock.".to_string()] } else { self.btw.words.clone() };
                let at = frame["recordId"].as_str().and_then(|named| self.btw.records.iter().position(|record| record["id"] == named));
                let at = match at {
                    Some(at) => {
                        let record = &mut self.btw.records[at];
                        if record["followUps"].is_null() {
                            record["followUps"] = json!([]);
                        }
                        record["followUps"].as_array_mut().expect("a list").push(json!({"question": question, "answer": "", "status": "running"}));
                        at
                    }
                    None => {
                        self.btw.made += 1;
                        let created = 1_700_000_000_000u64 + u64::from(self.btw.made);
                        let record = json!({"id": format!("btw-{}", self.btw.made), "leafId": "leaf", "question": question, "answer": "", "status": "running", "createdAt": created, "updatedAt": created});
                        self.btw.records.push(record);
                        self.btw.records.len() - 1
                    }
                };
                let record_id = self.btw.records[at]["id"].as_str().unwrap_or_default().to_string();
                let frame_of = |record: &Value| json!({"type": "btw_record", "record": record}).to_string();
                let mut lines = vec![frame_of(&self.btw.records[at])];
                lines.extend(words.iter().map(|piece| json!({"type": "btw_delta", "recordId": record_id, "delta": piece}).to_string()));
                let turn = newest(&mut self.btw.records[at]);
                turn["answer"] = json!(words.concat());
                turn["status"] = json!("complete");
                lines.push(frame_of(&self.btw.records[at]));
                lines.push(reply(id, kind, json!({"record": self.btw.records[at]})));
                lines
            }
            "btw_cancel" => {
                self.btw.stops.push(frame["recordId"].as_str().map(str::to_string));
                vec![reply(id, kind, json!({"cancelled": true}))]
            }
            _ => vec![reply(id, kind, json!({"records": self.btw.records.iter().rev().collect::<Vec<_>>()}))],
        }
    }
}
