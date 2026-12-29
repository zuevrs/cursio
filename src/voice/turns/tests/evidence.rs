//! What a talk that ends with no words is told to be, from what the microphone gave while it was open, and the rest of the way from a key and a sound to a message: the level of the microphone,
//! a key that is pressed, held and let go, hands-free, Russian, and the leave of the system.
//!
//! Everything here runs against stand-ins: a clock that is told the time, a microphone that says what the test makes it say, and a recognizer that says what the test makes it say. It proves
//! the order of the conversation and the words it tells. It proves nothing about a real microphone, a real leave of the system or a real recognizer, and none of it is a claim that a person
//! was heard: what a Mac's own are is what `cursio --voice` reads, and a scripted run labels the stand-in that it uses.

use super::fixtures::*;
use super::super::*;
use crate::speech::{Access, Heard};
use std::cell::RefCell;
use std::rc::Rc;

/// A reading of loudness from the tap about fifteen times a second, from `from` to `to` milliseconds, each of `level`.
fn readings(rig: &mut Rig, from: u64, to: u64, level: f32) {
    for ms in (from..=to).step_by(70) {
        assert!(rig.hear(ms, Heard::Level(level)).is_none());
    }
}

/// The person holds the key for `held` milliseconds, with the microphone giving `level` all along and the recognizer finding no words, and lets go.
fn talk_with_no_words(rig: &mut Rig, level: Option<f32>, held: u64) -> Snapshot {
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    if let Some(level) = level {
        readings(rig, 70, held - 100, level);
    }
    assert!(rig.turns.key_up(rig.at(held)).is_none());
    assert!(rig.hear(held + 100, Heard::Said(String::new())).is_none());
    rig.snap(held + 100)
}

#[test]
fn a_talk_goes_from_the_key_and_the_levels_to_one_message() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    readings(&mut rig, 70, 490, 0.4);
    let shown = rig.snap(490);
    assert_eq!(shown.phase, Phase::Listening);
    assert!(shown.levels.len() >= 6 && shown.levels.iter().all(|level| (*level - 0.4).abs() < 1e-6), "the chart is what the microphone gave: {:?}", shown.levels);
    assert!(rig.hear(500, Heard::Words("fix the parser".into())).is_none());
    assert!(rig.turns.key_up(rig.at(900)).is_none());
    let sent = rig.hear(1000, Heard::Said("Fix the parser.".into())).expect("the words go");
    assert_eq!(sent.text, "Fix the parser.");
    assert_eq!(rig.mic.borrow().stopped.len(), 1, "the recognizer was asked once for its last words");
}

#[test]
fn a_press_shorter_than_a_tap_is_no_talk_and_says_only_that_it_was_short() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert!(rig.turns.key_up(rig.at(120)).is_none());
    let shown = rig.snap(120);
    assert_eq!(shown.notice, Some(Notice::TooShort), "nothing is said of the microphone: it was not given the time to be heard");
    assert_eq!(shown.phase, Phase::Idle);
    assert_eq!(rig.mic.borrow().cancelled.len(), 1, "what was opened is let go of");
}

