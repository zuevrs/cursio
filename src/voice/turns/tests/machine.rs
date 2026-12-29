//! The order of a conversation, run with no devices and a clock that only moves when the test says: push to talk, hands-free, what is handed to the
//! Thread, what is said back, and what is let go of.

use super::fixtures::*;
use super::super::*;
use crate::speech::{Heard, Trouble};

fn is_submit(effect: &Effect) -> bool {
    matches!(effect, Effect::Submit { .. })
}

#[test]
fn a_spoken_hang_up_ends_the_call_locally_only_after_the_final_words() {
    for command in ["Заверши звонок.", "Положи трубку!", "End the call.", "Hang up", "КОНЕЦ связи!",
        "Закончи звонок", "Отключи звонок", "Выключи голос", "Стоп звонок", "Прерви звонок", "End call",
        "Stop call", "Stop the call", "Disconnect call", "Disconnect", "Sign off"] {
        let mut b = Bench::new(hands_free_config());
        b.at(0, Input::Listen);
        let id = b.id();
        b.at(500, words(id, command));
        // The short endpoint asks for a final. Only that final ends the call.
        assert!(b.at(1149, Input::Tick).is_empty());
        assert_eq!(b.at(1150, Input::Tick), [Effect::Stop(id)]);
        assert_eq!(b.phase(), Phase::Finalizing);
        b.at(1200, said(id, command));
        assert_eq!(b.phase(), Phase::Ended(End::Person));
        b.at(5000, Input::Tick);
        assert!(b.submitted().is_empty());
    }
}

#[test]
fn talking_about_ending_a_call_does_not_hang_up() {
    for phrase in ["Не заверши звонок", "Заверши звонок завтра", "Hang up?", "Say “hang up”", "Стоп"] {
        let mut b = Bench::new(Config::default());
        b.at(0, down());
        let id = b.id();
        b.at(400, words(id, "Hang up"));
        b.at(900, Input::KeyUp);
        let fx = b.at(1100, said(id, phrase));
        assert!(fx.iter().any(is_submit), "{phrase}: {fx:?}");
    }
}

// Push to talk.

#[test]
fn releasing_the_key_hands_over_the_final_words_once() {
    let mut b = Bench::new(Config::default());
    let fx = b.at(0, down());
    let id = b.id();
    assert_eq!(fx, vec![Effect::Open { id }]);
    assert_eq!(b.phase(), Phase::Listening);
    b.at(300, words(id, "run the"));
    b.at(500, words(id, "run the tests"));
    assert_eq!(b.at(900, Input::KeyUp), vec![Effect::Stop(id)]);
    assert_eq!(b.phase(), Phase::Finalizing);
    let fx = b.at(1100, said(id, "Run the tests."));
    let [Effect::Submit { text, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(text, "Run the tests.", "the recognizer's last words, and not the partial ones");
    assert_eq!(b.phase(), Phase::Sending);
    // A second final of the same talk is a repeat of it.
    assert!(b.at(1150, said(id, "Run the tests.")).is_empty());
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(b.m.ignored(), 1);
}

#[test]
fn partial_words_are_never_sent_when_the_final_is_empty() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "run the tests"));
    b.at(900, Input::KeyUp);
    assert!(b.at(1000, said(id, "  ")).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(1000).notice, Some(Notice::HeardNothing));
    assert!(b.submitted().is_empty());
    // MENDED TO THE NEW FACT: nothing is sent, as before, and the words that were heard are no longer thrown away with the talk: they are kept as text to write over by hand.
    assert_eq!(b.snap(1000).kept, Some(Kept { text: "run the tests".into(), why: KeptWhy::Partial }));
}

// MENDED TO THE NEW FACT (the name said that what the recognizer had is dropped): it is still never sent and the talk still ends without a phrase, but the words that it had are kept as text to
// write over by hand, so that a recognizer that is late takes nothing away without a trace.
#[test]
fn what_the_recognizer_had_when_it_did_not_finish_in_time_is_never_sent_and_is_kept_to_write_over() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "run the tests"));
    b.at(900, Input::KeyUp);
    // MENDED TO THE NEW FACT: the recognizer is given five seconds for its last words and not three (`Timing::finalize`), so that a request that showed words and said none can be asked once more.
    assert!(b.at(5800, Input::Tick).is_empty(), "five seconds are not over yet");
    assert_eq!(b.at(5900, Input::Tick), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(5900).notice, Some(Notice::DidNotFinish));
    assert_eq!(b.snap(5900).kept, Some(Kept { text: "run the tests".into(), why: KeptWhy::Partial }));
    // The last words that come later have nowhere to go.
    assert!(b.at(6500, said(id, "Run the tests.")).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn a_key_that_repeats_or_is_held_by_an_input_method_does_not_begin_a_talk() {
    let mut b = Bench::new(Config::default());
    assert!(b.at(0, Input::KeyDown { repeat: true, composing: false }).is_empty());
    assert!(b.at(10, Input::KeyDown { repeat: false, composing: true }).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    b.at(20, down());
    assert_eq!(b.phase(), Phase::Listening);
    for ms in [60, 100, 140] {
        assert!(b.at(ms, Input::KeyDown { repeat: true, composing: false }).is_empty());
    }
    assert!(b.at(200, down()).is_empty(), "a second press while it is held is not another talk");
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 1);
}

#[test]
fn a_tap_is_not_speech() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    assert_eq!(b.at(100, Input::KeyUp), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(100).notice, Some(Notice::TooShort));
}

