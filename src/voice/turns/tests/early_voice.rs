//! What is said of a reply whose words are told as a stream: the first whole phrase before the turn is over, the rest once, in its order, when it is, and nothing said twice, over a stand-in voice
//! and the turns of the agents as their adapters tell them (`fixtures`). Where the words have no stream to go by (Codex tells a message whole) the reply is read in full when the turn is over, and
//! that is the way that is kept wherever a phrase cannot be told to stand. Nothing here opens a device, starts an agent or waits for time.

use super::fixtures::*;
use super::super::*;
use crate::chat::{Event, How as Ended};
use crate::speech::Heard;
use std::time::Duration;

const ASKED: &str = "fix the parser";
const TOLD: &str = "The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted. The fix is one change in the lexer, and the tests that failed now pass. Nothing else needed to change.";
const FIRST: &str = "The parser dropped the last token of every line.";
const REST: &str = "I found it in the lexer, where the end of the line was never emitted. The fix is one change in the lexer, and the tests that failed now pass. Nothing else needed to change.";
const NARRATION: &str = "I will start by reading the lexer module to see how it emits its tokens. Then I will compare it with what the parser expects. After that I will run the tests.";
const NARRATION_FIRST: &str = "I will start by reading the lexer module to see how it emits its tokens.";

/// The person holds the key from `from` and says `ASKED`; returns what is handed to the Thread.
fn talk(rig: &mut Rig, from: u64) -> Submission {
    assert!(rig.turns.key_down(false, false, rig.at(from)).is_none());
    assert!(rig.hear(from + 300, Heard::Words(ASKED.into())).is_none());
    assert!(rig.turns.key_up(rig.at(from + 900)).is_none());
    rig.hear(from + 1000, Heard::Said(ASKED.into())).expect("the final words are handed over")
}

fn spoken(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

fn tell(rig: &mut Rig, ms: u64, events: &[Event]) {
    for event in events {
        rig.turns.thread_event(7, event, rig.at(ms));
    }
}

/// `text` as a stream tells it: the first piece begins a message, the others go on from it.
fn streamed(text: &str, size: usize) -> Vec<Event> {
    let mut at = 0;
    let mut events = Vec::new();
    while at < text.len() {
        let mut end = (at + size).min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        events.push(Event::Said { text: text[at..end].into(), fresh: at == 0 });
        at = end;
    }
    events
}

fn echo_and_start() -> Vec<Event> {
    vec![Event::User { text: ASKED.into(), queued: false, files: Vec::new() }, Event::Started]
}

/// A turn of the stream that is told up to its end, and the first phrase said, with the voice that said it: `(rig, the voice of the first phrase)`.
fn said_ahead(agent: Agent, config: Config) -> (Rig, SpeechId) {
    let mut rig = Rig::new(agent, config);
    let sent = talk(&mut rig, 0);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    let mut told = echo_and_start();
    told.extend(streamed(TOLD, 12));
    tell(&mut rig, 1100, &told);
    assert_eq!(spoken(&rig), [FIRST], "the first phrase is said while the turn is at work");
    let voice = rig.voice.borrow().last();
    (rig, voice)
}

#[test]
fn each_agent_whose_words_come_as_a_stream_has_the_first_phrase_said_before_the_end_and_the_rest_once_after_it() {
    for agent in [Agent::Claude, Agent::Omp] {
        let mut rig = Rig::new(agent, Config::default());
        let sent = talk(&mut rig, 0);
        let mut told = turn_of(agent, ASKED, TOLD);
        let end = told.pop().expect("a turn ends");
        rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
        tell(&mut rig, 1100, &told);
        assert_eq!(spoken(&rig), [FIRST], "{agent:?}: the first phrase, before the turn is over, and nothing of what the agent said on the way");
        assert_eq!(rig.snap(1200).phase, Phase::Speaking, "{agent:?}");
        let last = rig.snap(1200).last.expect("the turn is in sight");
        assert_eq!((last.reply.as_deref(), last.voicing), (Some(FIRST), true), "{agent:?}");
        rig.voice_done(3000, Spoke::Finished);
        assert_eq!(rig.snap(3000).phase, Phase::Waiting, "{agent:?}: the turn is still waited for");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "{agent:?}: nothing listens by itself while the turn is at work");

        tell(&mut rig, 9000, &[end]);
        assert_eq!(spoken(&rig), [FIRST, REST], "{agent:?}: the rest of the reply, once, and the phrase that was said is not said again");
        assert_eq!(format!("{FIRST} {REST}"), clean::speakable(TOLD, 1600).text, "{agent:?}: in its order, and nothing left out");
        let last = rig.snap(9100).last.expect("the turn is in sight");
        assert_eq!((last.reply.as_deref(), last.voicing), (Some(TOLD), true), "{agent:?}: the strip shows the reply whole while the rest of it is said");
        rig.voice_done(12_000, Spoke::Finished);
        assert_eq!(rig.snap(12_000).phase, Phase::Idle, "{agent:?}");
        assert_eq!(spoken(&rig).len(), 2, "{agent:?}");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
    }
}

