//! The voice heard on its own in a conversation (`Turns::sample`): one sentence is said as a reply is, with the microphone shut, and it is no reply. Nothing is sent, nothing waits for it, what
//! the person has in hand is never given up for it, and the conversation is where it was when the sentence is over. Stand-ins for the microphone and the voice; the time is the test's.

use super::super::*;
use super::fixtures::*;
use crate::chat::Event;
use crate::speech::Heard;

const SENTENCE: &str = "This is how I sound.";
const REPLY: &str = "The suite is green. Two files changed.";

fn said(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

/// The person says a message with the key and the agent answers it: the reply is being read.
fn reply_is_being_read(rig: &mut Rig) {
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    rig.hear(300, Heard::Words("fix the parser".into()));
    assert!(rig.turns.key_up(rig.at(900)).is_none());
    let sent = rig.hear(1000, Heard::Said("Fix the parser.".into())).expect("the words go");
    rig.deliver(1100, &sent, &claude_turn("Fix the parser.", REPLY));
    assert_eq!(rig.snap(1200).phase, Phase::Speaking);
    assert_eq!(said(rig), [REPLY]);
}

#[test]
fn a_call_that_is_ready_says_the_sentence_with_the_microphone_shut_and_is_ready_again_after_it() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    assert!(rig.turns.sample(SENTENCE, rig.at(0)), "a call that waits for nothing says it");
    assert_eq!(said(&rig), [SENTENCE]);
    let shown = rig.snap(0);
    assert_eq!(shown.phase, Phase::Speaking, "it is the stage of a reply, so that the strip can stop it");
    assert_eq!(shown.saying.as_deref(), Some(SENTENCE));
    assert!(shown.words.is_empty() && shown.kept.is_none(), "nothing of it is a message");
    assert!(rig.mic.borrow().opened.is_empty() && rig.mic.borrow().cancelled.is_empty(), "no microphone is opened for it or let go of");
    rig.voice_done(1500, Spoke::Finished);
    let after = rig.snap(1500);
    assert_eq!(after.phase, Phase::Idle, "the call is where it was");
    assert_eq!(after.saying, None);
    assert_eq!(after.notice, None);
    assert_eq!(said(&rig), [SENTENCE], "and the sentence was said once");
}

