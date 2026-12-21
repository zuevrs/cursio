//! A second spoken turn in the same conversation, with each of the three agents, as a window runs a conversation: the first reply is read to its end or is cut, the person speaks again, and
//! only the reply to the second message is read. Around it, what must not disturb it: the end of the first reading that comes late, the wait that the person gives up, the agent that is
//! started again between the two turns, a conversation that is begun anew in the same Thread, and a call that is paused and resumed while the window shows another Thread (`target_then_pause`).
//!
//! What each agent tells the Thread is what its adapter tells (`fixtures::turn_of`, held against the wires of the agents by `adapters`). The three of them differ in what a reply is made of,
//! so each scenario is run with every one. Nothing here opens a device, starts an agent or waits for time.

use super::fixtures::*;
use super::super::*;
use crate::chat::{Event, How as Ended};
use crate::speech::Heard;
use std::collections::VecDeque;
use std::time::Instant;

mod hands_free;
mod late_answer;
mod target_then_pause;

const FIRST: &str = "Run the tests.";
const SECOND: &str = "And then the lint.";
const THIRD: &str = "Now the docs.";
const FIRST_REPLY: &str = "The suite is green. Two files changed.";
const SECOND_REPLY: &str = "Lint is clean. Nothing to fix.";
const THIRD_REPLY: &str = "The docs build. One link is dead.";

/// The person holds the key from `from` for most of a second and says `words`; returns what is handed to the Thread.
fn talk(rig: &mut Rig, from: u64, words: &str) -> Submission {
    assert!(rig.turns.key_down(false, false, rig.at(from)).is_none());
    assert!(rig.hear(from + 300, Heard::Words(words.into())).is_none());
    assert!(rig.turns.key_up(rig.at(from + 900)).is_none());
    rig.hear(from + 1000, Heard::Said(words.into())).expect("the final words are handed over")
}

fn spoken(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

/// The first turn, whole: said, handed over, answered, and the answer read. Returns what was handed over and the voice that reads it.
fn first_turn(rig: &mut Rig, agent: Agent) -> (Submission, SpeechId) {
    let first = talk(rig, 0, FIRST);
    assert_eq!(first.text, FIRST, "{agent:?}");
    rig.deliver(1100, &first, &turn_of(agent, FIRST, FIRST_REPLY));
    assert_eq!(spoken(rig), [FIRST_REPLY], "{agent:?}: the reply to the first message is read, once");
    assert_eq!(rig.snap(1200).phase, Phase::Speaking, "{agent:?}");
    let voice = rig.voice.borrow().last();
    (first, voice)
}

/// What the Thread tells of a turn that the person stopped: the echo of the words, the start, a part of an answer, and an end that says it was stopped.
fn stopped_turn(asked: &str) -> Vec<Event> {
    vec![
        Event::User { text: asked.into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Half of an answer that".into(), fresh: true },
        done(Ended::Stopped),
    ]
}

#[test]
fn two_spoken_turns_with_each_agent_are_two_messages_and_two_readings_of_two_replies() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let call = rig.turns.call().expect("a call");
        let (first, first_voice) = first_turn(&mut rig, agent);
        // The recognizer says the last words of the first talk again, late: it is nothing, and nothing is handed over twice.
        assert!(rig.hear(1200, Heard::Said(FIRST.into())).is_none(), "{agent:?}");
        rig.voice_done(3000, Spoke::Finished);
        assert_eq!(rig.snap(3000).phase, Phase::Idle, "{agent:?}");
        assert!(rig.turns.tick(rig.at(3500)).is_none(), "{agent:?}: nothing goes by itself behind the first message");

        let second = talk(&mut rig, 4000, SECOND);
        assert_eq!(second.text, SECOND, "{agent:?}: the words of the second talk and no part of the first");
        assert_eq!((first.turn.number(), second.turn.number()), (1, 2), "{agent:?}: two messages, numbered");
        assert_ne!(first.turn, second.turn, "{agent:?}");
        rig.deliver(5100, &second, &turn_of(agent, SECOND, SECOND_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}: one reading for each reply, in order, and the first is not read again");
        assert_ne!(rig.voice.borrow().last(), first_voice, "{agent:?}: the second reading is another one");
        rig.voice_done(7000, Spoke::Finished);
        assert_eq!(rig.snap(7000).phase, Phase::Idle, "{agent:?}");
        assert!(rig.turns.tick(rig.at(9000)).is_none(), "{agent:?}");
        assert_eq!(spoken(&rig).len(), 2, "{agent:?}");
        assert_eq!(rig.mic.borrow().opened.len(), 2, "{agent:?}: one talk for each message, and push to talk opens nothing by itself");
        assert_eq!(rig.turns.call(), Some(call), "{agent:?}: the same conversation");
        assert_eq!(rig.turns.binding(), Some(&binding(agent)), "{agent:?}: and the same Thread, agent and session");
    }
}

#[test]
fn a_second_turn_that_is_said_in_the_same_words_or_answered_in_the_same_words_is_still_a_message_and_a_reading() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let (first, _) = first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        // The person says the same words again: a second message with a number of its own, answered in other words.
        let again = talk(&mut rig, 4000, FIRST);
        assert_eq!(again.text, FIRST, "{agent:?}");
        assert_ne!(again.turn, first.turn, "{agent:?}");
        rig.deliver(5100, &again, &turn_of(agent, FIRST, SECOND_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}: the same question is a new turn, and the answer to it is the one read");
        rig.voice_done(7000, Spoke::Finished);
        // Another question, answered in the very words of the first answer: it is read again, for it is the answer of this turn.
        let third = talk(&mut rig, 8000, THIRD);
        rig.deliver(9100, &third, &turn_of(agent, THIRD, FIRST_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY, FIRST_REPLY], "{agent:?}: an answer is told apart by the turn it ends, and not by its words");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}: nothing of it was a callback that named what is not open");
    }
}

