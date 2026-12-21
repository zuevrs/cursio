//! The sound of a dictation that failed, as the window's voice holds it (`dictation::keep`): off until it is asked for, one, in memory, bounded, let go of at every end of its life, never held
//! longer than two minutes from the first failure whether the computer slept or not, and heard again only where the recognizer on this computer says it can. The microphone, the recognizer and
//! the clock are stand-ins, and the samples are a synthetic tone: nothing here listens, and no real device is touched.

use super::*;
use crate::config::VoiceMode;
use crate::dictation::keep::{KEPT_FOR, MOST};
use crate::speech::Trouble;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Mutex;

/// A microphone that has nothing to count.
struct Mic;

impl Ear for Mic {
    fn stop(&self) {}
    fn cancel(&self) {}
}

std::thread_local! {
    /// Whether the last talk that opened the microphone was given a place to put its sound.
    static GIVEN: Cell<Option<bool>> = const { Cell::new(None) };
    /// How many seconds of a tone the stand-in microphone gives to what keeps the sound.
    static SECONDS: Cell<usize> = const { Cell::new(1) };
}

/// A microphone that opens and puts a tone in the place for the sound, where the talk was given one, at the rate that a Mac's microphone has.
fn open(settings: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    GIVEN.with(|given| given.set(Some(settings.keep.is_some())));
    if let Some(keep) = &settings.keep {
        let seconds = SECONDS.with(Cell::get);
        let tone: Vec<f32> = (0..48_000 * seconds).map(|at| (at as f32 * 0.02).sin() * 0.5).collect();
        keep.push(48_000.0, &tone);
    }
    Ok(Box::new(Mic))
}

fn broken(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    Err("The microphone would not open".to_string())
}

fn allowed() -> Access {
    Access::Ready
}

fn ask(_: Sink) {}

/// The recognizer on this computer: whether it can be used, what it answers, what it was asked and how often it was told to stop.
struct Engine {
    usable: Mutex<Result<(), String>>,
    answer: Mutex<Result<String, String>>,
    asked: Mutex<Vec<(usize, String)>>,
    stopped: Mutex<usize>,
}

impl Engine {
    fn ready() -> Arc<Engine> {
        Arc::new(Engine {
            usable: Mutex::new(Ok(())),
            answer: Mutex::new(Ok("fix the login".to_string())),
            asked: Mutex::new(Vec::new()),
            stopped: Mutex::new(0),
        })
    }

    fn stops(&self) -> usize {
        *self.stopped.lock().unwrap()
    }
}

impl Local for Engine {
    fn verified(&self) -> Result<(), String> {
        self.usable.lock().unwrap().clone()
    }

    fn hear(&self, samples: &[i16], language: &str) -> Result<String, String> {
        self.asked.lock().unwrap().push((samples.len(), language.to_string()));
        self.answer.lock().unwrap().clone()
    }

    fn stop(&self) {
        *self.stopped.lock().unwrap() += 1;
    }
}

/// A window's dictation with the recognizer and the clock put in, and the clock in the hand of the test.
struct Room {
    voice: Voice,
    engine: Arc<Engine>,
    now: Rc<Cell<Moment>>,
    at: Instant,
}

impl Room {
    fn new(keep_failed: bool, listen: Listen) -> Room {
        GIVEN.with(|given| given.set(None));
        SECONDS.with(|seconds| seconds.set(1));
        let config = VoiceConfig { mode: VoiceMode::Hold, keep_failed, ..VoiceConfig::default() };
        let mut voice = Voice::new(config, Senses { access: allowed, ask, listen }, true).0;
        let (engine, now) = (Engine::ready(), Rc::new(Cell::new(Moment::now())));
        let clock = now.clone();
        voice.standing_in(engine.clone(), Box::new(move || clock.get()));
        Room { voice, engine, now, at: Instant::now() }
    }

    /// The common case: it is asked for, and the microphone opens.
    fn asked() -> Room {
        Room::new(true, open)
    }

    /// Time goes by on both clocks.
    fn pass(&self, by: u64) {
        self.now.set(self.now.get().later(secs(by)));
    }