#[test]
fn where_a_message_is_told_whole_nothing_is_said_before_the_end_and_the_reply_is_read_in_full_then() {
    // Codex tells a message in one piece, and again as the end of the turn: nothing says that the first is the last, so the way that is kept is the end of the turn.
    let mut rig = Rig::new(Agent::Codex, Config::default());
    let sent = talk(&mut rig, 0);
    let mut told = turn_of(Agent::Codex, ASKED, TOLD);
    let end = told.pop().expect("a turn ends");
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    tell(&mut rig, 1100, &told);
    assert!(spoken(&rig).is_empty(), "the reply is complete in one piece, and still it is not known to be the last");
    assert_eq!(rig.snap(1200).phase, Phase::Waiting);
    tell(&mut rig, 9000, &[end]);
    assert_eq!(spoken(&rig), [TOLD], "read in full, once, when the turn is over");
}

#[test]
fn a_phrase_that_was_said_of_a_message_that_was_a_step_is_cut_at_the_call_that_follows_and_only_the_message_that_ends_the_turn_is_said_after() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, 0);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    let mut told = echo_and_start();
    told.extend(streamed(NARRATION, 10));
    tell(&mut rig, 1100, &told);
    assert_eq!(spoken(&rig), [NARRATION_FIRST], "what the agent said before a call looked like the beginning of an answer");
    let narration = rig.voice.borrow().last();
    tell(&mut rig, 1500, &tool("cargo"));
    assert_eq!(rig.voice.borrow().stopped, [narration], "and the call takes it back: the voice stops");
    assert_eq!(rig.snap(1500).phase, Phase::Waiting, "the turn is waited for as before");
    tell(&mut rig, 2000, &streamed(TOLD, 12));
    tell(&mut rig, 2100, &[done(Ended::Fine)]);
    assert_eq!(spoken(&rig), [NARRATION_FIRST, FIRST], "the rest is held while the phrase is said");
    rig.voice_done(3000, Spoke::Finished);
    assert_eq!(spoken(&rig), [NARRATION_FIRST, FIRST, REST], "and said at once when it is over: no word of the first message is in the reply");
    assert_eq!(rig.voice.borrow().stopped, [narration], "nothing else was cut");
}

#[test]
fn a_turn_that_is_stopped_or_fails_after_the_first_phrase_was_said_says_nothing_more_and_stops_what_is_said() {
    for (ended, how) in [(Ended::Stopped, How::Stopped), (Ended::Failed, How::Failed)] {
        let (mut rig, voice) = said_ahead(Agent::Claude, Config::default());
        tell(&mut rig, 1500, &[done(ended)]);
        assert!(rig.voice.borrow().stopped.contains(&voice), "{how:?}: the phrase that is still said stops");
        assert_eq!(spoken(&rig), [FIRST], "{how:?}: and nothing follows it");
        assert_eq!(rig.snap(1600).phase, Phase::Idle, "{how:?}");
        assert_eq!(rig.snap(1600).notice, Some(Notice::NoReply(how)), "{how:?}: the person is told that there is no reply");
        assert!(rig.turns.tick(rig.at(9000)).is_none());
        assert_eq!(spoken(&rig).len(), 1, "{how:?}");
    }
}

