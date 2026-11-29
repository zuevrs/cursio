//! A message typed while the agent compacts its context by itself, with no turn open (b446, fix148).
//!
//! omp and Pi compact a full context on their own, and omp does it right after it ended a turn. A message that is sent to them then was refused by
//! Pi (bb #6420: the Thread ended in an error and the message was lost), so the Thread holds it as a message that waits, and sends it once, when the
//! compaction has ended. The ends are all of them: `completed`, and what a compaction that did not finish says (`failed`, `cancelled`), which omp
//! says as a notice and the bridge now says as a compaction too. Each stand-in is a list of messages (never a real agent).

use super::hostile::ends_turn;
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

/// The agents that compact by themselves: omp (the bridge's way), Pi, and any other that sends the lifecycle of the protocol.
const STAND_INS: [(&str, &[&str], bool); 3] = [
    ("omp", &["omp", "--mode", "rpc"], true),
    ("pi", &["npx", "-y", "pi-acp"], false),
    ("another agent", &["/opt/fake/agent", "--acp"], false),
];

/// A Thread whose first turn has ended: it waits for what is said next, and the next request has the id 4.
fn idle(command: &[&str], omp_rpc: bool) -> Talk {
    let command = command.iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, omp_rpc, prompt: Some("first".into()), ..chatty() });
    talk.up();
    assert_eq!(prompts_sent(&talk), ["first"]);
    ends_turn(&mut talk, 3);
    talk.heard();
    talk
}

fn compaction(status: &str) -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": "c1", "status": status})
}

fn says(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

fn waiting(told: &[chat::Event], text: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::User { text: said, queued: true, .. } if said == text))
}

#[test]
fn a_message_typed_while_the_agent_compacts_by_itself_is_held_until_it_ends_and_sent_once() {
    for (who, command, omp_rpc) in STAND_INS {
        let mut talk = idle(command, omp_rpc);
        talk.update(compaction("in_progress"));
        says(&mut talk, "next");
        // It is shown as a message that waits, and nothing goes to the agent while it compacts.
        let told = talk.heard();
        assert!(waiting(&told, "next"), "{who}: {told:?}");
        assert_eq!(prompts_sent(&talk), ["first"], "{who}: sent while the agent compacted");
        // Time passes and the agent says other things (its usage, a notice): it is still compacting, and the message is still held.
        talk.later(Duration::from_secs(20));
        talk.ev(Ev::Tick);
        talk.update(json!({"sessionUpdate": "usage_update", "used": 90_000, "size": 200_000}));
        assert_eq!(prompts_sent(&talk), ["first"], "{who}: sent while the agent still compacted");
        // The compaction ends: the message goes, once, as the next turn.
        talk.update(compaction("completed"));
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}");
        ends_turn(&mut talk, 4);
        talk.update(compaction("completed"));
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}: it is sent once");
    }
}

#[test]
fn a_message_typed_when_the_agent_does_not_compact_goes_at_once() {
    for (who, command, omp_rpc) in STAND_INS {
        let mut talk = idle(command, omp_rpc);
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}");
        // A compaction that began and ended before it was said is not a reason to hold it.
        let mut talk = idle(command, omp_rpc);
        talk.update(compaction("in_progress"));
        talk.update(compaction("completed"));
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}");
    }
}

#[test]
fn what_is_said_while_it_compacts_goes_in_the_order_it_was_said() {
    let mut talk = idle(STAND_INS[2].1, false);
    talk.update(compaction("in_progress"));
    says(&mut talk, "one");
    says(&mut talk, "two");
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk.update(compaction("completed"));
    assert_eq!(prompts_sent(&talk), ["first", "one"], "the first goes when it ends, the second waits behind its turn as always");
    ends_turn(&mut talk, 4);
    assert_eq!(prompts_sent(&talk), ["first", "one", "two"]);
}

#[test]
fn a_compaction_that_fails_or_is_cancelled_lets_the_held_message_go_too() {
    for status in ["failed", "cancelled", "canceled", "aborted", "skipped", "error"] {
        let mut talk = idle(STAND_INS[2].1, false);
        talk.update(compaction("in_progress"));
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first"], "{status}");
        talk.update(compaction(status));
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{status}");
    }
}

