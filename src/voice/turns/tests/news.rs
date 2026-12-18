//! What a conversation does with what a helper of the Thread's agent has to tell (`Input::Announce`): a question that waits on the screen, or an end. It is said aloud ONCE, when nothing else
//! is going on, after a reply that waits and never over one; it is let go of, and never said late, by a pause, a mute, the end, another Thread and a wait that is too long; the same event told
//! twice, and a speech that comes back after it was stopped, are nothing; and nothing that is said allows anything. The order of it is run on the machine alone (`Bench`).

use super::fixtures::*;
use super::super::*;
use std::time::Duration;

fn announce(key: u64, text: &str) -> Input {
    Input::Announce { key, text: text.into() }
}

/// Every speech that these effects ask for, with its words, in the order they were asked.
fn speeches(fx: &[Effect]) -> Vec<(SpeechId, String)> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Speak { id, text } => Some((*id, text.clone())),
            _ => None,
        })
        .collect()
}

/// The one speech that these effects ask for: more or fewer is a fault of the conversation.
fn one(fx: &[Effect]) -> (SpeechId, String) {
    let mut all = speeches(fx);
    assert_eq!(all.len(), 1, "one thing was to be said: {fx:?}");
    all.remove(0)
}

/// Everything that the conversation asked to be said so far.
fn said_so_far(b: &Bench) -> Vec<String> {
    speeches(&b.log).into_iter().map(|(_, text)| text).collect()
}

fn finished(b: &mut Bench, ms: u64, id: SpeechId) -> Vec<Effect> {
    b.at(ms, Input::Spoke { speech: id, how: Spoke::Finished })
}

/// A message of the conversation that the Thread took, whose reply is waited for.
fn waiting(config: Config) -> (Bench, TurnId) {
    let mut b = Bench::new(config);
    let turn = b.talk(0, 900, "ask the tester to run the checks");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1100, Input::Saw(Seen::Took { turn, queued: false }));
    assert_eq!(b.phase(), Phase::Waiting);
    (b, turn)
}

/// A conversation in which the key can be held for as long as a test wants it (a talk is ended for the person at `longest`).
fn long_talk() -> Config {
    let mut config = Config::default();
    config.timing.longest = Duration::from_secs(3600);
    config
}

// ---- said once, when nothing else is going on

#[test]
fn a_question_of_a_helper_is_said_once_and_the_same_event_again_is_nothing() {
    let mut b = Bench::new(Config::default());
    let (id, text) = one(&b.at(100, announce(1, "tester needs you: Run it?")));
    assert_eq!(text, "tester needs you: Run it?");
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.snap(100).saying.as_deref(), Some("tester needs you: Run it?"), "the strip shows what is said");
    assert!(b.at(150, announce(1, "tester needs you: Run it?")).is_empty(), "told again while it is said: once");
    assert!(finished(&mut b, 2000, id).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(2500, announce(1, "tester needs you: Run it?")).is_empty(), "told again after it was said: once");
    assert!(b.at(2600, Input::Tick).is_empty());
    assert_eq!(said_so_far(&b).len(), 1);
}

#[test]
fn nothing_that_is_said_allows_anything_and_a_question_that_waits_on_the_screen_is_not_answered_by_voice() {
    let mut b = Bench::new(Config::default());
    b.at(100, Input::Look(look_with(Agent::Claude, Facts { ask_waits: true, ..Facts::open() })));
    let (id, _) = one(&b.at(200, announce(1, "reviewer needs you: Allow it?")));
    // The key is pressed over it: the voice stops, and the microphone is not opened for an answer to a question that stands on the screen.
    let fx = b.at(300, down());
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == id)), "the key stops the voice: {fx:?}");
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Open { .. })), "a question that waits on the screen is answered on the screen: {fx:?}");
    assert_eq!(b.snap(300).notice, Some(Notice::Cannot(Refusal::AskWaits)), "the person is told why");
    assert!(b.submitted().is_empty(), "nothing was sent");
}

