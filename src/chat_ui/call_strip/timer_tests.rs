//! What the head of the strip of a spoken conversation says of whom it is with and how long it has gone (`call_strip::plan`), as plain values: the clock of a conversation that goes, none before
//! it has begun, and the name of an assistant in place of the agent and the Thread. No window is drawn here.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, CutIn};
use std::time::Duration;

fn snapshot(phase: Phase) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Claude, account: String::new(), generation: 0 },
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
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

fn call(agent: &str, thread: &str, phase: Phase, secs: Option<u64>) -> Model {
    Model {
        agent: agent.into(),
        thread: thread.into(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Call { snapshot: Box::new(snapshot(phase)) },
        elapsed: secs.map(Duration::from_secs),
    }
}

#[test]
fn a_conversation_that_goes_says_how_long_in_its_head_and_goes_on_saying_it() {
    for (secs, said) in [(0, "0:00"), (15, "0:15"), (75, "1:15"), (3599, "59:59"), (3725, "1:02:05")] {
        let shown = plan(&call("Codex", "fix-parser", Phase::Listening, Some(secs)), 780.0);
        assert!(shown.note.ends_with(said), "{secs} s is said as {said}: {:?}", shown.note);
        assert!(shown.note.starts_with("Codex"), "whom it is with comes first: {:?}", shown.note);
    }
}

#[test]
fn a_conversation_that_is_over_keeps_the_time_it_went_and_one_that_has_not_begun_has_none() {
    let over = plan(&call("Codex", "fix-parser", Phase::Ended(crate::voice::turns::End::Person), Some(31)), 780.0);
    assert!(over.note.ends_with("0:31"), "{:?}", over.note);
    let before = plan(&call("Codex", "fix-parser", Phase::Idle, None), 780.0);
    assert!(!before.note.contains(':'), "no clock before it began: {:?}", before.note);
}

#[test]
fn the_thread_of_an_assistant_is_the_assistant_and_has_no_second_name_in_the_head() {
    let shown = plan(&call("ada", "", Phase::Speaking, Some(40)), 780.0);
    assert_eq!(shown.note, format!("ada \u{b7} 0:40"), "the assistant, and how long: nothing else stands beside the name");
    let first = Model {
        agent: "ada".into(),
        thread: String::new(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Intro { place: Where::OnThisMac, input: None, language: "Russian".into(), hands_free: false, lack: None },
        elapsed: None,
    };
    let shown = plan(&first, 780.0);
    assert!(shown.title.contains("ada"), "the first row is with the assistant: {:?}", shown.title);
    assert!(!shown.note.starts_with(" \u{b7}") && !shown.note.starts_with('\u{b7}'), "no empty place before where the voice goes: {:?}", shown.note);
    assert!(shown.note.contains("Russian"), "{:?}", shown.note);
}