#[test]
fn cancel_drops_the_talk_and_what_comes_after_it() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "delete everything"));
    assert_eq!(b.at(500, Input::Cancel), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(600, said(id, "Delete everything.")).is_empty());
    assert!(b.at(700, Input::KeyUp).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn losing_the_focus_while_the_key_is_held_drops_the_talk() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "send it"));
    assert_eq!(b.at(500, Input::Focus(false)), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(500).notice, Some(Notice::FocusLost));
    assert!(b.at(600, Input::KeyUp).is_empty(), "the key that is let go elsewhere is nothing to it");
    // Nothing opens while the window is not in front.
    assert!(b.at(700, down()).is_empty());
    b.at(800, Input::Focus(true));
    assert!(!b.at(900, down()).is_empty());
}

#[test]
fn a_talk_that_the_person_ended_is_given_the_moment_it_needs_when_the_focus_goes() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "send the plan"));
    assert_eq!(b.at(900, Input::KeyUp), vec![Effect::Stop(id)]);
    // The microphone is shut already: nothing is listened to behind anyone's back, and the person did say it.
    assert!(b.at(950, Input::Focus(false)).is_empty());
    let fx = b.at(1100, said(id, "Send the plan."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Send the plan."));
}

#[test]
fn a_microphone_that_goes_away_drops_the_talk_and_says_so() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "almost"));
    assert_eq!(b.at(500, Input::MicLost { capture: id, why: "the input changed".into() }), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(500).notice, Some(Notice::Failed("the input changed".into())));
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(600, said(id, "Almost.")).is_empty());
}

#[test]
fn a_callback_of_another_talk_is_let_go_of() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    b.at(400, Input::Cancel);
    b.at(500, down());
    let second = b.id();
    assert_ne!(first, second);
    assert!(b.at(600, words(first, "stale words")).is_empty());
    assert!(b.at(700, said(first, "Stale words.")).is_empty());
    assert!(b.at(800, Input::Heard { capture: first, heard: Heard::Failed("late".into()) }).is_empty());
    assert_eq!(b.phase(), Phase::Listening, "the talk that is open is not touched by what the first one says");
    assert_eq!(b.snap(800).words, "");
    assert_eq!(b.m.ignored(), 3);
}

#[test]
fn a_callback_of_an_earlier_conversation_is_let_go_of() {
    let mut old = Bench::new(Config::default());
    old.at(0, down());
    let stale = old.id();
    let mut new = Bench::new(Config::default());
    new.at(0, down());
    assert_ne!(new.id(), stale, "the number of a capture is the conversation's own");
    assert!(new.at(500, said(stale, "Hello.")).is_empty());
    assert_eq!(new.phase(), Phase::Listening);
}

// Mended to the new fact: a recognizer that ends under a key that is still down no longer leaves the person with nobody to hear them. The talk goes on over another recognizer (`machine/held.rs`), and
// what the first said is sent with the rest of the talk when the key is let go. What the pin held is the same: nothing goes while the key is down, and the recognizer's words are what is sent.
#[test]
fn a_recognizer_that_ends_while_the_key_is_down_has_its_words_sent_on_release() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "run it"));
    let fx = b.at(40_000, said(id, "Run it."));
    let again = b.id();
    assert_ne!(again, id, "the person is listened to still, by a recognizer of its own");
    assert_eq!(fx, vec![Effect::Cancel(id), Effect::Open { id: again }], "the microphone that the recognizer left open is closed");
    assert_eq!(b.phase(), Phase::Listening);
    assert!(b.submitted().is_empty(), "the key is still down: nothing goes yet");
    assert_eq!(b.at(41_000, Input::KeyUp), vec![Effect::Stop(again)]);
    let fx = b.at(41_300, said(again, ""));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Run it."), "{fx:?}");
}

// Mended to the new fact, as the one before it: the final that ends the recognizer begins another for the talk, and a second final that names the recognizer that ended is still let go of and counted.
#[test]
fn a_second_final_of_a_talk_that_is_still_open_is_let_go_of() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "run it"));
    let fx = b.at(1000, said(id, "Run it."));
    assert!(matches!(&fx[..], [Effect::Cancel(_), Effect::Open { .. }]), "{fx:?}");
    let again = b.id();
    assert!(b.at(1100, said(id, "Run it twice.")).is_empty());
    assert_eq!(b.m.ignored(), 1);
    assert_eq!(b.at(1500, Input::KeyUp), vec![Effect::Stop(again)]);
    let fx = b.at(1700, said(again, ""));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Run it."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn the_send_words_of_dictation_mean_nothing_to_a_conversation() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "please send it now");
    assert_eq!(b.submitted(), vec![(turn, "please send it now".to_string())]);
}

