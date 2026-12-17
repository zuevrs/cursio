//! What goes wrong with the system, and what the window is told of it: no output to play to, an engine that fails or falls over, a text that is let go of before the room began it, and a voice that is dropped while
//! the room is busy. In every case nothing is said that was not asked for, nothing waits for the system on the window's thread, and a PC that works again is used again.

use super::super::engine::Fault;
use super::fake::Fake;
use super::{ready_over, voice_over};
use crate::testkit::slack_for;
use crate::voice::turns::{Call as Series, NoVoice, Speaker, SpeechId, Spoke};
use std::time::{Duration, Instant};

const FIRST: &str = "The build was checked first.";
const SECOND: &str = "The tests were run again.";

fn id(n: u32) -> SpeechId {
    SpeechId::in_reading(Series::next(), n)
}

/// What the voice tells once it has something to tell, for as long as a slow machine may take: the end of a text that the room's thread tells by itself, when it is the last thing that it does.
fn told_within(voice: &mut dyn Speaker) -> Vec<(SpeechId, Spoke)> {
    let deadline = Instant::now() + slack_for(Duration::from_secs(30));
    loop {
        let told = voice.poll();
        if !told.is_empty() || Instant::now() >= deadline {
            return told;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_pc_with_nowhere_to_play_to_says_so_and_nothing_is_sent_to_the_engine() {
    let fake = Fake::default();
    fake.cannot_open(Fault::Unavailable);
    let (mut voice, probe) = ready_over(&fake);
    let first = id(1);
    // The voices are there; that the output is not is found when it is asked for, and told as the text's end.
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Failed(NoVoice::Unavailable))]);
    assert!(!voice.busy());
    assert!(fake.said().is_empty(), "nothing was sent to the engine");
    assert_eq!(fake.outputs(), 0);

    // The output is back: the next text is said, with no restart of anything.
    fake.opens_again();
    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), [SECOND]);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn an_engine_that_fails_to_say_ends_the_text_as_failed_and_the_next_text_gets_a_new_output() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    fake.cannot_say(Fault::Failed("no way".into()));
    let first = id(1);
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Failed(NoVoice::Failed("no way".into())))]);
    assert!(!voice.busy());
    assert_eq!(fake.outputs(), 0, "an output that failed is let go of");

    fake.says_again();
    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.opens(), 2, "a new output was made for it");
    assert_eq!(fake.outputs(), 1);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn an_engine_that_fails_in_the_middle_of_a_text_ends_it_as_failed() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let first = id(1);
    voice.speak(first, FIRST, "").expect("a voice for it");
    probe.settle();
    fake.fail(Fault::Failed("the voice was lost".into()));
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Failed(NoVoice::Failed("the voice was lost".into())))]);
    assert!(!voice.busy());
    assert_eq!(fake.outputs(), 0, "an output that failed is let go of");
}

#[test]
fn an_engine_that_says_it_is_unavailable_mid_text_is_told_as_unavailable() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let first = id(1);
    voice.speak(first, FIRST, "").expect("a voice for it");
    probe.settle();
    fake.fail(Fault::Unavailable);
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Failed(NoVoice::Unavailable))]);
}

#[test]
fn a_text_that_was_stopped_before_the_room_began_it_never_reaches_the_engine() {
    let fake = Fake::default();
    let (mut voice, probe) = voice_over(&fake);
    // The room is inside the engine's list of voices, so what is asked now waits in its queue.
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    let first = id(1);
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    voice.stop(first);
    fake.release();
    probe.settle();
    assert!(fake.said().is_empty(), "it was let go of before it began");
    assert_eq!(fake.silences(), 0, "and there was nothing to silence");
    assert!(!voice.busy());
    assert!(voice.poll().is_empty());
}

#[test]
fn a_text_that_was_replaced_before_the_room_began_it_is_never_said() {
    let fake = Fake::default();
    let (mut voice, probe) = voice_over(&fake);
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    let (first, second) = (id(1), id(2));
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    fake.release();
    probe.settle();
    assert_eq!(fake.said(), [SECOND], "only the text that was wanted");
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn a_voice_that_is_dropped_falls_silent_lets_go_of_the_engine_and_tells_nobody() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    voice.speak(id(1), FIRST, "").expect("a voice for it");
    probe.settle();
    assert_eq!(fake.outputs(), 1);
    drop(probe);
    drop(voice);
    fake.wait_until_closed(1);
    assert_eq!(fake.silences(), 1, "what was being said was silenced");
    assert_eq!(fake.outputs(), 0, "and the engine's output was let go of");
    fake.wait_until_alone();
}

#[test]
fn dropping_the_voice_does_not_wait_for_the_engine_and_nothing_is_opened_after_it() {
    let fake = Fake::default();
    let (mut voice, probe) = voice_over(&fake);
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    drop(probe);
    drop(voice);
    assert!(fake.is_listing(), "the window went on while the room was still inside the engine");
    fake.release();
    fake.wait_until_alone();
    assert_eq!(fake.opens(), 0, "a voice that was dropped opens nothing");
    assert!(fake.said().is_empty());
}

#[test]
fn an_engine_that_falls_over_ends_the_text_as_failed_and_the_voice_goes_on_with_a_new_room() {
    let fake = Fake::default();
    let (mut voice, _probe) = ready_over(&fake);
    fake.falls_over(true);
    let first = id(1);
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    assert_eq!(told_within(&mut voice), [(first, Spoke::Failed(NoVoice::Failed(String::new())))], "what the window waited for is over, and it is told that it failed");
    assert!(!voice.busy());

    fake.falls_over(false);
    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    let probe = voice.probe();
    probe.settle();
    assert_eq!(fake.said(), [FIRST, SECOND], "the first reached the engine, which fell over; the second was said by a new room");
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}