#[test]
fn two_events_are_said_one_after_the_other_and_none_over_the_other() {
    let mut b = Bench::new(Config::default());
    let (first, _) = one(&b.at(100, announce(1, "builder is done")));
    assert!(b.at(110, announce(2, "tester needs you")).is_empty(), "the second waits for the voice");
    let (_, text) = one(&finished(&mut b, 1500, first));
    assert_eq!(text, "tester needs you", "and is said when the first is over");
    assert_eq!(said_so_far(&b), ["builder is done", "tester needs you"]);
}

// ---- a reply to the person goes first, and the voice is never over itself

#[test]
fn a_reply_that_comes_while_a_helper_is_told_waits_and_is_said_after_it() {
    let (mut b, turn) = waiting(Config::default());
    let (id, _) = one(&b.at(1200, announce(1, "builder is done")));
    assert_eq!(b.phase(), Phase::Speaking);
    let fx = b.at(1500, Input::Saw(Seen::Replied { turn, text: "Started the checks.".into() }));
    assert!(fx.is_empty(), "the voice is not over itself: {fx:?}");
    assert!(b.snap(1500).reply_held, "the reply is kept for when the voice is quiet");
    let (_, text) = one(&finished(&mut b, 2500, id));
    assert_eq!(text, "Started the checks.", "the reply is said after it");
}

#[test]
fn a_reply_that_waits_for_the_end_of_a_talk_is_said_before_a_helper_is_told() {
    let (mut b, turn) = waiting(long_talk());
    b.at(2000, down());
    assert_eq!(b.phase(), Phase::Listening);
    assert!(b.at(2100, announce(1, "tester is done")).is_empty(), "the microphone is open: nothing is said over it");
    assert!(b.at(2200, Input::Saw(Seen::Replied { turn, text: "On it.".into() })).is_empty(), "nor is the reply");
    let fx = b.at(2300, Input::Cancel);
    let (id, text) = one(&fx);
    assert_eq!(text, "On it.", "the reply that was waited for goes first: {fx:?}");
    let (_, text) = one(&finished(&mut b, 3300, id));
    assert_eq!(text, "tester is done", "and the helper is told after it");
}

#[test]
fn the_key_cuts_it_short_and_what_comes_back_for_it_is_let_go_of_and_it_is_not_said_again() {
    let mut b = Bench::new(Config::default());
    let (id, _) = one(&b.at(100, announce(1, "builder is done")));
    let fx = b.at(400, down());
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == id)), "the key stops the voice: {fx:?}");
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Open { .. })), "and the person goes on: {fx:?}");
    assert!(finished(&mut b, 900, id).is_empty(), "what comes back for a speech that was stopped is let go of");
    assert_eq!(b.m.ignored(), 1);
    assert_eq!(said_so_far(&b).len(), 1, "what was cut short is not said again");
}

#[test]
fn what_the_person_cut_short_is_not_followed_by_the_next_of_them_at_once() {
    let mut b = Bench::new(Config::default());
    let (_, _) = one(&b.at(100, announce(1, "builder is done")));
    assert!(b.at(110, announce(2, "tester needs you")).is_empty());
    let fx = b.at(400, Input::Interrupt);
    assert!(speeches(&fx).is_empty(), "the person asked for quiet: {fx:?}");
    assert!(b.at(900, Input::Tick).is_empty());
    assert_eq!(said_so_far(&b), ["builder is done"]);
}

#[test]
fn it_waits_while_the_person_talks_and_is_said_when_the_talk_is_over() {
    let mut b = Bench::new(long_talk());
    b.at(0, down());
    assert!(b.at(500, announce(1, "tester failed: exit 1")).is_empty(), "the microphone is open");
    let fx = b.at(600, Input::Cancel);
    let (_, text) = one(&fx);
    assert_eq!(text, "tester failed: exit 1", "{fx:?}");
}