#[test]
fn a_talk_that_lasts_as_long_as_the_recognizer_lasts_is_ended_for_the_person() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "a very long thought"));
    assert!(b.at(54_900, Input::Tick).is_empty());
    assert_eq!(b.at(55_000, Input::Tick), vec![Effect::Stop(id)]);
    let fx = b.at(55_200, said(id, "A very long thought."));
    assert!(is_submit(&fx[0]));
}

#[test]
fn words_with_extra_white_space_go_on_one_line() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "run\n the   tests ");
    assert_eq!(b.submitted(), vec![(turn, "run the tests".to_string())]);
}

// Hands-free.

#[test]
fn hands_free_is_for_those_who_switched_it_on() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::HandsFree(true));
    assert_eq!(b.m.mode(), Mode::PushToTalk);
    assert_eq!(b.snap(0).notice, Some(Notice::HandsFreeOff));
    assert!(b.at(100, Input::Listen).is_empty(), "nothing listens by itself in push to talk");

    let mut on = Bench::new(hands_free_config());
    assert_eq!(on.m.mode(), Mode::HandsFree);
    on.at(0, Input::HandsFree(false));
    assert_eq!(on.m.mode(), Mode::PushToTalk);
}

#[test]
fn a_hands_free_conversation_does_not_listen_until_it_is_asked_to() {
    let mut b = Bench::new(hands_free_config());
    assert!(b.at(5000, Input::Tick).is_empty());
    assert!(b.at(5100, Input::Look(open_look(Agent::Claude))).is_empty(), "coming to a Thread opens nothing");
    assert_eq!(b.phase(), Phase::Idle);
    let fx = b.at(6000, Input::Listen);
    assert!(matches!(&fx[..], [Effect::Open { .. }]));
}

