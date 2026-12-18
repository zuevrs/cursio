//! What hears the person's words before the conversation takes them: a screen control that takes some of them, and a conversation that goes on as ever with the rest.

use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;
use std::cell::RefCell;
use std::rc::Rc;

/// What a stand-in for the screen control was told.
#[derive(Default)]
struct Told {
    partial: Vec<(CaptureId, String)>,
    said: Vec<(CaptureId, String)>,
}

/// It takes the last words that are one of `words`, and no others.
struct Takes {
    told: Rc<RefCell<Told>>,
    words: &'static [&'static str],
}

impl Overhear for Takes {
    fn partial(&mut self, id: CaptureId, words: &str) {
        self.told.borrow_mut().partial.push((id, words.to_string()));
    }

    fn said(&mut self, id: CaptureId, words: &str) -> bool {
        self.told.borrow_mut().said.push((id, words.to_string()));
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
