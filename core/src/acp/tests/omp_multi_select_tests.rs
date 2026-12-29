//! A choice of many that omp 19.0.0 asks as a list of ticks, tested against a recorded wire (a real omp in `--mode rpc-ui`, told `set_ask_dialog`, on 2026-11-19). omp does not
//! send the question of its `ask` tool as the `ask` frame but as a `select` that it asks AGAIN after every pick: a pick ticks the row or unticks it (`checkedIndices`; `markableCount`
//! says how many rows can be ticked), `Other (type your own)` is followed by an `input` for the words, and the row after the ones that can be ticked ends the question. The Thread
//! shows ONE card of it and the bridge makes the picks of that card itself, one for each frame that omp asks. The frames below are the recording's, written out; no real omp is
//! run, and the stand-in plays what the recording says.

use super::omp_standin::*;
use super::*;
use crate::acp::omp_rpc::{ExtensionUiRequest, elicitation_reply_to_extension_ui, extension_ui_to_elicitation};

/// The question that the recording asked, with ALPHA, BRAVO and CHARLIE to tick and a row for words, and what was written on the wire while it was answered with the first
/// two ticked and a line of the person's own: `<` is a line that omp wrote, `>` one that the host wrote back.
const WIRE: &str = r##"
< {"type":"extension_ui_request","id":"15d49fa5d9cad754","method":"select","title":"Which of these do you want? (Tick two, or add your own.)\n\nOptions","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":0,"selectionMarker":"checkbox","checkedIndices":[],"markableCount":4}
> {"type":"extension_ui_response","id":"15d49fa5d9cad754","value":"ALPHA"}
< {"type":"extension_ui_request","id":"15d49fa5f2cad755","method":"select","title":"Which of these do you want? (Tick two, or add your own.)\n\n(1 selected) Options","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":0,"selectionMarker":"checkbox","checkedIndices":[0],"markableCount":4}
> {"type":"extension_ui_response","id":"15d49fa5f2cad755","value":"BRAVO"}
< {"type":"extension_ui_request","id":"15d49fa671cad756","method":"select","title":"Which of these do you want? (Tick two, or add your own.)\n\n(2 selected) Options","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":1,"selectionMarker":"checkbox","checkedIndices":[0,1],"markableCount":4}
> {"type":"extension_ui_response","id":"15d49fa671cad756","value":"Other (type your own)"}
< {"type":"extension_ui_request","id":"15d49fa6f00ad757","method":"input","title":"Which of these do you want? (Tick two, or add your own.)\n\nOptions"}
> {"type":"extension_ui_response","id":"15d49fa6f00ad757","value":"my own line"}
< {"type":"extension_ui_request","id":"15d49fa7708ad758","method":"select","title":"Which of these do you want? (Tick two, or add your own.)\n\n(3 selected) Options","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":3,"selectionMarker":"checkbox","checkedIndices":[0,1,3],"markableCount":4}
> {"type":"extension_ui_response","id":"15d49fa7708ad758","value":"\uf00c Done selecting"}
"##;

const QUESTION: &str = "Which of these do you want? (Tick two, or add your own.)";
const DONE: &str = "\u{f00c} Done selecting";
const FIRST_ID: &str = "15d49fa5d9cad754";

/// The frames of the recording that `side` wrote, in order.
fn recorded(side: char) -> Vec<Value> {
    recorded_of(WIRE, side)
}

/// The frames of `wire` that `side` wrote, in order.
fn recorded_of(wire: &str, side: char) -> Vec<Value> {
    wire.lines().filter_map(|line| line.strip_prefix(side)).map(|frame| serde_json::from_str(frame.trim()).expect("a frame of the recording")).collect()
}

/// The answer of the host to the dialog `id` with the row (or the words) `value`.
fn said(id: &str, value: &str) -> Value {
    json!({"type": "extension_ui_response", "id": id, "value": value})
}

/// The same list as the recording's first frame, asked as the frame `id` with `checked` ticked.
fn list(id: &str, checked: &[usize]) -> Value {
    let mut frame = recorded('<')[0].clone();
    frame["id"] = json!(id);
    frame["checkedIndices"] = json!(checked);
    frame
}