    /// The computer slept: only the clock of the wall goes on.
    fn sleep(&self, by: u64) {
        self.now.set(self.now.get().slept(secs(by)));
    }

    /// A talk begins and ends in a failure that says `why`.
    fn fails(&mut self, why: &str) -> Option<String> {
        self.voice.pressed(self.at);
        self.voice.heard(Heard::Failed(why.to_string()), self.at + secs(1))
    }

    /// A failure that mending could be asked of.
    fn fails_somehow(&mut self) -> Option<String> {
        self.fails("The recognizer stopped")
    }

    fn stage(&self) -> Option<Stage> {
        self.voice.bar().map(|bar| bar.stage)
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn nothing_is_kept_unless_the_person_asked_for_it() {
    let mut room = Room::new(false, open);
    assert_eq!(room.fails_somehow(), None);
    assert_eq!(GIVEN.with(Cell::get), Some(false), "the talk was given no place to put its sound: the microphone has nothing to copy it into");
    assert!(!room.voice.holds_failed() && room.voice.bar().is_none());
    assert_eq!(room.voice.describe().as_deref(), Some("failed: The recognizer stopped"), "the pill says what failed, as it always did, and nothing is said of a sound");
    assert!(room.voice.retry().is_none(), "there is nothing to try again");
    // The setting is a switch of the person's own and is off until they make it.
    assert!(!VoiceConfig::default().keep_failed);
}

#[test]
fn a_talk_that_fails_keeps_its_sound_when_it_is_asked_for_and_offers_one_second_try() {
    let mut room = Room::asked();
    assert_eq!(room.fails_somehow(), None, "nothing is typed for a failure");
    assert_eq!(GIVEN.with(Cell::get), Some(true));
    assert!(room.voice.holds_failed() && room.voice.wants_ticks());
    let bar = room.voice.bar().expect("the strip over the field says it");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::Retry, "The recognizer stopped"), "what failed, and Retry is offered");
    assert_eq!(room.voice.describe().as_deref(), Some("failed: The recognizer stopped\nkept=retry"));
    assert_eq!(format!("{:?}", room.voice.failed), "Some(Failed { state: ready, samples: 16000 })", "what is printed of it says how much there is, and nothing of what it is");
    let run = room.voice.retry().expect("the recognizer on this computer is usable");
    // A second of a tone at the Mac's rate is a second at the recognizer's: sixteen thousand samples, and no sample is silent.
    assert_eq!((run.id, run.sound.len()), (1, 16_000));
    assert!(run.sound.samples().iter().any(|sample| sample.abs() > 1000), "the synthetic tone is what was kept");
    assert_eq!(room.stage(), Some(Stage::Retrying), "the strip says that it is being heard again");
    assert!(room.voice.retry().is_none(), "a try that is going on is not begun a second time");
    // The sound is for the recognizer on this computer and for no other: the engine was asked nothing here, and nothing is sent anywhere by this.
    assert!(room.engine.asked.lock().unwrap().is_empty());
}

#[test]
fn a_failure_that_says_nobody_spoke_keeps_nothing_and_neither_does_a_microphone_that_never_opened() {
    let mut room = Room::asked();
    let nobody = Trouble::NoSpeech.words().expect("told in our words");
    room.fails(&nobody);
    assert!(!room.voice.holds_failed(), "hearing nothing again would hear nothing");
    assert_eq!(room.voice.describe(), Some(format!("failed: {nobody}")));
    let mut room = Room::new(true, broken);
    room.voice.pressed(room.at);
    assert!(!room.voice.holds_failed() && room.voice.tap.is_none(), "no microphone, no sound, and no place that waits for one");
    // The other two that are told in our own words are failures that hearing again could mend.
    for kind in [Trouble::Interrupted, Trouble::DictationOff] {
        let mut room = Room::asked();
        room.fails(&kind.words().expect("told in our words"));
        assert!(room.voice.holds_failed(), "{kind:?}");
    }
}

