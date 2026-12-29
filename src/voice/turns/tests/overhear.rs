//! What hears the person's words before the conversation takes them: a screen control that takes some of them, and a conversation that goes on as ever with the rest.

use super::fixtures::*;
use super::super::*;
use super::barge::{asked, stage};
use super::cut_in::{FRAME, SPEECH, quiet};
use crate::speech::Heard;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// What a stand-in for the screen control was told.
#[derive(Default)]
struct Told {
    /// Each opening of the microphone that it was told of, with how long before the opening the sound that it takes began.
    opened: Vec<(CaptureId, Duration)>,
    /// Each opening of the microphone that it was told a person's sound began in.
    spoke: Vec<CaptureId>,
    partial: Vec<(CaptureId, String)>,
    said: Vec<(CaptureId, String)>,
    /// What it was told, in the order that it was told: `opened`, `spoke`, `partial` or `said`.
    order: Vec<&'static str>,
}

/// It takes the last words that are one of `words`, and no others.
struct Takes {
    told: Rc<RefCell<Told>>,
    words: &'static [&'static str],
}

impl Overhear for Takes {
    fn opened(&mut self, id: CaptureId, ago: Duration) {
        let mut told = self.told.borrow_mut();
        told.opened.push((id, ago));
        told.order.push("opened");
    }

    fn spoke(&mut self, id: CaptureId) {
        let mut told = self.told.borrow_mut();
        told.spoke.push(id);
        told.order.push("spoke");
    }

    fn partial(&mut self, id: CaptureId, words: &str) {
        let mut told = self.told.borrow_mut();
        told.partial.push((id, words.to_string()));
        told.order.push("partial");
    }

    fn said(&mut self, id: CaptureId, words: &str) -> bool {
        let mut told = self.told.borrow_mut();
        told.said.push((id, words.to_string()));
        told.order.push("said");
        drop(told);
        self.words.iter().any(|one| *one == words)
    }
}

fn rig_that_takes(config: Config, words: &'static [&'static str]) -> (Rig, Rc<RefCell<Told>>) {
    let mut rig = Rig::new(Agent::Claude, config);
    let told = Rc::new(RefCell::new(Told::default()));
    rig.turns.overhear(Some(Box::new(Takes { told: told.clone(), words })));
    (rig, told)
}

/// The person holds the key from `at` and says `words`; what is handed to the Thread, if anything is.
fn talk(rig: &mut Rig, at: u64, words: &str) -> Option<Submission> {
    assert!(rig.turns.key_down(false, false, rig.at(at)).is_none());
    assert!(rig.hear(at + 300, Heard::Words(words.into())).is_none());
    assert!(rig.turns.key_up(rig.at(at + 900)).is_none());
    rig.hear(at + 1000, Heard::Said(words.into()))
}

#[test]
fn words_that_were_taken_are_no_message_and_the_talk_ends_without_a_word_of_it() {
    let (mut rig, told) = rig_that_takes(Config::default(), &["stop"]);
    assert!(talk(&mut rig, 0, "stop").is_none(), "what the screen took is not also sent to the agent");
    let id = rig.mic.borrow().last();
    assert_eq!(told.borrow().partial, [(id, "stop".to_string())]);
    assert_eq!(told.borrow().said, [(id, "stop".to_string())]);
    let snap = rig.snap(1100);
    assert_eq!(snap.phase, Phase::Idle);
    assert_eq!(snap.notice, None, "nothing is told of words that were done with");
    assert_eq!(snap.kept, None);
    assert!(!snap.listening);
    assert!(rig.mic.borrow().cancelled.contains(&id), "the microphone is let go of");
    // The next talk is the person's as ever.
    let sent = talk(&mut rig, 5000, "Fix the parser.").expect("the other words go");
    assert_eq!(sent.text, "Fix the parser.");
}

#[test]
fn the_ears_are_told_once_when_a_persons_sound_began_and_before_any_word_of_it() {
    let (mut rig, told) = rig_that_takes(Config { hands_free: true, ..Config::default() }, &[]);
    assert!(rig.turns.listen(rig.at(0)).is_none());
    let id = rig.mic.borrow().last();
    let mut at = 0;
    for level in quiet(600) {
        at += FRAME;
        rig.hear(at, Heard::Level(level));
    }
    assert!(told.borrow().spoke.is_empty(), "a quiet room is nobody speaking");
    for level in SPEECH {
        at += FRAME;
        rig.hear(at, Heard::Level(level));
    }
    assert_eq!(told.borrow().spoke, [id], "told once, however long the sound goes on");
    rig.hear(at + 300, Heard::Words("fix the parser".into()));
    assert_eq!(told.borrow().order, ["opened", "spoke", "partial"], "the sound came before the first word");
}

#[test]
fn words_that_the_screen_leaves_are_the_conversations_as_they_always_were() {
    let (mut rig, told) = rig_that_takes(Config::default(), &["stop"]);
    let sent = talk(&mut rig, 0, "Fix the parser.").expect("the words go");
    assert_eq!(sent.text, "Fix the parser.");
    assert_eq!(told.borrow().said.len(), 1, "the screen heard them first");
    assert_eq!(rig.snap(1100).phase, Phase::Sending);
}

#[test]
fn hands_free_listens_again_after_words_that_were_taken() {
    let (mut rig, _) = rig_that_takes(Config { hands_free: true, ..Config::default() }, &["stop"]);
    assert!(rig.turns.listen(rig.at(0)).is_none());
    rig.hear(500, Heard::Words("stop".into()));
    assert!(rig.hear(900, Heard::Said("stop".into())).is_none(), "no grace period and no message");
    assert_eq!(rig.snap(900).notice, None);
    rig.turns.tick(rig.at(1000));
    assert_eq!(rig.mic.borrow().opened.len(), 2, "as after any talk");
    assert!(rig.snap(1000).armed);
}