#[test]
fn a_key_that_is_held_listens_for_as_long_as_it_is_held_and_not_after() {
    let mut rig = Rig::new(Agent::Codex, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("run".into()));
    // A key that stays down repeats, and the repeats are not another press.
    assert!(rig.turns.key_down(true, false, rig.at(400)).is_none());
    assert!(rig.turns.key_down(true, false, rig.at(800)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    assert_eq!(rig.snap(900).phase, Phase::Listening);
    rig.hear(1000, Heard::Words("run the tests".into()));
    assert!(rig.turns.key_up(rig.at(1200)).is_none());
    assert_eq!(rig.snap(1200).phase, Phase::Finalizing);
    let sent = rig.hear(1300, Heard::Said("Run the tests.".into())).expect("it goes when the key is up");
    assert_eq!(sent.text, "Run the tests.");
}

/// What a recognizer of Russian says, written as the source of a test must write it.
const RUSSIAN_WORDS: &str = "\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{44c} \u{442}\u{435}\u{441}\u{442}\u{44b}.";
const RUSSIAN_PARTIAL: &str = "\u{43f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{44c} \u{442}\u{435}\u{441}\u{442}\u{44b}";

#[test]
fn what_is_said_in_russian_goes_as_it_was_recognized_and_is_shown_as_it_is_heard() {
    let mut rig = Rig::new(Agent::Omp, Config { language: "ru-RU".into(), ..Config::default() });
    rig.turns.key_down(false, false, rig.at(0));
    readings(&mut rig, 70, 420, 0.5);
    rig.hear(500, Heard::Words(RUSSIAN_PARTIAL.into()));
    assert_eq!(rig.snap(500).words, RUSSIAN_PARTIAL, "the words under the head are the recognizer's own letters");
    rig.turns.key_up(rig.at(900));
    let sent = rig.hear(1000, Heard::Said(RUSSIAN_WORDS.into())).expect("the words go");
    assert_eq!(sent.text, RUSSIAN_WORDS, "not one letter of it is changed on the way to the Thread");
}

/// A microphone that writes down the language and the place that it was asked to recognize in.
struct Recording {
    asked: Rc<RefCell<Vec<(String, bool)>>>,
}

impl Microphone for Recording {
    fn access(&self) -> Access {
        Access::Ready
    }

    fn ask(&mut self) {}

    fn open(&mut self, _: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.asked.borrow_mut().push((language.to_string(), on_device));
        Ok(())
    }

    fn stop(&mut self, _: CaptureId) {}

    fn cancel(&mut self, _: CaptureId) {}

    fn poll(&mut self) -> Vec<MicEvent> {
        Vec::new()
    }

    fn busy(&self) -> bool {
        false
    }
}

#[test]
fn the_language_that_was_asked_for_is_the_one_the_microphone_is_opened_with() {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let voice = Rc::new(RefCell::new(VoiceState::default()));
    let mut turns = Turns::new(Box::new(Recording { asked: asked.clone() }), Box::new(FakeVoice(voice)));
    let clock = Clock::new();
    let config = Config { language: "ru-RU".into(), on_device: true, ..Config::default() };
    turns.start(binding(Agent::Claude), config, open_look(Agent::Claude), clock.at(0)).expect("the conversation begins");
    turns.key_down(false, false, clock.at(0));
    assert_eq!(*asked.borrow(), vec![("ru-RU".to_string(), true)], "the recognizer is asked for Russian, on this computer, and for nothing else");
}

#[test]
fn a_talk_with_sound_and_no_words_is_only_that_nothing_was_heard() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let shown = talk_with_no_words(&mut rig, Some(0.35), 1500);
    assert_eq!(shown.notice, Some(Notice::HeardNothing));
    assert_eq!(shown.phase, Phase::Idle);
}

#[test]
fn a_talk_in_which_the_microphone_gave_only_silence_is_no_sound_and_not_nothing_heard() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let shown = talk_with_no_words(&mut rig, Some(0.0), 1500);
    assert_eq!(shown.notice, Some(Notice::NoSound), "zero from the first reading to the last is the microphone's, not the recognizer's");
    assert!(shown.levels.iter().all(|level| *level == 0.0), "the chart shows what was read: {:?}", shown.levels);
}

#[test]
fn a_talk_in_which_the_microphone_handed_on_nothing_at_all_is_no_sound_too() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let shown = talk_with_no_words(&mut rig, None, 1500);
    assert_eq!(shown.notice, Some(Notice::NoSound));
    assert!(shown.levels.is_empty());
}

#[test]
fn a_talk_in_which_the_sound_was_faint_says_it_was_faint() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let shown = talk_with_no_words(&mut rig, Some(0.012), 1500);
    assert_eq!(shown.notice, Some(Notice::Faint));
}

#[test]
fn a_talk_that_was_only_just_long_enough_is_not_called_silent_for_a_microphone_that_is_still_starting() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let shown = talk_with_no_words(&mut rig, None, 450);
    assert_eq!(shown.notice, Some(Notice::HeardNothing), "an engine that has had less than its settling time has not been heard to give nothing");
}

#[test]
fn the_notice_of_a_silent_microphone_stays_until_the_next_talk_and_the_others_go_by_themselves() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    talk_with_no_words(&mut rig, Some(0.0), 1500);
    assert_eq!(rig.snap(60_000).notice, Some(Notice::NoSound), "what has to be mended before anything can be heard is not taken away by time");
    rig.turns.key_down(false, false, rig.at(61_000));
    assert_eq!(rig.snap(61_000).notice, None, "the next talk begins clean");

    let mut rig = Rig::new(Agent::Claude, Config::default());
    talk_with_no_words(&mut rig, Some(0.35), 1500);
    assert_eq!(rig.snap(1700).notice, Some(Notice::HeardNothing));
    assert_eq!(rig.snap(60_000).notice, None, "nothing heard is told for a few seconds and no more");
}