#[test]
fn the_end_of_a_phrase_begins_a_grace_period_that_can_be_cancelled() {
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "open the settings"));
    assert!(b.at(1000, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Listening);
    assert!(b.at(1700, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Pending);
    // MENDED TO THE NEW FACT: the grace period is counted from the last words (at 500 ms) and the quiet that ends the phrase is inside it, so 800 ms of it are left when the phrase is shown and 500 ms
    // at 2000, and not 2000 and 1700.
    assert_eq!(b.snap(1700).grace_left, Some(std::time::Duration::from_millis(800)));
    let shown = b.snap(2000);
    assert_eq!(shown.words, "open the settings");
    assert_eq!(shown.grace_left, Some(std::time::Duration::from_millis(500)));
    assert_eq!(b.at(2000, Input::Cancel), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert!(!b.snap(2000).armed, "a cancelled phrase leaves it listening for nothing");
    assert!(b.at(6000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn speech_that_goes_on_takes_the_phrase_back_from_the_grace_period() {
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    // MENDED TO THE NEW FACT: the first phrase's grace period runs out at 2500 ms (2000 ms after its last words), so the person goes on a moment before that, and the new phrase's period is counted from
    // its own last words in the same way.
    b.at(2300, words(id, "open the settings and the theme"));
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(b.snap(2300).grace_left, None);
    // The first phrase's time is out, and nothing goes.
    assert!(b.at(2600, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Listening);
    assert!(b.at(3500, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.snap(3500).words, "open the settings and the theme");
    assert!(b.at(4200, Input::Tick).is_empty(), "the new phrase has its own grace period");
    assert_eq!(b.at(4300, Input::Tick), vec![Effect::Stop(id)]);
    let fx = b.at(4400, said(id, "Open the settings and the theme."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings and the theme."));
    // A repeat of the final at the very boundary is one repeat.
    assert!(b.at(4401, said(id, "Open the settings and the theme.")).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_final_that_comes_in_the_grace_period_waits_for_it_to_end() {
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    // MENDED TO THE NEW FACT: the recognizer that said its last words by itself is replaced by one that listens for what the person says while the phrase waits to go (`goes_on`), so the final
    // opens a microphone, and it is that one that is closed with the phrase.
    // MENDED TO THE NEW FACT: the grace period runs out 2000 ms after the last words (2500 ms), and not 2000 ms after the quiet that ends the phrase was noticed, so the final comes inside it at 2000 ms.
    let fx = b.at(2000, said(id, "Open the settings."));
    let next = b.id();
    assert_eq!(fx, vec![Effect::Cancel(id), Effect::Open { id: next }], "the person can still cancel it, and say more");
    assert_eq!(b.phase(), Phase::Pending);
    assert!(b.at(2400, Input::Tick).is_empty(), "the phrase waits for its time to end");
    let fx = b.at(2500, Input::Tick);
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], Effect::Cancel(next), "the microphone that was left open for the rest is closed");
    assert!(matches!(&fx[1], Effect::Submit { text, .. } if text == "Open the settings."));
}

#[test]
fn a_second_final_in_the_grace_period_changes_nothing() {
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    // MENDED TO THE NEW FACT: the first final replaces the recognizer (`goes_on`), so the second one of the old recognizer names what is not open any more: it is counted and let go of, as before.
    let fx = b.at(2500, said(id, "Open the settings."));
    assert!(matches!(&fx[..], [Effect::Cancel(_), Effect::Open { .. }]), "{fx:?}");
    assert!(b.at(2600, said(id, "Open the settings and quit.")).is_empty());
    assert_eq!(b.m.ignored(), 1);
    let fx = b.at(3700, Input::Tick);
    assert!(matches!(&fx[..], [Effect::Cancel(_), Effect::Submit { text, .. }] if text == "Open the settings."), "{fx:?}");
}

#[test]
fn hands_free_gives_up_after_a_stretch_of_silence() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    // MENDED TO THE NEW FACT: a stretch in which the microphone gave no reading at all is told as no sound (`evidence`), not as a quiet room. The room here is alive and nobody speaks in it.
    b.at(500, level(id, 0.05));
    for ms in (1000..30_000).step_by(1000) {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    assert_eq!(b.at(30_000, Input::Tick), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(30_000).notice, Some(Notice::Silence));
    assert!(!b.snap(30_000).armed);
    assert!(b.at(40_000, Input::Tick).is_empty(), "it does not begin again by itself");
}

#[test]
fn a_recognizer_that_gives_up_on_quiet_is_begun_again_without_a_fault() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let first = b.id();
    // MENDED TO THE NEW FACT: it is the quiet that a recognizer says it gave up on (the system's own words for it) that is begun again without a word; any other failure, however long the wait, is told.
    let fx = b.at(8000, Input::Heard { capture: first, heard: Heard::Failed(Trouble::NoSpeech.words().expect("the words of a room where nothing was said")) });
    assert_eq!(fx, vec![Effect::Cancel(first)]);
    assert_eq!(b.snap(8000).notice, None, "quiet is no fault");
    let fx = b.at(8000, Input::Tick);
    assert!(matches!(&fx[..], [Effect::Open { .. }]));
    assert_ne!(b.id(), first);
    // The quiet that was gone through counts toward giving up.
    assert!(b.at(30_000, Input::Tick).iter().any(|effect| matches!(effect, Effect::Cancel(_))));
}

#[test]
fn a_failure_in_a_hands_free_talk_stops_it_and_says_why() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "hello"));
    b.at(900, Input::Heard { capture: id, heard: Heard::Failed("The recognizer stopped".into()) });
    assert_eq!(b.snap(900).notice, Some(Notice::Failed("The recognizer stopped".into())));
    assert!(!b.snap(900).armed);
    assert!(b.at(5000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn nothing_is_heard_behind_the_persons_back() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "half a thought"));
    assert_eq!(b.at(900, Input::Focus(false)), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    assert!(b.at(1000, Input::Focus(true)).is_empty(), "coming back to the window does not begin to listen");
    assert!(b.at(5000, Input::Tick).is_empty());
    assert!(b.at(5100, Input::Sleep).is_empty());
    assert!(b.at(5200, Input::Wake).is_empty());
    assert!(b.at(9000, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Sleep));
    // Only the person's own resume does.
    assert!(b.at(10_000, Input::Resume).is_empty());
    assert!(matches!(&b.at(10_000, Input::Tick)[..], [Effect::Open { .. }]));
}

#[test]
fn an_armed_conversation_that_loses_the_window_stops_listening_even_between_talks() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let id = b.id();
    // MENDED TO THE NEW FACT: the quiet that a recognizer gave up on, in the system's own words (see `a_recognizer_that_gives_up_on_quiet_is_begun_again_without_a_fault`).
    b.at(3000, Input::Heard { capture: id, heard: Heard::Failed(Trouble::NoSpeech.words().expect("the words of a room where nothing was said")) });
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.snap(3000).armed);
    b.at(3100, Input::Focus(false));
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    assert!(b.at(8000, Input::Tick).is_empty());
}

#[test]
fn a_suspended_conversation_never_listens() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    b.at(500, Input::Pause);
    assert_eq!(b.phase(), Phase::Paused(Pause::Person));
    for ms in [1000, 5000, 60_000] {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    assert!(!b.snap(60_000).listening);
}

#[test]
fn the_key_of_a_hands_free_conversation_turns_listening_on_and_off() {
    let mut b = Bench::new(hands_free_config());
    assert!(matches!(&b.at(0, down())[..], [Effect::Open { .. }]));
    let id = b.id();
    assert_eq!(b.at(500, down()), vec![Effect::Cancel(id)]);
    assert!(!b.snap(500).armed);
    assert!(b.at(600, Input::KeyUp).is_empty());
}

// What is handed to the Thread.

#[test]
fn words_that_the_thread_cannot_take_are_kept_and_never_queued() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "run the tests"));
    // The agent begins work on its own while the person is talking.
    b.at(500, Input::Look(look_with(Agent::Claude, Facts { working: true, ..Facts::open() })));
    b.at(900, Input::KeyUp);
    let fx = b.at(1000, said(id, "Run the tests."));
    assert!(fx.is_empty(), "{fx:?}");
    let shown = b.snap(1000);
    assert_eq!(shown.kept, Some(Kept { text: "Run the tests.".into(), why: KeptWhy::NotSent(Refusal::Busy) }));
    assert_eq!(shown.notice, Some(Notice::NotSent(Refusal::Busy)));
    assert_eq!(b.phase(), Phase::Idle);
    // The notice stays while the words do.
    assert_eq!(b.snap(60_000).notice, Some(Notice::NotSent(Refusal::Busy)));
    // The person sends them again when the Thread is free: a message of its own number.
    b.at(61_000, Input::Look(open_look(Agent::Claude)));
    let fx = b.at(62_000, Input::Resend);
    let [Effect::Submit { turn, text }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(text, "Run the tests.");
    assert!(b.snap(62_000).kept.is_none());
    assert_eq!(turn.number(), 1);
}

#[test]
fn a_refusal_of_the_thread_keeps_the_words_and_stops_hands_free() {
    let mut b = Bench::new(hands_free_config());
    let turn = b.talk_hands_free(0, "open the settings");
    let fx = b.at(8000, Input::Sent { turn, outcome: Submitted::Refused(Refusal::Declined("Wait for the Worktree".into())) });
    assert_eq!(fx, vec![Effect::Disarm]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(8000).kept.map(|kept| kept.text), Some("Open the settings.".to_string()));
    assert!(!b.snap(8000).armed, "it does not go on listening to what cannot be sent");
}

#[test]
fn a_message_that_may_have_gone_is_never_sent_again_by_itself() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "deploy the site");
    let fx = b.at(1500, Input::Sent { turn, outcome: Submitted::Uncertain });
    assert!(fx.is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Uncertain));
    assert_eq!(b.snap(1500).kept.map(|kept| kept.why), Some(KeptWhy::Uncertain));
    for ms in [2000, 20_000, 120_000] {
        assert!(b.at(ms, Input::Tick).is_empty());
        assert!(b.at(ms + 1, Input::Resume).is_empty(), "resuming does not decide it either");
    }
    assert_eq!(b.submitted().len(), 1);
    // Only the person's own word does, and the reply to the first is no reply to the second.
    let fx = b.at(130_000, Input::Resend);
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], Effect::Disarm);
    let Effect::Submit { turn: second, text } = &fx[1] else { panic!("{fx:?}") };
    assert_eq!(text, "deploy the site");
    assert_ne!(*second, turn);
    assert!(b.at(131_000, Input::Saw(Seen::Replied { turn, text: "Deployed.".into() })).is_empty());
    assert_eq!(b.m.ignored(), 1);
}