/// A Thread of omp's own protocol with a turn under way, as there is when an agent asks, so that a Stop has a turn to stop.
fn thread_of(name: &str) -> Wired {
    let folder = work_folder(name);
    let mut wired = Wired::start(Options { prompt: Some("go".into()), ..omp_rpc_options(&folder, None) }, Vec::new());
    wired.heard();
    wired
}

/// The answers to dialogs that omp was written since `before` lines were in the record of its stand-in.
fn answers_since(wired: &Wired, before: usize) -> Vec<Value> {
    wired.omp.got[before..].iter().filter(|line| line["type"] == "extension_ui_response").cloned().collect()
}

/// omp writes `frame`: the bridge reads it, what it tells the engine goes to the engine, and what it writes back is taken by the stand-in as it takes every line. The answers
/// to dialogs that omp was written by that, in order.
fn omp_writes(wired: &mut Wired, frame: &Value) -> Vec<Value> {
    let before = wired.omp.got.len();
    let (to_omp, told) = wired.bridge.from_rpc(&frame.to_string());
    for message in told {
        wired.talk.ev(Ev::Agent(message));
    }
    let mut waiting: VecDeque<String> = to_omp.into();
    while let Some(line) = waiting.pop_front() {
        for answer in wired.omp.answer(&line) {
            let (more, told) = wired.bridge.from_rpc(&answer);
            waiting.extend(more);
            for message in told {
                wired.talk.ev(Ev::Agent(message));
            }
        }
    }
    wired.run();
    answers_since(wired, before)
}

/// The person answers the card `ask` with `chosen` ticked and `text` written: what omp was written by that, in order.
fn person_sends(wired: &mut Wired, ask: u64, chosen: &[usize], text: Option<&str>) -> Vec<Value> {
    let before = wired.omp.got.len();
    wired.talk.says(chat::Input::Pick { ask, chosen: chosen.to_vec(), text: text.map(str::to_string) });
    wired.run();
    answers_since(wired, before)
}

/// The cards that the Thread was told, as (id, title, offers, shape).
fn cards(told: &[chat::Event]) -> Vec<(u64, String, Vec<String>, chat::Shape)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ask { id, title, offers, shape, .. } => Some((*id, title.clone(), offers.clone(), shape.clone())),
            _ => None,
        })
        .collect()
}

/// The one card that the Thread was told, taken.
fn the_card(wired: &mut Wired) -> (u64, String, Vec<String>, chat::Shape) {
    let mut told = cards(&wired.heard());
    assert_eq!(told.len(), 1, "one card for the whole question: {told:?}");
    told.remove(0)
}

/// The form that a frame of omp's dialog becomes.
fn form_of(frame: &Value) -> Value {
    let request: ExtensionUiRequest = serde_json::from_value(frame.clone()).expect("a dialog of omp's wire");
    match extension_ui_to_elicitation("s1", json!(7), &request) {
        Some(Message::Request { params, .. }) => params,
        other => panic!("a form, and not {other:?}"),
    }
}

// ---- the card

#[test]
fn the_first_frame_is_one_card_of_three_offers_to_tick_with_a_row_for_words_and_omp_is_not_answered() {
    let mut wired = thread_of("omp-ticks-card");
    assert!(omp_writes(&mut wired, &recorded('<')[0]).is_empty(), "omp is answered when the person has answered, and not before");
    let (_, title, offers, shape) = the_card(&mut wired);
    assert_eq!(title, QUESTION, "the line that names omp's list is no part of the question");
    assert_eq!(offers, ["ALPHA", "BRAVO", "CHARLIE"], "the rows that can be ticked, without the row for words and the row that ends the question");
    assert!(shape.multi, "a choice of many: {shape:?}");
    assert_eq!(shape.free.as_deref(), Some("Other (type your own)"), "the words of omp's own row for the person's words");
    assert!(shape.picked.is_empty(), "nothing is ticked in the first frame: {shape:?}");
    assert_eq!(wired.bridge.pending_elicit_count(), 1);
    assert!(!wired.bridge.is_picking());
}

