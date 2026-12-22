//! One capture in order, on a clock that only moves when a test moves it: what the conversation is told of what a recognizer says, in English and in Russian, in silence, with a final that
//! comes twice, with a callback that comes late, and when the recognizer is slow or fails.

use super::super::capture::{Capture, Limits};
use super::super::{Event, Slow, Stamped, Trouble};
use crate::speech::Heard;
use std::time::{Duration, Instant};

const ID: u64 = 7;

struct Rig {
    capture: Capture,
    t0: Instant,
}

impl Rig {
    fn new() -> Rig {
        let t0 = Instant::now();
        Rig { capture: Capture::new(ID, Limits::default(), t0), t0 }
    }

    fn at(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }

    /// What a recognizer of this capture tells at `ms`.
    fn tell(&mut self, ms: u64, events: Vec<Event>) -> Vec<Heard> {
        let stamped = events.into_iter().map(|event| Stamped { capture: ID, event }).collect();
        self.capture.step(self.at(ms), stamped)
    }

    fn phrase(text: &str, at: u64) -> Event {
        Event::Phrase { text: text.to_string(), at: Some(at) }
    }
}

fn hypothesis(text: &str) -> Event {
    Event::Hypothesis(text.to_string())
}

fn words(text: &str) -> Heard {
    Heard::Words(text.to_string())
}

#[test]
fn english_phrases_grow_into_one_text_and_the_talk_ends_with_one_said() {
    let mut rig = Rig::new();
    assert_eq!(rig.tell(10, vec![Event::Listening]), vec![]);
    assert_eq!(rig.tell(100, vec![hypothesis("run the")]), vec![words("run the")]);
    assert_eq!(rig.tell(200, vec![hypothesis("run the tests")]), vec![words("run the tests")]);
    assert_eq!(rig.tell(300, vec![Rig::phrase("run the tests", 1)]), vec![], "the same words as final are not told again");
    assert_eq!(rig.tell(500, vec![hypothesis("and then")]), vec![words("run the tests and then")]);
    assert_eq!(rig.tell(600, vec![Rig::phrase("and then commit", 2)]), vec![words("run the tests and then commit")]);
    assert!(rig.capture.finishing(rig.at(700)));
    assert_eq!(rig.tell(800, vec![Event::Ended]), vec![Heard::Said("run the tests and then commit".into())]);
    assert!(rig.capture.is_done());
}

#[test]
fn russian_phrases_are_taken_as_they_come() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    assert_eq!(rig.tell(100, vec![hypothesis("запусти")]), vec![words("запусти")]);
    assert_eq!(rig.tell(200, vec![Rig::phrase("запусти тесты", 1)]), vec![words("запусти тесты")]);
    assert_eq!(rig.tell(400, vec![Rig::phrase("  потом\nзакоммить ", 2)]), vec![words("запусти тесты потом закоммить")], "the recognizer's spaces and line ends are one space");
    assert!(rig.capture.finishing(rig.at(500)));
    assert_eq!(rig.tell(600, vec![Event::Ended]), vec![Heard::Said("запусти тесты потом закоммить".into())]);
}

#[test]
fn what_is_still_being_said_is_shown_and_never_made_final() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening, Rig::phrase("one two", 1)]);
    assert_eq!(rig.tell(100, vec![hypothesis("three")]), vec![words("one two three")]);
    assert!(rig.capture.finishing(rig.at(200)));
    assert_eq!(rig.tell(300, vec![Event::Ended]), vec![Heard::Said("one two".into())], "a phrase that the recognizer did not finish is not in what is said");
}