#[test]
fn words_that_were_heard_before_a_failure_are_typed_and_no_sound_is_kept_for_a_talk_that_gave_words() {
    let mut room = Room::asked();
    room.voice.pressed(room.at);
    room.voice.heard(Heard::Words("run the tests".into()), room.at + secs(1));
    let typed = room.voice.heard(Heard::Failed("The recognizer stopped".into()), room.at + secs(2));
    assert_eq!(typed.as_deref(), Some("run the tests"));
    assert!(!room.voice.holds_failed() && room.voice.tap.is_none(), "the talk did not fail for the words that it gave: nothing is kept");
    assert_eq!(room.stage(), None);
}

#[test]
fn the_sound_is_bounded_to_a_minute_whatever_the_talk_gave() {
    let mut room = Room::asked();
    SECONDS.with(|seconds| seconds.set(90));
    room.fails_somehow();
    let run = room.voice.retry().expect("kept");
    assert_eq!(run.sound.len(), MOST, "a minute of sound at 16 kHz, and the rest of the ninety seconds was not kept");
}

#[test]
fn the_sound_is_let_go_two_minutes_after_the_first_failure_asleep_or_awake() {
    let mut room = Room::asked();
    room.fails_somehow();
    room.pass(119);
    assert!(!room.voice.tick_kept() && room.voice.holds_failed(), "a second short of the time it is held");
    room.pass(1);
    assert!(room.voice.tick_kept(), "the time is up, and what held it is told so");
    assert!(!room.voice.holds_failed() && room.voice.bar().is_none() && room.voice.retry().is_none());
    // A computer that slept lets it go too: the clock that stops in sleep is not the one that is believed.
    let mut room = Room::asked();
    room.fails_somehow();
    room.sleep(KEPT_FOR.as_secs());
    assert!(room.voice.tick_kept(), "two minutes of sleep are two minutes");
    // And a clock that was set back is not believed at all.
    let mut room = Room::asked();
    room.fails_somehow();
    room.now.set(room.now.get().set_back(secs(10)));
    assert!(room.voice.tick_kept(), "a time that went backwards lets go of it");
}

#[test]
fn a_retry_that_fails_does_not_make_the_sound_live_longer_and_one_after_the_time_is_not_begun() {
    let mut room = Room::asked();
    room.fails_somehow();
    room.pass(100);
    let first = room.voice.retry().expect("within the time");
    *room.engine.answer.lock().unwrap() = Err("the model would not load".into());
    assert_eq!(room.voice.retried(first.id, Err("the model would not load".into())), None);
    let bar = room.voice.bar().expect("Retry is offered again");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::Retry, "Could not hear it again: the model would not load"));
    room.pass(19);
    let second = room.voice.retry().expect("119 seconds from the first failure: still within it");
    assert_eq!(second.id, 2);
    assert_eq!(room.voice.retried(second.id, Err("the model would not load".into())), None);
    room.pass(2);
    assert!(room.voice.tick_kept(), "121 seconds from the first failure, though the last try failed two seconds ago");
    assert!(room.voice.retry().is_none() && !room.voice.holds_failed());
}