#[test]
fn an_uncertain_message_that_shows_as_a_turn_after_all_is_no_longer_uncertain() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "deploy the site");
    b.at(1500, Input::Sent { turn, outcome: Submitted::Uncertain });
    assert_eq!(b.phase(), Phase::Paused(Pause::Uncertain));
    b.at(2500, Input::Saw(Seen::Took { turn, queued: false }));
    assert_eq!(b.phase(), Phase::Waiting);
    assert!(b.snap(2500).kept.is_none());
    assert_eq!(b.snap(2500).notice, None);
}

#[test]
fn a_thread_that_never_says_what_became_of_the_words_leaves_them_uncertain() {
    let mut b = Bench::new(Config::default());
    b.talk(0, 900, "deploy the site");
    assert!(b.at(8000, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Sending);
    assert!(b.at(9000, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Uncertain));
    assert_eq!(b.snap(9000).kept.map(|kept| kept.text), Some("deploy the site".to_string()));
}

#[test]
fn a_message_that_is_taken_but_never_shows_as_a_turn_is_uncertain_too() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "deploy the site");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    assert_eq!(b.phase(), Phase::Waiting);
    assert!(b.at(30_900, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Waiting);
    assert!(b.at(31_100, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Uncertain));
}

#[test]
fn a_question_of_the_agent_on_the_screen_is_not_answered_by_voice() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Look(look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() })));
    assert!(b.snap(0).ask_waits);
    assert!(b.at(100, down()).is_empty(), "no microphone is opened to hear a yes");
    assert_eq!(b.snap(100).notice, Some(Notice::Cannot(Refusal::AskWaits)));
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn words_said_while_a_question_appears_are_kept_and_not_taken_for_its_answer() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "yes allow it"));
    b.at(400, Input::Look(look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() })));
    b.at(900, Input::KeyUp);
    assert!(b.at(1000, said(id, "Yes, allow it.")).is_empty());
    assert_eq!(b.snap(1000).kept.map(|kept| kept.why), Some(KeptWhy::NotSent(Refusal::AskWaits)));
    assert!(b.submitted().is_empty());
}