#[test]
fn a_row_that_stands_ticked_in_the_first_frame_is_a_card_with_that_offer_ticked() {
    let mut wired = thread_of("omp-ticks-ticked");
    omp_writes(&mut wired, &list(FIRST_ID, &[2]));
    let (_, _, offers, shape) = the_card(&mut wired);
    assert_eq!(offers, ["ALPHA", "BRAVO", "CHARLIE"]);
    assert_eq!(shape.picked, [2], "the third offer is ticked: {shape:?}");
    assert!(shape.multi);
}

#[test]
fn the_form_is_an_ask_question_of_many_with_the_ticks_it_has_and_a_line_for_words_only_where_omp_has_a_row_for_them() {
    let first = recorded('<')[0].clone();
    let properties = form_of(&first)["requestedSchema"]["properties"].clone();
    assert_eq!(properties["ticks"]["type"], "array");
    assert_eq!(
        properties["ticks"]["items"]["oneOf"],
        json!([{"const": "ALPHA", "title": "ALPHA"}, {"const": "BRAVO", "title": "BRAVO"}, {"const": "CHARLIE", "title": "CHARLIE"}])
    );
    assert!(properties["ticks"].get("default").is_none(), "nothing ticked beforehand");
    assert_eq!(properties["ticks__other"]["title"], "Other (type your own)");
    // The ticks of the frame are the default of the card.
    assert_eq!(form_of(&list("x", &[2]))["requestedSchema"]["properties"]["ticks"]["default"], json!(["CHARLIE"]));
    assert_eq!(form_of(&list("x", &[0, 1]))["requestedSchema"]["properties"]["ticks"]["default"], json!(["ALPHA", "BRAVO"]));
    // The row for words and the row that ends the question are not offers; a list that has no row for words has no line for them either.
    let mut no_words = first.clone();
    no_words["options"] = json!(["ALPHA", "BRAVO", "CHARLIE", DONE]);
    no_words["markableCount"] = json!(3);
    let properties = form_of(&no_words)["requestedSchema"]["properties"].clone();
    assert_eq!(properties["ticks"]["items"]["oneOf"].as_array().map(Vec::len), Some(3));
    assert!(properties.get("ticks__other").is_none(), "{properties}");
    // A row that says more than its words keeps what it says.
    let mut noted = first.clone();
    noted["optionDetails"] = json!([{"description": "the first letter"}, {}, {"description": "the third"}]);
    let one_of = form_of(&noted)["requestedSchema"]["properties"]["ticks"]["items"]["oneOf"].clone();
    assert_eq!(one_of[0]["description"], "the first letter");
    assert!(one_of[1].get("description").is_none());
    assert_eq!(one_of[2]["description"], "the third");
}

#[test]
fn a_select_that_does_not_say_how_many_rows_can_be_ticked_is_a_choice_of_one_as_it_was() {
    let plain = json!({"type": "extension_ui_request", "id": "p1", "method": "select", "title": "Which?", "options": ["a", "b", "c"]});
    let plain_form = form_of(&plain);
    assert_eq!(plain_form["requestedSchema"]["properties"]["value"]["enum"], json!(["a", "b", "c"]));
    for (key, value) in [
        ("markableCount", json!("two")),
        ("markableCount", json!(0)),
        ("markableCount", json!(3)),
        ("markableCount", json!(30)),
        ("markableCount", json!(-1)),
        ("markableCount", json!(null)),
        ("checkedIndices", json!([0])),
        ("checkedIndices", json!("none")),
        ("selectionMarker", json!("checkbox")),
    ] {
        let mut frame = plain.clone();
        frame[key] = value.clone();
        assert_eq!(form_of(&frame), plain_form, "{key}: {value}");
        let request: ExtensionUiRequest = serde_json::from_value(frame).expect("a frame that is read");
        let answer = elicitation_reply_to_extension_ui("p1", &request, &json!({"action": "accept", "content": {"value": "b"}}));
        assert_eq!(serde_json::to_value(&answer).unwrap(), said("p1", "b"), "{key}: {value}");
    }
}

// ---- the picks

