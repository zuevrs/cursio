//! What the protocol of an agent may change without the Thread changing a row. The next release of an agent adds a field to an object, tells a call twice, cuts its words in other
//! places, or names a session that is not this Thread's: none of that is the person's doing, and none of it is to move a row. Each recording of `captures/` is run through the engine as
//! it was recorded and again with one such change made in the lines of the agent; the rows of the two Threads are held against each other, and the recordings where they part are
//! said together, each with the first row that differs, so that one run says how far a change reaches.
//!
//! A change that a row is to follow on purpose is left out of the change, and the reason is where the change is made.

use super::*;
use crate::wire::AgentState;
use std::collections::HashSet;

/// The field that a later protocol may add to any object, and that nothing here has a name for.
const LATER: &str = "zzLater";

/// The fields of an object where the agent writes what it likes: its own words of a call's input and output, and its notes. A field added there is a change of the agent's own words.
const FREE: [&str; 4] = ["rawInput", "rawOutput", "_meta", "data"];

/// What a change is told of the recording that it is made in.
struct Recording {
    /// The session that the recording began.
    main: String,
    /// The calls that the agent's own requests name, its asks: the Thread holds each of them from its ask on, whichever session the agent's words about it name (`Engine::holds_asked_call`).
    asked: HashSet<String>,
}

/// What a change makes of one step of a recording, given the recording: the steps that stand where the step stood.
type Drift = fn(&Step, &Recording) -> Vec<Step>;

/// A step, as it is (a step is not `Clone`).
fn kept(step: &Step) -> Step {
    match step {
        Step::Agent(line) => Step::Agent(line.clone()),
        Step::Reply { method, nth, body } => Step::Reply { method: method.clone(), nth: *nth, body: body.clone() },
        Step::Say(words) => Step::Say(words.clone()),
        Step::Stop => Step::Stop,
        Step::Answer { request, option } => Step::Answer { request: request.clone(), option: option.clone() },
        Step::Wait(secs) => Step::Wait(*secs),
    }
}

/// No change at all.
fn as_recorded(step: &Step, _: &Recording) -> Vec<Step> {
    vec![kept(step)]
}