#[test]
fn a_thread_that_is_another_one_pauses_the_conversation_and_takes_nothing_along() {
    for other in [
        Binding { thread: 8, ..binding(Agent::Claude) },
        Binding { agent: Agent::Codex, ..binding(Agent::Claude) },
        Binding { account: "personal".into(), ..binding(Agent::Claude) },
        Binding { generation: 2, ..binding(Agent::Claude) },
        Binding { host: "build-box".into(), ..binding(Agent::Claude) },
    ] {
        let mut b = Bench::new(Config::default());
        b.at(0, down());
        let id = b.id();
        b.at(300, words(id, "run the tests"));
        let fx = b.at(500, Input::Look(Look { binding: Some(other.clone()), facts: Facts::open() }));
        assert_eq!(fx, vec![Effect::Cancel(id)], "{other:?}");
        assert_eq!(b.phase(), Phase::Paused(Pause::Target));
        assert!(b.at(600, said(id, "Run the tests.")).is_empty());
        assert!(b.at(700, down()).is_empty());
        assert!(b.submitted().is_empty());
        // It cannot be resumed for another one, only for the same.
        assert!(b.at(800, Input::Resume).is_empty());
        assert_eq!(b.phase(), Phase::Paused(Pause::Target));
        b.at(900, Input::Look(open_look(Agent::Claude)));
        b.at(1000, Input::Resume);
        assert_eq!(b.phase(), Phase::Idle, "{other:?}");
    }
}

#[test]
fn a_thread_that_cannot_be_told_pauses_it_too() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Look(Look { binding: None, facts: Facts::open() }));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
}

#[test]
fn losing_the_connection_pauses_and_the_agent_coming_back_does_not_resume() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    let down_look = look_with(Agent::Claude, Facts { link_up: false, ..Facts::open() });
    assert_eq!(b.at(300, Input::Look(down_look.clone())), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Paused(Pause::Link));
    b.at(400, Input::Resume);
    assert_eq!(b.phase(), Phase::Paused(Pause::Link), "it cannot go on over a link that is down");
    b.at(500, Input::Look(open_look(Agent::Claude)));
    assert_eq!(b.phase(), Phase::Paused(Pause::Link), "the link coming back does not begin anything");
    b.at(600, Input::Resume);
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn a_permission_that_is_taken_back_closes_the_microphone_and_pauses() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    assert_eq!(b.at(300, Input::Access(Err("Speech recognition was turned off".into()))), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Paused(Pause::Permission));
    assert_eq!(b.snap(300).notice, Some(Notice::Failed("Speech recognition was turned off".into())));
}

#[test]
fn the_microphone_that_ordinary_dictation_has_is_not_taken() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::MicTaken(true));
    assert!(b.at(100, down()).is_empty());
    assert_eq!(b.snap(100).notice, Some(Notice::MicTaken));
    b.at(200, Input::MicTaken(false));
    assert!(!b.at(300, down()).is_empty());
    let id = b.id();
    assert_eq!(b.at(400, Input::MicTaken(true)), vec![Effect::Cancel(id)]);
}

#[test]
fn the_system_asking_the_person_opens_nothing_and_the_key_is_pressed_again_after() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    assert!(b.at(10, Input::AccessAsked { capture: id }).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(10).notice, Some(Notice::AccessAsked));
    assert!(b.at(20, said(id, "Hello.")).is_empty());
}

#[test]
fn a_microphone_that_cannot_be_opened_says_why() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    assert_eq!(b.at(1, Input::OpenFailed { capture: id, why: "There is no microphone".into() }), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(1).notice, Some(Notice::Failed("There is no microphone".into())));
    assert_eq!(b.phase(), Phase::Idle);
}

// What is said back.

fn replied(b: &mut Bench, ms: u64, turn: TurnId, text: &str) -> Vec<Effect> {
    b.at(ms, Input::Saw(Seen::Replied { turn, text: text.into() }))
}