#[test]
fn a_talk_that_was_asked_for_with_no_words_ends_with_an_empty_said_and_one_that_ended_by_itself_in_quiet_says_so() {
    let mut asked = Rig::new();
    asked.tell(10, vec![Event::Listening]);
    assert!(asked.capture.finishing(asked.at(500)));
    assert_eq!(asked.tell(600, vec![Event::Ended]), vec![Heard::Said(String::new())], "the conversation words what it does with nothing");

    let mut quiet = Rig::new();
    quiet.tell(10, vec![Event::Listening, hypothesis("uh")]);
    assert_eq!(quiet.tell(3000, vec![Event::Ended]), vec![Heard::Failed("Heard nothing".into())], "a hypothesis that was never made final is no words");
    assert!(quiet.capture.is_done());
}

#[test]
fn a_recognizer_that_ends_by_itself_with_words_says_them_once() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening, Rig::phrase("hello", 1)]);
    assert_eq!(rig.tell(900, vec![Event::Ended]), vec![Heard::Said("hello".into())]);
}

#[test]
fn a_final_that_comes_twice_is_one_and_a_second_last_word_is_let_go() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    assert_eq!(rig.tell(100, vec![Rig::phrase("send it", 4), Rig::phrase("send it", 4)]), vec![words("send it")], "the same phrase at the same place is told once");
    assert_eq!(rig.capture.ignored(), 1);
    // Two phrases that read alike, said one after the other, are two.
    assert_eq!(rig.tell(200, vec![Rig::phrase("send it", 5)]), vec![words("send it send it")]);
    assert!(rig.capture.finishing(rig.at(300)));
    assert_eq!(rig.tell(400, vec![Event::Ended, Event::Ended, Rig::phrase("late", 9)]), vec![Heard::Said("send it send it".into())]);
    assert_eq!(rig.capture.ignored(), 3, "the second end and the phrase after the last word are let go and counted");
    assert!(rig.tell(500, vec![Event::Ended]).is_empty());
}

#[test]
fn a_final_with_no_place_is_never_taken_for_a_repeat() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    let phrase = || Event::Phrase { text: "yes".into(), at: None };
    assert_eq!(rig.tell(100, vec![phrase()]), vec![words("yes")]);
    assert_eq!(rig.tell(200, vec![phrase()]), vec![words("yes yes")], "a person may say yes twice");
}

#[test]
fn a_callback_that_is_late_or_is_of_another_capture_is_let_go() {
    let mut rig = Rig::new();
    let other = vec![
        Stamped { capture: ID - 1, event: Event::Phrase { text: "from before".into(), at: Some(1) } },
        Stamped { capture: ID + 1, event: Event::Trouble(Trouble::DeviceLost) },
        Stamped { capture: ID - 1, event: Event::Ended },
    ];
    assert_eq!(rig.capture.step(rig.at(10), other), vec![]);
    assert_eq!(rig.capture.ignored(), 3);
    assert!(!rig.capture.is_done(), "a callback of another capture ends nothing of this one");
    rig.tell(20, vec![Event::Listening, Rig::phrase("mine", 1)]);
    assert!(rig.capture.finishing(rig.at(30)));
    assert_eq!(rig.tell(40, vec![Event::Ended]), vec![Heard::Said("mine".into())]);
}

#[test]
fn a_failure_ends_it_with_what_to_do_and_nothing_after_it_is_told() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening, hypothesis("start")]);
    // MENDED TO THE NEW FACT: a microphone that went used to be the failure that this tried; it is told as what it is (`a_microphone_that_goes_...` below), and a failure of the recognizer is this.
    assert_eq!(rig.tell(100, vec![Event::Trouble(Trouble::Network)]), vec![Heard::Failed(Trouble::Network.say())]);
    assert!(rig.capture.is_done());
    assert_eq!(rig.capture.take_lost(), None, "a failure of the recognizer is no loss of the microphone");
    assert!(rig.tell(200, vec![Rig::phrase("late", 1), Event::Level(0.5), Event::Ended]).is_empty());
    assert!(!rig.capture.finishing(rig.at(300)), "a capture that is over cannot be asked to finish");
}