#[test]
fn a_hands_free_microphone_that_only_waited_is_closed_for_the_sentence_and_listens_again_after_it() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    let waiting = rig.mic.borrow().last();
    assert_eq!(rig.snap(100).phase, Phase::Listening);
    assert!(rig.turns.sample(SENTENCE, rig.at(200)));
    assert_eq!(rig.mic.borrow().cancelled, vec![waiting], "a microphone that had heard nothing is let go of");
    assert_eq!(rig.snap(200).phase, Phase::Speaking);
    assert!(rig.turns.tick(rig.at(900)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1, "it is not opened over the voice");
    rig.voice_done(1500, Spoke::Finished);
    let after = rig.snap(1500);
    assert_eq!(after.phase, Phase::Idle);
    assert!(after.armed, "hands-free is still on");
    // A sample always keeps the 150 ms playback delay.
    assert!(rig.turns.tick(rig.at(1649)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1, "the room still rings with the voice");
    assert!(rig.turns.tick(rig.at(1650)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 2, "and a moment later it listens again");
    assert_eq!(rig.snap(1650).phase, Phase::Listening);
}

#[test]
fn what_the_microphone_hears_of_a_long_sentence_afterwards_is_let_go_of_and_never_sent() {
    // A sentence of some length is told by the comparison that tells a reply's echo (`echo::is_echo`). A short one has a comparison of its own, and `sample_echo` has those.
    const LONG: &str = "This is how the voice sounds when it reads a reply to you.";
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    rig.turns.listen(rig.at(0));
    rig.turns.sample(LONG, rig.at(200));
    rig.voice_done(1500, Spoke::Finished);
    rig.turns.tick(rig.at(2300));
    assert_eq!(rig.snap(2300).phase, Phase::Listening);
    rig.hear(2500, Heard::Words("this is how the voice sounds when it reads".into()));
    assert!(rig.turns.tick(rig.at(3800)).is_none());
    assert!(rig.turns.tick(rig.at(6000)).is_none());
    let sent = rig.hear(6100, Heard::Said("This is how the voice sounds when it reads a reply to you.".into()));
    assert!(sent.is_none(), "the voice's own words are no one's: {sent:?}");
    assert_eq!(rig.snap(6100).notice, Some(Notice::Echo));
}

#[test]
fn the_chosen_voice_says_the_sentence_whatever_its_language_and_the_next_reply_is_read_as_any_other() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    reply_is_being_read(&mut rig);
    assert_eq!(rig.voice.borrow().anywhere, [false], "a reply goes to the voice that fits its language");
    assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
    assert_eq!(rig.voice.borrow().anywhere, [false, true], "the sentence is said by the voice that was chosen, so that it is that voice that is heard");
    assert!(!preferences().anywhere, "and what the process holds is as it was");
    rig.voice_done(3000, Spoke::Finished);
    assert_eq!(said(&rig), [REPLY, SENTENCE, REPLY]);
    assert_eq!(rig.voice.borrow().anywhere, [false, true, false], "the reply that is read again is read as it was the first time");
}

#[test]
fn a_reply_that_is_being_read_is_put_back_and_read_again_from_its_start_after_the_sentence() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    reply_is_being_read(&mut rig);
    let reply = rig.voice.borrow().last();
    assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
    assert_eq!(rig.voice.borrow().stopped, vec![reply], "the reply is stopped so that two voices never talk");
    assert_eq!(said(&rig), [REPLY, SENTENCE]);
    assert_eq!(rig.snap(1500).saying.as_deref(), Some(SENTENCE));
    assert!(rig.snap(1500).reply_held, "and it is kept for after the sentence");
    rig.voice_done(3000, Spoke::Finished);
    assert_eq!(said(&rig), [REPLY, SENTENCE, REPLY], "it is read again once the sentence is over");
    assert_eq!(rig.snap(3000).phase, Phase::Speaking);
    rig.voice_done(5000, Spoke::Finished);
    assert_eq!(rig.snap(5000).phase, Phase::Idle);
    assert_eq!(said(&rig).len(), 3, "and nothing is said a fourth time");
}

#[test]
fn a_reply_that_comes_while_the_sentence_is_said_waits_for_its_end() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("fix the parser".into()));
    rig.turns.key_up(rig.at(900));
    let sent = rig.hear(1000, Heard::Said("Fix the parser.".into())).expect("the words go");
    let events = claude_turn("Fix the parser.", REPLY);
    assert!(matches!(events[..2], [Event::User { .. }, Event::Started]));
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    for event in &events[..2] {
        rig.turns.thread_event(7, event, rig.at(1060));
    }
    assert_eq!(rig.snap(1100).phase, Phase::Waiting, "the agent is at work");
    assert!(rig.turns.sample(SENTENCE, rig.at(1200)), "the call that waits for the agent says it");
    assert_eq!(rig.snap(1200).phase, Phase::Speaking);
    for event in &events[2..] {
        rig.turns.thread_event(7, event, rig.at(1500));
    }
    assert_eq!(said(&rig), [SENTENCE], "the reply does not talk over the sentence");
    assert!(rig.voice.borrow().stopped.is_empty());
    assert!(rig.snap(1600).reply_held);
    rig.voice_done(2600, Spoke::Finished);
    assert_eq!(said(&rig), [SENTENCE, REPLY], "it is read when the sentence is over");
    assert_eq!(rig.snap(2600).phase, Phase::Speaking);
}

