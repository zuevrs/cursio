//! The conversation against what the agents really told the Thread. The turns of `fixtures` are what each adapter is believed to tell; here the recordings of Claude Code and Codex
//! (`src/acp/tests/captures`) and the corpus trace of omp (`src/vendors/traces/omp`) are run through the engine that the Thread lives on, with the person's own words in them as the moves of the
//! conversation, and what the tap makes of each turn is held against what the wire itself says the agent's last words of that turn were. Where a real turn ends in a way that a stand-in does
//! not, this is where it shows.

use super::super::*;
use crate::chat::Event;
use crate::testkit::acp::capture_rows::{Rig, Step, read, recordings_of, steps_of, steps_of_corpus};
use crate::vendors::VendorId;
use serde_json::{Value, json};

/// One turn of a replay: the words that were said, what the wire says the end of the agent's answer was, how the wire ended the turn, and what the tap told.
struct Turn {
    said: String,
    wire: Option<Wire>,
    seen: Vec<Seen>,
}

/// What the wire says of one turn: the words that the agent said last, and how it ended the turn.
struct Wire {
    last: String,
    stop: String,
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the wire says of the turn that begins at `steps[from]`, which is a `Say`: the agent's last words (a message that follows a call, a question or a try again, and none of the
/// earlier ones; a plan that follows the words, or a message with no words in it, is no step of the agent, so they stand when nothing is said after it) and the stop reason of the prompt
/// that the turn ends with; none where the recording ends before the prompt is answered.
// Mended to the new fact (`reply::Said::aside`): this said that a plan clears the words before it, and the tap did the same, so the plan that the engine holds back and tells last, after
// the agent's last words, took the reply away; now the words before a plan, or before a message of white space, stand as the last ones when nothing is said after it.
fn wire_of(steps: &[Step], from: usize) -> Option<Wire> {
    let mut last = String::new();
    // What was said before a plan that came after it, and is the last words if nothing is said after the plan.
    let mut aside = String::new();
    let mut message: Option<String> = None;
    for step in &steps[from + 1..] {
        match step {
            Step::Say(_) => return None,
            Step::Reply { method, body, .. } if method == "session/prompt" => {
                let stop = body["result"]["stopReason"].as_str().unwrap_or("error").to_string();
                if squeezed(&last).is_empty() {
                    last = aside;
                }
                return Some(Wire { last, stop });
            }
            Step::Agent(line) if line["method"] == "session/request_permission" => {
                last.clear();
                aside.clear();
                message = None;
            }
            Step::Agent(line) if line["method"] == "session/update" => {
                let update = &line["params"]["update"];
                match update["sessionUpdate"].as_str().unwrap_or_default() {
                    "agent_message_chunk" => {
                        let id = update["messageId"].as_str().map(str::to_string);
                        // A message that has an id of its own is another message where the id is another; chunks with none follow one another. The one before a message with no words in it stands.
                        if id.is_some() && message.is_some() && id != message {
                            if !squeezed(&last).is_empty() {
                                aside = std::mem::take(&mut last);
                            }
                            last.clear();
                        }
                        if id.is_some() {
                            message = id;
                        }
                        let words = update["content"]["text"].as_str().unwrap_or_default();
                        if !words.trim().is_empty() {
                            aside.clear();
                        }
                        last.push_str(words);
                    }
                    "tool_call" => {
                        last.clear();
                        aside.clear();
                        message = None;
                    }
                    "plan" => {
                        if !squeezed(&last).is_empty() {
                            aside = std::mem::take(&mut last);
                        }
                        message = None;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    None
}

/// The recording replayed on the engine, and each turn of it read by the tap as the conversation reads it.
fn turns_of(vendor: VendorId, steps: &[Step]) -> Vec<Turn> {
    let mut rig = Rig::new(vendor, None);
    let mut tap = ReplyTap::new();
    let (mut taken, mut finished, mut open): (usize, Vec<Turn>, Option<Turn>) = (0, Vec::new(), None);
    let mut count = 0u32;
    let feed = |rig: &Rig, tap: &mut ReplyTap, open: &mut Option<Turn>, finished: &mut Vec<Turn>, taken: &mut usize| {
        for event in &rig.events[*taken..] {
            let seen = tap.observe(event);
            if let Some(turn) = open.as_mut() {
                let done = seen.iter().any(|seen| matches!(seen, Seen::Replied { .. } | Seen::Ended { .. } | Seen::Lost { .. }));
                turn.seen.extend(seen);
                if done {
                    finished.extend(open.take());
                }
            }
        }
        *taken = rig.events.len();
    };
    for (at, step) in steps.iter().enumerate() {
        if let Step::Say(text) = step {
            count += 1;
            // Armed before the words go, as the driver does it.
            tap.arm(TurnId::new(Call(1), count), text);
            finished.extend(open.take());
            open = Some(Turn { said: text.clone(), wire: wire_of(steps, at), seen: Vec::new() });
        }
        rig.play(step);
        feed(&rig, &mut tap, &mut open, &mut finished, &mut taken);
    }
    // The silence after the last line: a turn that the agent began by itself ends when it has been quiet.
    rig.run(&[]);
    feed(&rig, &mut tap, &mut open, &mut finished, &mut taken);
    finished.extend(open.take());
    finished
}

fn terminal(turn: &Turn) -> Vec<&Seen> {
    turn.seen.iter().filter(|seen| matches!(seen, Seen::Replied { .. } | Seen::Ended { .. } | Seen::Lost { .. })).collect()
}

/// Holds every turn of the recording that the wire ends against what the tap told of it. Returns how many turns were held.
fn held(name: &str, vendor: VendorId, steps: &[Step]) -> usize {
    let mut held = 0;
    for turn in turns_of(vendor, steps) {
        let Some(wire) = &turn.wire else { continue };
        let words = &turn.said;
        let ends = terminal(&turn);
        assert_eq!(ends.len(), 1, "{name}: the turn of {words:?} ends once for the conversation, and not otherwise: {:?}", turn.seen);
        let took = turn.seen.iter().filter(|seen| matches!(seen, Seen::Took { .. })).count();
        assert_eq!(took, 1, "{name}: the Thread shows {words:?} as a turn of its own once: {:?}", turn.seen);
        match ends[0] {
            Seen::Replied { text, .. } => {
                assert_eq!(wire.stop, "end_turn", "{name}: a reply is only read of a turn that ended well, and the wire ended {words:?} with {}", wire.stop);
                assert_eq!(squeezed(text), squeezed(&wire.last), "{name}: what is read of {words:?} is the last words of the agent on the wire");
            }
            Seen::Ended { how: How::Empty, .. } => {
                assert!(squeezed(&wire.last).is_empty(), "{name}: nothing is read of {words:?}, but the wire has the agent's last words: {:?}", wire.last);
            }
            Seen::Ended { how: How::Stopped, .. } => assert_eq!(wire.stop, "cancelled", "{name}: {words:?} is a turn that was stopped on the wire too"),
            Seen::Ended { how: How::Failed, .. } => assert_ne!(wire.stop, "end_turn", "{name}: {words:?} failed for the conversation but not on the wire"),
            Seen::Lost { why, .. } => panic!("{name}: the reply to {words:?} could not be told ({why:?}); a recording of one person's turns is told through to its end"),
            other => panic!("{name}: {other:?} is no end"),
        }
        held += 1;
    }
    held
}

#[test]
fn what_is_read_of_each_turn_of_claude_code_is_the_last_words_on_its_wire() {
    let mut turns = 0;
    for name in recordings_of("claude-") {
        turns += held(&name, VendorId::Claude, &steps_of(&read(&name)));
    }
    assert!(turns > 0, "the recordings of Claude Code hold turns that the wire ends");
}

#[test]
fn what_is_read_of_each_turn_of_codex_is_the_last_words_on_its_wire() {
    let mut turns = 0;
    for name in recordings_of("codex-") {
        turns += held(&name, VendorId::Codex, &steps_of(&read(&name)));
    }
    assert!(turns > 0, "the recordings of Codex hold turns that the wire ends");
}

#[test]
fn what_is_read_of_a_turn_of_omp_is_the_last_words_on_its_wire() {
    let turns = held("omp/omp_subagent", VendorId::Omp, &steps_of_corpus("omp/omp_subagent"));
    assert!(turns > 0, "the corpus trace of omp holds a turn that the wire ends");
}

#[test]
fn every_agent_ends_a_turn_once_in_the_recordings_as_the_stand_in_turns_do() {
    // The stand-ins end one turn with one `Done`; so must every real run of a message of the person's, and the events of a recording are held to it: no turn of it has two ends, and an end
    // that follows no start is not one of ours.
    for (vendor, names) in [(VendorId::Claude, recordings_of("claude-")), (VendorId::Codex, recordings_of("codex-"))] {
        for name in names {
            let steps = steps_of(&read(&name));
            let mut rig = Rig::new(vendor, None);
            rig.run(&steps);
            let dones = rig.events.iter().filter(|event| matches!(event, Event::Done { .. })).count();
            let starts = rig.events.iter().filter(|event| matches!(event, Event::Started)).count();
            assert!(dones <= starts, "{name}: {dones} ends of a turn for {starts} starts");
        }
    }
}

// ---- turns that an agent could tell and no recording holds

/// A line of the agent's, an update of the session that the recordings of Claude Code name `S1`.
fn update(body: Value) -> Step {
    Step::Agent(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "S1", "update": body}}))
}

/// A plan as Claude Code tells its to-do list: the whole of it, each entry with its state.
fn plan(entries: &[(&str, &str)]) -> Step {
    let entries: Vec<Value> = entries.iter().map(|(content, status)| json!({"content": content, "priority": "medium", "status": status})).collect();
    update(json!({"sessionUpdate": "plan", "entries": entries}))
}

/// The agent says `text`, a message with the id `message`.
fn words(message: &str, text: &str) -> Step {
    update(json!({"sessionUpdate": "agent_message_chunk", "messageId": message, "content": {"type": "text", "text": text}}))
}

/// The agent ends the `nth` prompt that the window sent, as it should.
fn ends(nth: usize) -> Step {
    Step::Reply { method: "session/prompt".into(), nth, body: json!({"jsonrpc": "2.0", "id": 0, "result": {"stopReason": "end_turn"}}) }
}

/// How a session of Claude Code begins in a recording, up to the first words of the person.
fn claude_begun() -> Vec<Step> {
    steps_of(&read("claude-2026-12-10-history")).into_iter().take_while(|step| !matches!(step, Step::Say(_))).collect()
}

#[test]
fn a_plan_that_comes_after_the_last_words_of_a_turn_does_not_take_the_reply_away() {
    // While a turn is at work the engine holds back a plan that has fewer entries than the one on the screen, and tells it when the turn ends: after the agent's last words and before the
    // end (`plan_hold`). A plan that the agent tells after its words is told in the same place. The tap took each of them for a step of the agent, and the reply to the person was never read.
    // No recording holds such a turn, so the wire of two is made here on the setup of a recording of Claude Code, and the engine tells what the tap reads: this is a stand-in wire, and
    // not a run of the agent.
    let mut steps = claude_begun();
    steps.extend([
        Step::Say("fix the parser".into()),
        plan(&[("Read the code", "completed"), ("Fix it", "in_progress"), ("Run the tests", "pending")]),
        // One entry of three: held back while the turn is at work.
        plan(&[("Read the code", "completed")]),
        words("m1", "The fix is in the parser."),
        ends(0),
        // The next message: the agent says all it has, and then marks its list.
        Step::Say("and the docs".into()),
        words("m2", "The docs say the same now."),
        plan(&[("Update the docs", "completed")]),
        ends(1),
    ]);

    // The premise: the engine tells the plan that it held back after the last words of the first turn.
    let mut rig = Rig::new(VendorId::Claude, None);
    rig.run(&steps);
    let first_end = rig.events.iter().position(|event| matches!(event, Event::Done { .. })).expect("the first turn ends");
    let last_words = rig.events[..first_end].iter().rposition(|event| matches!(event, Event::Said { .. })).expect("the words of the agent are told");
    assert!(
        rig.events[last_words..first_end].iter().any(|event| matches!(event, Event::Plan { .. })),
        "the plan that was held back is told after the agent's last words: {:?}",
        rig.events
    );

    let turns = turns_of(VendorId::Claude, &steps);
    assert_eq!(turns.len(), 2);
    assert_eq!(terminal(&turns[0]), [&Seen::Replied { turn: TurnId::new(Call(1), 1), text: "The fix is in the parser.".into() }]);
    assert_eq!(terminal(&turns[1]), [&Seen::Replied { turn: TurnId::new(Call(1), 2), text: "The docs say the same now.".into() }]);
    // And it is what the wire says the last words of each turn were.
    assert_eq!(held("a plan after the last words", VendorId::Claude, &steps), 2);
}
