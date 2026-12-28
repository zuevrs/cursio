//! A reading, from the chosen paragraph to the end of a reply, through the Windows voice over the stand-in: English and Cyrillic, a start in the middle of a reply, code that is not said, a PC with no output or an
//! engine that fails, and a pause, a continue, a stop and the closing of the Thread that holds the voice. The reading is the shared one (`voice::reader::reading`) and the voice is the Windows voice, so what is
//! tried here is the two together: the engine says only what the reading asked for, once, and in order.

use super::super::WindowsVoice;
use super::super::engine::Fault;
use super::fake::{Fake, only_english};
use super::{Probe, ready_over, voice_over};
use crate::voice::reader::floor;
use crate::voice::reader::passage::Passage;
use crate::voice::reader::reading::{End, Reading, Stage, Why};
use crate::voice::turns::{NoVoice, Speaker};

const ENGLISH: &str = "The build was checked first.";
const RUSSIAN: &str = "Сначала проверили сборку.";
const LAST: &str = "The notes are written down at the end.";

fn mixed() -> String {
    format!("{ENGLISH}\n\n{RUSSIAN}\n\n{LAST}")
}

fn reading_of(reply: &str, unit: usize) -> Reading {
    Reading::new(&Passage::of(reply, ""), unit).expect("something to read")
}

/// Drives a reading to its end: the text that the engine is saying ends when the test says so, and the reading is asked what happened. A reading has as many turns as it has texts, and no more.
fn run_out(reading: &mut Reading, voice: &mut WindowsVoice, probe: &Probe, fake: &Fake) {
    for _ in 0..20 {
        probe.settle();
        if reading.is_over() {
            return;
        }
        fake.finish();
        probe.settle();
        reading.tick(voice);
    }
    panic!("the reading did not end: {:?}", reading.stage());
}

fn the_voices_of_english_and_of_cyrillic(fake: &Fake, mut voice: WindowsVoice, probe: &Probe) {
    let mut reading = reading_of(&mixed(), 0);
    reading.begin(&mut voice);
    run_out(&mut reading, &mut voice, probe, fake);
    assert_eq!(fake.said(), [ENGLISH, RUSSIAN, LAST], "each text once, in order");
    assert_eq!(fake.voices_said_with(), [Some("en-us-david".to_string()), Some("ru-ru-irina".to_string()), Some("en-us-david".to_string())]);
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: Vec::new() }));
    assert_eq!(fake.opens(), 1, "one output says the whole reading");
}

#[test]
fn english_and_cyrillic_paragraphs_are_read_in_order_each_by_the_voice_of_its_language() {
    let fake = Fake::default();
    let (voice, probe) = ready_over(&fake);
    the_voices_of_english_and_of_cyrillic(&fake, voice, &probe);
}

#[test]
fn and_the_same_when_the_window_has_not_yet_been_told_which_voices_there_are() {
    let fake = Fake::default();
    let (voice, probe) = voice_over(&fake);
    the_voices_of_english_and_of_cyrillic(&fake, voice, &probe);
    assert_eq!(fake.listings(), 1, "the voices were listed once for the whole reading, and not for each text");
}

#[test]
fn a_reading_that_begins_at_a_later_paragraph_says_nothing_of_what_stands_before_it() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(&mixed(), 1);
    reading.begin(&mut voice);
    run_out(&mut reading, &mut voice, &probe, &fake);
    assert_eq!(fake.said(), [RUSSIAN, LAST]);
    assert_eq!(fake.voices_said_with(), [Some("ru-ru-irina".to_string()), Some("en-us-david".to_string())]);
}

#[test]
fn code_in_the_reply_is_not_said_and_the_text_around_it_is() {
    let reply = format!("{ENGLISH}\n\n```rust\nfn main() {{ println!(\"loud\"); }}\n```\n\n{LAST}");
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(&reply, 0);
    reading.begin(&mut voice);
    run_out(&mut reading, &mut voice, &probe, &fake);
    assert_eq!(fake.said(), [ENGLISH, LAST]);
    assert!(fake.said().iter().all(|text| !text.contains("println") && !text.contains("fn main")), "no line of the code reached the engine");
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: Vec::new() }));
}