#[test]
fn a_person_who_stops_the_voice_over_the_first_phrase_is_not_read_the_rest_by_itself() {
    let (mut rig, voice) = said_ahead(Agent::Claude, Config::default());
    assert!(rig.turns.interrupt(rig.at(1500)).is_none());
    assert!(rig.voice.borrow().stopped.contains(&voice), "the voice is cut");
    assert_eq!(rig.snap(1500).phase, Phase::Waiting, "the turn is still waited for");
    tell(&mut rig, 2000, &[done(Ended::Fine)]);
    assert_eq!(spoken(&rig), [FIRST], "they asked for quiet: the rest of the reply is in the Thread, and nothing of it is said");
    assert_eq!(rig.snap(2100).phase, Phase::Idle);
    let last = rig.snap(2100).last.expect("the turn is in sight");
    assert_eq!((last.reply.as_deref(), last.voicing), (Some(TOLD), false), "the strip has the reply whole, and nothing is said of it");
    assert_eq!(rig.snap(2100).notice, None, "and no word of a reply that is missing: it is there");
}

#[test]
fn stopping_the_first_phrase_survives_a_tool_call_until_the_turn_ends() {
    let (mut rig, voice) = said_ahead(Agent::Claude, Config::default());
    assert!(rig.turns.interrupt(rig.at(1500)).is_none());
    tell(&mut rig, 1600, &tool("cargo"));
    tell(&mut rig, 1800, &streamed(NARRATION, 10));
    tell(&mut rig, 2000, &[done(Ended::Fine)]);
    assert_eq!(rig.voice.borrow().stopped, [voice]);
    assert_eq!(spoken(&rig), [FIRST]);
    assert_eq!(rig.snap(2100).last.unwrap().reply.as_deref(), Some(NARRATION));
    assert_eq!(rig.snap(2100).phase, Phase::Idle);

    let sent = talk(&mut rig, 3000);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(4050));
    tell(&mut rig, 4100, &echo_and_start());
    tell(&mut rig, 4200, &streamed(TOLD, 12));
    assert_eq!(spoken(&rig), [FIRST, FIRST]);
}

#[test]
fn leaving_the_thread_after_a_stop_does_not_delay_the_next_turn_on_return() {
    let (mut rig, _) = said_ahead(Agent::Claude, Config::default());
    assert!(rig.turns.interrupt(rig.at(1500)).is_none());
    let mut away = rig.look();
    away.binding = None;
    assert!(rig.turns.observe(away, rig.at(1600)).is_none());
    assert_eq!(rig.snap(1600).phase, Phase::Paused(Pause::Target));
    assert!(rig.turns.observe(open_look(Agent::Claude), rig.at(1800)).is_none());
    assert!(rig.turns.resume(rig.at(2000)).is_none());
    assert_eq!(rig.snap(2100).phase, Phase::Idle);
    let sent = talk(&mut rig, 3000);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(4050));
    tell(&mut rig, 4100, &echo_and_start());
    tell(&mut rig, 4200, &streamed(TOLD, 12));
    assert_eq!(spoken(&rig), [FIRST, FIRST]);
}

#[test]
fn stopping_the_first_phrase_after_the_turn_ended_does_not_start_the_rest() {
    let (mut rig, voice) = said_ahead(Agent::Claude, Config::default());
    tell(&mut rig, 1400, &[done(Ended::Fine)]);
    assert!(rig.snap(1400).reply_held);
    assert!(rig.turns.interrupt(rig.at(1500)).is_none());
    assert!(rig.voice.borrow().stopped.contains(&voice));
    assert_eq!(rig.snap(1500).phase, Phase::Idle);
    assert!(!rig.snap(1500).reply_held);
    assert_eq!(rig.snap(1500).last.unwrap().reply.as_deref(), Some(TOLD));
    assert!(rig.turns.tick(rig.at(9000)).is_none());
    assert_eq!(spoken(&rig), [FIRST]);
}