#[test]
fn the_end_of_the_first_reading_that_comes_late_is_nothing_to_the_second_turn_with_each_agent() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let (_, first_voice) = first_turn(&mut rig, agent);
        // The person speaks over the reading: the voice is cut at the press and the microphone opens.
        assert!(rig.turns.key_down(false, false, rig.at(2500)).is_none(), "{agent:?}");
        assert!(rig.voice.borrow().stopped.contains(&first_voice), "{agent:?}: the voice is cut at the press");
        assert_eq!(rig.snap(2500).phase, Phase::Listening, "{agent:?}");
        // The reading had reached its end in the same moment, and the system says so, late: it is no news to the talk that began over it.
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Finished));
        assert!(rig.turns.tick(rig.at(2550)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(2550).phase, Phase::Listening, "{agent:?}: the talk goes on");
        assert_eq!(rig.turns.ignored(), 1, "{agent:?}: the late word named a reading that is over");
        assert!(rig.hear(2800, Heard::Words(SECOND.into())).is_none(), "{agent:?}");
        assert!(rig.turns.key_up(rig.at(3400)).is_none(), "{agent:?}");
        let second = rig.hear(3500, Heard::Said(SECOND.into())).expect("the second message goes, whole");
        assert_eq!(second.text, SECOND, "{agent:?}");

        // The end of the first reading is told once more while the agent works on the second message: the wait for its reply is not touched.
        rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(3600));
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Cut));
        assert!(rig.turns.tick(rig.at(3700)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(3700).phase, Phase::Waiting, "{agent:?}");
        let events = turn_of(agent, SECOND, SECOND_REPLY);
        let (echo, rest) = events.split_first().expect("a turn has events");
        rig.turns.thread_event(7, echo, rig.at(3800));
        for event in rest {
            rig.turns.thread_event(7, event, rig.at(3900));
        }
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}: the reply to the second message is read once, and the first is not read again");
        let second_voice = rig.voice.borrow().last();
        assert_ne!(second_voice, first_voice, "{agent:?}");

        // And while the second reading is on, the first one's end comes yet again: the voice that is on is not ended by it, and nothing opens the microphone over it.
        let opened = rig.mic.borrow().opened.len();
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Finished));
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Cut));
        assert!(rig.turns.tick(rig.at(4000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4000).phase, Phase::Speaking, "{agent:?}: the second reading goes on");
        assert!(!rig.voice.borrow().stopped.contains(&second_voice), "{agent:?}: it was not cut by a word about the first");
        assert_eq!(rig.mic.borrow().opened.len(), opened, "{agent:?}: and the microphone stays shut over it");
        assert_eq!(rig.turns.ignored(), 4, "{agent:?}: every word about the first reading was let go of");
        rig.voice_done(6000, Spoke::Finished);
        assert_eq!(rig.snap(6000).phase, Phase::Idle, "{agent:?}: the second reading ends as its own end says");
        // A last word about the first, long after: nothing.
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Finished));
        assert!(rig.turns.tick(rig.at(8000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(8000).phase, Phase::Idle, "{agent:?}");
        assert_eq!(spoken(&rig).len(), 2, "{agent:?}");
    }
}

#[test]
fn a_first_reading_that_never_ends_is_let_go_of_and_its_end_that_comes_much_later_is_nothing_to_the_second_turn() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let (_, first_voice) = first_turn(&mut rig, agent);
        // The voice never says that it is done: after the time that the reply is given, the call lets go of it and the person's turn has come.
        assert!(rig.turns.tick(rig.at(20_000)).is_none(), "{agent:?}");
        assert!(rig.voice.borrow().stopped.contains(&first_voice), "{agent:?}: a voice that is quiet for too long is let go of");
        assert_eq!(rig.snap(20_000).phase, Phase::Idle, "{agent:?}");
        let second = talk(&mut rig, 21_000, SECOND);
        rig.deliver(22_100, &second, &turn_of(agent, SECOND, SECOND_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}");
        // The system tells at last that the first reading was over, while the second is on: it is the first's, and the second goes on.
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Finished));
        assert!(rig.turns.tick(rig.at(22_200)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(22_200).phase, Phase::Speaking, "{agent:?}");
        assert_eq!(rig.turns.ignored(), 1, "{agent:?}");
        rig.voice_done(24_000, Spoke::Finished);
        assert_eq!(rig.snap(24_000).phase, Phase::Idle, "{agent:?}");
    }
}

#[test]
fn the_end_of_the_first_reading_that_comes_after_a_second_turn_was_begun_by_hands_free_changes_nothing() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        assert!(rig.turns.listen(rig.at(0)).is_none(), "{agent:?}");
        // The first phrase goes after its pause, and its reply is read with the microphone shut.
        assert!(rig.hear(500, Heard::Words("run the tests".into())).is_none());
        assert!(rig.turns.tick(rig.at(1700)).is_none());
        assert!(rig.turns.tick(rig.at(3700)).is_none());
        let first = rig.hear(3800, Heard::Said(FIRST.into())).expect("the phrase goes after its pause");
        rig.deliver(3900, &first, &turn_of(agent, FIRST, FIRST_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}");
        let first_voice = rig.voice.borrow().last();
        rig.voice_done(6000, Spoke::Finished);
        // The call listens again by itself once the reading is over, and the second phrase goes.
        assert!(rig.turns.tick(rig.at(6800)).is_none());
        assert_eq!(rig.mic.borrow().opened.len(), 2, "{agent:?}: it listens again after the reading, and not before");
        // The end of the first reading is told once more, from the system's own thread, while the person is speaking: the talk goes on.
        rig.voice.borrow_mut().ended.push((first_voice, Spoke::Finished));
        assert!(rig.hear(7300, Heard::Words("and then the lint".into())).is_none());
        assert_eq!(rig.snap(7300).phase, Phase::Listening, "{agent:?}: a word about a reading that is over does not end a talk");
        assert!(rig.turns.tick(rig.at(8500)).is_none());
        assert!(rig.turns.tick(rig.at(10_500)).is_none());
        let second = rig.hear(10_600, Heard::Said(SECOND.into())).expect("the second phrase goes after its pause");
        assert_eq!(second.text, SECOND, "{agent:?}");
        assert_eq!(second.turn.number(), 2, "{agent:?}");
        rig.deliver(10_700, &second, &turn_of(agent, SECOND, SECOND_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}");
        assert_eq!(rig.turns.ignored(), 1, "{agent:?}");
    }
}