#[test]
fn a_card_sent_with_two_ticks_and_a_line_makes_the_picks_of_the_recording_one_for_each_frame_and_ends_the_card() {
    let (omp, host) = (recorded('<'), recorded('>'));
    let mut wired = thread_of("omp-ticks-send");
    omp_writes(&mut wired, &omp[0]);
    let (ask, ..) = the_card(&mut wired);
    // Only the first pick goes at once: the rest are made as omp asks the list again.
    let mut written = person_sends(&mut wired, ask, &[0, 1], Some("my own line"));
    assert_eq!(written, host[..1]);
    assert!(wired.bridge.is_picking());
    for frame in &omp[1..] {
        written.extend(omp_writes(&mut wired, frame));
    }
    assert_eq!(written, host, "ALPHA, BRAVO, Other, the line, Done selecting: what the recording says, and nothing else");
    assert!(!wired.bridge.is_picking(), "the last pick ends the question");
    assert_eq!(wired.bridge.pending_elicit_count(), 0);
    assert!(wired.talk.asks_is_empty(), "no card is left");
    let told = wired.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: true, .. } if *id == ask)),
        "the Thread is told that the card is answered, and the card is not asked again: {told:?}"
    );
    assert!(cards(&told).is_empty(), "no second card: {told:?}");
}

#[test]
fn the_ticks_of_the_card_are_made_from_the_ticks_that_stand_and_the_ones_to_take_off_are_picked_again() {
    // The third offer stands ticked, and the person ticks the first and takes the third off.
    let mut wired = thread_of("omp-ticks-untick");
    omp_writes(&mut wired, &list("a1", &[2]));
    let (ask, ..) = the_card(&mut wired);
    let mut written = person_sends(&mut wired, ask, &[0], None);
    written.extend(omp_writes(&mut wired, &list("a2", &[0, 2])));
    written.extend(omp_writes(&mut wired, &list("a3", &[0])));
    assert_eq!(written, [said("a1", "ALPHA"), said("a2", "CHARLIE"), said("a3", DONE)]);
    assert!(!wired.bridge.is_picking());
}

#[test]
fn the_row_that_ends_the_question_is_picked_by_the_words_of_the_frame_that_asks_it() {
    let mut wired = thread_of("omp-ticks-done-words");
    omp_writes(&mut wired, &list("d1", &[]));
    let (ask, ..) = the_card(&mut wired);
    let mut written = person_sends(&mut wired, ask, &[0], None);
    // omp words the last row another way in the list that it asks next: the row that ends the question is the one of THAT frame.
    let mut next = list("d2", &[0]);
    next["options"][4] = json!("Done (1 selected)");
    written.extend(omp_writes(&mut wired, &next));
    assert_eq!(written, [said("d1", "ALPHA"), said("d2", "Done (1 selected)")]);
    assert!(!wired.bridge.is_picking());
}

#[test]
fn a_card_that_leaves_the_ticks_as_they_stand_ends_the_question_at_once_with_the_row_that_ends_it() {
    let mut wired = thread_of("omp-ticks-keep");
    omp_writes(&mut wired, &list("k1", &[2]));
    let (ask, ..) = the_card(&mut wired);
    assert_eq!(person_sends(&mut wired, ask, &[2], None), [said("k1", DONE)]);
    assert!(!wired.bridge.is_picking(), "no picks are left to make");
    assert_eq!(wired.bridge.pending_elicit_count(), 0);
    // Words that are only blanks are no words: there is no row for them to pick.
    omp_writes(&mut wired, &list("k2", &[]));
    let (ask, ..) = the_card(&mut wired);
    let mut written = person_sends(&mut wired, ask, &[1], Some("   "));
    written.extend(omp_writes(&mut wired, &list("k3", &[1])));
    assert_eq!(written, [said("k2", "BRAVO"), said("k3", DONE)]);
}

#[test]
fn words_alone_pick_the_row_for_words_and_answer_its_input() {
    let mut wired = thread_of("omp-ticks-words");
    omp_writes(&mut wired, &list("w1", &[]));
    let (ask, ..) = the_card(&mut wired);
    let mut written = person_sends(&mut wired, ask, &[], Some("only mine"));
    assert_eq!(written, [said("w1", "Other (type your own)")]);
    let input = json!({"type": "extension_ui_request", "id": "w2", "method": "input", "title": format!("{QUESTION}\n\nOptions")});
    written.extend(omp_writes(&mut wired, &input));
    written.extend(omp_writes(&mut wired, &list("w3", &[3])));
    assert_eq!(written, [said("w1", "Other (type your own)"), said("w2", "only mine"), said("w3", DONE)]);
}