#[test]
fn a_language_with_no_installed_voice_is_passed_over_and_told_at_the_end() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(&mixed(), 0);
    reading.begin(&mut voice);
    run_out(&mut reading, &mut voice, &probe, &fake);
    assert_eq!(fake.said(), [ENGLISH, LAST], "what has no voice is not sent to another");
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: vec!["ru".to_string()] }));
}

#[test]
fn a_pc_with_no_voice_for_the_language_of_the_whole_reply_says_so_and_says_nothing() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(RUSSIAN, 0);
    reading.begin(&mut voice);
    probe.settle();
    // Preparing again can defer the language check to the worker. Consume its refusal.
    reading.tick(&mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Failed(Why::Voice(NoVoice::Language("ru".into())))));
    assert!(fake.said().is_empty());
}

#[test]
fn a_pc_with_no_output_ends_the_reading_as_unavailable_and_nothing_is_sent() {
    for known in [true, false] {
        let fake = Fake::default();
        fake.cannot_open(Fault::Unavailable);
        let (mut voice, probe) = if known { ready_over(&fake) } else { voice_over(&fake) };
        let mut reading = reading_of(&mixed(), 0);
        reading.begin(&mut voice);
        run_out(&mut reading, &mut voice, &probe, &fake);
        assert_eq!(reading.stage(), &Stage::Over(End::Failed(Why::Voice(NoVoice::Unavailable))), "voices known: {known}");
        assert!(fake.said().is_empty(), "nothing was sent to the engine (voices known: {known})");
        assert!(!voice.busy());
    }
}

#[test]
fn an_engine_error_ends_the_reading_with_its_words_and_says_no_more() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(&mixed(), 0);
    reading.begin(&mut voice);
    probe.settle();
    fake.finish();
    probe.settle();
    reading.tick(&mut voice);
    // The second text is being said when the engine fails.
    probe.settle();
    fake.fail(Fault::Failed("the voice was lost".into()));
    probe.settle();
    reading.tick(&mut voice);
    assert_eq!(reading.stage(), &Stage::Over(End::Failed(Why::Voice(NoVoice::Failed("the voice was lost".into())))));
    assert_eq!(fake.said(), [ENGLISH, RUSSIAN], "and the third was never given to it");
    assert!(!voice.busy());
}

#[test]
fn a_pause_silences_at_once_and_a_continue_says_the_cut_text_again_and_not_the_first() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(&mixed(), 0);
    reading.begin(&mut voice);
    probe.settle();
    fake.finish();
    probe.settle();
    reading.tick(&mut voice);
    probe.settle();
    assert_eq!(fake.said(), [ENGLISH, RUSSIAN]);

    reading.pause(&mut voice);
    assert!(!voice.busy(), "silent at once");
    probe.settle();
    assert_eq!(reading.stage(), &Stage::Paused);
    assert_eq!(fake.silences(), 1);
    assert_eq!(fake.live(), None);

    reading.resume(&mut voice);
    probe.settle();
    assert_eq!(fake.said(), [ENGLISH, RUSSIAN, RUSSIAN], "the text that was cut, again");
    // The engine told of the end of the text that the pause cut: it is an old word, and the reading does not move on for it.
    assert!(!reading.tick(&mut voice));
    assert_eq!(reading.progress(), (1, 3));

    run_out(&mut reading, &mut voice, &probe, &fake);
    assert_eq!(fake.said(), [ENGLISH, RUSSIAN, RUSSIAN, LAST]);
    assert_eq!(reading.stage(), &Stage::Over(End::Done { skipped: Vec::new() }));
}