#[test]
fn a_recognizer_that_is_slow_to_listen_to_finish_or_to_end_is_a_failure_that_says_which() {
    let limits = Limits::default();
    let mut slow_start = Rig::new();
    assert!(slow_start.tell(1000, vec![]).is_empty());
    let late = u64::try_from(limits.start.as_millis()).unwrap();
    assert_eq!(slow_start.tell(late, vec![]), vec![Heard::Failed(Trouble::Slow(Slow::Start).say())]);

    let mut slow_finish = Rig::new();
    slow_finish.tell(10, vec![Event::Listening, Rig::phrase("kept", 1)]);
    assert!(slow_finish.capture.finishing(slow_finish.at(1000)));
    assert!(slow_finish.tell(1000 + 2000, vec![]).is_empty());
    let last = 1000 + u64::try_from(limits.finish.as_millis()).unwrap();
    assert_eq!(slow_finish.tell(last, vec![]), vec![Heard::Failed(Trouble::Slow(Slow::Finish).say())], "the words that were heard are dropped with it, and not sent as if they were the last");

    let mut long = Rig::new();
    long.tell(10, vec![Event::Listening]);
    let whole = u64::try_from(limits.whole.as_millis()).unwrap();
    assert!(long.tell(whole - 1, vec![]).is_empty());
    assert_eq!(long.tell(whole, vec![]), vec![Heard::Failed(Trouble::Slow(Slow::Whole).say())]);
}

#[test]
fn asking_for_the_last_words_before_it_listens_asks_once_and_a_late_listening_changes_nothing() {
    let mut rig = Rig::new();
    assert!(rig.capture.finishing(rig.at(100)));
    assert!(!rig.capture.finishing(rig.at(200)), "asking twice asks once");
    assert!(rig.tell(1000, vec![Event::Listening]).is_empty(), "a recognizer that says it listens after it was asked to finish changes nothing");
    assert_eq!(rig.tell(1100, vec![Event::Ended]), vec![Heard::Said(String::new())]);
}

#[test]
fn levels_are_paced_and_kept_between_nothing_and_full() {
    let mut rig = Rig::new();
    rig.tell(0, vec![Event::Listening]);
    assert_eq!(rig.tell(10, vec![Event::Level(0.5)]), vec![Heard::Level(0.5)]);
    assert!(rig.tell(40, vec![Event::Level(0.7)]).is_empty(), "no faster than the pace");
    assert_eq!(rig.tell(80, vec![Event::Level(1.7)]), vec![Heard::Level(1.0)]);
    assert!(rig.tell(200, vec![Event::Level(f32::NAN)]).is_empty(), "a level that is not a number is no level");
    assert_eq!(rig.tell(300, vec![Event::Level(-1.0)]), vec![Heard::Level(0.0)]);
}

#[test]
fn words_that_have_not_changed_are_not_told_again() {
    let mut rig = Rig::new();
    rig.tell(0, vec![Event::Listening]);
    assert_eq!(rig.tell(10, vec![hypothesis("a")]), vec![words("a")]);
    assert!(rig.tell(20, vec![hypothesis("a"), hypothesis("  a ")]).is_empty());
    assert!(rig.tell(30, vec![hypothesis("")]).is_empty(), "nothing is not words");
}

// ---- the end of a talk, and a microphone that goes --------------------------------------------------------------------------------------------------

/// Time goes on from `from` to `to` in the beats of the thread of a capture (every 20 milliseconds): at each the microphone hands on the level that `levels` has for that moment (none: it
/// hands on nothing), and the capture is asked whether its recognizer is due to be asked for its last words. The moment at which it was, if it was.
fn beats(rig: &mut Rig, from: u64, to: u64, levels: &dyn Fn(u64) -> Option<f32>) -> Option<u64> {
    for beat in (from / 20 + 1)..=(to / 20) {
        let ms = beat * 20;
        rig.tell(ms, levels(ms).map(Event::Level).into_iter().collect());
        if rig.capture.last_words_due(rig.at(ms)) {
            return Some(ms);
        }
    }
    None
}

