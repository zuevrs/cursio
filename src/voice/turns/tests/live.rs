use super::super::*;
use super::fixtures::*;
use crate::chat::{Event, How as Ended};

fn listening() -> Bench {
    let mut b = Bench::new(hands_free_config().for_system_call());
    b.m.conversation(0, "");
    b.at(0, Input::Listen);
    b
}

#[test]
fn the_complete_assignment_goes_once_without_a_confirmation_turn() {
    let mut b = listening();
    let id = b.id();
    let task = "Create a file and check it.";
    b.at(100, words(id, "Create a file"));
    b.at(350, words(id, task));
    b.at(700, Input::Tick);
    assert!(b.submitted().is_empty());
    b.at(710, said(id, task));
    b.at(720, said(id, task));
    let sent = b.submitted();
    assert_eq!(sent.len(), 1);
    let (turn, text) = &sent[0];
    assert_eq!(text, task);
    assert!(b.snap(720).kept.is_none());
    b.at(740, Input::Saw(Seen::Took { turn: *turn, queued: false }));
    b.at(750, Input::Saw(Seen::Asks { turn: *turn, open: true }));
    b.at(1000, Input::Tick);
    assert!(b.m.open_capture().is_none());
    assert!(b.snap(1000).ask_waits);
}

#[test]
fn clean_local_receipt_reopens_on_the_completion_beat_but_never_over_mute() {
    for mute in [false, true] {
        let mut b = listening();
        let id = b.id();
        b.at(100, words(id, "Can you hear me?"));
        b.at(500, Input::Tick);
        let fx = b.at(510, said(id, "Can you hear me?"));
        let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
        if mute { b.at(600, Input::Mute(true)); }
        b.at(900, Input::Spoke { speech, how: Spoke::Finished });
        b.at(900, Input::Tick);
        assert_eq!(b.m.open_capture().is_some(), !mute);
        assert_eq!(b.snap(900).muted, mute);
        assert!(b.submitted().is_empty());
    }
}

#[test]
fn complete_sentences_play_in_order_before_done_and_barge_in_discards_the_tail() {
    for interrupt in [false, true] {
        let mut b = listening();
        let id = b.id();
        let task = "Check the file";
        b.at(500, said(id, task));
        b.at(900, Input::Tick);
        let turn = b.submitted()[0].0;
        let mut tap = ReplyTap::new();
        tap.arm(turn, task);
        let mut feed = |b: &mut Bench, ms, event| {
            tap.observe_live(&event, 1600).into_iter().flat_map(|seen| b.at(ms, Input::Saw(seen))).collect::<Vec<_>>()
        };
        let tell = |text: &str, fresh| Event::Said { text: text.into(), fresh };
        feed(&mut b, 950, Event::User { text: task.into(), files: vec![], queued: false });
        assert!(feed(&mut b, 960, tell("File", true)).is_empty());
        let fx = feed(&mut b, 970, tell(" created.", false));
        let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, text } if text == "File created." => Some(*id), _ => None }).unwrap();
        assert!(feed(&mut b, 980, tell(" Checks passed. More", false)).is_empty());
        if interrupt { b.at(990, Input::Interrupt); }
        b.at(1000, Input::Spoke { speech, how: Spoke::Finished });
        feed(&mut b, 1010, tell(" details.", false));
        feed(&mut b, 1020, done(Ended::Fine));
        if !interrupt {
            let second = b.log.iter().rev().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
            b.at(1100, Input::Spoke { speech: second, how: Spoke::Finished });
        }
        let lines: Vec<_> = b.log.iter().filter_map(|f| match f { Effect::Speak { text, .. } => Some(text.as_str()), _ => None }).collect();
        if interrupt { assert_eq!(lines, ["File created."]); }
        else { assert_eq!(lines, ["File created.", "Checks passed.", "More details."]); }
    }
}

#[test]
fn a_gap_between_sentences_keeps_the_microphone_available() {
    let mut b = listening();
    let id = b.id();
    b.at(500, said(id, "Check the file"));
    b.at(900, Input::Tick);
    let turn = b.submitted()[0].0;
    b.at(910, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(920, Input::Saw(Seen::Early { turn, text: "Created.".into() }));
    let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
    b.at(1250, Input::Spoke { speech, how: Spoke::Finished });
    b.at(1250, Input::Tick);
    let next = b.id();
    assert_ne!(id, next);
    b.at(1280, words(next, "Wait a moment"));
    let fx = b.at(1300, Input::Saw(Seen::Early { turn, text: "Created. Checked.".into() }));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Speak { .. })));
    assert_eq!(b.m.open_capture(), Some(next));
}

#[test]
fn streaming_never_uses_an_invented_period_or_a_tool_as_a_sentence() {
    for text in ["Still writing", "Version 3.", "Ask Dr.", "Wait...", "```\nsecret.\n```"] {
        assert_eq!(clean::completed(text, 1600), None, "{text}");
    }
    let mut tap = ReplyTap::new();
    let turn = TurnId::new(Call::next(), 1);
    tap.arm(turn, "Check");
    tap.observe_live(&Event::User { text: "Check".into(), files: vec![], queued: false }, 1600);
    let line = Event::Said { text: "Checking.".into(), fresh: true };
    assert!(matches!(tap.observe_live(&line, 1600).as_slice(), [Seen::Early { .. }]));
    assert_eq!(tap.observe_live(&tool("read")[0], 1600), [Seen::Withdrawn { turn }]);
    assert!(tap.observe_live(&line, 1600).is_empty());
}