/// The ids of the calls that the agent's requests name: what an ask is about is told in the request, as a call with an id, wherever in the request it stands.
fn asked_calls(steps: &[Step]) -> HashSet<String> {
    fn named(value: &Value, ids: &mut HashSet<String>) {
        match value {
            Value::Object(fields) => {
                for (key, inner) in fields {
                    match inner.as_str() {
                        Some(id) if key == "toolCallId" => {
                            ids.insert(id.to_string());
                        }
                        _ => named(inner, ids),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| named(item, ids)),
            _ => {}
        }
    }
    let mut ids = HashSet::new();
    for step in steps {
        if let Step::Agent(line) = step {
            if line["method"] != "session/update" {
                named(line, &mut ids);
            }
        }
    }
    ids
}

/// The steps of a recording with `drift` made in each.
fn drifted(steps: &[Step], drift: Drift) -> Vec<Step> {
    let recording = Recording { main: main_session(steps), asked: asked_calls(steps) };
    steps.iter().flat_map(|step| drift(step, &recording)).collect()
}

/// The steps as text, to say whether a change changed any of them.
fn written(steps: &[Step]) -> String {
    let lines: Vec<String> = steps
        .iter()
        .map(|step| match step {
            Step::Agent(line) => format!("agent {line}"),
            Step::Reply { method, nth, body } => format!("reply {method} {nth} {body}"),
            Step::Say(words) => format!("say {words}"),
            Step::Stop => "stop".to_string(),
            Step::Answer { request, option } => format!("answer {request} {option}"),
            Step::Wait(secs) => format!("wait {secs}"),
        })
        .collect();
    lines.join("\n")
}

/// What a Thread of `case` holds after `steps`: each row of its log as it is written out, and the kinds of update that nothing here reads that it heard.
fn thread_after(case: &Case, steps: &[Step]) -> (Vec<String>, Vec<(String, u32)>) {
    let mut rig = Rig::new(case.vendor, None);
    rig.run(steps);
    (rig.log.items.iter().map(|item| format!("{item:?}")).collect(), rig.talk.engine.unheard_kinds())
}

/// Where two lists of rows part: the first row that is not the same, each side cut to what a line of a report holds.
fn first_difference(left: &[String], right: &[String]) -> String {
    let at = (0..left.len().max(right.len())).find(|&at| left.get(at) != right.get(at)).unwrap_or(0);
    let row = |rows: &[String]| rows.get(at).map_or("nothing".to_string(), |row| crate::graphemes::head(row, 150).to_string());
    format!("row {at} (of {} and {}): {} | {}", left.len(), right.len(), row(left), row(right))
}

/// The recordings that `before` and `after` change at all, and of those the ones whose rows are not the same with the one as with the other, each with the first row that differs.
fn sweep(before: Drift, after: Drift) -> (usize, Vec<String>) {
    let (mut changed, mut parted) = (0, Vec::new());
    for case in CASES {
        let steps = steps_of(&read(case.name));
        let (left, right) = (drifted(&steps, before), drifted(&steps, after));
        if written(&left) == written(&right) {
            continue;
        }
        changed += 1;
        let (rows_left, _) = thread_after(case, &left);
        let (rows_right, _) = thread_after(case, &right);
        if rows_left == rows_right {
            continue;
        }
        // A replay that is not the same twice parts from itself: that is no doing of the change.
        if thread_after(case, &left).0 != rows_left {
            parted.push(format!("{}: the replay is not the same twice", case.name));
            continue;
        }
        parted.push(format!("{}: {}", case.name, first_difference(&rows_left, &rows_right)));
    }
    (changed, parted)
}

/// A change that leaves every row where it was: it was made in at least `least` recordings, and in none of them do the rows part.
fn leaves_the_rows(what: &str, drift: Drift, least: usize) {
    let (changed, parted) = sweep(as_recorded, drift);
    assert!(parted.is_empty(), "{what}: the rows of {} of {changed} recordings are not the same:\n{}", parted.len(), parted.join("\n"));
    assert!(changed >= least, "{what}: only {changed} recordings have anything for it to change, and it proves little where it changes so few");
}

// ---- a field that nothing knows

/// What a later protocol adds: an object with a list, a null, a text and an object of its own in it.
fn later() -> Value {
    json!({"list": [1, null, "x"], "deeper": {"flag": true}})
}

/// `value` with the field in it, if it is an object.
fn with_later(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.insert(LATER.to_string(), later());
    }
}

/// Whether `update` is a word for a call (`tool_call_update`), which is left out of the change at its top: a word for a call that its turn did not make (an agent says again how a call of the turn
/// before stands, once the next message has begun another turn) is no call of this turn when it says nothing but the call and how it stands, or nothing that the call did not say before, and a
/// field that nothing here knows is something more that it says (`Transcript::tool_call`). The protocol has the same ten fields for a call in each version of `schema/`, and a later field of an
/// agent's own goes in `_meta`; the unit tests of `drift_turns.rs` hold the words of a call at work to the change, and what the call holds is changed here as everywhere.
fn is_word_for_call(update: &Value) -> bool {
    update["sessionUpdate"] == "tool_call_update"
}

/// The field in the objects that are about the protocol itself: the line, its parameters or its result, and the update (but not a word for a call, `is_word_for_call`).
fn at_the_top(step: &Step, _: &Recording) -> Vec<Step> {
    let mut step = kept(step);
    if let Step::Agent(line) | Step::Reply { body: line, .. } = &mut step {
        for key in ["params", "result"] {
            if let Some(inner) = line.get_mut(key) {
                if let Some(update) = inner.get_mut("update").filter(|update| !is_word_for_call(update)) {
                    with_later(update);
                }
                with_later(inner);
            }
        }
        with_later(line);
    }
    vec![step]
}

/// The field in `value` and in every object under it, but not in what the agent writes as it likes (`FREE`), not at the top of a word for a call (`is_word_for_call`), and not as one more
/// name in the `properties` of a form: the keys of that object are the fields of the form, so a key added there is another question to the person, and no change of the protocol.
fn sprinkle(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, inner) in fields.iter_mut() {
                if FREE.contains(&key.as_str()) {
                    continue;
                }
                match (key.as_str(), inner) {
                    ("properties", Value::Object(named)) => named.values_mut().for_each(sprinkle),
                    (_, inner) => sprinkle(inner),
                }
            }
            if fields.get("sessionUpdate").and_then(Value::as_str) != Some("tool_call_update") {
                fields.insert(LATER.to_string(), later());
            }
        }
        Value::Array(items) => items.iter_mut().for_each(sprinkle),
        _ => {}
    }
}