#[test]
fn a_talk_that_is_open_is_never_spoken_over_by_a_phrase_and_the_reply_is_said_in_full_after_it() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, 0);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    tell(&mut rig, 1100, &echo_and_start());
    // The person holds the key for a follow-up while the agent works: the microphone is theirs.
    assert!(rig.turns.key_down(false, false, rig.at(2000)).is_none());
    assert_eq!(rig.snap(2000).phase, Phase::Listening);
    tell(&mut rig, 2050, &streamed(TOLD, 12));
    assert!(spoken(&rig).is_empty(), "the voice is never over the microphone");
    tell(&mut rig, 2100, &[done(Ended::Fine)]);
    assert!(spoken(&rig).is_empty(), "and the reply waits for the talk to be over");
    assert!(rig.snap(2100).reply_held);
    assert!(rig.turns.key_up(rig.at(2200)).is_none(), "a tap of the key is no speech");
    assert_eq!(spoken(&rig), [TOLD], "the whole reply, once: no phrase of it was said before");
    assert_eq!(rig.snap(2300).phase, Phase::Speaking);
}

#[test]
fn a_pause_holds_the_reply_whole_for_the_person_who_goes_on_whether_it_came_before_the_first_phrase_or_after() {
    // Paused over the phrase that is being said: it is cut, and is said again from its start with the rest when the conversation goes on, once.
    let (mut rig, voice) = said_ahead(Agent::Claude, Config::default());
    assert!(rig.turns.pause(rig.at(1500)).is_none());
    assert!(rig.voice.borrow().stopped.contains(&voice));
    tell(&mut rig, 2000, &[done(Ended::Fine)]);
    assert_eq!(spoken(&rig), [FIRST], "nothing is said over a pause");
    assert!(rig.snap(2100).reply_held);
    assert!(rig.turns.resume(rig.at(3000)).is_none());
    assert_eq!(spoken(&rig), [FIRST, TOLD], "the reply is read once, whole, when it goes on");
    assert!(!rig.snap(3100).reply_held);

    // Paused before the stream: no phrase is said, and the reply is read whole when it goes on.
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, 0);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    tell(&mut rig, 1100, &echo_and_start());
    assert!(rig.turns.pause(rig.at(1200)).is_none());
    tell(&mut rig, 1300, &streamed(TOLD, 12));
    assert!(spoken(&rig).is_empty());
    tell(&mut rig, 1400, &[done(Ended::Fine)]);
    assert!(rig.turns.resume(rig.at(2000)).is_none());
    assert_eq!(spoken(&rig), [TOLD]);
}

#[test]
fn the_rest_waits_for_the_phrase_that_is_still_said_and_follows_it_in_the_same_moment_that_it_ends() {
    let (mut rig, _) = said_ahead(Agent::Claude, Config::default());
    tell(&mut rig, 1500, &[done(Ended::Fine)]);
    assert_eq!(spoken(&rig), [FIRST], "the voice is never over itself");
    assert!(rig.snap(1500).reply_held);
    assert_eq!(rig.snap(1500).phase, Phase::Speaking);
    rig.voice_done(3000, Spoke::Finished);
    assert_eq!(spoken(&rig), [FIRST, REST], "the rest is said as the phrase ends, and once");
    assert!(!rig.snap(3000).reply_held);
    assert_eq!(rig.snap(3000).phase, Phase::Speaking);
    rig.voice_done(6000, Spoke::Finished);
    assert_eq!(rig.snap(6000).phase, Phase::Idle);
    assert_eq!(spoken(&rig).len(), 2);
}