#[test]
fn giving_up_the_wait_for_the_second_reply_reads_nothing_of_it_and_the_third_turn_has_only_its_own_reply() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        let second = talk(&mut rig, 4000, SECOND);
        rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5000));
        // The agent has begun the turn and has not ended it.
        let events = stopped_turn(SECOND);
        for event in &events[..3] {
            rig.turns.thread_event(7, event, rig.at(5100));
        }
        assert_eq!(rig.snap(5200).phase, Phase::Waiting, "{agent:?}");
        // The person stops the agent in the Thread: the turn ends as one that was stopped, and there is nothing of it to read.
        rig.turns.thread_event(7, &events[3], rig.at(5300));
        let after = rig.snap(5300);
        assert_eq!(after.phase, Phase::Idle, "{agent:?}");
        assert_eq!(after.notice, Some(Notice::NoReply(How::Stopped)), "{agent:?}: it says that there is no reply");
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: nothing of the stopped turn is read");
        assert!(rig.turns.tick(rig.at(6000)).is_none(), "{agent:?}: nothing is sent again by itself");
        // The agent's last words of the stopped turn reach the Thread after its end: nobody waits for them any more.
        rig.turns.thread_event(7, &Event::Said { text: "A last word of the stopped turn.".into(), fresh: true }, rig.at(6100));
        rig.turns.thread_event(7, &done(Ended::Fine), rig.at(6200));
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: and they are read by nobody");
        assert_eq!(rig.snap(6300).phase, Phase::Idle, "{agent:?}");

        // The third message goes, and the late tail of the stopped turn that the Thread tells before the third turn shows is no part of its reply.
        let third = talk(&mut rig, 7000, THIRD);
        assert_eq!(third.text, THIRD, "{agent:?}");
        assert_eq!(third.turn.number(), 3, "{agent:?}: the second was never handed over again");
        rig.turns.submitted(third.turn, Submitted::Accepted, rig.at(8050));
        rig.turns.thread_event(7, &Event::Said { text: "The tail of the stopped turn.".into(), fresh: true }, rig.at(8060));
        rig.turns.thread_event(7, &done(Ended::Stopped), rig.at(8070));
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: the tail of a turn that was stopped is read by nobody");
        for event in turn_of(agent, THIRD, THIRD_REPLY) {
            rig.turns.thread_event(7, &event, rig.at(8100));
        }
        assert_eq!(spoken(&rig), [FIRST_REPLY, THIRD_REPLY], "{agent:?}: the reply of the third turn, and of no other");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
    }
}

/// The conversation after its first reply was read and its second message went: the agent has begun the turn and has not ended it. What a person does next, while it is at work, is for the
/// test to say.
fn at_work_on_the_second(agent: Agent) -> (Rig, Submission) {
    let mut rig = Rig::new(agent, Config::default());
    first_turn(&mut rig, agent);
    rig.voice_done(3000, Spoke::Finished);
    let second = talk(&mut rig, 4000, SECOND);
    rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5000));
    for event in &stopped_turn(SECOND)[..3] {
        rig.turns.thread_event(7, event, rig.at(5100));
    }
    assert_eq!(rig.snap(5200).phase, Phase::Waiting, "{agent:?}");
    (rig, second)
}

#[test]
fn the_end_of_a_stopped_turn_that_comes_while_the_next_words_are_awaited_does_not_take_them_with_it() {
    for agent in AGENTS {
        let (mut rig, second) = at_work_on_the_second(agent);
        // The person holds the key for the third message and lets it go: the recognizer has not said its last words yet.
        assert!(rig.turns.key_down(false, false, rig.at(6000)).is_none(), "{agent:?}");
        assert!(rig.hear(6300, Heard::Words(THIRD.into())).is_none(), "{agent:?}");
        assert!(rig.turns.key_up(rig.at(6900)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(6950).phase, Phase::Finalizing, "{agent:?}");
        // The turn that was stopped ends in the same moment: nothing to read, and the talk is still the person's.
        assert!(rig.turns.thread_event(7, &done(Ended::Stopped), rig.at(6980)).is_none(), "{agent:?}");
        let shown = rig.snap(6990);
        assert_eq!(shown.notice, Some(Notice::NoReply(How::Stopped)), "{agent:?}: it says that there is no reply");
        assert_eq!(shown.phase, Phase::Finalizing, "{agent:?}: the talk goes on to its last words, and the end of the turn is not the end of it");
        // The last words come and go to the Thread as the third message: they are not let go of, and the microphone is not left open.
        let third = rig.hear(7000, Heard::Said(THIRD.into())).expect("the words of the talk go");
        assert_eq!(third.text, THIRD, "{agent:?}");
        assert_eq!(third.turn.number(), 3, "{agent:?}: the second was not handed over again");
        assert_ne!(third.turn, second.turn, "{agent:?}");
        assert_eq!(rig.snap(7050).phase, Phase::Sending, "{agent:?}");
        assert!(!rig.snap(7050).listening, "{agent:?}: the microphone is shut");
        rig.deliver(7100, &third, &turn_of(agent, THIRD, THIRD_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, THIRD_REPLY], "{agent:?}: the reply of the third message is read, and the stopped turn had none");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
    }
}

#[test]
fn the_end_of_a_stopped_turn_that_comes_while_the_key_is_held_leaves_the_talk_where_it_is() {
    for agent in AGENTS {
        let (mut rig, _) = at_work_on_the_second(agent);
        assert!(rig.turns.key_down(false, false, rig.at(6000)).is_none(), "{agent:?}");
        assert!(rig.hear(6300, Heard::Words(THIRD.into())).is_none(), "{agent:?}");
        assert!(rig.turns.thread_event(7, &done(Ended::Stopped), rig.at(6500)).is_none(), "{agent:?}");
        let shown = rig.snap(6600);
        assert_eq!(shown.phase, Phase::Listening, "{agent:?}: the person is still talking, and the conversation says so");
        assert_eq!(shown.words, THIRD, "{agent:?}: and what was said so far is still shown");
        assert!(shown.listening, "{agent:?}");
        assert!(rig.turns.key_up(rig.at(6900)).is_none(), "{agent:?}");
        let third = rig.hear(7000, Heard::Said(THIRD.into())).expect("the words of the talk go");
        assert_eq!((third.text.as_str(), third.turn.number()), (THIRD, 3), "{agent:?}");
        assert!(!rig.snap(7050).listening, "{agent:?}");
    }
}

#[test]
fn a_cancel_while_the_second_reply_is_awaited_leaves_the_wait_and_the_reply_is_read_once_when_it_comes() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        let second = talk(&mut rig, 4000, SECOND);
        rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5000));
        let events = turn_of(agent, SECOND, SECOND_REPLY);
        let (before_end, end) = events.split_at(events.len() - 1);
        for event in before_end {
            rig.turns.thread_event(7, event, rig.at(5100));
        }
        assert_eq!(rig.snap(5200).phase, Phase::Waiting, "{agent:?}");
        // What the panel's Cancel and the voice's Stop do with the agent at work is nothing: the wait goes on, and the agent is not touched.
        assert!(rig.turns.cancel(rig.at(5300)).is_none(), "{agent:?}");
        assert!(rig.turns.interrupt(rig.at(5310)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(5400).phase, Phase::Waiting, "{agent:?}");
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: nothing was read for the cancel");
        // The second reply comes, and is read once, and is not read again by anything that follows.
        rig.turns.thread_event(7, &end[0], rig.at(5500));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}");
        assert!(rig.turns.tick(rig.at(5600)).is_none(), "{agent:?}");
        rig.voice_done(7500, Spoke::Finished);
        assert!(rig.turns.tick(rig.at(9000)).is_none(), "{agent:?}");
        assert_eq!(spoken(&rig).len(), 2, "{agent:?}");
    }
}

