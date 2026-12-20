//! What the conversation keeps in sight of the turn that the Thread took last (`Snapshot::last`), so that the strip can show what was said and what the agent answered: the words as they went, what
//! the voice was asked to read of the reply, whether it is reading it now, and when all of it is let go of. Run with no devices and a clock that only moves when the test says. The words are made up
//! for the tests.

use super::super::*;
use super::fixtures::*;

const ASKED: &str = "Click Add one and tell me the count.";
const REPLY: &str = "The count is now one.";

/// A talk by the key whose words the Thread took, and the reply that came to it, which is being read. The turn, and the speech that reads it.
fn answered(b: &mut Bench, from: u64, asked: &str, reply: &str) -> (TurnId, SpeechId) {
    let turn = b.talk(from, from + 900, asked);
    b.at(from + 1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = b.at(from + 1100, Input::Saw(Seen::Replied { turn, text: reply.into() }));
    let speech = fx
        .iter()
        .find_map(|effect| match effect {
            Effect::Speak { id, .. } => Some(*id),
            _ => None,
        })
        .expect("the reply is read");
    (turn, speech)
}

#[test]
fn what_the_thread_took_is_kept_in_sight_with_the_reply_that_was_read_and_whether_it_is_read_now() {
    let mut b = Bench::new(Config::default());
    assert_eq!(b.snap(0).last, None);
    let turn = b.talk(0, 900, ASKED);
    assert_eq!(b.snap(1000).last, None, "the words are the phrase of the strip until the Thread says that it took them");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let last = b.snap(1050).last.expect("the turn that was taken is kept");
    assert_eq!((last.said.as_str(), last.reply.as_deref(), last.voicing), (ASKED, None, false), "no reply yet");
    let fx = b.at(1100, Input::Saw(Seen::Replied { turn, text: REPLY.into() }));
    let speech = fx.iter().find_map(|effect| if let Effect::Speak { id, .. } = effect { Some(*id) } else { None }).expect("read");
    let last = b.snap(1150).last.expect("kept");
    assert_eq!((last.said.as_str(), last.reply.as_deref(), last.voicing), (ASKED, Some(REPLY), true), "the reply is read now");
    b.at(3000, Input::Spoke { speech, how: Spoke::Finished });
    let last = b.snap(3050).last.expect("kept after it was read");
    assert_eq!((last.said.as_str(), last.reply.as_deref(), last.voicing), (ASKED, Some(REPLY), false), "read, and no longer");
}

#[test]
fn a_reply_that_could_not_be_read_is_kept_as_it_was_asked_to_be_read_and_is_no_longer_read() {
    let mut b = Bench::new(Config::default());
    let (_, speech) = answered(&mut b, 0, ASKED, REPLY);
    b.at(2000, Input::Spoke { speech, how: Spoke::Failed(NoVoice::Language("ru-RU".into())) });
    let last = b.snap(2050).last.expect("kept");
    assert_eq!((last.reply.as_deref(), last.voicing), (Some(REPLY), false));
}

#[test]
fn a_reply_with_nothing_to_read_leaves_the_words_alone_in_sight() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "show me the command");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(2000, Input::Saw(Seen::Replied { turn, text: "```sh\ncargo test\n```".into() }));
    let last = b.snap(2050).last.expect("kept");
    assert_eq!((last.said.as_str(), last.reply, last.voicing), ("show me the command", None, false));
}

#[test]
fn words_that_the_thread_refused_do_not_take_the_place_of_the_turn_it_took() {
    let mut b = Bench::new(Config::default());
    let (_, speech) = answered(&mut b, 0, ASKED, REPLY);
    b.at(3000, Input::Spoke { speech, how: Spoke::Finished });
    let second = b.talk(10_000, 10_900, "and the next one");
    b.at(11_000, Input::Sent { turn: second, outcome: Submitted::Refused(Refusal::Busy) });
    let last = b.snap(11_050).last.expect("the turn that was taken stays");
    assert_eq!((last.said.as_str(), last.reply.as_deref()), (ASKED, Some(REPLY)), "what did not go is kept as words that did not go, and is no turn");
}

#[test]
fn the_next_turn_that_the_thread_takes_takes_the_place_of_the_last_with_no_reply_of_its_own_yet() {
    let mut b = Bench::new(Config::default());
    let (_, speech) = answered(&mut b, 0, ASKED, REPLY);
    b.at(3000, Input::Spoke { speech, how: Spoke::Finished });
    let second = b.talk(10_000, 10_900, "and the next one");
    b.at(11_000, Input::Sent { turn: second, outcome: Submitted::Accepted });
    let last = b.snap(11_050).last.expect("kept");
    assert_eq!((last.said.as_str(), last.reply, last.voicing), ("and the next one", None, false), "the old reply does not stand beside the new words");
}

#[test]
fn what_a_helper_has_to_tell_is_no_reply_and_is_not_marked_as_one_that_is_read() {
    let mut b = Bench::new(Config::default());
    let (_, speech) = answered(&mut b, 0, ASKED, REPLY);
    b.at(3000, Input::Spoke { speech, how: Spoke::Finished });
    let fx = b.at(4000, Input::Announce { key: 1, text: "tester needs you: Run it?".into() });
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Speak { .. })), "the news is said");
    assert!(b.snap(4050).saying.is_some());
    let last = b.snap(4050).last.expect("kept");
    assert_eq!((last.reply.as_deref(), last.voicing), (Some(REPLY), false), "the voice is reading the news and not the reply");
}

#[test]
fn what_was_said_and_answered_stays_with_the_thread_it_was_said_in() {
    let mut b = Bench::new(Config::default());
    let (_, speech) = answered(&mut b, 0, ASKED, REPLY);
    b.at(3000, Input::Spoke { speech, how: Spoke::Finished });
    assert!(b.snap(3050).last.is_some());
    b.at(4000, Input::Look(Look { binding: Some(Binding { agent: Agent::Codex, ..binding(Agent::Claude) }), facts: Facts::open() }));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert_eq!(b.snap(4050).last, None, "another Thread has no part in it");
}