/// The field in every object of every line of the agent: the blocks of a call's content, its places, the steps of a plan, the offers of a question, the settings and what an answer holds.
fn everywhere(step: &Step, _: &Recording) -> Vec<Step> {
    let mut step = kept(step);
    if let Step::Agent(line) | Step::Reply { body: line, .. } = &mut step {
        sprinkle(line);
    }
    vec![step]
}

#[test]
fn a_field_that_nothing_knows_on_a_line_its_parameters_and_its_update_changes_no_row_of_any_recording() {
    leaves_the_rows("an unknown field at the top of each line", at_the_top, 100);
}

#[test]
fn a_field_that_nothing_knows_in_every_object_of_every_line_changes_no_row_of_any_recording() {
    leaves_the_rows("an unknown field in every object", everywhere, 100);
}

// ---- a call told twice

/// Whether `line` is an update of one of `kinds` with no `_meta`: what a `_meta` holds may be what is added to the words before (the output of a command, as it is printed), and told twice is
/// then more words and not the same ones.
fn update_of(line: &Value, kinds: &[&str]) -> bool {
    line["method"] == "session/update"
        && line["params"]["update"]["sessionUpdate"].as_str().is_some_and(|kind| kinds.contains(&kind))
        && line["params"]["update"].get("_meta").is_none()
}

/// The step as many times as it was said, twice, where it is an update of one of `kinds`.
fn told_twice(kinds: &[&str], step: &Step) -> Vec<Step> {
    match step {
        Step::Agent(line) if update_of(line, kinds) => vec![kept(step), kept(step)],
        _ => vec![kept(step)],
    }
}

/// Each call and each word of a call, said again at once.
fn calls_twice(step: &Step, _: &Recording) -> Vec<Step> {
    told_twice(&["tool_call", "tool_call_update"], step)
}

/// Each report of how things stand (the plan, the count, the commands, the mode, the settings, the title), said again at once.
fn states_twice(step: &Step, _: &Recording) -> Vec<Step> {
    told_twice(&["plan", "usage_update", "available_commands_update", "current_mode_update", "config_option_update", "session_info_update"], step)
}

#[test]
fn a_call_and_the_words_of_a_call_told_twice_make_no_row_more_in_any_recording() {
    leaves_the_rows("each call told twice", calls_twice, 70);
}

#[test]
fn a_report_of_how_things_stand_told_twice_makes_no_row_more_in_any_recording() {
    leaves_the_rows("each report of how things stand told twice", states_twice, 100);
}

// ---- words told in other pieces

/// Whether the words open in a bracket: the engine reads a line of that form as the program's own and no part of what the agent says (Gemini CLI says a change of its mode as the one piece
/// `[MODE_UPDATE] plan`, and a thought of one bracketed line is a status that is kept quietly), which it can do only of the piece that says all of it.
fn is_read_whole(words: &str) -> bool {
    words.trim_start().starts_with('[')
}