#[test]
fn an_agent_that_is_started_again_between_two_turns_pauses_the_call_and_nothing_goes_to_the_new_one() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let call = rig.turns.call().expect("a call");
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        assert_eq!(rig.snap(3000).phase, Phase::Idle, "{agent:?}");
        let opened = rig.mic.borrow().opened.len();

        // The person starts the agent again: the Thread is tied to a session that is not the one the call began with.
        let moved = Binding { generation: binding(agent).generation + 1, ..binding(agent) };
        let look = Look { binding: Some(moved.clone()), facts: Facts::open() };
        assert!(rig.turns.observe(look.clone(), rig.at(4000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4000).phase, Phase::Paused(Pause::Target), "{agent:?}: the call stands still");
        assert_eq!(rig.turns.binding(), Some(&binding(agent)), "{agent:?}: and is never moved to the new session");
        // The person tries to talk: nothing is listened to, and nothing is handed to the new run.
        assert!(rig.turns.key_down(false, false, rig.at(4500)).is_none(), "{agent:?}");
        assert!(rig.turns.key_up(rig.at(4900)).is_none(), "{agent:?}");
        assert_eq!(rig.mic.borrow().opened.len(), opened, "{agent:?}: the microphone is not opened for a call that stands still");
        // What the new run tells is not the call's: a turn of its own, with a reply, is not read.
        for event in [Event::Reset].into_iter().chain(turn_of(agent, FIRST, "A reply of the new run.")) {
            assert!(rig.turns.thread_event(7, &event, rig.at(5000)).is_none(), "{agent:?}");
        }
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: nothing of the new run is read");
        // Going on is refused for as long as the Thread is another one, and the call stays where it stood.
        assert!(rig.turns.observe(look, rig.at(5500)).is_none());
        assert!(rig.turns.resume(rig.at(5600)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(5600).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert_eq!(rig.turns.call(), Some(call), "{agent:?}");
    }
}

#[test]
fn a_call_that_is_begun_again_after_a_restart_is_a_new_call_and_takes_nothing_of_the_old_one() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let old_call = rig.turns.call().expect("a call");
        let (_, old_voice) = first_turn(&mut rig, agent);
        // The agent is started again while its answer is being read: the voice is cut at once, and the call stands still.
        let moved = Binding { generation: binding(agent).generation + 1, ..binding(agent) };
        let look = Look { binding: Some(moved.clone()), facts: Facts::open() };
        assert!(rig.turns.observe(look.clone(), rig.at(2000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(2000).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert!(rig.voice.borrow().stopped.contains(&old_voice), "{agent:?}: a reading of the old run is cut when the call stands still");
        // The person ends the call and begins another one, in the Thread as it is now.
        rig.turns.end(rig.at(3000));
        assert!(!rig.turns.active(), "{agent:?}");
        let new_call = rig.turns.start(moved.clone(), Config::default(), look, rig.at(4000)).expect("a call is begun again");
        assert_ne!(new_call, old_call, "{agent:?}");
        assert_eq!(rig.turns.binding(), Some(&moved), "{agent:?}: it is tied to the Thread as it is, and not to what the old call was");
        assert_eq!(rig.snap(4000).phase, Phase::Idle, "{agent:?}");
        // A word of the old reading, a late one, is nobody's here.
        rig.voice.borrow_mut().ended.push((old_voice, Spoke::Finished));
        assert!(rig.turns.tick(rig.at(4100)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4100).phase, Phase::Idle, "{agent:?}");
        assert_eq!(rig.turns.ignored(), 1, "{agent:?}");
        assert_eq!(rig.snap(4100).call, new_call, "{agent:?}");
        // The old run's answer, which the Thread tells late, is read by nobody: nothing of the new call waits for it.
        for event in turn_of(agent, FIRST, FIRST_REPLY) {
            assert!(rig.turns.thread_event(7, &event, rig.at(4200)).is_none(), "{agent:?}");
        }
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: the old answer is not read again");
        // The new call's first message goes once, to the new session, and its reply is the one that is read.
        let again = talk(&mut rig, 5000, SECOND);
        assert_eq!(again.text, SECOND, "{agent:?}");
        assert_eq!(again.turn.number(), 1, "{agent:?}: the numbers of a call are its own");
        rig.deliver(6100, &again, &turn_of(agent, SECOND, SECOND_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}: the answer of the new call's own turn");
        // The old reading is told over once more while the new call's first reading is on: the numbers of the two calls' readings are the same, and the calls are not.
        let new_voice = rig.voice.borrow().last();
        assert_ne!(new_voice, old_voice, "{agent:?}");
        rig.voice.borrow_mut().ended.push((old_voice, Spoke::Cut));
        assert!(rig.turns.tick(rig.at(6200)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(6200).phase, Phase::Speaking, "{agent:?}: the word about the old call's voice does not end this call's");
        assert!(!rig.voice.borrow().stopped.contains(&new_voice), "{agent:?}");
        rig.voice_done(8000, Spoke::Finished);
        assert_eq!(rig.snap(8000).phase, Phase::Idle, "{agent:?}");
    }
}

#[test]
fn words_that_are_being_said_when_the_agent_is_started_again_never_go_to_the_new_one() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        // The person is in the middle of a sentence for the second turn when the agent is started again.
        assert!(rig.turns.key_down(false, false, rig.at(4000)).is_none(), "{agent:?}");
        let capture = rig.mic.borrow().last();
        assert!(rig.hear(4300, Heard::Words(SECOND.into())).is_none(), "{agent:?}");
        let moved = Binding { generation: binding(agent).generation + 1, ..binding(agent) };
        let look = Look { binding: Some(moved), facts: Facts::open() };
        assert!(rig.turns.observe(look, rig.at(4400)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4400).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert!(rig.mic.borrow().cancelled.contains(&capture), "{agent:?}: the talk is dropped with its microphone");
        // The key is let go and the recognizer says its last words: they belong to a talk that is gone.
        assert!(rig.turns.key_up(rig.at(4900)).is_none(), "{agent:?}");
        assert!(rig.hear(5000, Heard::Said(SECOND.into())).is_none(), "{agent:?}: the words of a talk that was dropped go nowhere");
        assert!(rig.turns.tick(rig.at(9000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(9000).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}");
        assert_eq!(rig.turns.unsent(), None, "{agent:?}: nothing is kept to be sent to the new run by the person's next press");
    }
}

#[test]
fn another_agent_in_the_same_thread_while_the_second_reply_is_awaited_pauses_the_call_and_its_answer_is_not_read() {
    for (at, agent) in AGENTS.into_iter().enumerate() {
        let other = AGENTS[(at + 1) % AGENTS.len()];
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        let second = talk(&mut rig, 4000, SECOND);
        rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5000));
        assert_eq!(rig.snap(5000).phase, Phase::Waiting, "{agent:?}");
        // The person carries the Thread on with another agent: the same pane, and an agent that the call was not begun with.
        let switched = Binding { agent: other, generation: binding(agent).generation + 1, ..binding(agent) };
        let look = Look { binding: Some(switched), facts: Facts::open() };
        assert!(rig.turns.observe(look, rig.at(5100)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(5100).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert_eq!(rig.turns.binding(), Some(&binding(agent)), "{agent:?}: the call stays tied to the agent it began with");
        // The other agent answers the same words in the same Thread: it is not the answer that the call waited for, and it is not read.
        for event in turn_of(other, SECOND, SECOND_REPLY) {
            assert!(rig.turns.thread_event(7, &event, rig.at(5200)).is_none(), "{agent:?}");
        }
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: the answer of another agent is not read by a call that was not begun with it");
        assert!(!rig.snap(5300).reply_held, "{agent:?}: and it is not kept to be read when the call goes on");
        assert!(rig.turns.resume(rig.at(5400)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(5400).phase, Phase::Paused(Pause::Target), "{agent:?}: going on is refused while the Thread is the other agent's");
    }
}

#[test]
fn the_third_turn_of_one_call_is_as_whole_as_the_second_whatever_the_agent() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        let second = talk(&mut rig, 4000, SECOND);
        rig.deliver(5100, &second, &turn_of(agent, SECOND, SECOND_REPLY));
        rig.voice_done(7000, Spoke::Finished);
        let third = talk(&mut rig, 8000, THIRD);
        assert_eq!((second.turn.number(), third.turn.number()), (2, 3), "{agent:?}");
        rig.deliver(9100, &third, &turn_of(agent, THIRD, THIRD_REPLY));
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY, THIRD_REPLY], "{agent:?}");
        rig.voice_done(11_000, Spoke::Finished);
        assert_eq!(rig.snap(11_000).phase, Phase::Idle, "{agent:?}");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
    }
}

#[test]
fn a_reply_that_the_thread_tells_a_plan_after_is_read_once_and_the_call_is_ready_for_the_next_turn_with_each_agent() {
    // The engine tells a plan that it held back while the turn was at work only when the turn ends, after the agent's last words (`plan_hold`), and the adapters tell the card of a helper and an
    // update of the agent's own to-do list in the same place. The reply was dropped for it, the voice never spoke and the person waited. It is read once, the call goes back to waiting
    // for the person when it is over, and the turn after it is read as well.
    for agent in AGENTS {
        for (what, rows) in beside_the_words() {
            let mut rig = Rig::new(agent, Config::default());
            let first = talk(&mut rig, 0, FIRST);
            rig.deliver(1100, &first, &with_rows_before_the_end(turn_of(agent, FIRST, FIRST_REPLY), &rows));
            assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}, {what}: the reply is read, once");
            assert_eq!(rig.snap(1200).phase, Phase::Speaking, "{agent:?}, {what}");
            rig.voice_done(3000, Spoke::Finished);
            assert_eq!(rig.snap(3000).phase, Phase::Idle, "{agent:?}, {what}: the call waits for the person again");
            assert!(rig.turns.tick(rig.at(3500)).is_none(), "{agent:?}, {what}: and nothing goes by itself");
            let second = talk(&mut rig, 4000, SECOND);
            rig.deliver(5100, &second, &turn_of(agent, SECOND, SECOND_REPLY));
            assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}, {what}: the next turn is read after it, and the first is not read again");
            rig.voice_done(7000, Spoke::Finished);
            assert_eq!(rig.snap(7000).phase, Phase::Idle, "{agent:?}, {what}");
            assert_eq!(rig.turns.ignored(), 0, "{agent:?}, {what}");
        }
    }
}