#[test]
fn words_of_an_opening_that_is_not_listened_to_are_never_heard_by_it() {
    let (mut rig, told) = rig_that_takes(Config::default(), &["stop"]);
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    let id = rig.mic.borrow().last();
    let other = CaptureId::new(id.call(), id.number() + 7);
    rig.mic.borrow_mut().events.push(MicEvent::Heard(other, Heard::Words("stop".into())));
    rig.mic.borrow_mut().events.push(MicEvent::Heard(other, Heard::Said("stop".into())));
    rig.turns.tick(rig.at(500));
    assert!(told.borrow().partial.is_empty() && told.borrow().said.is_empty());
    assert_eq!(rig.turns.ignored(), 2);
    assert!(rig.snap(500).listening, "the talk that is on goes on");
}

#[test]
fn a_conversation_that_is_over_has_no_ears_and_the_next_one_none_until_it_is_given_some() {
    let (mut rig, told) = rig_that_takes(Config::default(), &["stop"]);
    rig.turns.end(rig.at(100));
    rig.turns.start(binding(Agent::Claude), Config::default(), open_look(Agent::Claude), rig.at(200)).expect("a conversation begins");
    let sent = talk(&mut rig, 300, "stop").expect("with no ears every word is the conversation's");
    assert_eq!(sent.text, "stop");
    assert!(told.borrow().partial.is_empty() && told.borrow().said.is_empty());
}

#[test]
fn the_ears_are_told_that_the_microphone_opened_before_any_word_of_its_talk() {
    let (mut rig, told) = rig_that_takes(Config::default(), &[]);
    talk(&mut rig, 0, "Fix the parser.").expect("the words go");
    let id = rig.mic.borrow().last();
    assert_eq!(told.borrow().opened, [(id, Duration::ZERO)], "the sound of a talk that the key began is from the opening");
    assert_eq!(told.borrow().order, ["opened", "partial", "said"]);
}

#[test]
fn each_talk_is_a_new_opening_and_each_is_told() {
    let (mut rig, told) = rig_that_takes(Config::default(), &["stop"]);
    assert!(talk(&mut rig, 0, "stop").is_none());
    let first = rig.mic.borrow().last();
    assert!(talk(&mut rig, 5000, "stop").is_none());
    let second = rig.mic.borrow().last();
    assert_ne!(first, second);
    assert_eq!(told.borrow().opened, [(first, Duration::ZERO), (second, Duration::ZERO)]);
}

#[test]
fn a_talk_that_began_by_speaking_over_the_voice_is_told_with_the_sound_that_it_took_from_before() {
    let mut s = stage(asked(), Route::Headset);
    let told = Rc::new(RefCell::new(Told::default()));
    s.rig.turns.overhear(Some(Box::new(Takes { told: told.clone(), words: &[] })));
    s.speaking();
    let watch = *s.watches.borrow().opened.last().expect("a watch");
    let mut at = 4000;
    for level in quiet(1000).into_iter().chain(SPEECH) {
        at += FRAME;
        s.rig.mic.borrow_mut().events.push(MicEvent::Heard(watch, Heard::Level(level)));
        s.rig.turns.tick(s.rig.at(at));
    }
    let (_, talk, preroll) = *s.watches.borrow().adopted.first().expect("the voice was cut");
    assert!(preroll > Duration::ZERO, "the first word is inside the sound that is asked for");
    let told = told.borrow();
    assert!(told.order.ends_with(&["opened", "spoke"]));
    assert_eq!(told.spoke.iter().filter(|id| **id == talk).count(), 1);
    assert_eq!(told.opened.last(), Some(&(talk, preroll)), "the ears are told what the microphone is told");
    assert!(told.opened.iter().filter(|(id, _)| *id == talk).count() == 1, "once");
}

#[test]
fn a_sealed_segment_cannot_trigger_a_second_screen_action() {
    let (mut rig, told) = rig_that_takes(hands_free_config(), &["stop"]);
    rig.turns.listen(rig.at(0));
    let first = rig.mic.borrow().last();
    for heard in [
        Heard::Words("draft".into()),
        Heard::Said("Run the suite".into()),
        Heard::Words("stop".into()),
        Heard::Said("stop".into()),
    ] {
        rig.mic.borrow_mut().events.push(MicEvent::Heard(first, heard));
    }
    assert!(rig.turns.tick(rig.at(900)).is_none());
    assert_eq!(told.borrow().partial, [(first, "draft".into())]);
    assert_eq!(told.borrow().said, [(first, "Run the suite".into())]);
    let sent = rig.turns.tick(rig.at(2900)).expect("only the original final goes");
    assert_eq!(sent.text, "Run the suite");
    assert!(rig.turns.tick(rig.at(3001)).is_none());
}

#[test]
fn a_spoken_hang_up_reaches_the_call_before_the_shared_window() {
    let (mut rig, told) = rig_that_takes(hands_free_config(), &["Конец связи!"]);
    rig.turns.listen(rig.at(0));
    rig.hear(200, Heard::Words("Конец связи!".into()));
    assert!(rig.hear(300, Heard::Said("Конец связи!".into())).is_none());
    assert_eq!(rig.snap(300).phase, Phase::Ended(End::Person));
    assert!(told.borrow().partial.is_empty() && told.borrow().said.is_empty());
    let mic = rig.mic.borrow();
    assert_eq!(mic.cancelled, [mic.last()]);
}