#[test]
fn words_that_are_only_spaces_are_nothing_and_are_never_sent() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    readings(&mut rig, 70, 1300, 0.3);
    rig.turns.key_up(rig.at(1400));
    assert!(rig.hear(1500, Heard::Said("   ".into())).is_none());
    assert_eq!(rig.snap(1500).notice, Some(Notice::HeardNothing));

    let mut hands_free = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    hands_free.turns.listen(hands_free.at(0));
    readings(&mut hands_free, 70, 700, 0.3);
    assert!(hands_free.hear(800, Heard::Said("  \n ".into())).is_none());
    for ms in (1000..10_000).step_by(500) {
        assert!(hands_free.turns.tick(hands_free.at(ms)).is_none(), "nothing goes at {ms} ms");
    }
}

#[test]
fn hands_free_that_gave_up_on_a_microphone_that_was_silent_says_so() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    for ms in (70..=31_000).step_by(70) {
        rig.hear(ms, Heard::Level(0.0));
    }
    rig.turns.tick(rig.at(31_000));
    assert_eq!(rig.snap(31_100).notice, Some(Notice::NoSound), "thirty seconds of nothing but zeros is the microphone's");
    assert_eq!(rig.snap(31_100).phase, Phase::Idle);
}

#[test]
fn hands_free_that_gave_up_with_sound_in_the_room_says_that_nothing_was_said() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    for ms in (70..=31_000).step_by(70) {
        rig.hear(ms, Heard::Level(0.12));
    }
    rig.turns.tick(rig.at(31_000));
    assert_eq!(rig.snap(31_100).notice, Some(Notice::Silence));
}

#[test]
fn hands_free_that_hears_a_phrase_sends_it_after_its_pause_and_not_before() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, language: "ru-RU".into(), ..long_grace_config() });
    rig.turns.listen(rig.at(0));
    readings(&mut rig, 70, 420, 0.4);
    rig.hear(500, Heard::Words(RUSSIAN_PARTIAL.into()));
    assert!(rig.turns.tick(rig.at(1000)).is_none(), "the phrase is not over");
    assert!(rig.turns.tick(rig.at(1800)).is_none());
    assert_eq!(rig.snap(1800).phase, Phase::Pending, "it waits out its grace period, in which it can be dropped");
    assert!(rig.turns.tick(rig.at(3900)).is_none());
    let sent = rig.hear(4000, Heard::Said(RUSSIAN_WORDS.into())).expect("it goes after the pause");
    assert_eq!(sent.text, RUSSIAN_WORDS);
}

#[test]
fn a_leave_that_is_refused_opens_nothing_and_pauses_the_conversation_where_it_can_be_given() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.mic.borrow_mut().access = Access::Refused("Microphone access is off".into());
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert!(rig.mic.borrow().opened.is_empty(), "a microphone that the system will not give is never opened");
    let shown = rig.snap(10);
    assert_eq!(shown.phase, Phase::Paused(Pause::Permission));
    assert_eq!(shown.notice, Some(Notice::Failed("Microphone access is off".into())), "the system's own words are what is told");
}

#[test]
fn a_leave_that_was_not_asked_yet_is_asked_and_the_key_is_pressed_again_after_the_answer() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.mic.borrow_mut().access = Access::Undecided;
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert_eq!(rig.mic.borrow().asked, 1, "the system is asked once");
    assert!(rig.mic.borrow().opened.is_empty());
    assert_eq!(rig.snap(10).notice, Some(Notice::AccessAsked));
    assert_eq!(rig.snap(10).phase, Phase::Idle, "nothing stands still: the person answers, and presses again");
}

#[test]
fn a_recognizer_that_cannot_be_had_is_told_in_the_system_s_words_and_nothing_is_sent() {
    let mut rig = Rig::new(Agent::Claude, Config { language: "ru-RU".into(), ..Config::default() });
    rig.mic.borrow_mut().fail_open = Some("Speech recognition is not available just now".into());
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    let shown = rig.snap(10);
    assert_eq!(shown.notice, Some(Notice::Failed("Speech recognition is not available just now".into())));
    assert_eq!(shown.phase, Phase::Idle);
    assert!(rig.mic.borrow().opened.is_empty());
}

#[test]
fn a_recognizer_that_fails_while_it_listens_ends_the_talk_with_its_words_and_sends_nothing() {
    let mut rig = Rig::new(Agent::Claude, Config { language: "ru-RU".into(), ..Config::default() });
    rig.turns.key_down(false, false, rig.at(0));
    readings(&mut rig, 70, 420, 0.4);
    assert!(rig.hear(500, Heard::Failed("Speech recognition was interrupted: try again".into())).is_none());
    let shown = rig.snap(500);
    assert_eq!(shown.notice, Some(Notice::Failed("Speech recognition was interrupted: try again".into())));
    assert_eq!(shown.phase, Phase::Idle);
}