#[test]
fn an_answer_that_comes_late_or_for_another_try_is_dropped_and_changes_nothing() {
    // It comes after the time was up: the words are not used and the sound is gone, and the recognizer is told to stop.
    let mut room = Room::asked();
    room.fails_somehow();
    room.pass(10);
    let run = room.voice.retry().expect("kept");
    room.pass(115);
    assert_eq!(room.voice.retried(run.id, Ok("fix the login".into())), None, "125 seconds after the failure");
    assert!(!room.voice.holds_failed());
    assert_eq!(room.engine.stops(), 1, "the try that was going on was ended with the sound");
    // It comes after the sound was discarded.
    let mut room = Room::asked();
    room.fails_somehow();
    let run = room.voice.retry().expect("kept");
    room.voice.cancel(room.at + secs(3));
    assert!(!room.voice.holds_failed());
    assert_eq!(room.voice.retried(run.id, Ok("fix the login".into())), None);
    assert_eq!(room.engine.stops(), 1);
    // It is the answer of an earlier try, and a later one is going on.
    let mut room = Room::asked();
    room.fails_somehow();
    let old = room.voice.retry().expect("kept");
    assert_eq!(room.voice.retried(old.id, Err("slow".into())), None);
    let new = room.voice.retry().expect("kept");
    assert_eq!(room.voice.retried(old.id, Ok("the old answer".into())), None, "not the answer of the try that is going on");
    assert_eq!(room.stage(), Some(Stage::Retrying), "the new try goes on");
    assert_eq!(room.voice.retried(new.id, Ok("the new answer".into())).as_deref(), Some("the new answer"));
    // It is the answer of a try that a NEW TALK replaced: the new talk let go of the sound and ended the try.
    let mut room = Room::asked();
    room.fails_somehow();
    let run = room.voice.retry().expect("kept");
    room.voice.pressed(room.at + secs(5));
    assert!(!room.voice.holds_failed(), "a new talk lets go of what an earlier one left");
    assert_eq!(room.engine.stops(), 1);
    assert_eq!(room.voice.retried(run.id, Ok("fix the login".into())), None);
}

#[test]
fn the_words_of_a_second_try_come_once_tidied_and_the_sound_goes_with_them() {
    let mut room = Room::asked();
    room.fails_somehow();
    let run = room.voice.retry().expect("kept");
    let words = room.voice.retried(run.id, Ok("  Fix the\n login.  ".into()));
    assert_eq!(words.as_deref(), Some("Fix the login."), "one line and single spaces, as every dictation");
    assert!(!room.voice.holds_failed() && room.voice.bar().is_none(), "the sound has done what it was kept for");
    assert_eq!(room.voice.retried(run.id, Ok("again".into())), None, "the words come once");
    // Nothing heard is no words: the strip says so, the sound is kept for as long as it was, and Retry is offered again.
    let mut room = Room::asked();
    room.fails_somehow();
    let run = room.voice.retry().expect("kept");
    assert_eq!(room.voice.retried(run.id, Ok("   ".into())), None);
    let bar = room.voice.bar().expect("kept");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::Retry, "Nothing was heard"));
    assert!(room.voice.retry().is_some());
}

#[test]
fn the_sound_goes_when_the_setting_or_dictation_is_turned_off_and_when_the_person_discards_it() {
    let mut room = Room::asked();
    room.fails_somehow();
    room.voice.reconfigure(VoiceConfig { keep_failed: true, ..room.voice.config.clone() });
    assert!(room.voice.holds_failed(), "a setting that did not change lets go of nothing");
    room.voice.reconfigure(VoiceConfig { keep_failed: false, ..room.voice.config.clone() });
    assert!(!room.voice.holds_failed() && room.voice.bar().is_none(), "the switch of the sound is turned off");
    let mut room = Room::asked();
    room.fails_somehow();
    room.voice.reconfigure(VoiceConfig { enabled: false, ..room.voice.config.clone() });
    assert!(!room.voice.holds_failed(), "dictation itself is turned off");
    // `Discard`.
    let mut room = Room::asked();
    room.fails_somehow();
    room.voice.cancel(room.at + secs(2));
    assert!(!room.voice.holds_failed() && room.voice.bar().is_none());
    // The window's own word for a place that is gone, and the quick-entry bar that has the talk.
    let mut room = Room::asked();
    room.fails_somehow();
    assert!(room.voice.discard(), "there was a sound to let go of");
    assert!(!room.voice.discard(), "and there is none now");
    let mut room = Room::asked();
    room.voice.pressed(room.at);
    room.voice.forget_sound();
    room.voice.heard(Heard::Failed("The recognizer stopped".into()), room.at + secs(1));
    assert!(!room.voice.holds_failed(), "the bar's talk is not held for a pane");
}