#[test]
fn a_compaction_that_never_says_it_ended_does_not_hold_a_message_for_ever() {
    let mut talk = idle(STAND_INS[0].1, true);
    talk.update(compaction("in_progress"));
    says(&mut talk, "next");
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["first"], "a minute is not too long for a compaction");
    talk.later(Duration::from_secs(600));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["first", "next"], "ten minutes is");
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["first", "next"], "and it goes once");
}

#[test]
fn send_now_on_a_message_that_is_held_sends_it() {
    let mut talk = idle(STAND_INS[1].1, false);
    talk.update(compaction("in_progress"));
    says(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["first"]);
    // The person pressed it: it is theirs to say, and the agent is told it.
    talk.says(chat::Input::SendNow { at: 0, text: "next".into() });
    assert_eq!(prompts_sent(&talk), ["first", "next"]);
}

#[test]
fn a_report_of_a_helper_that_comes_while_the_agent_compacts_waits_for_its_end_too() {
    let mut talk = idle(STAND_INS[0].1, true);
    talk.update(compaction("in_progress"));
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
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk.update(compaction("completed"));
    assert_eq!(prompts_sent(&talk), ["first", "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\""]);
}

#[test]
fn a_compaction_inside_a_turn_changes_nothing_of_how_a_message_waits_behind_it() {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.update(compaction("in_progress"));
    says(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk.update(compaction("completed"));
    assert_eq!(prompts_sent(&talk), ["first"], "the turn is still at work: it waits behind it, as it did");
    ends_turn(&mut talk, 3);
    assert_eq!(prompts_sent(&talk), ["first", "next"]);
}

// ---- omp's own words: what the bridge says of the ends that are not a success

/// The bridge as `cursio acp` runs it, told the name of the session that the stand-in's `session/new` answer gave (`s1`): a frame of another session is
/// not for this Thread, and the engine would not read it.
fn bridge() -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "s1".to_string();
    bridge
}

/// What the engine does with the frames that omp's own protocol makes of `line`.
fn through_bridge(talk: &mut Talk, bridge: &mut OmpRpcBridge, line: &str) {
    let (_, told): (_, Vec<Message>) = bridge.from_rpc(line);
    for message in told {
        talk.ev(Ev::Agent(message));
    }
}

#[test]
fn omp_ends_a_compaction_that_it_aborted_skipped_or_failed_in_a_way_that_lets_the_held_message_go() {
    let ends = [
        r#"{"type":"auto_compaction_end","aborted":true,"willRetry":false,"result":{}}"#,
        r#"{"type":"auto_compaction_end","skipped":true,"willRetry":false,"result":{}}"#,
        r#"{"type":"auto_compaction_end","errorMessage":"no model to summarise with","aborted":false,"willRetry":false,"result":{}}"#,
        r#"{"type":"auto_compaction_end","result":{"tokensBefore":42000,"tokensAfter":9000},"aborted":false,"willRetry":false}"#,
    ];
    for end in ends {
        let mut talk = idle(STAND_INS[0].1, true);
        let mut bridge = bridge();
        through_bridge(&mut talk, &mut bridge, r#"{"type":"auto_compaction_start","reason":"threshold"}"#);
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first"], "{end}");
        through_bridge(&mut talk, &mut bridge, end);
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{end}");
    }
}

#[test]
fn what_omp_says_of_a_compaction_that_did_not_end_well_is_still_said() {
    // The notice of why stays: the compaction frame that ends the wait comes after it and says nothing to a person.
    let mut talk = idle(STAND_INS[0].1, true);
    let mut bridge = bridge();
    through_bridge(&mut talk, &mut bridge, r#"{"type":"auto_compaction_start","reason":"threshold"}"#);
    through_bridge(&mut talk, &mut bridge, r#"{"type":"auto_compaction_end","errorMessage":"no model","aborted":false,"willRetry":false,"result":{}}"#);
    let told = talk.heard();
    let notes: Vec<&str> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notes, ["Compaction failed: no model"], "{told:?}");
}