#[test]
fn the_reply_is_said_and_the_microphone_opens_again_only_after_it() {
    let mut b = Bench::new(hands_free_config());
    let turn = b.talk_hands_free(0, "how did the build go");
    b.at(8000, Input::Sent { turn, outcome: Submitted::Accepted });
    assert_eq!(b.phase(), Phase::Waiting);
    b.at(9000, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = replied(&mut b, 12_000, turn, "The build is green.");
    let [Effect::Speak { id, text }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(text, "The build is green.");
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.snap(12_000).saying.as_deref(), Some("The build is green."));
    // The microphone stays shut as long as the voice is on, however long that is.
    for ms in (13_000..20_000).step_by(1000) {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    assert!(!b.snap(20_000).listening);
    assert!(b.at(21_000, Input::Spoke { speech: *id, how: Spoke::Finished }).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    // Ordinary playback retains the shorter 150 ms delay outside live calls.
    assert!(b.at(21_149, Input::Tick).is_empty(), "the room still rings with the voice");
    assert!(matches!(&b.at(21_150, Input::Tick)[..], [Effect::Open { .. }]));
}

#[test]
fn what_comes_back_through_the_microphone_after_a_reply_is_no_turn_of_the_person() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "how did the build go");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "The build is green. Two tests were slow, so I moved them to the nightly run and left a note.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    b.at(9000, Input::Spoke { speech: *id, how: Spoke::Finished });
    // The key is pressed a little after, and the room's own echo is what the recognizer gives.
    b.at(9500, down());
    let capture = b.id();
    b.at(10_000, Input::KeyUp);
    let fx = b.at(10_100, said(capture, "the build is green two tests were slow so I moved them to the nightly run"));
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.snap(10_100).notice, Some(Notice::Echo));
    assert_eq!(b.submitted().len(), 1);
    // An answer that says a few of its words is an answer.
    b.at(11_000, down());
    let capture = b.id();
    b.at(12_000, Input::KeyUp);
    let fx = b.at(12_100, said(capture, "move them to the nightly run"));
    assert!(matches!(&fx[..], [Effect::Submit { .. }]), "{fx:?}");
}

#[test]
fn the_voice_is_stopped_and_nothing_else_by_the_person() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "tell me about the build");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "The build is green. All of it. Every test passed on every platform.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(b.at(2500, Input::Interrupt), vec![Effect::Silence(*id)], "the agent is not told to stop, and the message is not withdrawn");
    assert_eq!(b.phase(), Phase::Idle);
    // The voice says that it was cut, a moment later, and that is no news.
    assert!(b.at(2600, Input::Spoke { speech: *id, how: Spoke::Cut }).is_empty());
    assert_eq!(b.m.ignored(), 1);
}

#[test]
fn pressing_the_key_over_the_voice_stops_it_and_begins_to_listen() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "tell me about the build");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "The build is green. All of it.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    let fx = b.at(2500, down());
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], Effect::Silence(*id));
    assert!(matches!(fx[1], Effect::Open { .. }));
}

#[test]
fn cancel_while_the_voice_is_on_stops_the_voice_and_does_not_touch_the_agent() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "tell me about the build");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "The build is green.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(b.at(2100, Input::Cancel), vec![Effect::Silence(*id)]);
}

#[test]
fn cancel_while_the_agent_works_does_not_stop_the_agent() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "refactor the engine");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    assert!(b.at(2000, Input::Cancel).is_empty());
    assert!(b.at(2100, Input::Interrupt).is_empty());
    assert_eq!(b.phase(), Phase::Waiting);
}

#[test]
fn a_key_pressed_while_the_agent_works_is_listened_to_and_before_the_thread_took_the_message_it_is_not() {
    // MENDED to the new fact: a key pressed while the agent works on the message that was just said used to be refused (`Cannot(Busy)`). The words that come of it are kept for the person and
    // go nowhere by themselves (`follow_up.rs` holds what comes of them), so the microphone is opened. Only the moment before the Thread has said that it took the message is still refused.
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "refactor the engine");
    assert!(b.at(1050, down()).is_empty());
    assert_eq!(b.snap(1050).notice, Some(Notice::Cannot(Refusal::Busy)));
    b.at(1100, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = b.at(2000, down());
    assert!(matches!(&fx[..], [Effect::Open { .. }]), "{fx:?}");
    assert_eq!(b.phase(), Phase::Listening);
}

#[test]
fn a_voice_that_never_says_that_it_is_done_is_let_go_of() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "hi");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "Hello.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    // Six characters, at most a little over a second for them and some seconds of slack.
    assert!(b.at(10_700, Input::Tick).is_empty());
    assert_eq!(b.at(10_720, Input::Tick), vec![Effect::Silence(*id)]);
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn a_voice_that_cannot_be_had_leaves_the_reply_on_the_screen() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "hi");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "Hello.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    b.at(2001, Input::Spoke { speech: *id, how: Spoke::Failed(NoVoice::Language("ru-RU".into())) });
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(2001).notice, Some(Notice::NoVoice(NoVoice::Language("ru-RU".into()))));
}

#[test]
fn a_reply_with_nothing_to_read_is_said_to_be_on_the_screen() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "show me the command");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    assert!(replied(&mut b, 2000, turn, "```sh\ncargo test\n```").is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(2000).notice, Some(Notice::NothingToSay));
}