/// Each piece of what the agent says or thinks, cut in two where its middle is: a stream of words has no fixed place to be cut at. A piece that carries a note of its own, a picture or
/// a link is left whole: what is made of it is made of the piece (`separated` tells a picture from the words about it). So are the words that the engine reads whole (`is_read_whole`).
fn in_pieces(step: &Step, _: &Recording) -> Vec<Step> {
    let Step::Agent(line) = step else { return vec![kept(step)] };
    if !update_of(line, &["agent_message_chunk", "agent_thought_chunk"]) {
        return vec![kept(step)];
    }
    let content = &line["params"]["update"]["content"];
    let plain = content["type"] == "text" && content.as_object().is_some_and(|fields| fields.len() == 2);
    let Some(words) = content["text"]
        .as_str()
        .filter(|words| plain && words.chars().count() >= 2 && !words.contains("![") && !words.contains("file://") && !is_read_whole(words))
    else {
        return vec![kept(step)];
    };
    let cut = words.char_indices().nth(words.chars().count() / 2).map_or(0, |(at, _)| at);
    [&words[..cut], &words[cut..]]
        .iter()
        .map(|part| {
            let mut piece = line.clone();
            piece["params"]["update"]["content"]["text"] = json!(*part);
            Step::Agent(piece)
        })
        .collect()
}

#[test]
fn words_that_come_in_other_pieces_are_the_same_rows_in_any_recording() {
    leaves_the_rows("each piece of words cut in two", in_pieces, 80);
}

// ---- another session, and none

/// Whether `line` is an update of the session that the recording began.
fn of_the_main_session(line: &Value, recording: &Recording) -> bool {
    line["method"] == "session/update" && line["params"]["sessionId"] == recording.main.as_str()
}

/// Whether `line` is a word for a call that an ask of the agent was about. The Thread holds such a call from the ask: what the agent says of it, whichever session it names, is what ends its row
/// (`Engine::updated`). That is the engine's way and no crossing of Threads, so a change of session leaves it where it stands.
fn of_an_asked_call(line: &Value, recording: &Recording) -> bool {
    let update = &line["params"]["update"];
    matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")) && update["toolCallId"].as_str().is_some_and(|id| recording.asked.contains(id))
}

/// Whether `line` is an update that a change of session moves: one of the session of the recording that is no word for an asked call.
fn is_moved_by_a_change_of_session(line: &Value, recording: &Recording) -> bool {
    of_the_main_session(line, recording) && !of_an_asked_call(line, recording)
}

/// Each update of the session, said of a session that is not this Thread's.
fn as_another_thread(step: &Step, recording: &Recording) -> Vec<Step> {
    match step {
        Step::Agent(line) if is_moved_by_a_change_of_session(line, recording) => {
            let mut other = line.clone();
            other["params"]["sessionId"] = json!("zzAnotherThread");
            vec![Step::Agent(other)]
        }
        _ => vec![kept(step)],
    }
}

/// Each update of the session, not said at all.
fn dropped(step: &Step, recording: &Recording) -> Vec<Step> {
    match step {
        Step::Agent(line) if is_moved_by_a_change_of_session(line, recording) => Vec::new(),
        _ => vec![kept(step)],
    }
}

/// Each update of the session, with no session named: an update that names none is the Thread's own.
fn unnamed(step: &Step, recording: &Recording) -> Vec<Step> {
    match step {
        Step::Agent(line) if of_the_main_session(line, recording) => {
            let mut bare = line.clone();
            if let Some(params) = bare["params"].as_object_mut() {
                params.remove("sessionId");
            }
            vec![Step::Agent(bare)]
        }
        _ => vec![kept(step)],
    }
}

#[test]
fn what_is_said_of_another_session_is_in_no_row_of_any_recording() {
    let (changed, parted) = sweep(dropped, as_another_thread);
    assert!(parted.is_empty(), "the rows of {} of {changed} recordings hold what was said of another session:\n{}", parted.len(), parted.join("\n"));
    assert!(changed >= 100, "only {changed} recordings have an update to say of another session");
}

#[test]
fn an_update_that_names_no_session_is_the_threads_own_in_every_recording() {
    leaves_the_rows("each update with no session named", unnamed, 100);
}

// ---- what the engine has a name for

#[test]
fn every_update_of_every_recording_is_of_a_kind_that_the_engine_has_a_name_for() {
    let mut new = Vec::new();
    for case in CASES {
        let (_, kinds) = thread_after(case, &steps_of(&read(case.name)));
        if !kinds.is_empty() {
            new.push(format!("{}: {kinds:?}", case.name));
        }
    }
    assert!(new.is_empty(), "{} recordings hold updates of a kind that the engine counts as new:\n{}", new.len(), new.join("\n"));
}