#[test]
fn words_in_the_making_are_never_given_up_for_a_sentence() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut rig = Rig::new(Agent::Claude, long_grace_config());
    rig.turns.listen(rig.at(0));
    rig.hear(500, Heard::Words("open the settings".into()));
    assert!(!rig.turns.can_sample());
    assert!(!rig.turns.sample(SENTENCE, rig.at(600)), "the person is talking");
    assert!(said(&rig).is_empty());
    assert!(rig.mic.borrow().cancelled.is_empty(), "their microphone is left open");
    assert_eq!(rig.snap(600).phase, Phase::Listening);
    assert_eq!(rig.snap(600).words, "open the settings");
    assert_eq!(rig.snap(600).notice, Some(Notice::SampleWaits), "and they are told why");
    // The phrase that waits to go is theirs too.
    rig.turns.tick(rig.at(1900));
    assert_eq!(rig.snap(1900).phase, Phase::Pending);
    assert!(!rig.turns.sample(SENTENCE, rig.at(2000)));
    assert_eq!(rig.snap(2000).phase, Phase::Pending);
    // And so is the message that they put together.
    rig.turns.edit(rig.at(2100));
    assert_eq!(rig.snap(2100).phase, Phase::Editing);
    assert!(!rig.turns.sample(SENTENCE, rig.at(2200)));
    assert_eq!(rig.snap(2200).phase, Phase::Editing);
    assert!(said(&rig).is_empty(), "nothing was said in any of the three");
}

#[test]
fn a_key_that_is_held_is_the_persons_and_no_sentence_is_said_over_it() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("fix".into()));
    assert!(!rig.turns.sample(SENTENCE, rig.at(500)));
    assert!(said(&rig).is_empty());
    assert_eq!(rig.snap(500).phase, Phase::Listening);
    rig.turns.key_up(rig.at(900));
    let sent = rig.hear(1000, Heard::Said("Fix.".into()));
    assert_eq!(sent.map(|sent| sent.text), Some("Fix.".to_string()), "what they said still goes");
}

#[test]
fn previews_wait_for_explicit_resume() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.pause(rig.at(0));
    for at in [100, 2000] {
        assert!(!rig.turns.sample(SENTENCE, rig.at(at)));
        assert!(said(&rig).is_empty());
        assert_eq!(rig.snap(at).phase, Phase::Paused(Pause::Person));
        assert!(rig.mic.borrow().opened.is_empty());
    }
    rig.turns.resume(rig.at(2100));
    assert_eq!(rig.snap(2100).phase, Phase::Idle);
    assert!(rig.turns.sample(SENTENCE, rig.at(2200)));
    rig.voice_done(3500, Spoke::Finished);
    assert_eq!(rig.snap(3500).phase, Phase::Idle);
}

#[test]
fn a_pause_for_the_words_that_may_have_gone_keeps_its_quiet() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("fix the parser".into()));
    rig.turns.key_up(rig.at(900));
    let sent = rig.hear(1000, Heard::Said("Fix the parser.".into())).expect("the words go");
    rig.turns.submitted(sent.turn, Submitted::Uncertain, rig.at(1100));
    assert_eq!(rig.snap(1100).phase, Phase::Paused(Pause::Uncertain));
    assert!(!rig.turns.sample(SENTENCE, rig.at(1200)));
    assert!(said(&rig).is_empty());
    assert_eq!(rig.snap(1200).phase, Phase::Paused(Pause::Uncertain));
}

#[test]
fn a_voice_that_cannot_be_had_is_told_and_the_call_is_where_it_was() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.voice.borrow_mut().refuse = Some(NoVoice::Unavailable);
    rig.turns.sample(SENTENCE, rig.at(0));
    let shown = rig.snap(0);
    assert_eq!(shown.notice, Some(Notice::NoVoice(NoVoice::Unavailable)));
    assert_eq!(shown.phase, Phase::Idle);
    assert!(rig.mic.borrow().opened.is_empty());
}

#[test]
fn stopping_the_voice_stops_the_sentence_and_ending_the_call_does_too() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.sample(SENTENCE, rig.at(0));
    let first = rig.voice.borrow().last();
    rig.turns.interrupt(rig.at(500));
    assert_eq!(rig.voice.borrow().stopped, vec![first]);
    assert_eq!(rig.snap(500).phase, Phase::Idle);
    rig.turns.sample(SENTENCE, rig.at(900));
    let second = rig.voice.borrow().last();
    rig.turns.end(rig.at(1000));
    assert_eq!(rig.voice.borrow().stopped, vec![first, second]);
    assert!(!rig.turns.active());
}

