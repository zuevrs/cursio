//! The first whole phrase of a reply that is told before the turn is over (`Seen::Early`), as the tap makes it of what the Thread is told, and what takes it back (`Seen::Withdrawn`). Only a
//! message that comes as a stream that has gone far enough is told so; what comes whole, what is short and what has a thought or an open call behind it waits for the end of the turn, as it
//! always did. The events are the ones the adapters tell (`fixtures`); nothing here starts an agent.

use super::fixtures::*;
use super::super::*;
use crate::chat::{Event, How as Ended};

const ASKED: &str = "fix the parser";
const TOLD: &str = "The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted. The fix is one change in the lexer, and the tests that failed now pass. Nothing else needed to change.";
const FIRST: &str = "The parser dropped the last token of every line.";
const NARRATION: &str = "I will start by reading the lexer module to see how it emits its tokens. Then I will compare it with what the parser expects. After that I will run the tests.";
const NARRATION_FIRST: &str = "I will start by reading the lexer module to see how it emits its tokens.";

fn turn() -> TurnId {
    TurnId::new(Call(1), 1)
}

fn tap() -> ReplyTap {
    let mut tap = ReplyTap::new();
    tap.arm(turn(), ASKED);
    tap
}

fn begun() -> Vec<Event> {
    vec![Event::User { text: ASKED.into(), queued: false, files: Vec::new() }, Event::Started]
}

fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

/// `text` as a stream tells it: the first piece begins a message, the others go on from it, each of about `size` characters.
fn streamed(text: &str, size: usize) -> Vec<Event> {
    let mut at = 0;
    let mut events = Vec::new();
    while at < text.len() {
        let mut end = (at + size).min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        events.push(said(&text[at..end], at == 0));
        at = end;
    }
    events
}

/// What is told after each event, with the number of the event that told it.
fn told_by_event(tap: &mut ReplyTap, events: &[Event]) -> Vec<(usize, Seen)> {
    events.iter().enumerate().flat_map(|(at, event)| tap.observe(event).into_iter().map(move |seen| (at, seen))).collect()
}

fn early(text: &str) -> Seen {
    Seen::Early { turn: turn(), text: text.into() }
}

fn replied(text: &str) -> Seen {
    Seen::Replied { turn: turn(), text: text.into() }
}

fn took() -> Seen {
    Seen::Took { turn: turn(), queued: false }
}

#[test]
fn a_message_that_is_told_in_pieces_has_its_first_phrase_told_once_it_stands_and_the_whole_reply_at_the_end() {
    let mut events = begun();
    events.extend(streamed(TOLD, 12));
    let last_piece = events.len() - 1;
    events.push(done(Ended::Fine));
    let told = told_by_event(&mut tap(), &events);
    let kinds: Vec<&Seen> = told.iter().map(|(_, seen)| seen).collect();
    assert_eq!(kinds, [&took(), &early(FIRST), &replied(TOLD)], "the phrase once, and then the reply whole: the phrase is no part that is left out of it");
    let (at, _) = told[1];
    assert!(at < last_piece, "it is told while the stream goes on, at event {at} of {last_piece}");
    let so_far: String = events[2..=at].iter().map(|event| if let Event::Said { text, .. } = event { text.as_str() } else { "" }).collect();
    assert!(so_far.contains("emitted. ") && !so_far.contains("Nothing else"), "once the third sentence has begun, and long before the end: {so_far:?}");
}