#[test]
fn only_the_newest_failed_talk_is_held() {
    let mut room = Room::asked();
    room.fails_somehow();
    let first = room.voice.retry().expect("kept");
    room.voice.pressed(room.at + secs(10));
    assert!(!room.voice.holds_failed(), "the next press let go of the earlier sound");
    assert_eq!(GIVEN.with(Cell::get), Some(true), "and the new talk was given a place for its own");
    room.voice.heard(Heard::Failed("The recognizer stopped".into()), room.at + secs(11));
    let second = room.voice.retry().expect("the second talk's sound is held");
    // Mended on purpose: the tries of a sound used to begin again at one, which let the late answer of the first talk's try pass for the second talk's. Their numbers now go on from one sound to the next.
    assert_eq!((first.id, second.id), (1, 2), "the second one is a sound of its own, and its tries are numbered on from the first one's");
}

#[test]
fn the_late_answer_of_an_earlier_talks_try_is_dropped_while_a_later_talks_sound_is_being_heard() {
    let mut room = Room::asked();
    room.fails_somehow();
    let early = room.voice.retry().expect("kept");
    // A new talk begins while the first sound is heard, and it fails in its turn: its sound is heard, with the answer of the first still to come.
    room.voice.pressed(room.at + secs(10));
    room.voice.heard(Heard::Failed("The recognizer stopped".into()), room.at + secs(11));
    let late = room.voice.retry().expect("the second talk's sound is held");
    assert_ne!(early.id, late.id, "no number is given twice");
    assert_eq!(room.voice.retried(early.id, Ok("the words of the first talk".into())), None, "the answer of the first try comes now, and it is nobody's");
    assert_eq!(room.stage(), Some(Stage::Retrying), "the second talk's try goes on");
    assert_eq!(room.voice.retried(late.id, Ok("fix the login".into())).as_deref(), Some("fix the login"), "and its own answer is the one that is taken");
}

#[test]
fn turning_the_setting_off_while_a_try_is_under_way_ends_the_try_and_drops_its_answer() {
    let mut room = Room::asked();
    room.fails_somehow();
    let run = room.voice.retry().expect("kept");
    room.voice.reconfigure(VoiceConfig { keep_failed: false, ..room.voice.config.clone() });
    assert!(!room.voice.holds_failed() && room.voice.bar().is_none(), "the sound is let go of with the setting");
    assert_eq!(room.engine.stops(), 1, "and the recognizer that was hearing it was told to stop");
    assert_eq!(room.voice.retried(run.id, Ok("fix the login".into())), None, "what it says after that is nobody's");
    // The next talk that fails keeps nothing while the setting is off.
    room.voice.pressed(room.at + secs(20));
    room.voice.heard(Heard::Failed("The recognizer stopped".into()), room.at + secs(21));
    assert!(!room.voice.holds_failed());
}

#[test]
fn where_the_recognizer_on_this_computer_cannot_be_used_no_sound_is_kept_and_the_strip_says_why() {
    let mut room = Room::asked();
    *room.engine.usable.lock().unwrap() = Err("no recognizer is installed".into());
    room.fails_somehow();
    let bar = room.voice.bar().expect("the strip says that it cannot be heard again");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::NoRetry, "It cannot be heard again here: no recognizer is installed"));
    assert_eq!(format!("{:?}", room.voice.failed.as_ref().expect("held")), "Failed { state: cannot, samples: 0 }", "there is no sound in it");
    assert_eq!(room.voice.describe().as_deref(), Some("failed: The recognizer stopped\nkept=unavailable"));
    assert!(room.voice.retry().is_none() && room.engine.asked.lock().unwrap().is_empty(), "nothing is run");
    // The recognizer was usable when the talk failed and is not when Retry is pressed: the sound goes, and the strip says why.
    let mut room = Room::asked();
    room.fails_somehow();
    assert_eq!(room.stage(), Some(Stage::Retry));
    *room.engine.usable.lock().unwrap() = Err("the model was removed".into());
    assert!(room.voice.retry().is_none());
    let bar = room.voice.bar().expect("kept");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::NoRetry, "It cannot be heard again here: the model was removed"));
    assert_eq!(format!("{:?}", room.voice.failed.as_ref().expect("held")), "Failed { state: cannot, samples: 0 }");
}