/// A room that is quiet, and a person who speaks (loud and not steady, as a voice is) between `from` and `to`.
fn speech_between(from: u64, to: u64) -> impl Fn(u64) -> Option<f32> {
    move |ms| Some(if (from..=to).contains(&ms) { 0.4 } else { 0.03 })
}

fn listening_rig() -> Rig {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    rig
}

#[test]
fn the_recognizer_is_asked_for_its_last_words_after_a_moment_and_only_once() {
    let mut rig = listening_rig();
    assert!(!rig.capture.last_words_due(rig.at(1000)), "nobody has asked the capture to end yet");
    assert!(rig.capture.finishing(rig.at(1000)));
    assert!(!rig.capture.last_words_due(rig.at(1100)), "the end of the last word is still taken");
    assert!(!rig.capture.last_words_due(rig.at(1249)));
    assert!(rig.capture.last_words_due(rig.at(1250)), "a quarter of a second after the ask");
    assert!(!rig.capture.last_words_due(rig.at(1300)), "once");
    assert!(!rig.capture.finishing(rig.at(1400)), "and the capture is asked to end once");
}

#[test]
fn a_person_who_is_still_speaking_when_the_key_is_let_go_is_waited_for_until_the_speech_is_over() {
    // A voice that begins late (after five seconds of room) and goes on for a word after the capture was asked to end.
    let mut rig = listening_rig();
    let levels = speech_between(5000, 5600);
    assert_eq!(beats(&mut rig, 0, 5200, &levels), None);
    assert!(rig.capture.finishing(rig.at(5200)));
    assert_eq!(beats(&mut rig, 5200, 5500, &levels), None, "the least that is waited is over, and the voice is not");
    let due = beats(&mut rig, 5500, 7000, &levels).expect("the recognizer is asked in the end");
    assert!((5780..=5900).contains(&due), "a moment after the last of the voice, and before the most that is waited: {due}");
}

#[test]
fn a_person_who_goes_on_speaking_is_waited_for_no_longer_than_the_most() {
    let mut rig = listening_rig();
    // A voice that does not stop and is never steady: the swings of speech.
    let levels = |ms: u64| Some(if (ms / 60).is_multiple_of(2) { 0.5 } else { 0.2 });
    assert_eq!(beats(&mut rig, 0, 2000, &levels), None);
    assert!(rig.capture.finishing(rig.at(2000)));
    assert_eq!(beats(&mut rig, 2000, 2680, &levels), None, "a voice is waited for");
    assert_eq!(beats(&mut rig, 2680, 3500, &levels), Some(2700), "and the most that it is waited for is 700 milliseconds");
}

#[test]
fn a_click_a_fan_and_the_silence_of_a_microphone_do_not_make_the_wait_longer() {
    // A click in the last moment: one frame is no voice.
    let mut click = listening_rig();
    let levels = |ms: u64| Some(if (1500..1540).contains(&ms) { 0.9 } else { 0.03 });
    assert_eq!(beats(&mut click, 0, 1400, &levels), None);
    assert!(click.capture.finishing(click.at(1400)));
    assert_eq!(beats(&mut click, 1400, 2500, &levels), Some(1660), "the wait was the least of it, from the ask to the end of the frames that it had");

    // A fan that starts and stays at one level is the room once it has lasted.
    let mut fan = listening_rig();
    let levels = |ms: u64| Some(if ms >= 500 { 0.3 } else { 0.03 });
    assert_eq!(beats(&mut fan, 0, 4000, &levels), None);
    assert!(fan.capture.finishing(fan.at(4000)));
    assert_eq!(beats(&mut fan, 4000, 5000, &levels), Some(4260), "a noise that has gone on and on is not a person");

    // A microphone that has nothing to say (no levels at all) has no voice in it.
    let mut mute = listening_rig();
    assert!(mute.capture.finishing(mute.at(2000)));
    assert_eq!(beats(&mut mute, 2000, 3000, &|_| None), Some(2260));
}