#[test]
fn a_message_that_comes_whole_or_is_short_or_has_a_thought_or_an_open_call_behind_it_is_not_told_before_the_end() {
    let end = done(Ended::Fine);
    let cases: Vec<(&str, Vec<Event>)> = vec![
        ("whole, in one piece", vec![said(TOLD, true)]),
        ("whole, told again as the end of the turn (Codex)", vec![said(TOLD, true), said(TOLD, true)]),
        ("short, in pieces", streamed("The build is green. Two tests were slow. Nothing else changed. Done.", 8)),
        (
            "a thought in the middle of it",
            vec![said("The parser dropped the last token of every line. I found it in the lexer, ", true), Event::Thought { text: "Is that so?".into() }, said("where the end of the line was never emitted. The fix is one change.", false)],
        ),
    ];
    for (what, events) in cases {
        let mut all = begun();
        all.extend(events);
        all.push(end.clone());
        let seen = told_by_event(&mut tap(), &all).into_iter().map(|(_, seen)| seen).collect::<Vec<_>>();
        assert!(!seen.iter().any(|seen| matches!(seen, Seen::Early { .. } | Seen::Withdrawn { .. })), "{what}: {seen:?}");
        assert!(matches!(seen.last(), Some(Seen::Replied { .. })), "{what}: what it said is still the reply, told at the end: {seen:?}");
    }
    // A call that is open (told as begun and not as ended) while the words stream is a step that is still going.
    let mut all = begun();
    all.push(Event::ToolBegan { id: "t1".into(), title: "Run the tests".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    all.extend(streamed(TOLD, 12));
    let told = told_by_event(&mut tap(), &all);
    assert_eq!(told.iter().map(|(_, seen)| seen).collect::<Vec<_>>(), [&took()], "a call that is open keeps the words from being told as a phrase");
}

#[test]
fn what_the_agent_does_after_its_first_phrase_takes_it_back_and_the_message_that_ends_the_turn_is_told_afresh() {
    let afterwards: Vec<(&str, Vec<Event>)> = vec![
        ("a call of a tool", tool("cargo").to_vec()),
        ("a thought", vec![Event::Thought { text: "Hmm.".into() }]),
        ("another message", vec![said("Now the second message begins.", true)]),
        ("a question", vec![ask(1), answered(1)]),
        ("a try again", vec![Event::Retrying { attempt: 1, of: 3, left: Some(2) }]),
    ];
    for (what, rows) in afterwards {
        let mut events = begun();
        events.extend(streamed(NARRATION, 10));
        events.extend(rows);
        events.extend(streamed(TOLD, 10));
        events.push(done(Ended::Fine));
        let told = told_by_event(&mut tap(), &events);
        let kinds: Vec<&Seen> = told.iter().map(|(_, seen)| seen).filter(|seen| !matches!(seen, Seen::Asks { .. })).collect();
        // The message that ends the turn begins afresh, and being told in pieces it tells its own first phrase: the one that was taken back is no part of it.
        let want = [took(), early(NARRATION_FIRST), Seen::Withdrawn { turn: turn() }, early(FIRST), replied(TOLD)];
        assert_eq!(kinds, want.iter().collect::<Vec<_>>(), "{what}");
    }
}

#[test]
fn a_plan_told_after_the_words_is_beside_them_and_leaves_the_phrase_that_was_told_standing() {
    let plan = Event::Plan { steps: vec![crate::chat::Step { what: "Fix the parser".into(), status: crate::chat::StepStatus::Done }] };
    let mut events = begun();
    events.extend(streamed(TOLD, 12));
    events.push(plan);
    events.push(said("   ", true));
    events.push(done(Ended::Fine));
    let seen = told_by_event(&mut tap(), &events).into_iter().map(|(_, seen)| seen).collect::<Vec<_>>();
    assert_eq!(seen, [took(), early(FIRST), replied(TOLD)], "a plan, and a message with no words in it, are no step of the agent's");
}

#[test]
fn a_turn_that_is_stopped_or_fails_after_the_first_phrase_was_told_has_no_reply_and_says_so() {
    for (ended, how) in [(Ended::Stopped, How::Stopped), (Ended::Failed, How::Failed)] {
        let mut events = begun();
        events.extend(streamed(TOLD, 12));
        events.push(done(ended));
        let seen = told_by_event(&mut tap(), &events).into_iter().map(|(_, seen)| seen).collect::<Vec<_>>();
        assert_eq!(seen, [took(), early(FIRST), Seen::Ended { turn: turn(), how }], "{how:?}");
    }
}

#[test]
fn a_message_told_again_whole_after_its_stream_is_no_second_phrase_and_one_that_differs_takes_the_first_back() {
    let mut same = begun();
    same.extend(streamed(TOLD, 12));
    same.push(said(TOLD, true));
    same.push(done(Ended::Fine));
    let seen = told_by_event(&mut tap(), &same).into_iter().map(|(_, seen)| seen).collect::<Vec<_>>();
    assert_eq!(seen, [took(), early(FIRST), replied(TOLD)], "the end of the stream, told again as it is, repeats nothing");

    let other = "A different account of it, told whole as the end of the turn, which says the same in other words.";
    let mut differs = begun();
    differs.extend(streamed(TOLD, 12));
    differs.push(said(other, true));
    differs.push(done(Ended::Fine));
    let seen = told_by_event(&mut tap(), &differs).into_iter().map(|(_, seen)| seen).collect::<Vec<_>>();
    assert_eq!(seen, [took(), early(FIRST), Seen::Withdrawn { turn: turn() }, replied(other)], "what was told is taken back, and what the turn ends with is the reply, told whole");
}

#[test]
fn a_streamed_click_after_a_tool_keeps_the_rest_for_the_end() {
    let first = "Нашёл кнопку Контакты и нажал её.";
    for ok in [false, true] {
        let mut events = begun();
        events.push(Event::ToolBegan { id: "p".into(), title: "Press".into(), kind: "execute".into(), parent: None, agent: None, args: None });
        events.push(Event::ToolEnded { id: "p".into(), title: "Press".into(), ok, details: vec![], stopped: false });
        events.push(said(first, true));
        events.push(said(" Кнопка", false));
        let mut t = tap();
        let seen = told_by_event(&mut t, &events);
        assert_eq!(seen.iter().any(|(i, s)| *i == 5 && *s == early(first)), ok);
        let mut reply = super::super::clean::speakable(&format!("{first} Кнопка исчезла, и на её месте появилась кнопка Done. Видимо, открылся экран контактов."), 450);
        super::super::clean::brief_click(&mut reply);
        assert_eq!(reply.text, first);
    }
}