#[test]
fn a_hands_free_call_keeps_its_microphone_shut_over_the_phrase_and_while_the_turn_is_at_work_and_listens_again_after_the_rest() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    rig.hear(500, Heard::Words("fix the parser".into()));
    rig.turns.tick(rig.at(1700));
    assert!(rig.turns.tick(rig.at(2500)).is_none());
    let sent = rig.hear(2600, Heard::Said("Fix the parser.".into())).expect("it goes");
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(2650));
    let mut told = vec![Event::User { text: "Fix the parser.".into(), queued: false, files: Vec::new() }, Event::Started];
    told.extend(streamed(TOLD, 12));
    tell(&mut rig, 2700, &told);
    assert_eq!(spoken(&rig), [FIRST]);
    assert_eq!(rig.mic.borrow().opened.len(), 1, "the microphone is not opened over the voice");
    rig.voice_done(4500, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(8000)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1, "and not while the turn is still waited for, as it was not before");
    assert_eq!(rig.snap(8000).phase, Phase::Waiting);
    tell(&mut rig, 9000, &[done(Ended::Fine)]);
    assert_eq!(spoken(&rig), [FIRST, REST]);
    rig.voice_done(12_000, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(12_800)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 2, "it listens again after the last of the reply, a moment later");
}

#[test]
fn the_voice_is_asked_for_as_the_first_phrase_is_told_and_that_is_the_moment_that_the_reply_is_counted_ready() {
    let ms = Duration::from_millis;
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, 0);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    let mut told = echo_and_start();
    told.extend(streamed(TOLD, 12));
    tell(&mut rig, 1100, &told);
    let pace = rig.turns.pace();
    assert_eq!((pace.ready, pace.queued), (Some(ms(200)), Some(ms(200))), "counted from the last words, at the phrase and not at the end of the turn");
    assert_eq!(pace.after_told, Some(ms(0)), "and the end of the turn was not what it waited for");
    tell(&mut rig, 9000, &[done(Ended::Fine)]);
    assert_eq!(rig.turns.pace().ready, Some(ms(200)), "the end of the turn changes none of it");
}

#[test]
fn a_reply_that_does_not_begin_with_the_words_that_were_said_is_said_whole_and_what_was_still_said_stops() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 1000, "fix the parser");
    b.at(1100, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1200, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(1300, Input::Saw(Seen::Early { turn, text: FIRST.into() }));
    let Some(Effect::Speak { id: first, text }) = fx.first() else { panic!("{fx:?}") };
    assert_eq!(text, FIRST);
    let other = "A different account of it entirely. It does not begin with the phrase that was said before.";
    let fx = b.at(2000, Input::Saw(Seen::Replied { turn, text: other.into() }));
    assert!(matches!(&fx[..], [Effect::Silence(stopped), Effect::Speak { text, .. }] if stopped == first && text == other), "{fx:?}");
}

#[test]
fn a_reply_that_is_all_said_already_leaves_nothing_to_read_and_nothing_to_say_about_it() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 1000, "fix the parser");
    b.at(1100, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1200, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(1300, Input::Saw(Seen::Early { turn, text: FIRST.into() }));
    let Some(Effect::Speak { id: first, .. }) = fx.first() else { panic!("{fx:?}") };
    b.at(2000, Input::Spoke { speech: *first, how: Spoke::Finished });
    assert_eq!(b.phase(), Phase::Waiting);
    let fx = b.at(3000, Input::Saw(Seen::Replied { turn, text: FIRST.into() }));
    assert!(fx.is_empty(), "nothing is said again: {fx:?}");
    assert_eq!(b.phase(), Phase::Idle, "and the conversation goes on");
    assert_eq!(b.snap(3000).notice, None, "with no notice that there was nothing to read");
    // A phrase that is told for a turn that is not waited for is nobody's.
    let stale = TurnId::new(Call(1), 9);
    assert!(b.at(3100, Input::Saw(Seen::Early { turn: stale, text: FIRST.into() })).is_empty());
}