// ---- how a turn ends

/// How each reason that ends a turn is told, whichever the agent: what the footer says of the turn and the state that the pane is told.
const REASONS: [(&str, chat::How, AgentState); 5] = [
    ("end_turn", chat::How::Fine, AgentState::Done),
    ("cancelled", chat::How::Stopped, AgentState::Done),
    ("max_tokens", chat::How::Stopped, AgentState::Done),
    ("max_turn_requests", chat::How::Stopped, AgentState::Done),
    ("refusal", chat::How::Failed, AgentState::Error),
];

/// What a Thread of `vendor`'s agent that was sent one message is told of the turn's end when the agent answers the message with `result`: the way of each footer, the state that the
/// pane was last told, and what the replay could not do.
fn told_end(vendor: VendorId, result: Value) -> (Vec<chat::How>, Option<AgentState>, Vec<String>) {
    let mut rig = Rig::new(vendor, None);
    let answer = |method: &str, result: Value| Step::Reply { method: method.to_string(), nth: 0, body: json!({"jsonrpc": "2.0", "result": result}) };
    rig.play(&answer("initialize", json!({"protocolVersion": 1, "agentInfo": {"name": "stand-in"}, "agentCapabilities": {}, "authMethods": []})));
    rig.play(&answer("session/new", json!({"sessionId": "s1"})));
    rig.play(&Step::Say("go".to_string()));
    rig.play(&answer("session/prompt", result));
    let ways = rig.log.items.iter().filter_map(|item| if let chat::Item::Footer { how, .. } = item { Some(*how) } else { None }).collect();
    let state = rig.talk.told.iter().rev().find_map(|told| told.state);
    (ways, state, rig.left_out.clone())
}

/// The agents that have recordings here, one of each.
fn agents_with_recordings() -> Vec<VendorId> {
    let mut vendors: Vec<VendorId> = CASES.iter().map(|case| case.vendor).collect();
    vendors.sort_by_key(|vendor| vendor.spec().key);
    vendors.dedup();
    vendors
}

#[test]
fn every_agent_that_has_recordings_ends_a_turn_as_the_protocol_names_each_reason() {
    let mut wrong = Vec::new();
    for vendor in agents_with_recordings() {
        for (reason, how, state) in REASONS {
            let (ways, told, left) = told_end(vendor, json!({"stopReason": reason}));
            if ways != [how] || told != Some(state) || !left.is_empty() {
                wrong.push(format!("{} {reason}: footers {ways:?} (want {how:?}), state {told:?} (want {state:?}), left out {left:?}", vendor.spec().key));
            }
        }
    }
    assert!(wrong.is_empty(), "{} ways of ending a turn are not the protocol's:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn an_answer_with_no_reason_is_an_ordinary_end_and_a_reason_nobody_knows_is_a_stop_for_every_agent_that_has_recordings() {
    let mut wrong = Vec::new();
    for vendor in agents_with_recordings() {
        for (what, result, how, state) in [
            ("no reason", json!({}), chat::How::Fine, AgentState::Done),
            ("a null reason", json!({"stopReason": null}), chat::How::Fine, AgentState::Done),
            ("a blank reason", json!({"stopReason": ""}), chat::How::Fine, AgentState::Done),
            ("a reason of a later protocol", json!({"stopReason": "paused"}), chat::How::Stopped, AgentState::Done),
        ] {
            let (ways, told, left) = told_end(vendor, result);
            if ways != [how] || told != Some(state) || !left.is_empty() {
                wrong.push(format!("{} {what}: footers {ways:?} (want {how:?}), state {told:?} (want {state:?}), left out {left:?}", vendor.spec().key));
            }
        }
    }
    assert!(wrong.is_empty(), "{} ways of ending a turn are not the ones that every agent has:\n{}", wrong.len(), wrong.join("\n"));
}