// A conversation walked at random, by the key. Whatever the order in which the person, the voice, the agent and the Thread do their things, these hold at every step: a message is handed over once,
// and only when the reply to the one before it is over; a reply is read once, and only the reply of the message that the conversation waits for; nothing is handed to a session that the
// conversation was not begun with; the microphone is open only for a talk; and the last words of a talk that was waited for are never let go of. A failure names its seed, so that the walk can be
// made again. A conversation that listens by itself opens the microphone only when nothing is at work, so that a talk and the end of a turn cannot meet there: it is walked apart (`hands_free`).

/// A small generator with a seed: the same seed gives the same walk.
struct Dice(u64);

impl Dice {
    fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

/// One message that the conversation handed to the Thread, and what became of its reply.
struct Told {
    call: Call,
    turn: TurnId,
    /// The words that went.
    text: String,
    reply: String,
    /// The Thread told the end of the turn, however it ended.
    ended: bool,
    /// The Thread told the end of the turn as a good one: the reply is whole.
    finished: bool,
    /// The agent that was at work on it was started again.
    lost: bool,
    /// The Thread did not take it.
    refused: bool,
    spoken: bool,
}

struct Walk {
    seed: u64,
    rig: Rig,
    dice: Dice,
    ms: u64,
    /// The session of the Thread as the conversation was last told it, and the one it was begun with.
    session: u64,
    begun_with: u64,
    /// The agent is at work on something that is none of the conversation's.
    own_work: bool,
    /// Whether the last look that the conversation was given said that the Thread is at work.
    working_seen: bool,
    /// What the Thread has yet to tell, each event with the message it belongs to, in the order that the Thread tells it.
    thread: VecDeque<(usize, Event)>,
    told: Vec<Told>,
    /// The words that the recognizer said at the end of a talk since a message last went: the next message is made of the last of them.
    finals: Vec<String>,
    talks: u32,
    read_before: usize,
    trace: Vec<String>,
}

/// Whether `text` is some of `finals`, in the order they were said and each once, put together with one space between them: what the conversation hands over is the words of the talks that went
/// into it, and a talk that the conversation let go of with a notice is not among them.
fn is_made_of(text: &str, finals: &[String]) -> bool {
    let mut rest = text;
    let mut taken = 0;
    for words in finals {
        let Some(after) = rest.strip_prefix(words.as_str()) else { continue };
        if after.is_empty() {
            rest = after;
            taken += 1;
        } else if let Some(after) = after.strip_prefix(' ') {
            rest = after;
            taken += 1;
        }
    }
    taken > 0 && rest.is_empty()
}

fn short(event: &Event) -> &'static str {
    match event {
        Event::User { .. } => "the echo of the words",
        Event::Started => "the start of the turn",
        Event::Said { .. } => "some words",
        Event::Thought { .. } => "a thought",
        Event::ToolBegan { .. } => "a tool begins",
        Event::ToolEnded { .. } => "a tool ends",
        Event::Retrying { .. } => "a retry",
        Event::Done { how: Ended::Fine, .. } => "the end of the turn",
        Event::Done { .. } => "the end of a stopped turn",
        _ => "something else",
    }
}