#[test]
fn stopping_the_voice_over_the_sentence_stops_it_for_good_and_the_reply_that_was_put_aside_is_left_in_the_thread() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    reply_is_being_read(&mut rig);
    let reply = rig.voice.borrow().last();
    assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
    let sentence = rig.voice.borrow().last();
    rig.turns.interrupt(rig.at(1700));
    assert_eq!(rig.voice.borrow().stopped, vec![reply, sentence], "both voices are still");
    assert_eq!(rig.snap(1700).phase, Phase::Idle);
    assert!(!rig.snap(1700).reply_held, "the reply is not kept to be read behind the stop");
    rig.turns.tick(rig.at(9000));
    assert_eq!(said(&rig), [REPLY, SENTENCE], "and nothing is begun again");
}

#[test]
fn a_key_pressed_over_the_sentence_stops_it_and_is_the_persons_turn_and_what_is_said_goes_as_it_always_does() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    // The window enables conversation handling even when the person holds the key to speak.
    rig.turns.conversation(0, "");
    reply_is_being_read(&mut rig);
    assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
    let sentence = rig.voice.borrow().last();
    let opened = rig.mic.borrow().opened.len();
    rig.turns.key_down(false, false, rig.at(1700));
    assert!(rig.voice.borrow().stopped.contains(&sentence), "the sentence is cut at the press");
    assert_eq!(rig.snap(1700).phase, Phase::Listening, "the person talks over the voice, as over a reply");
    assert_eq!(rig.mic.borrow().opened.len(), opened + 1);
    assert!(!rig.snap(1700).reply_held, "the key ended the sample before the next words were heard");
    rig.hear(1900, Heard::Words("and then the lint".into()));
    rig.turns.key_up(rig.at(2300));
    let sent = rig.hear(2400, Heard::Said("And then the lint.".into())).expect("what was said goes");
    assert_eq!(sent.text, "And then the lint.");
    assert!(!rig.snap(2400).reply_held, "and the reply that was put aside is not read over the new message");
    assert_eq!(said(&rig), [REPLY, SENTENCE]);
}

#[test]
fn a_sentence_that_its_voice_never_ends_is_let_go_of_in_a_call_that_is_ready_and_in_one_that_stands_still() {
    for paused in [false, true] {
        let mut rig = Rig::new(Agent::Claude, Config::default());
        if paused {
            rig.turns.pause(rig.at(0));
            assert!(!rig.turns.sample(SENTENCE, rig.at(100)));
            rig.turns.tick(rig.at(60_000));
            assert!(said(&rig).is_empty());
            assert_eq!(rig.snap(60_000).phase, Phase::Paused(Pause::Person));
            continue;
        }
        rig.turns.sample(SENTENCE, rig.at(100));
        let id = rig.voice.borrow().last();
        rig.turns.tick(rig.at(5000));
        assert!(rig.voice.borrow().stopped.is_empty(), "paused {paused}: it is waited for");
        rig.turns.tick(rig.at(60_000));
        assert_eq!(rig.voice.borrow().stopped, vec![id], "paused {paused}: and given up on");
        assert_eq!(rig.snap(60_000).saying, None);
        assert_eq!(rig.snap(60_000).phase, if paused { Phase::Paused(Pause::Person) } else { Phase::Idle });
    }
}

#[test]
fn the_language_that_is_changed_in_a_call_is_the_next_talks_and_the_next_replys_and_never_the_one_that_is_open() {
    let mut rig = Rig::new(Agent::Claude, Config { language: "en-US".into(), ..Config::default() });
    rig.turns.key_down(false, false, rig.at(0));
    assert_eq!(rig.mic.borrow().languages, ["en-US"]);
    rig.turns.set_language("ru-RU".into());
    assert_eq!(rig.mic.borrow().languages, ["en-US"], "the talk that is open goes on in its own");
    rig.hear(300, Heard::Words("fix the parser".into()));
    rig.turns.key_up(rig.at(900));
    let sent = rig.hear(1000, Heard::Said("Fix the parser.".into())).expect("the words go");
    rig.deliver(1100, &sent, &claude_turn("Fix the parser.", REPLY));
    assert_eq!(rig.voice.borrow().said.last().map(|(_, _, language)| language.as_str()), Some("ru-RU"), "the next reply is told the new language");
    rig.voice_done(3000, Spoke::Finished);
    rig.turns.key_down(false, false, rig.at(4000));
    assert_eq!(rig.mic.borrow().languages, ["en-US", "ru-RU"], "and the next talk listens in it");
}