#[test]
fn a_stop_silences_at_once_ends_the_reading_for_good_and_what_the_engine_tells_late_is_nothing() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut reading = reading_of(&mixed(), 0);
    reading.begin(&mut voice);
    probe.settle();
    let stream = fake.live().expect("being said");
    reading.stop(&mut voice);
    assert!(!voice.busy(), "silent at once");
    probe.settle();
    assert_eq!(fake.silences(), 1);
    assert_eq!(reading.stage(), &Stage::Over(End::Stopped));
    fake.tell_late(stream);
    probe.settle();
    assert!(!reading.tick(&mut voice));
    reading.resume(&mut voice);
    probe.settle();
    assert_eq!(fake.said(), [ENGLISH], "nothing is said after a stop, whatever is asked");
}

#[test]
fn unplugging_mid_passage_drops_the_tail_and_a_late_end_cannot_advance_a_fresh_reading() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut previous = reading_of(&mixed(), 0);
    previous.begin(&mut voice);
    probe.settle();
    let stream = fake.live().unwrap();
    fake.loses_the_output();
    probe.settle();
    assert!(previous.tick(&mut voice));
    assert_eq!(previous.stage(), &Stage::Over(End::Taken));
    assert_eq!(fake.outputs(), 0);
    assert!(!voice.busy() && !voice.audible());

    fake.gets_an_output("Display audio");
    let mut next = reading_of("A revised summary is available.", 0);
    next.begin(&mut voice);
    probe.settle();
    fake.tell_late(stream);
    probe.settle();
    assert!(!previous.tick(&mut voice));
    assert!(!next.tick(&mut voice));
    assert_eq!(next.progress(), (0, 1));
    assert!(voice.audible());
    run_out(&mut next, &mut voice, &probe, &fake);
    assert_eq!(fake.said(), [ENGLISH, "A revised summary is available."]);
    assert_eq!(next.stage(), &Stage::Over(End::Done { skipped: Vec::new() }));
}

#[test]
fn closing_the_thread_that_holds_the_voice_silences_the_reading_and_the_voice_is_nobodys() {
    let fake = Fake::default();
    let (voice, probe) = ready_over(&fake);
    floor::with(|floor| floor.use_voice(Box::new(voice)));
    let ticket = floor::with(|floor| floor.claim()).expect("the voice is free");
    let mut reading = reading_of(&mixed(), 0);
    floor::with(|floor| reading.begin(floor.voice(ticket).expect("the voice is the reading's")));
    probe.settle();
    assert!(fake.live().is_some(), "it is being said");

    // The Thread is closed: what held the ticket lets go of it, which is all that closing does.
    floor::let_go(ticket);
    probe.settle();
    assert_eq!(fake.live(), None, "nothing speaks once the Thread is gone");
    assert_eq!(fake.silences(), 1);
    assert!(!floor::with(|floor| floor.is_held()), "and the voice is nobody's");
    assert!(floor::with(|floor| floor.voice(ticket).is_none()), "a reading that let go has no voice to say anything with");
    assert_eq!(fake.said(), [ENGLISH]);
}

#[test]
fn a_second_reading_takes_the_voice_from_the_first_and_one_voice_says_one_thing_at_a_time() {
    let fake = Fake::default();
    let (voice, probe) = ready_over(&fake);
    floor::with(|floor| floor.use_voice(Box::new(voice)));
    let first = floor::with(|floor| floor.claim()).expect("the voice is free");
    let mut one = reading_of(&mixed(), 0);
    floor::with(|floor| one.begin(floor.voice(first).expect("the voice is the first reading's")));
    probe.settle();

    let second = floor::with(|floor| floor.claim()).expect("a new reading takes it");
    let mut two = reading_of(&mixed(), 2);
    floor::with(|floor| two.begin(floor.voice(second).expect("the voice is the second reading's")));
    probe.settle();
    assert!(floor::with(|floor| floor.voice(first).is_none()), "the first has no voice now");
    assert_eq!(fake.said(), [ENGLISH, LAST]);
    assert_eq!(fake.silences(), 1, "what the first was saying was silenced");
    assert_eq!(fake.outputs(), 1, "and one output served both");
    assert_eq!(fake.threads().len(), 1);
}
