//! The numbers of a spoken turn: counted from the person's last words, with the ask for the voice told apart from the first sound that the system makes of it.

use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;
use std::time::Duration;

#[test]
fn a_hands_free_turn_is_counted_from_the_last_words_and_the_ask_for_the_voice_from_its_first_sound() {
    let ms = Duration::from_millis;
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    rig.hear(500, Heard::Words("how did the build go".into()));
    rig.turns.tick(rig.at(1700));
    rig.turns.tick(rig.at(3700));
    let sent = rig.hear(3800, Heard::Said("How did the build go?".into())).expect("it goes");
    assert_eq!(rig.turns.pace().sent, Some(ms(3300)), "from the last words that were told, and not from the end of the wait for them");
    // The agent says all of its reply at 9000 ms and the turn is over 300 ms later: the reply is read when the turn is over.
    let mut told = claude_turn("How did the build go?", "The build is green. Nothing else changed.");
    let end = told.pop().expect("a turn ends");
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(9000));
    for event in &told {
        rig.turns.thread_event(7, event, rig.at(9000));
    }
    rig.turns.thread_event(7, &end, rig.at(9300));
    // The system says that the sound began a moment after the voice was asked for, and another utterance's beginning is no part of the turn.
    let asked = rig.voice.borrow().last();
    let other = SpeechId::new(Call(1), 99);
    rig.voice.borrow_mut().began.push((other, rig.at(9400)));
    rig.voice.borrow_mut().began.push((asked, rig.at(9700)));
    rig.turns.tick(rig.at(9800));
    let pace = rig.turns.pace();
    assert_eq!((pace.ready, pace.after_told), (Some(ms(8800)), Some(ms(300))), "what the end of the turn was waited for is counted apart");
    assert_eq!(pace.queued, Some(ms(8800)), "the voice was asked for as the reply was ready");
    assert_eq!(pace.began, Some(ms(9200)), "the sound is counted where the system began it, and the ask is not taken for it");
}

#[test]
fn a_talk_that_was_given_up_leaves_no_last_words_to_count_the_next_turn_from() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    rig.hear(500, Heard::Words("delete everything".into()));
    rig.turns.tick(rig.at(1700));
    assert!(rig.turns.cancel(rig.at(2000)).is_none());
    assert_eq!(rig.turns.pace(), Default::default(), "a talk that was cancelled sent nothing, and nothing is counted of it");
    rig.turns.listen(rig.at(2100));
    rig.hear(2500, Heard::Words("how did the build go".into()));
    rig.turns.tick(rig.at(3700));
    rig.turns.tick(rig.at(5700));
    let sent = rig.hear(5800, Heard::Said("How did the build go?".into())).expect("it goes");
    assert_eq!(sent.text, "How did the build go?");
    assert_eq!(rig.turns.pace().sent, Some(Duration::from_millis(3300)), "from the last words of the talk that went, and not of the one that was given up");
}