#[test]
fn a_message_that_is_put_together_is_the_persons_and_nothing_is_said_over_it() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    assert_eq!(b.phase(), Phase::Editing);
    assert!(b.at(100, announce(1, "builder is done")).is_empty(), "a message under the person's hands is not talked over");
    assert!(b.at(200, Input::Tick).is_empty());
    assert!(said_so_far(&b).is_empty());
}

// ---- let go of, never said late

#[test]
fn a_pause_stops_it_and_what_waited_is_not_said_when_the_conversation_goes_on() {
    let mut b = Bench::new(Config::default());
    let (id, _) = one(&b.at(100, announce(1, "builder is done")));
    assert!(b.at(200, announce(2, "tester needs you")).is_empty(), "this one waits for the voice");
    let fx = b.at(300, Input::Pause);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == id)), "what is said stops: {fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Person));
    assert!(b.at(400, announce(3, "fixer failed")).is_empty(), "a conversation that stands still says nothing");
    let fx = b.at(500, Input::Resume);
    assert!(speeches(&fx).is_empty(), "what waited is not news any more: {fx:?}");
    assert!(b.at(600, Input::Tick).is_empty());
    assert!(b.at(700, announce(3, "fixer failed")).is_empty(), "and what was let go of is not said as new when it is told again");
    assert_eq!(said_so_far(&b), ["builder is done"]);
}

#[test]
fn a_mute_says_none_of_it_and_stops_what_was_being_said_of_it_but_not_a_reply() {
    let mut b = Bench::new(Config::default());
    let (id, _) = one(&b.at(100, announce(1, "builder is done")));
    let fx = b.at(200, Input::Mute(true));
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == id)), "{fx:?}");
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(300, announce(2, "tester needs you")).is_empty(), "muted: nothing is said");
    b.at(400, Input::Mute(false));
    assert!(b.at(500, Input::Tick).is_empty(), "and what was told while it was muted is not said when it is not");
    assert_eq!(said_so_far(&b), ["builder is done"]);
    // A reply to the person is another thing: a mute does not stop it.
    let (mut b, turn) = waiting(Config::default());
    let (_, reply) = one(&b.at(1500, Input::Saw(Seen::Replied { turn, text: "Done.".into() })));
    assert_eq!(reply, "Done.");
    let fx = b.at(1600, Input::Mute(true));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Silence(_))), "{fx:?}");
}

#[test]
fn the_end_lets_go_of_it_and_what_is_told_after_the_end_is_nothing() {
    let mut b = Bench::new(long_talk());
    b.at(0, down());
    assert!(b.at(100, announce(1, "builder is done")).is_empty(), "waits for the talk");
    let fx = b.at(200, Input::End);
    assert!(speeches(&fx).is_empty(), "{fx:?}");
    assert_eq!(b.phase(), Phase::Ended(End::Person));
    assert!(b.at(300, announce(2, "tester needs you")).is_empty(), "an ended conversation says nothing");
    assert!(b.at(400, Input::Tick).is_empty());
    assert!(said_so_far(&b).is_empty());
}

#[test]
fn the_end_stops_what_is_being_said_and_a_speech_that_comes_back_late_changes_nothing() {
    let mut b = Bench::new(Config::default());
    let (id, _) = one(&b.at(100, announce(1, "builder is done")));
    let fx = b.at(200, Input::End);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == id)), "{fx:?}");
    assert!(finished(&mut b, 300, id).is_empty(), "the end of a speech of a conversation that is over is nobody's");
    assert_eq!(said_so_far(&b).len(), 1);
}

#[test]
fn another_thread_lets_go_of_it_and_nothing_is_told_of_a_thread_that_the_conversation_is_not_held_with() {
    let mut b = Bench::new(long_talk());
    b.at(0, down());
    assert!(b.at(100, announce(1, "builder is done")).is_empty(), "waits for the talk");
    // The window says that the Thread is another one now (another agent in it): the conversation pauses, and what waited is not said.
    b.at(200, Input::Look(open_look(Agent::Codex)));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert!(b.at(300, announce(2, "tester needs you")).is_empty(), "nothing is told of a Thread that the conversation is not held with");
    b.at(400, Input::Look(open_look(Agent::Claude)));
    b.at(500, Input::Resume);
    assert!(b.at(600, Input::Tick).is_empty());
    assert!(said_so_far(&b).is_empty());
}

