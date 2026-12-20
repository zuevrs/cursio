//! What the strip offers to a person who puts a message together in a spoken conversation (`editable`, `ways_of`, `said_of`), as plain values: which ways stand at each stage, that nothing is
//! offered where there is nothing to take in hand, that the send is the one way that goes on, and where the message and the reasons stand. No window is drawn here.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, End, Kept, KeptWays, KeptWhy, Refusal};

fn snapshot(phase: Phase) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
        kept: None,
        ask_waits: false,
        reply_held: false,
        message: None,
        cut_in: crate::voice::turns::CutIn::Off,
        kept_ways: Default::default(),
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

fn model(snapshot: Snapshot) -> Model {
    Model { agent: "Codex".into(), thread: "fix-parser".into(), computer: String::new(), key: "\u{2303}\u{2325}V".into(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

fn ways(snapshot: Snapshot) -> Vec<&'static str> {
    plan(&model(snapshot), 780.0).ways.iter().map(|way| way.probe).collect()
}

fn editing(text: &str) -> Snapshot {
    let mut snapshot = snapshot(Phase::Editing);
    snapshot.message = Some(text.to_string());
    snapshot
}

#[test]
fn a_phrase_that_is_said_or_waits_or_did_not_go_can_be_taken_in_hand_and_nothing_else_offers_it() {
    for phase in [Phase::Idle, Phase::Listening, Phase::Finalizing, Phase::Sending, Phase::Waiting, Phase::Speaking, Phase::Ended(End::Person)] {
        assert!(!ways(snapshot(phase)).contains(&"call-edit"), "{phase:?}: there is nothing to take in hand");
    }
    for phase in [Phase::Listening, Phase::Finalizing] {
        let mut saying = snapshot(phase);
        saying.listening = phase == Phase::Listening;
        saying.words = "fix the path".into();
        assert!(ways(saying).contains(&"call-edit"), "{phase:?}: the words that are being said are shown, and can be taken in hand");
    }
    let mut waiting = snapshot(Phase::Pending);
    waiting.mode = Mode::HandsFree;
    waiting.words = "run the tests".into();
    assert!(ways(waiting).contains(&"call-edit"), "the phrase that waits to go can be taken in hand");
    // MENDED TO THE NEW FACT: the strip itself used to offer `Send again` for any words that did not go. It decides nothing now: it offers what the engine says (`Snapshot::kept_ways`), and
    // at these two stages the engine says it, so the fixture says it as the engine does. The two ways that were asked for before still come first, and the edit stands beside them.
    for phase in [Phase::Idle, Phase::Paused(Pause::Uncertain)] {
        let mut kept = snapshot(phase);
        kept.kept = Some(Kept { text: "run the tests".into(), why: KeptWhy::Uncertain });
        let mut engine_says = kept.clone();
        engine_says.kept_ways = KeptWays { resend: true, ..Default::default() };
        let offered = ways(engine_says);
        assert!(offered.contains(&"call-edit"), "{phase:?}: words that did not go can be written over");
        assert_eq!(&offered[..2], ["call-discard", "call-resend"], "{phase:?}: what was asked for before comes first");
        // Where the engine says nothing of sending them again (the turn is still at work, or words went beside it), the strip does not say it either, and the edit is still there.
        let offered = ways(kept);
        assert!(!offered.contains(&"call-resend") && offered.contains(&"call-edit"), "{phase:?}: the strip decides nothing: {offered:?}");
        assert_eq!(offered[0], "call-discard", "{phase:?}");
    }
}

#[test]
fn a_message_in_hand_has_its_field_and_a_send_that_is_the_way_that_goes_on_and_a_discard() {
    let plan = plan(&model(editing("fix /tmp/a.rs")), 780.0);
    assert!(plan.field, "the words are in a field of their own");
    let send = plan.ways.iter().find(|way| way.probe == "call-send").expect("a message with words can be sent");
    assert_eq!(send.event, Some(CallPanelEvent::Send));
    assert!(send.main, "the send is the one way that goes on");
    let discard = plan.ways.iter().find(|way| way.probe == "call-discard").expect("a message can be thrown away");
    assert_eq!(discard.event, Some(CallPanelEvent::Discard));
    let talk = plan.ways.iter().find(|way| way.probe == "call-main").expect("the microphone stays");
    assert!(!talk.main, "the microphone is a quiet way beside the send");
    assert_eq!(plan.ways.last().map(|way| way.probe), Some("call-end"));
    let probes: Vec<_> = plan.ways.iter().map(|way| way.probe).collect();
    assert!(probes.iter().position(|probe| *probe == "call-send") < probes.iter().position(|probe| *probe == "call-end"), "{probes:?}");
    for not_here in ["call-pause", "call-edit", "call-hands-free", "call-resend"] {
        assert!(!probes.contains(&not_here), "{not_here}: not offered while a message is in hand: {probes:?}");
    }
}

#[test]
fn a_message_with_no_words_has_a_field_and_nothing_to_send() {
    for text in ["", "  \n "] {
        let plan = plan(&model(editing(text)), 780.0);
        assert!(plan.field, "the field is there to write in");
        assert!(plan.ways.iter().all(|way| way.probe != "call-send"), "{text:?}: nothing to send");
        assert!(plan.ways.iter().any(|way| way.probe == "call-discard"));
    }
}

#[test]
fn the_message_is_in_the_field_and_not_again_under_it_which_holds_what_is_heard_or_why_it_cannot_go() {
    let at_rest = plan(&model(editing("fix /tmp/a.rs")), 780.0);
    assert!(at_rest.said.is_empty(), "the message is not said twice: {:?}", at_rest.said);
    let mut hearing = editing("fix /tmp/a.rs");
    hearing.listening = true;
    hearing.words = "and then run it".into();
    let hearing = plan(&model(hearing), 780.0);
    assert_eq!(hearing.said, "and then run it", "what is being heard is under the field until it is final");
    assert!(!hearing.warn);
    let mut stopped = editing("fix /tmp/a.rs");
    stopped.message_blocked = Some(Refusal::Busy);
    let stopped = plan(&model(stopped), 780.0);
    assert!(stopped.warn);
    assert_eq!(stopped.said, call_panel::blocked_words(&Refusal::Busy, "Codex"), "why it cannot go now");
    let mut asked = editing("fix /tmp/a.rs");
    asked.ask_waits = true;
    let asked = plan(&model(asked), 780.0);
    assert!(asked.warn, "what waits on the screen comes before everything");
    assert_eq!(asked.said, call_panel::hint_words(&snapshot_asked(), "Codex", "\u{2303}\u{2325}V", false));
}

fn snapshot_asked() -> Snapshot {
    let mut asked = editing("fix /tmp/a.rs");
    asked.ask_waits = true;
    asked
}

#[test]
fn a_message_whose_conversation_stands_still_is_shown_and_cannot_be_sent_from_here() {
    let mut paused = editing("fix /tmp/a.rs");
    paused.phase = Phase::Paused(Pause::Target);
    let plan = plan(&model(paused), 780.0);
    assert!(plan.field, "the words are still shown");
    assert!(plan.ways.iter().all(|way| way.probe != "call-send"), "a conversation that stands still sends nothing");
    assert!(plan.warn, "and says why");
}
