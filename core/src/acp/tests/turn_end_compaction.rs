//! A message typed after the agent began to compact in the middle of the end of its own turn (b481, fix151). b446 (fix148) holds what is said while the
//! agent compacts with no turn open. Here the compaction began while the turn was still open (the agent says so, and then answers the turn's request
//! with the compaction going on), so the Thread was at rest only after it began and the message that came then went to an agent that still compacted,
//! which Pi refuses (bb #6420: the message was lost and the Thread ended in an error). The wait is the same wait: the message is shown as one that waits,
//! goes once when the compaction has ended, and "Send now" ends the wait. A compaction that begins and ends inside the turn, and the person's own
//! `/compact`, hold nothing back. Each stand-in is a list of messages (never a real agent).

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

/// A Thread whose first turn is at work (the request has the id 3).
fn at_work(command: &[&str], omp_rpc: bool) -> Talk {
    let command = command.iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, omp_rpc, prompt: Some("first".into()), ..chatty() });
    talk.up();
    assert_eq!(prompts_sent(&talk), ["first"]);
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

/// A Thread whose agent began to compact while its turn was open, and then ended the turn: it is at rest, and the compaction goes on.
fn compacting_at_the_end_of_a_turn(command: &[&str], omp_rpc: bool) -> Talk {
    let mut talk = at_work(command, omp_rpc);
    talk.update(compaction("in_progress"));
    ends_turn(&mut talk, 3);
    talk.heard();
    talk
}

#[test]
fn a_message_typed_after_the_agent_began_compacting_at_a_turns_end_is_held_until_it_ends_and_sent_once() {
    for (who, command, omp_rpc) in STAND_INS {
        let mut talk = compacting_at_the_end_of_a_turn(command, omp_rpc);
        says(&mut talk, "next");
        // It is shown as a message that waits, and nothing goes to the agent while it compacts.
        let told = talk.heard();
        assert!(waiting(&told, "next"), "{who}: {told:?}");
        assert_eq!(prompts_sent(&talk), ["first"], "{who}: sent while the agent compacted");
        // Time passes and the agent says other things: it is still compacting, and the message is still held.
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
fn a_message_that_waited_behind_the_turn_is_held_when_the_turn_ends_with_the_agent_compacting() {
    // Pi and the others keep it in the queue behind the turn, so that is where the hold is seen (omp takes a message into its own queue).
    for (who, command, omp_rpc) in &STAND_INS[1..] {
        let mut talk = at_work(command, *omp_rpc);
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first"], "{who}: it waits behind the turn");
        talk.update(compaction("in_progress"));
        ends_turn(&mut talk, 3);
        assert_eq!(prompts_sent(&talk), ["first"], "{who}: the turn ended with the agent compacting, and the message waits for that too");
        assert!(waiting(&talk.heard(), "next"), "{who}: it is still shown as waiting");
        talk.update(compaction("completed"));
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}");
        ends_turn(&mut talk, 4);
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}: once");
    }
}

#[test]
fn every_end_of_a_compaction_that_began_in_a_turn_lets_the_held_message_go() {
    for status in ["failed", "cancelled", "canceled", "aborted", "skipped", "error"] {
        let mut talk = compacting_at_the_end_of_a_turn(STAND_INS[2].1, false);
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first"], "{status}");
        talk.update(compaction(status));
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{status}");
    }
}

#[test]
fn a_compaction_that_began_and_ended_inside_the_turn_holds_nothing_back() {
    for (who, command, omp_rpc) in STAND_INS {
        let mut talk = at_work(command, omp_rpc);
        talk.update(compaction("in_progress"));
        talk.update(compaction("completed"));
        ends_turn(&mut talk, 3);
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{who}: the agent is not compacting any more, and a message goes at once");
    }
}

#[test]
fn the_compaction_of_a_compact_command_is_the_turns_own_and_holds_nothing_back_after_it() {
    // The person's `/compact` is a turn that is the compaction: its end is the compaction's end, whether or not the agent says that it ended.
    let mut talk = Talk::new(Options { prompt: Some("/compact".into()), ..chatty() });
    talk.up();
    assert_eq!(prompts_sent(&talk), ["/compact"]);
    talk.update(compaction("in_progress"));
    ends_turn(&mut talk, 3);
    talk.heard();
    says(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["/compact", "next"], "the compaction was the turn, and the turn is over");
}

#[test]
fn send_now_goes_at_once_whatever_the_agent_does_with_a_compaction_that_began_in_the_turn() {
    // Pi has no way to take a message into a turn: Send now stops the turn, and the message is what comes next, also while it compacts.
    let mut talk = at_work(STAND_INS[1].1, false);
    says(&mut talk, "next");
    talk.update(compaction("in_progress"));
    talk.says(chat::Input::SendNow { at: 0, text: "next".into() });
    assert!(talk.sent_methods().iter().any(|method| method == "session/cancel"), "{:?}", talk.sent_methods());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "next"], "the person's word is not held for a compaction");
}

#[test]
fn a_compaction_that_never_says_it_ended_does_not_hold_a_message_for_ever_when_it_began_in_a_turn() {
    let mut talk = compacting_at_the_end_of_a_turn(STAND_INS[0].1, true);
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
fn a_compaction_that_began_long_before_the_turn_ended_does_not_hold_what_is_said_after_it() {
    // The agent said it compacts, and nothing more for longer than any compaction takes, while the turn went on: it is not waited for at the end.
    let mut talk = at_work(STAND_INS[2].1, false);
    talk.update(compaction("in_progress"));
    talk.later(Duration::from_secs(900));
    talk.ev(Ev::Tick);
    ends_turn(&mut talk, 3);
    says(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["first", "next"]);
}

// ---- omp's own words: the bridge says the start of a compaction as the same update

/// The bridge as `cursio acp` runs it, told the name of the session that the stand-in's `session/new` answer gave (`s1`).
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
fn omp_that_starts_a_compaction_before_its_turn_is_answered_holds_the_message_until_the_compaction_end() {
    let mut talk = at_work(STAND_INS[0].1, true);
    let mut bridge = bridge();
    through_bridge(&mut talk, &mut bridge, r#"{"type":"auto_compaction_start","reason":"threshold"}"#);
    ends_turn(&mut talk, 3);
    says(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["first"], "the agent compacts: the message waits");
    through_bridge(&mut talk, &mut bridge, r#"{"type":"auto_compaction_end","result":{"tokensBefore":42000,"tokensAfter":9000},"aborted":false,"willRetry":false}"#);
    assert_eq!(prompts_sent(&talk), ["first", "next"]);
}