// ---- what ends the picking

#[test]
fn a_stop_in_the_middle_answers_the_next_frame_cancelled_and_leaves_no_frame_unanswered() {
    let (omp, host) = (recorded('<'), recorded('>'));
    let mut wired = thread_of("omp-ticks-stop");
    omp_writes(&mut wired, &omp[0]);
    let (ask, ..) = the_card(&mut wired);
    let mut written = person_sends(&mut wired, ask, &[0, 1], Some("my own line"));
    written.extend(omp_writes(&mut wired, &omp[1]));
    assert_eq!(written, host[..2], "ALPHA and BRAVO were picked");
    // Stop: the agent is told to stop, and the list that it asks next is answered `cancelled` and not with the pick of the row for words.
    let before = wired.omp.got.len();
    wired.talk.says(chat::Input::Cancel);
    wired.run();
    assert!(wired.talk.sent.iter().any(|line| line["method"] == "session/cancel"), "the turn was stopped: {:?}", wired.talk.sent);
    assert!(answers_since(&wired, before).is_empty(), "nothing waits for an answer at the time of the Stop");
    let last = omp_writes(&mut wired, &omp[2]);
    assert_eq!(last, [json!({"type": "extension_ui_response", "id": "15d49fa671cad756", "cancelled": true})]);
    assert!(!wired.bridge.is_picking());
    assert_eq!(wired.bridge.pending_elicit_count(), 0, "no frame was left unanswered");
    assert!(wired.talk.asks_is_empty());
}

#[test]
fn a_stop_before_the_card_is_sent_answers_the_first_frame_cancelled() {
    let mut wired = thread_of("omp-ticks-stop-first");
    omp_writes(&mut wired, &recorded('<')[0]);
    the_card(&mut wired);
    let before = wired.omp.got.len();
    wired.talk.says(chat::Input::Cancel);
    wired.run();
    assert_eq!(answers_since(&wired, before), [json!({"type": "extension_ui_response", "id": FIRST_ID, "cancelled": true})]);
    assert!(!wired.bridge.is_picking());
    assert_eq!(wired.bridge.pending_elicit_count(), 0);
    assert!(wired.talk.asks_is_empty());
}

#[test]
fn a_stop_with_the_words_picked_answers_their_input_cancelled() {
    let (omp, host) = (recorded('<'), recorded('>'));
    let mut wired = thread_of("omp-ticks-stop-input");
    omp_writes(&mut wired, &omp[0]);
    let (ask, ..) = the_card(&mut wired);
    let mut written = person_sends(&mut wired, ask, &[0, 1], Some("my own line"));
    for frame in &omp[1..3] {
        written.extend(omp_writes(&mut wired, frame));
    }
    assert_eq!(written, host[..3], "the row for words was picked");
    wired.talk.says(chat::Input::Cancel);
    wired.run();
    assert_eq!(omp_writes(&mut wired, &omp[3]), [json!({"type": "extension_ui_response", "id": "15d49fa6f00ad757", "cancelled": true})]);
    assert!(!wired.bridge.is_picking());
    assert_eq!(wired.bridge.pending_elicit_count(), 0);
}

#[test]
fn a_list_that_is_not_as_the_picks_made_it_ends_the_picking_and_is_a_card_for_the_person() {
    let mut wired = thread_of("omp-ticks-lost");
    omp_writes(&mut wired, &list("l1", &[]));
    let (ask, ..) = the_card(&mut wired);
    assert_eq!(person_sends(&mut wired, ask, &[0, 1], None), [said("l1", "ALPHA")]);
    // omp asks again, but with BRAVO ticked and not ALPHA: it is not the list that the pick made, and nobody answers for the person.
    assert!(omp_writes(&mut wired, &list("l2", &[1])).is_empty());
    assert!(!wired.bridge.is_picking());
    let (_, _, offers, shape) = the_card(&mut wired);
    assert_eq!((offers, shape.picked), (vec!["ALPHA".to_string(), "BRAVO".into(), "CHARLIE".into()], vec![1]));
    assert_eq!(wired.bridge.pending_elicit_count(), 1);
}