#[test]
fn a_hole_in_the_levels_does_not_make_the_last_voice_last() {
    // The levels stop for a while (a thread that was kept waiting); the voice before it is long over by the time they are back, and a new one is waited for as any.
    let mut rig = listening_rig();
    let levels = |ms: u64| {
        if (1560..2940).contains(&ms) {
            return None;
        }
        Some(if (1000..=1500).contains(&ms) || (3000..=3500).contains(&ms) { 0.4 } else { 0.03 })
    };
    assert_eq!(beats(&mut rig, 0, 3300, &levels), None);
    assert!(rig.capture.finishing(rig.at(3300)));
    let due = beats(&mut rig, 3300, 4500, &levels).expect("the recognizer is asked in the end");
    assert!((3660..=3720).contains(&due), "after the voice that was there at the ask, and not after the one before the hole: {due}");
}

/// A phrase that was said between 300 and 900 milliseconds, shown at 1000, and a room that is quiet after it, until the talk is asked to end at 3000 with the levels that `levels` has.
fn asked_to_end_at_three_seconds(levels: &dyn Fn(u64) -> Option<f32>, shown_again_at: Option<u64>) -> Rig {
    let mut rig = listening_rig();
    assert_eq!(beats(&mut rig, 0, 1000, levels), None);
    rig.tell(1000, vec![hypothesis("run the tests")]);
    match shown_again_at {
        Some(at) => {
            assert_eq!(beats(&mut rig, 1000, at, levels), None);
            rig.tell(at, vec![hypothesis("run the tests now")]);
            assert_eq!(beats(&mut rig, at, 3000, levels), None);
        }
        None => assert_eq!(beats(&mut rig, 1000, 3000, levels), None),
    }
    assert!(rig.capture.finishing(rig.at(3000)));
    rig
}

#[test]
fn a_talk_that_has_stood_still_in_its_words_and_its_levels_is_asked_for_its_last_words_the_moment_it_is_asked_to_end() {
    let mut rig = asked_to_end_at_three_seconds(&speech_between(300, 900), None);
    assert!(rig.capture.last_words_due(rig.at(3000)), "nothing is on its way, and there is no end of a word to wait for");
    assert!(!rig.capture.last_words_due(rig.at(3100)), "once");
}

#[test]
fn a_talk_whose_words_changed_a_moment_ago_has_its_tail_still() {
    let mut rig = asked_to_end_at_three_seconds(&speech_between(300, 900), Some(2900));
    assert!(!rig.capture.last_words_due(rig.at(3000)), "a word was shown a moment ago, and the end of another may be on its way");
    assert_eq!(beats(&mut rig, 3000, 4000, &speech_between(300, 900)), Some(3260), "the tail is the plain one, from the ask");
}

#[test]
fn a_talk_in_which_a_voice_was_heard_a_moment_ago_has_its_tail_still_though_its_words_stand_still() {
    // The recognizer has no words of the voice that comes again between 2400 and 2800 yet.
    let levels = |ms: u64| Some(if (300..=900).contains(&ms) || (2400..=2800).contains(&ms) { 0.4 } else { 0.03 });
    let mut rig = asked_to_end_at_three_seconds(&levels, None);
    assert!(!rig.capture.last_words_due(rig.at(3000)), "a voice was in the levels a moment ago");
    assert_eq!(beats(&mut rig, 3000, 4000, &levels), Some(3260), "the tail is the plain one, from the ask");
}

#[test]
fn a_talk_whose_microphone_gives_no_levels_has_its_tail_whatever_its_words_say() {
    let levels = |ms: u64| if ms > 1500 { None } else { Some(if (300..=900).contains(&ms) { 0.4 } else { 0.03 }) };
    let mut rig = asked_to_end_at_three_seconds(&levels, None);
    assert!(!rig.capture.last_words_due(rig.at(3000)), "nothing is known of what the microphone hears");
    assert_eq!(beats(&mut rig, 3000, 4000, &levels), Some(3260), "the tail is the plain one, from the ask");
}

