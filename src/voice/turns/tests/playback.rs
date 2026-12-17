//! The microphone is not opened while the voice can be heard. On a system that cannot take its own voice out of what the microphone hears (Windows' desktop apps have no echo cancellation of their own), the
//! voice would be recognized as the person; so a capture that is asked for over a voice that is still audible waits for it to go quiet, and is given up on if it does not. The voice says whether it can be
//! heard (`Speaker::audible`), and a test says it for the stand-in.

use super::super::*;
use super::fixtures::*;
use crate::speech::Heard;

const REPLY: &str = "The fix is in the parser. Nothing else changed.";

fn audible(rig: &Rig, yes: bool) {
    rig.voice.borrow_mut().audible = yes;
}

#[test]
fn a_key_pressed_over_a_voice_that_can_still_be_heard_opens_the_microphone_only_when_it_is_quiet() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    audible(&rig, true);
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert!(rig.mic.borrow().opened.is_empty(), "nothing is opened for the person to talk into the voice");
    assert!(rig.turns.wants_ticks(), "the window keeps looking while a capture waits");
    for ms in (100..1000).step_by(100) {
        assert!(rig.turns.tick(rig.at(ms)).is_none());
    }
    assert!(rig.mic.borrow().opened.is_empty(), "for as long as the voice can be heard");
    audible(&rig, false);
    rig.turns.tick(rig.at(1000));
    assert_eq!(rig.mic.borrow().opened.len(), 1, "the moment it is quiet");
    let id = rig.mic.borrow().last();
    rig.hear(1200, Heard::Words("fix the parser".into()));
    assert!(rig.turns.key_up(rig.at(1500)).is_none());
    let sent = rig.hear(1600, Heard::Said("Fix the parser.".into())).expect("what was said after the voice went quiet is sent");
    assert_eq!(sent.text, "Fix the parser.");
    assert_eq!(rig.mic.borrow().stopped, vec![id]);
}

#[test]
fn pressing_the_key_over_a_reply_stops_the_voice_at_once_and_listens_only_after_it_is_quiet() {
    let mut rig = Rig::new(Agent::Codex, Config::default());
    let first = {
        assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
        rig.hear(300, Heard::Words("review the diff".into()));
        rig.turns.key_up(rig.at(900));
        rig.hear(1000, Heard::Said("Review the diff.".into())).expect("it goes")
    };
    rig.deliver(1100, &first, &codex_turn("Review the diff.", REPLY));
    let speech = rig.voice.borrow().last();
    // The voice is saying the reply, and once it was told to stop it goes on being heard for a moment, as a system's voice does.
    audible(&rig, true);
    assert!(rig.turns.key_down(false, false, rig.at(2000)).is_none());
    assert_eq!(rig.voice.borrow().stopped, vec![speech], "the voice is told to stop at once");
    assert_eq!(rig.mic.borrow().opened.len(), 1, "but the microphone is not opened over it");
    assert!(rig.turns.tick(rig.at(2100)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    audible(&rig, false);
    rig.turns.tick(rig.at(2200));
    assert_eq!(rig.mic.borrow().opened.len(), 2);
}

#[test]
fn a_key_let_go_before_the_voice_was_quiet_hears_nothing_and_opens_nothing() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    audible(&rig, true);
    rig.turns.key_down(false, false, rig.at(0));
    assert!(rig.turns.key_up(rig.at(900)).is_none());
    let shown = rig.snap(900);
    assert_eq!(shown.notice, Some(Notice::HeardNothing));
    assert_eq!(shown.phase, Phase::Idle);
    audible(&rig, false);
    assert!(rig.turns.tick(rig.at(1000)).is_none());
    assert!(rig.mic.borrow().opened.is_empty(), "a capture that was let go of before it began never begins");
}

#[test]
fn a_voice_that_stays_audible_is_given_up_on_and_the_person_is_told_why() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    audible(&rig, true);
    rig.turns.key_down(false, false, rig.at(0));
    assert!(rig.turns.tick(rig.at(1400)).is_none());
    assert_eq!(rig.snap(1400).notice, None, "it is waited for a while");
    assert!(rig.turns.tick(rig.at(1600)).is_none());
    let shown = rig.snap(1600);
    assert!(matches!(&shown.notice, Some(Notice::Failed(why)) if why.contains("still speaking")), "{:?}", shown.notice);
    assert_eq!(shown.phase, Phase::Idle);
    audible(&rig, false);
    rig.turns.tick(rig.at(1700));
    assert!(rig.mic.borrow().opened.is_empty(), "nothing opens by itself after it was given up on");
}

#[test]
fn a_capture_that_waits_is_forgotten_when_it_is_cancelled_or_the_conversation_ends() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    audible(&rig, true);
    assert!(rig.turns.listen(rig.at(0)).is_none());
    assert!(rig.mic.borrow().opened.is_empty());
    assert!(rig.turns.cancel(rig.at(500)).is_none());
    audible(&rig, false);
    assert!(rig.turns.tick(rig.at(600)).is_none());
    assert!(rig.mic.borrow().opened.is_empty(), "the person cancelled it: it is not opened behind their back");

    let mut rig = Rig::new(Agent::Claude, Config::default());
    audible(&rig, true);
    rig.turns.key_down(false, false, rig.at(0));
    rig.turns.end(rig.at(100));
    audible(&rig, false);
    assert!(!rig.turns.wants_ticks());
    assert!(rig.turns.tick(rig.at(200)).is_none());
    assert!(rig.mic.borrow().opened.is_empty(), "nothing is opened for a conversation that is over");
}

#[test]
fn a_voice_that_is_never_audible_is_listened_over_at_once() {
    // The Mac's voice, and a build with no voice: `audible` is false and the order of a conversation is what it always was.
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    assert_eq!(rig.mic.borrow().opened.len(), 1);
}