#[test]
fn an_event_that_is_told_before_the_thread_was_looked_at_or_when_it_cannot_take_words_is_nothing() {
    let b = Bench::new(Config::default());
    // The look at the Thread has not been taken in yet: a conversation says nothing of a Thread that it has not seen, and does not keep it for when there is one.
    let mut m = Machine::new(Call::next(), binding(Agent::Claude), Config::default(), b.clock.at(0));
    assert!(m.step(announce(1, "builder is done"), b.clock.at(10)).is_empty(), "no look at the Thread yet");
    m.step(Input::Look(open_look(Agent::Claude)), b.clock.at(20));
    assert!(m.step(Input::Tick, b.clock.at(30)).is_empty(), "and it is not kept for when there is one");
    // A Thread whose link is down takes no news either.
    let mut b = Bench::new(Config::default());
    b.at(100, Input::Look(look_with(Agent::Claude, Facts { link_up: false, ..Facts::open() })));
    assert_eq!(b.phase(), Phase::Paused(Pause::Link));
    assert!(b.at(200, announce(2, "tester needs you")).is_empty());
}

#[test]
fn the_mac_going_to_sleep_lets_go_of_it() {
    let mut b = Bench::new(long_talk());
    b.at(0, down());
    assert!(b.at(100, announce(1, "builder is done")).is_empty(), "waits for the talk");
    b.at(200, Input::Sleep);
    assert!(matches!(b.phase(), Phase::Paused(Pause::Sleep)), "{:?}", b.phase());
    b.at(300, Input::Wake);
    b.at(400, Input::Resume);
    assert!(b.at(500, Input::Tick).is_empty());
    assert!(said_so_far(&b).is_empty());
}

#[test]
fn what_waits_too_long_is_let_go_of_and_not_said_late() {
    let mut b = Bench::new(long_talk());
    b.at(0, down());
    assert!(b.at(1_000, announce(1, "builder is done")).is_empty(), "waits for the talk");
    assert!(b.at(30_000, Input::Tick).is_empty());
    // The talk ends a minute after the event: the voice that would say it now would be telling the person what they saw a minute ago.
    let fx = b.at(62_000, Input::Cancel);
    assert!(speeches(&fx).is_empty(), "{fx:?}");
    assert!(b.at(62_500, Input::Tick).is_empty());
    assert!(said_so_far(&b).is_empty());
}

#[test]
fn only_so_many_wait_and_the_oldest_are_let_go_of() {
    let mut b = Bench::new(long_talk());
    b.at(0, down());
    for key in 1..=5 {
        assert!(b.at(100 + key, announce(key, &format!("helper {key} is done"))).is_empty());
    }
    let (id, text) = one(&b.at(1_000, Input::Cancel));
    assert_eq!(text, "helper 3 is done", "the two oldest were let go of");
    let (id, text) = one(&finished(&mut b, 2_000, id));
    assert_eq!(text, "helper 4 is done");
    let (_, text) = one(&finished(&mut b, 3_000, id));
    assert_eq!(text, "helper 5 is done");
}

#[test]
fn a_voice_that_cannot_say_it_is_told_of_in_a_notice_and_the_event_is_not_tried_again() {
    let mut b = Bench::new(Config::default());
    let (id, _) = one(&b.at(100, announce(1, "builder is done")));
    let fx = b.at(200, Input::Spoke { speech: id, how: Spoke::Failed(NoVoice::Unavailable) });
    assert!(speeches(&fx).is_empty(), "{fx:?}");
    assert!(matches!(b.snap(200).notice, Some(Notice::NoVoice(_))), "the person is told that the voice did not say it");
    assert!(b.at(300, announce(1, "builder is done")).is_empty(), "the same event is not tried again");
}