impl Walk {
    fn new(seed: u64) -> Walk {
        Walk::with(seed, Config::default())
    }

    fn with(seed: u64, config: Config) -> Walk {
        let agent = AGENTS[(seed % 3) as usize];
        let session = binding(agent).generation;
        Walk {
            seed,
            rig: Rig::new(agent, config),
            dice: Dice::new(seed),
            ms: 0,
            session,
            begun_with: session,
            own_work: false,
            working_seen: false,
            thread: VecDeque::new(),
            told: Vec::new(),
            finals: Vec::new(),
            talks: 0,
            read_before: 0,
            trace: Vec::new(),
        }
    }

    fn note(&mut self, what: String) {
        self.trace.push(what);
        if self.trace.len() > 16 {
            self.trace.remove(0);
        }
    }

    fn fail(&self, why: &str) -> ! {
        panic!("walk {} ({:?}): {why}\nthe last steps, the newest last:\n  {}", self.seed, self.rig.agent, self.trace.join("\n  "))
    }

    fn now(&mut self) -> Instant {
        self.ms += 30 + self.dice.below(1800);
        self.rig.at(self.ms)
    }

    fn look(&self) -> Look {
        let facts = Facts { working: self.own_work || !self.thread.is_empty(), ..Facts::open() };
        Look { binding: Some(Binding { generation: self.session, ..binding(self.rig.agent) }), facts }
    }

    fn observe(&mut self) {
        let look = self.look();
        self.working_seen = look.facts.working;
        let now = self.now();
        let got = self.rig.turns.observe(look, now);
        self.handed(got);
    }

