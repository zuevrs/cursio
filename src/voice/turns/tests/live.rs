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
    // The full sentence stays open for 1350 ms after the last partial.
    assert_eq!(b.at(1700, Input::Tick), [Effect::Stop(id)]);
    assert!(b.submitted().is_empty());
    b.at(1710, said(id, task));
    b.at(1720, said(id, task));
    let sent = b.submitted();
    assert_eq!(sent.len(), 1);
    let (turn, text) = &sent[0];
    assert_eq!(text, task);
    assert!(b.snap(1720).kept.is_none());
    b.at(1740, Input::Saw(Seen::Took { turn: *turn, queued: false }));
    b.at(1750, Input::Saw(Seen::Asks { turn: *turn, open: true }));
    b.at(2000, Input::Tick);
    assert!(b.m.open_capture().is_none());
    assert!(b.snap(2000).ask_waits);
}

#[test]
fn clean_local_receipt_reopens_on_the_completion_beat_but_never_over_mute() {
    for mute in [false, true] {
        let mut b = listening();
        let id = b.id();
        b.at(100, words(id, "Can you hear me?"));
        b.at(800, Input::Tick);
        let fx = b.at(810, said(id, "Can you hear me?"));
        let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
        if mute { b.at(900, Input::Mute(true)); }
        b.at(1200, Input::Spoke { speech, how: Spoke::Finished });
        b.at(1200, Input::Tick);
        assert_eq!(b.m.open_capture().is_some(), !mute);
        assert_eq!(b.snap(1200).muted, mute);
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
        b.at(1900, Input::Tick);
        let turn = b.submitted()[0].0;
        let mut tap = ReplyTap::new();
        tap.arm(turn, task);
        let mut feed = |b: &mut Bench, ms, event| {
            tap.observe_live(&event, 1600).into_iter().flat_map(|seen| b.at(ms, Input::Saw(seen))).collect::<Vec<_>>()
        };
        let tell = |text: &str, fresh| Event::Said { text: text.into(), fresh };
        feed(&mut b, 1950, Event::User { text: task.into(), files: vec![], queued: false });
        assert!(feed(&mut b, 1960, tell("File", true)).is_empty());
        let fx = feed(&mut b, 1970, tell(" created.", false));
        let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, text } if text == "File created." => Some(*id), _ => None }).unwrap();
        assert!(feed(&mut b, 1980, tell(" Checks passed. More", false)).is_empty());
        if interrupt { b.at(1990, Input::Interrupt); }
        b.at(2000, Input::Spoke { speech, how: Spoke::Finished });
        feed(&mut b, 2010, tell(" details.", false));
        feed(&mut b, 2020, done(Ended::Fine));
        if !interrupt {
            let second = b.log.iter().rev().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
            b.at(2100, Input::Spoke { speech: second, how: Spoke::Finished });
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
    b.at(1900, Input::Tick);
    let turn = b.submitted()[0].0;
    b.at(1910, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(1920, Input::Saw(Seen::Early { turn, text: "Created.".into() }));
    let speech = fx.iter().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
    b.at(2250, Input::Spoke { speech, how: Spoke::Finished });
    b.at(2250, Input::Tick);
    let next = b.id();
    assert_ne!(id, next);
    b.at(2280, words(next, "Wait a moment"));
    let fx = b.at(2300, Input::Saw(Seen::Early { turn, text: "Created. Checked.".into() }));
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

#[test]
fn final_only_segments_reset_the_pending_deadline_before_dispatch() {
    let mut b = listening();
    for (at, segment) in [(500, "Find"), (1200, "the slow"), (2200, "test")] {
        let id = b.id();
        b.at(at, said(id, segment));
        assert_ne!(b.id(), id);
        b.at(at + 1, said(id, segment));
        assert!(b.submitted().is_empty());
    }
    assert!(b.at(3549, Input::Tick).is_empty());
    b.at(3550, Input::Tick);
    b.at(6000, Input::Tick);
    assert!(matches!(b.submitted().as_slice(), [(_, text)] if text == "Find the slow test"));
}

#[test]
fn a_trailing_clause_gets_time_to_continue_but_never_waits_forever() {
    for part in ["Проверь, что", "Найди в", "Уточни, эм", "Review and", "Look for", "Try, um", "First,", "Next:", "Then —"] {
        let mut b = listening();
        let id = b.id();
        b.at(500, words(id, part));
        assert!(b.at(1850, Input::Tick).is_empty(), "{part}");
        assert!(b.at(2699, Input::Tick).is_empty(), "{part}");
        assert_eq!(b.at(2700, Input::Tick), [Effect::Stop(id)], "{part}");
    }
    let mut b = listening();
    let id = b.id();
    b.at(500, words(id, "Проверь, что"));
    b.at(1850, Input::Tick);
    b.at(2350, words(id, "Проверь, что тесты проходят"));
    assert!(b.at(2700, Input::Tick).is_empty());
    assert_eq!(b.at(3700, Input::Tick), [Effect::Stop(id)]);
    b.at(3800, said(id, "Проверь, что тесты проходят."));
    assert!(matches!(b.submitted().as_slice(), [(_, text)] if text == "Проверь, что тесты проходят."));
}

#[test]
fn urgent_controls_use_the_short_endpoint_and_never_become_prompts() {
    for command in ["stop", "стоп", "конец связи", "end call"] {
        let mut b = listening();
        let id = b.id();
        b.at(100, words(id, command));
        assert!(b.at(749, Input::Tick).is_empty());
        assert_eq!(b.at(750, Input::Tick), [Effect::Stop(id)]);
        b.at(760, said(id, command));
        assert_eq!(b.phase() == Phase::Ended(End::Person), matches!(command, "конец связи" | "end call"));
        assert!(!b.log.iter().any(|e| matches!(e, Effect::Submit { .. } | Effect::HandOver { .. })));
    }
}

#[test]
fn a_long_agent_turn_keeps_healthy_follow_up_capture_until_the_next_reply() {
    let mut b = listening();
    let first = b.id();
    b.at(500, said(first, "Check the file"));
    b.at(1900, Input::Tick);
    let turn = b.submitted()[0].0;
    b.at(1910, Input::Saw(Seen::Took { turn, queued: false }));
    b.at(2200, Input::Tick);
    let follow = b.id();
    assert_ne!(follow, first);
    for ms in (2300..=34000).step_by(100) {
        b.at(ms, level(follow, if ms % 200 == 0 { 0.001 } else { 0.002 }));
        b.at(ms, Input::Tick);
    }
    assert_eq!(b.id(), follow);
    assert!(b.snap(34000).armed && !b.snap(34000).muted);
    b.at(34100, Input::Saw(Seen::Replied { turn, text: "All done.".into() }));
    b.at(34200, Input::Tick);
    let speech = b.log.iter().rev().find_map(|f| match f { Effect::Speak { id, .. } => Some(*id), _ => None }).unwrap();
    b.at(35100, Input::Spoke { speech, how: Spoke::Finished });
    b.at(36100, Input::Tick);
    assert_ne!(b.id(), follow);
    b.at(36200, Input::Mute(true));
    b.at(37000, Input::Tick);
    assert!(b.snap(37000).muted && b.m.open_capture().is_none());
}