#[test]
fn the_wait_for_the_last_words_is_the_macs_and_leaves_room_for_the_recognizer_inside_what_the_conversation_gives() {
    let limits = Limits::default();
    let gives = crate::voice::turns::Timing::default().finalize;
    assert!(limits.tail < limits.most_tail, "the least is less than the most");
    assert!(limits.most_tail < limits.settled && limits.settled < crate::voice::turns::Timing::default().grace, "a talk that stood still did so for longer than a tail waits, and for less than a call waits to end a phrase");
    assert!(limits.most_tail * 3 < gives, "the most that a voice is waited for is a part of what the conversation waits for the last words, whatever else is in it");
    assert!(limits.finish < gives, "a recognizer that is slow says so before the conversation gives up on it");
    assert!(limits.most_tail < limits.finish, "the wait is a part of the time to finish, which is counted from the ask");
}

#[test]
fn a_microphone_that_goes_while_the_talk_is_listened_to_is_told_once_and_nothing_follows_it() {
    let mut rig = Rig::new();
    assert_eq!(rig.tell(10, vec![Event::Listening, Rig::phrase("run the", 1), hypothesis("tests and")]), vec![words("run the"), words("run the tests and")]);
    assert_eq!(rig.tell(100, vec![Event::Trouble(Trouble::DeviceLost)]), vec![], "a microphone that went is not a word of the recognizer");
    assert!(rig.capture.is_done());
    assert_eq!(rig.capture.take_lost(), Some(Trouble::DeviceLost.say()), "the words say what became of it");
    assert_eq!(rig.capture.take_lost(), None, "once");
    let after = rig.tell(200, vec![Rig::phrase("late", 2), Event::Level(0.5), Event::Ended, Event::Trouble(Trouble::DeviceLost)]);
    assert!(after.is_empty(), "what a recognizer says after its microphone went is nobody's: {after:?}");
    assert_eq!(rig.capture.take_lost(), None, "a second loss is not a second telling");
    assert!(!rig.capture.finishing(rig.at(300)), "nothing is asked of what is over");
    assert!(!rig.capture.last_words_due(rig.at(2000)));
}

#[test]
fn a_microphone_that_goes_after_the_talk_was_said_in_full_is_no_loss_of_it() {
    let mut rig = listening_rig();
    rig.tell(20, vec![Rig::phrase("run the tests", 1), Rig::phrase("and commit", 2)]);
    assert!(rig.capture.finishing(rig.at(500)));
    assert_eq!(rig.tell(600, vec![Event::Trouble(Trouble::DeviceLost)]), vec![Heard::Said("run the tests and commit".into())], "what was final is what was said");
    assert_eq!(rig.capture.take_lost(), None, "and there was nothing to lose");
    assert!(rig.capture.is_done());
}

#[test]
fn a_microphone_that_goes_with_half_a_sentence_at_the_end_is_a_loss_and_the_half_is_not_sent() {
    let mut rig = listening_rig();
    rig.tell(20, vec![Rig::phrase("run the tests", 1), hypothesis("and comm")]);
    assert!(rig.capture.finishing(rig.at(500)));
    assert_eq!(rig.tell(600, vec![Event::Trouble(Trouble::DeviceLost)]), vec![], "half a sentence is not the last words");
    assert_eq!(rig.capture.take_lost(), Some(Trouble::DeviceLost.say()));
    assert!(rig.capture.is_done());

    // Nothing at all that was final: asked to end and gone is a loss too, and not an empty talk that was said.
    let mut nothing = listening_rig();
    assert!(nothing.capture.finishing(nothing.at(500)));
    assert_eq!(nothing.tell(600, vec![Event::Trouble(Trouble::DeviceLost)]), vec![]);
    assert_eq!(nothing.capture.take_lost(), Some(Trouble::DeviceLost.say()));
    assert_eq!(nothing.capture.take_said_before_loss(), None, "and there was nothing said in full to keep");
}