    /// What the conversation hands to the Thread is looked at, and the Thread takes it or does not.
    fn handed(&mut self, got: Option<Submission>) {
        self.reads();
        let Some(sent) = got else { return };
        let Some(call) = self.rig.turns.call() else { self.fail("a message was handed over when no conversation is going") };
        self.note(format!("handed over {:?} as number {}", sent.text, sent.turn.number()));
        if self.told.iter().any(|told| told.turn == sent.turn) {
            self.fail("a message was handed over twice");
        }
        if let Some(before) = self.told.iter().rev().find(|told| told.call == call) {
            if !(before.ended || before.refused || before.lost) {
                self.fail("a message was handed over while the reply to the one before it was still awaited");
            }
        }
        if self.begun_with != self.session {
            self.fail("a message was handed over to a session that the conversation was not begun with");
        }
        if self.working_seen {
            self.fail("a message was handed over to a Thread that was said to be at work");
        }
        if !is_made_of(&sent.text, &self.finals) {
            self.fail(&format!("a message was handed over that is made of no words said since the last one: {:?} of {:?}", sent.text, self.finals));
        }
        self.finals.clear();
        let at = self.told.len();
        let reply = format!("Reply number {} is ready.", at + 1);
        self.told.push(Told { call, turn: sent.turn, text: sent.text.clone(), reply: reply.clone(), ended: false, finished: false, lost: false, refused: false, spoken: false });
        let now = self.now();
        if self.dice.below(20) == 0 {
            self.told[at].refused = true;
            self.finals = vec![sent.text.clone()];
            let got = self.rig.turns.submitted(sent.turn, Submitted::Refused(Refusal::Busy), now);
            self.handed(got);
            return;
        }
        let got = self.rig.turns.submitted(sent.turn, Submitted::Accepted, now);
        self.handed(got);
        let agent = self.rig.agent;
        self.thread.extend(turn_of(agent, &sent.text, &reply).into_iter().map(|event| (at, event)));
        // A Thread shows the words as a turn the moment that it takes them, most of the time.
        if self.dice.below(5) != 0 {
            self.tell(1);
        }
    }

    fn tell(&mut self, most: usize) {
        for _ in 0..most {
            let Some((at, event)) = self.thread.pop_front() else { return };
            match &event {
                Event::Done { how: Ended::Fine, .. } => {
                    self.told[at].ended = true;
                    self.told[at].finished = true;
                }
                Event::Done { .. } => self.told[at].ended = true,
                _ => {}
            }
            self.note(format!("the Thread tells {} of message {}", short(&event), at + 1));
            let now = self.now();
            let got = self.rig.turns.thread_event(7, &event, now);
            self.handed(got);
        }
    }

    fn recognizer(&mut self, capture: Option<CaptureId>, heard: Heard) {
        let Some(id) = capture.or_else(|| self.rig.mic.borrow().opened.last().copied()) else { return };
        self.rig.mic.borrow_mut().events.push(MicEvent::Heard(id, heard));
        let now = self.now();
        let got = self.rig.turns.tick(now);
        self.handed(got);
    }

    fn person_talks(&mut self) {
        self.talks += 1;
        let words = format!("say number {:03}", self.talks);
        self.note(format!("the person says {words:?}"));
        let now = self.now();
        let got = self.rig.turns.key_down(false, false, now);
        self.handed(got);
        self.and_then_something_else();
        self.recognizer(None, Heard::Words(words.clone()));
        self.and_then_something_else();
        let now = self.now();
        let got = self.rig.turns.key_up(now);
        self.handed(got);
        self.and_then_something_else();
        self.finals.push(words.clone());
        let waited_for = self.rig.turns.snapshot(self.rig.at(self.ms)).is_some_and(|shown| shown.phase == Phase::Finalizing);
        let handed_before = self.told.len();
        self.recognizer(None, Heard::Said(words));
        if waited_for {
            // The last words of a talk that was waited for are the end of it: they went to the Thread, or were kept with the reason, or the conversation stands still. They are never let go of.
            let shown = self.rig.turns.snapshot(self.rig.at(self.ms)).expect("a conversation is going");
            let went = self.told.len() > handed_before || shown.kept.is_some() || matches!(shown.phase, Phase::Paused(_)) || shown.notice.is_some();
            if shown.listening || !went {
                self.fail(&format!("the last words of a talk were let go of: phase {:?}, listening {}, kept {:?}", shown.phase, shown.listening, shown.kept));
            }
        }
    }

    /// Now and then something happens in the middle of what the person is doing.
    fn and_then_something_else(&mut self) {
        match self.dice.below(12) {
            0 => self.tell(1),
            1 => self.the_voice_says(),
            2 => self.observe(),
            3 => self.late_words_of_an_old_talk(),
            _ => {}
        }
    }

    /// The recognizer says the last words of a talk that is over, again and late. A talk that the microphone is open for is not over, and what is said of it is its own.
    fn late_words_of_an_old_talk(&mut self) {
        let opened: Vec<CaptureId> = self.rig.mic.borrow().opened.clone();
        let Some(&newest) = opened.last() else { return };
        let old = opened[self.dice.below(opened.len() as u64) as usize];
        let open = self.rig.turns.snapshot(self.rig.at(self.ms)).is_some_and(|shown| shown.listening);
        if old == newest && open {
            return;
        }
        self.note(format!("the recognizer says the last words of talk {} again", old.number()));
        self.recognizer(Some(old), Heard::Said("some old words".into()));
    }

    fn the_voice_says(&mut self) {
        let voices: Vec<SpeechId> = self.rig.voice.borrow().said.iter().map(|(id, _, _)| *id).collect();
        let Some(&last) = voices.last() else { return };
        // The end of what was said last, or a late one about what was said before, of this conversation or of another.
        let id = if self.dice.below(3) == 0 { voices[self.dice.below(voices.len() as u64) as usize] } else { last };
        let how = if self.dice.below(2) == 0 { Spoke::Finished } else { Spoke::Cut };
        self.note(format!("the voice says that reading number {} is over", id.number()));
        self.rig.voice.borrow_mut().ended.push((id, how));
        let now = self.now();
        let got = self.rig.turns.tick(now);
        self.handed(got);
    }

    fn time_goes(&mut self) {
        self.ms += self.dice.below(15_000);
        self.note("time goes".into());
        let now = self.now();
        let got = self.rig.turns.tick(now);
        self.handed(got);
    }