#[test]
fn another_question_with_the_same_rows_is_not_answered_for_the_person() {
    let mut wired = thread_of("omp-ticks-other-question");
    omp_writes(&mut wired, &list("o1", &[]));
    let (ask, ..) = the_card(&mut wired);
    assert_eq!(person_sends(&mut wired, ask, &[0], None), [said("o1", "ALPHA")]);
    // The next frame has the ticks that the pick made, but it asks something else.
    let mut other = list("o2", &[0]);
    other["title"] = json!("Which others?\n\n(1 selected) Options");
    assert!(omp_writes(&mut wired, &other).is_empty(), "no pick is made for a question that was not answered");
    assert!(!wired.bridge.is_picking());
    let (_, title, ..) = the_card(&mut wired);
    assert_eq!(title, "Which others?");
}

#[test]
fn the_end_of_the_turn_and_a_frame_that_omp_takes_back_end_the_picking() {
    for ending in [
        json!({"type": "agent_end", "messages": []}),
        json!({"type": "extension_ui_request", "id": "t9", "method": "cancel", "targetId": "t1"}),
    ] {
        let mut wired = thread_of("omp-ticks-ends");
        omp_writes(&mut wired, &list("t1", &[]));
        let (ask, ..) = the_card(&mut wired);
        assert_eq!(person_sends(&mut wired, ask, &[0, 1], None), [said("t1", "ALPHA")]);
        assert!(wired.bridge.is_picking());
        omp_writes(&mut wired, &ending);
        assert!(!wired.bridge.is_picking(), "{ending}");
    }
}

#[test]
fn a_card_that_is_given_up_answers_omp_cancelled_and_starts_no_picking() {
    let mut wired = thread_of("omp-ticks-given-up");
    omp_writes(&mut wired, &recorded('<')[0]);
    let (ask, ..) = the_card(&mut wired);
    let before = wired.omp.got.len();
    // Skip is the answer of no choice.
    wired.talk.says(chat::Input::Answer { ask, choice: None });
    wired.run();
    assert_eq!(answers_since(&wired, before), [json!({"type": "extension_ui_response", "id": FIRST_ID, "cancelled": true})]);
    assert!(!wired.bridge.is_picking());
}

// ---- the count that omp 19.0.0 words in front of the question

/// What a real omp 19.0.0 wrote on 2026-12-09 for the same question (its `ask` tool with the switch for many on, in a private home, through the local router): the count of the ticked
/// rows comes in FRONT of the question (`(1 selected) Which of these do you want?`) and no paragraph names the list, so the question did not read the same in two frames of one list, the
/// bridge took the second frame for another question and the person was given a new card for every tick (the run answered fifteen). `<` is a line that omp wrote and `>` the answer of a host
/// that ticks ALPHA and BRAVO and writes a line of its own (the run's own answers after the second frame were those of a host that kept answering the new cards).
const WIRE_19_0_0: &str = r##"
< {"type":"extension_ui_request","id":"15ed868e3a0e91ac","method":"select","title":"Which of these do you want?","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":0,"selectionMarker":"checkbox","checkedIndices":[],"markableCount":4}
> {"type":"extension_ui_response","id":"15ed868e3a0e91ac","value":"ALPHA"}
< {"type":"extension_ui_request","id":"15ed868e93ce91ad","method":"select","title":"(1 selected) Which of these do you want?","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":0,"selectionMarker":"checkbox","checkedIndices":[0],"markableCount":4}
> {"type":"extension_ui_response","id":"15ed868e93ce91ad","value":"BRAVO"}
< {"type":"extension_ui_request","id":"15ed868f444e91ae","method":"select","title":"(2 selected) Which of these do you want?","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":1,"selectionMarker":"checkbox","checkedIndices":[0,1],"markableCount":4}
> {"type":"extension_ui_response","id":"15ed868f444e91ae","value":"Other (type your own)"}
< {"type":"extension_ui_request","id":"15ed8690044e91af","method":"input","title":"Which of these do you want?"}
> {"type":"extension_ui_response","id":"15ed8690044e91af","value":"my own line"}
< {"type":"extension_ui_request","id":"15ed8690048e91b0","method":"select","title":"(3 selected) Which of these do you want?","options":["ALPHA","BRAVO","CHARLIE","Other (type your own)","\uf00c Done selecting"],"initialIndex":3,"selectionMarker":"checkbox","checkedIndices":[0,1,3],"markableCount":4}
> {"type":"extension_ui_response","id":"15ed8690048e91b0","value":"\uf00c Done selecting"}
"##;