#[test]
fn a_microphone_that_goes_under_a_talk_that_is_listened_to_keeps_what_was_said_in_full_for_the_loss_and_never_what_was_in_progress() {
    let mut rig = Rig::new();
    assert_eq!(rig.tell(10, vec![Event::Listening, Rig::phrase("run the tests", 1), Rig::phrase("and commit", 2), hypothesis("and pu")]), vec![words("run the tests"), words("run the tests and commit"), words("run the tests and commit and pu")]);
    assert_eq!(rig.tell(100, vec![Event::Trouble(Trouble::DeviceLost)]), vec![], "a microphone that went is no word of the recognizer, and what was said in full is told with the loss and not as one");
    assert_eq!(rig.capture.take_said_before_loss(), Some("run the tests and commit".to_string()), "the phrases that were final are the last words, and the one in progress is not in them");
    assert_eq!(rig.capture.take_said_before_loss(), None, "once");
    assert_eq!(rig.capture.take_lost(), Some(Trouble::DeviceLost.say()), "the loss is told with them");
    assert!(rig.capture.is_done());
    // Nothing that the recognizer says after it is the talk's: not a final that comes late, not the end, not a second loss.
    let after = rig.tell(200, vec![Rig::phrase("late", 3), Event::Ended, Event::Trouble(Trouble::DeviceLost)]);
    assert!(after.is_empty(), "{after:?}");
    assert_eq!(rig.capture.take_said_before_loss(), None, "the words are not told again by a second loss");
    assert_eq!(rig.capture.take_lost(), None);
}

#[test]
fn a_microphone_that_goes_before_anything_was_said_in_full_has_no_last_words_to_keep() {
    let mut half = Rig::new();
    half.tell(10, vec![Event::Listening, hypothesis("run the")]);
    half.tell(100, vec![Event::Trouble(Trouble::DeviceLost)]);
    assert_eq!(half.capture.take_said_before_loss(), None, "half a phrase is no last words");
    assert_eq!(half.capture.take_lost(), Some(Trouble::DeviceLost.say()));

    let mut quiet = Rig::new();
    quiet.tell(10, vec![Event::Listening]);
    quiet.tell(100, vec![Event::Trouble(Trouble::DeviceLost)]);
    assert_eq!(quiet.capture.take_said_before_loss(), None, "a talk of nothing has none either, and is no empty message");
    assert_eq!(quiet.capture.take_lost(), Some(Trouble::DeviceLost.say()));
}

#[test]
fn a_talk_that_was_asked_to_end_tells_no_words_with_its_loss_it_ends_as_said_or_is_lost_whole() {
    // Every phrase was final: it is said in full as the recognizer would have said it, and there is no loss and no second telling.
    let mut said = listening_rig();
    said.tell(20, vec![Rig::phrase("run the tests", 1)]);
    assert!(said.capture.finishing(said.at(500)));
    assert_eq!(said.tell(600, vec![Event::Trouble(Trouble::DeviceLost)]), vec![Heard::Said("run the tests".into())]);
    assert_eq!(said.capture.take_said_before_loss(), None, "what was said is told once, as said");
    assert_eq!(said.capture.take_lost(), None);

    // A phrase was in progress as it was asked to end: it is lost whole, as it was, and none of it is told as said.
    let mut half = listening_rig();
    half.tell(20, vec![Rig::phrase("run the tests", 1), hypothesis("and comm")]);
    assert!(half.capture.finishing(half.at(500)));
    assert_eq!(half.tell(600, vec![Event::Trouble(Trouble::DeviceLost)]), vec![]);
    assert_eq!(half.capture.take_said_before_loss(), None);
    assert_eq!(half.capture.take_lost(), Some(Trouble::DeviceLost.say()));
}