#[test]
fn a_reply_that_is_too_long_is_read_in_part_and_says_so() {
    let mut b = Bench::new(Config { most_spoken: 120, ..Config::default() });
    let turn = b.talk(0, 900, "explain it");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let long = "This is a sentence of some length. ".repeat(20);
    let fx = replied(&mut b, 2000, turn, &long);
    let [Effect::Speak { text, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert!(text.chars().count() <= 120);
    assert_eq!(b.snap(2000).notice, Some(Notice::CutShort));
}

#[test]
fn a_turn_that_was_stopped_or_failed_has_nothing_to_read() {
    for how in [How::Stopped, How::Failed, How::Empty] {
        let mut b = Bench::new(hands_free_config());
        let turn = b.talk_hands_free(0, "do it");
        b.at(8000, Input::Sent { turn, outcome: Submitted::Accepted });
        assert!(b.at(9000, Input::Saw(Seen::Ended { turn, how })).is_empty());
        assert_eq!(b.phase(), Phase::Idle);
        assert_eq!(b.snap(9000).notice, Some(Notice::NoReply(how)));
        assert!(matches!(&b.at(9000, Input::Tick)[..], [Effect::Open { .. }]), "hands-free goes on listening");
    }
}

#[test]
fn a_reply_of_another_message_is_no_reply() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "first");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let other = TurnId::new(b.m.call(), 99);
    assert!(b.at(2000, Input::Saw(Seen::Replied { turn: other, text: "Not ours.".into() })).is_empty());
    assert_eq!(b.phase(), Phase::Waiting);
    assert_eq!(b.m.ignored(), 1);
}

#[test]
fn a_reply_that_comes_while_paused_is_read_when_the_person_resumes() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "how did the build go");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1500, Input::Pause);
    assert!(replied(&mut b, 2000, turn, "The build is green.").is_empty(), "nothing is said to a person who paused it");
    assert!(b.snap(2000).reply_held);
    let fx = b.at(3000, Input::Resume);
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == "The build is green."));
    assert!(!b.snap(3000).reply_held);
}

#[test]
fn a_reply_that_can_no_longer_be_told_pauses_the_conversation() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "run it");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = b.at(2000, Input::Saw(Seen::Lost { turn, why: Lost::Told }));
    assert_eq!(fx, vec![Effect::Disarm]);
    assert_eq!(b.phase(), Phase::Paused(Pause::ReplyLost));
    b.at(3000, Input::Resume);
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn the_agent_asking_the_person_is_shown_and_never_answered() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "run the tests");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(2000, Input::Saw(Seen::Asks { turn, open: true }));
    assert!(b.snap(2000).ask_waits);
    assert_eq!(b.phase(), Phase::Waiting);
    assert!(b.at(2500, down()).is_empty(), "what the person says is no answer, and is not listened for");
    b.at(3000, Input::Saw(Seen::Asks { turn, open: false }));
    assert!(!b.snap(3000).ask_waits);
}

#[test]
fn ending_the_conversation_lets_go_of_everything() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "hi");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "Hello.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(b.at(3000, Input::End), vec![Effect::Silence(*id)]);
    assert_eq!(b.phase(), Phase::Ended(End::Person));
    for input in [down(), Input::Tick, Input::Listen, Input::Resume, Input::Spoke { speech: *id, how: Spoke::Finished }] {
        assert!(b.at(4000, input).is_empty());
    }
    assert_eq!(b.phase(), Phase::Ended(End::Person));
    assert!(!b.m.wants_ticks());
}

#[test]
fn ending_while_the_agent_works_stops_waiting_for_its_reply() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "hi");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    assert_eq!(b.at(2000, Input::ThreadClosed), vec![Effect::Disarm]);
    assert_eq!(b.phase(), Phase::Ended(End::ThreadClosed));
}

#[test]
fn sleep_stops_the_voice_and_the_microphone() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "hi");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 2000, turn, "Hello.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(b.at(3000, Input::Sleep), vec![Effect::Silence(*id)]);
    assert_eq!(b.phase(), Phase::Paused(Pause::Sleep));
}

#[test]
fn the_conversation_asks_for_the_clock_only_when_time_matters() {
    let mut b = Bench::new(Config::default());
    assert!(!b.m.wants_ticks());
    b.at(0, down());
    assert!(b.m.wants_ticks());
    b.at(100, Input::KeyUp);
    assert!(b.m.wants_ticks(), "the notice that it leaves goes by itself");
    b.at(5000, Input::Tick);
    assert!(!b.m.wants_ticks());
}

#[test]
fn a_notice_goes_by_itself() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    b.at(100, Input::KeyUp);
    assert_eq!(b.snap(3000).notice, Some(Notice::TooShort));
    assert_eq!(b.snap(4200).notice, None);
}

impl Bench {
    /// A hands-free talk that ends in words handed over. Returns the turn.
    fn talk_hands_free(&mut self, from: u64, final_words: &str) -> TurnId {
        self.at(from, Input::Listen);
        let id = self.id();
        self.at(from + 500, words(id, final_words));
        self.at(from + 1700, Input::Tick);
        self.at(from + 3700, Input::Tick);
        let fx = self.at(from + 3800, said(id, &format!("{}{}.", &final_words[..1].to_uppercase(), &final_words[1..])));
        match &fx[..] {
            [Effect::Submit { turn, .. }] => *turn,
            other => panic!("the words were not handed over: {other:?}"),
        }
    }
}