    fn person_presses(&mut self) {
        let now = self.now();
        let got = match self.dice.below(4) {
            0 => {
                self.note("the person cancels".into());
                self.rig.turns.cancel(now)
            }
            1 => {
                self.note("the person says stop".into());
                self.rig.turns.interrupt(now)
            }
            2 => {
                self.note("the key goes down".into());
                self.rig.turns.key_down(false, false, now)
            }
            _ => {
                self.note("the key goes up".into());
                self.rig.turns.key_up(now)
            }
        };
        self.handed(got);
    }

    fn person_pauses_or_goes_on(&mut self) {
        let now = self.now();
        let got = match self.dice.below(4) {
            0 => {
                self.note("the call is paused".into());
                self.rig.turns.pause(now)
            }
            1 => {
                self.note("the call goes on".into());
                self.rig.turns.resume(now)
            }
            2 => {
                self.note("the window loses its focus".into());
                self.rig.turns.focus(false, now)
            }
            _ => {
                self.note("the window has its focus back".into());
                self.rig.turns.focus(true, now)
            }
        };
        self.handed(got);
    }

    fn the_agent_is_stopped(&mut self) {
        let Some((at, front)) = self.thread.front() else { return };
        // A turn that was not shown yet has nothing to stop.
        if matches!(front, Event::User { .. }) {
            return;
        }
        let at = *at;
        self.note(format!("the agent is stopped in message {}", at + 1));
        self.thread.clear();
        self.thread.push_back((at, Event::Said { text: "A part of an answer that".into(), fresh: true }));
        self.thread.push_back((at, done(Ended::Stopped)));
    }

    fn the_agent_works_on_its_own(&mut self) {
        self.own_work = !self.own_work;
        self.note(format!("the agent {} at work on its own", if self.own_work { "is" } else { "is no longer" }));
        self.observe();
    }

    /// The agent is started again: what it was at work on is gone, the Thread tells that a new run begins, and sometimes what the run has of the conversation so far.
    fn the_agent_is_started_again(&mut self) {
        self.note("the agent is started again".into());
        for (at, _) in std::mem::take(&mut self.thread) {
            self.told[at].lost = true;
        }
        self.own_work = false;
        let hello = |ready| Event::Hello { who: "agent".into(), cwd: "/work".into(), ready, session: None };
        for event in [Event::Over, hello(false), hello(true)] {
            let now = self.now();
            let got = self.rig.turns.thread_event(7, &event, now);
            self.handed(got);
        }
        if self.dice.below(3) == 0 {
            self.note("the new run tells what it has of the conversation".into());
            let now = self.now();
            let got = self.rig.turns.thread_event(7, &Event::Reset, now);
            self.handed(got);
            let agent = self.rig.agent;
            for at in 0..self.told.len() {
                if !self.told[at].finished {
                    continue;
                }
                for event in turn_of(agent, "earlier words", &self.told[at].reply.clone()) {
                    let now = self.now();
                    let got = self.rig.turns.thread_event(7, &event, now);
                    self.handed(got);
                }
            }
        }
        self.session += 1;
        self.observe();
    }

    fn a_call_is_begun_again(&mut self) {
        self.note("the call is ended and another is begun".into());
        let now = self.now();
        self.rig.turns.end(now);
        let tied = Binding { generation: self.session, ..binding(self.rig.agent) };
        let look = self.look();
        self.working_seen = look.facts.working;
        let now = self.now();
        self.rig.turns.start(tied, Config::default(), look, now).expect("a call is begun again");
        self.begun_with = self.session;
        self.finals.clear();
    }

    /// What the conversation is after a step: the microphone is open only for a talk, and what was read is right.
    fn check(&mut self) {
        if let Some(shown) = self.rig.turns.snapshot(self.rig.at(self.ms)) {
            let in_a_talk = matches!(shown.phase, Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Editing);
            if shown.listening && !in_a_talk {
                self.fail(&format!("the microphone is open and the conversation is {:?}", shown.phase));
            }
        }
        self.reads();
    }

    /// What was read since it was last looked at is the reply of a message of this conversation that the agent ended well, read once, with no later message handed over before it was read.
    /// It is looked at after every call into the conversation, so that a reading and a message that follows it are told apart.
    fn reads(&mut self) {
        let read = spoken(&self.rig);
        let current = self.rig.turns.call();
        for text in read[self.read_before..].to_vec() {
            let Some(at) = self.told.iter().position(|told| told.reply == text) else {
                self.fail(&format!("something was read that is the reply to no message: {text:?}"));
            };
            let told = &self.told[at];
            if told.spoken {
                self.fail(&format!("a reply was read twice: {text:?}"));
            }
            if !told.finished {
                self.fail(&format!("a reply was read that the agent had not told to its end: {text:?}"));
            }
            if Some(told.call) != current {
                self.fail(&format!("the reply of an earlier conversation was read: {text:?}"));
            }
            if self.told[at + 1..].iter().any(|later| later.call == told.call) {
                self.fail(&format!("a reply was read after a later message of the conversation was handed over: {text:?}"));
            }
            self.told[at].spoken = true;
        }
        self.read_before = read.len();
    }

    fn walk(&mut self, steps: usize) {
        for _ in 0..steps {
            match self.dice.below(100) {
                0..=29 => self.person_talks(),
                30..=57 => {
                    let most = 1 + self.dice.below(4) as usize;
                    self.tell(most)
                }
                58..=62 => self.the_agent_is_stopped(),
                63..=72 => self.the_voice_says(),
                73..=79 => self.time_goes(),
                80..=84 => self.person_presses(),
                85 => self.the_agent_is_started_again(),
                86..=89 => self.a_call_is_begun_again(),
                90..=92 => self.person_pauses_or_goes_on(),
                93 => self.the_agent_works_on_its_own(),
                _ => self.observe(),
            }
            self.check();
        }
    }
}

#[test]
fn a_conversation_that_is_walked_at_random_never_sends_a_message_twice_reads_a_stale_reply_or_follows_another_session() {
    for seed in 1..=400 {
        Walk::new(seed).walk(80);
    }
}