/// The first list of `WIRE_19_0_0`, asked as the frame `id` with `checked` ticked.
fn list_19_0_0(id: &str, checked: &[usize]) -> Value {
    let mut frame = recorded_of(WIRE_19_0_0, '<')[0].clone();
    frame["id"] = json!(id);
    frame["checkedIndices"] = json!(checked);
    frame
}

#[test]
fn the_wire_of_omp_19_0_0_is_one_card_and_the_picks_of_the_recording_with_no_new_card_for_a_tick() {
    let (omp, host) = (recorded_of(WIRE_19_0_0, '<'), recorded_of(WIRE_19_0_0, '>'));
    let mut wired = thread_of("omp-ticks-19-0-0");
    assert!(omp_writes(&mut wired, &omp[0]).is_empty(), "omp is answered when the person has answered, and not before");
    let (ask, _, offers, shape) = the_card(&mut wired);
    assert_eq!(offers, ["ALPHA", "BRAVO", "CHARLIE"]);
    assert!(shape.multi, "a choice of many: {shape:?}");
    let mut written = person_sends(&mut wired, ask, &[0, 1], Some("my own line"));
    assert_eq!(written, host[..1], "only the first pick goes at once");
    for frame in &omp[1..] {
        written.extend(omp_writes(&mut wired, frame));
        assert!(cards(&wired.heard()).is_empty(), "no new card for the frame {frame}");
    }
    assert_eq!(written, host, "ALPHA, BRAVO, Other, the line, Done selecting: one answer for each frame, as the recording went");
    assert!(!wired.bridge.is_picking(), "the last pick ends the question");
    assert_eq!(wired.bridge.pending_elicit_count(), 0);
    assert!(wired.talk.asks_is_empty(), "no card is left");
}

#[test]
fn a_count_in_front_of_the_question_or_of_the_line_after_its_context_is_no_part_of_the_cards_title() {
    for (title, shown) in [
        ("(1 selected) Which of these do you want?", "Which of these do you want?"),
        ("(12 selected) Which of these do you want?", "Which of these do you want?"),
        ("Pick what you need.\n\n(1 selected) Which of these do you want?", "Pick what you need.\n\nWhich of these do you want?"),
        ("(1 selected) Which of these do you want?\n\n(1 selected) Options", "Which of these do you want?"),
        // What only looks like a count is part of the question.
        ("(Tick two) Which of these do you want?", "(Tick two) Which of these do you want?"),
        ("(x selected) Which of these do you want?", "(x selected) Which of these do you want?"),
        ("(1 selected)Which of these do you want?", "(1 selected)Which of these do you want?"),
    ] {
        let mut wired = thread_of("omp-ticks-title-count");
        let mut frame = list_19_0_0("c1", &[2]);
        frame["title"] = json!(title);
        omp_writes(&mut wired, &frame);
        let (_, card_title, ..) = the_card(&mut wired);
        assert_eq!(card_title, shown, "the title {title:?}");
    }
}

#[test]
fn a_list_that_asks_another_question_with_a_count_in_front_is_still_a_card_for_the_person() {
    let mut wired = thread_of("omp-ticks-other-counted");
    omp_writes(&mut wired, &list_19_0_0("o1", &[]));
    let (ask, ..) = the_card(&mut wired);
    assert_eq!(person_sends(&mut wired, ask, &[0], None), [said("o1", "ALPHA")]);
    // The next list has the ticks that the pick made and a count in front, but it asks something else.
    let mut other = list_19_0_0("o2", &[0]);
    other["title"] = json!("(1 selected) Which others?");
    assert!(omp_writes(&mut wired, &other).is_empty(), "no pick is made for a question that was not answered");
    assert!(!wired.bridge.is_picking());
    let (_, title, ..) = the_card(&mut wired);
    assert_eq!(title, "Which others?");
}
