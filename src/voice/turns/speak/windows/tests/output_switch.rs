//! The Windows voice when the output that the PC plays to changes under it: a headset is plugged in, the headphones are pulled out, a screen with speakers is turned off. A voice of SAPI goes on playing to the
//! output that it was made for, so before each text, and on every beat while one is being said, the room asks the output whether the PC still plays where it was made to (`Output::moved`). What is tried here, on
//! the stand-in that makes no sound and whose place the test moves (`fake::Fake`), is what the adapter does with the answer: what was being said is silenced and told as cut, the old output is let go of, the next
//! text is said through a new one with the voice and the pace that the person chose, a text that was let go of is never said, and a PC that has no output for a while says so and is used again when it has one.
//!
//! What this cannot say is what SAPI and Windows do when a real output is plugged in or pulled out: that is for the run on a real PC, and the report of the work says so.

use super::super::WindowsVoice;
use super::super::engine::{Endpoint, Fault};
use super::fake::{Call, Fake};
use super::{Probe, ready_over};
use crate::voice::turns::speak::{Pace, Prefs, preferences, set_preferences};
use crate::voice::turns::{Call as Series, NoVoice, Speaker, SpeechId, Spoke};

const FIRST: &str = "The build was checked first.";
const SECOND: &str = "The tests were run again.";
const THIRD: &str = "Nothing else changed.";

fn id(n: u32) -> SpeechId {
    SpeechId::in_reading(Series::next(), n)
}

/// What the person chose, for as long as the test holds it. It is read on this thread, where it was set, and put back as it was when the test is over, a panic of the test included.
struct Chosen(Prefs);

impl Chosen {
    fn set(prefs: Prefs) -> Chosen {
        let before = preferences();
        set_preferences(prefs);
        Chosen(before)
    }
}

impl Drop for Chosen {
    fn drop(&mut self) {
        set_preferences(self.0.clone());
    }
}

/// A voice over `fake` that is saying `FIRST` through the output that was made for it, and the number that the window gave that text.
fn begun(fake: &Fake) -> (WindowsVoice, Probe, SpeechId) {
    let (mut voice, probe) = ready_over(fake);
    let first = id(1);
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), [FIRST]);
    (voice, probe, first)
}

/// What the engine was asked, in order and in short.
fn asked(fake: &Fake) -> Vec<String> {
    fake.calls()
        .into_iter()
        .map(|call| match call {
            Call::Voices => "list".to_string(),
            Call::Open => "open".to_string(),
            Call::Say { output, .. } => format!("say through {output}"),
            Call::Silence => "silence".to_string(),
            Call::Closed => "close".to_string(),
        })
        .collect()
}

#[test]
fn a_text_that_is_being_said_when_the_pc_changes_its_output_is_silenced_and_told_as_cut() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    assert!(voice.audible());

    // A headset is plugged in and Windows plays to it: the output that the text is being said through was made for the speakers.
    fake.plays_to("the headset");
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Cut)], "it did not end by itself and the person did not stop it: it was cut, as the Mac's voice tells a text that the system stopped");
    assert_eq!(asked(&fake), ["list", "open", "say through 1", "silence", "close"], "the old output was silenced, and then let go of");
    assert_eq!(fake.outputs(), 0);
    assert!(!voice.busy());
    assert!(!voice.audible(), "nothing is heard of it any more");
    assert_eq!(fake.said(), [FIRST], "and it is not said again in its place");
    let threads = fake.threads();
    assert_eq!(threads.len(), 1, "the engine was only ever called on the room's thread, the end of the old output included");
    assert_ne!(threads[0], std::thread::current().id());
}

#[test]
fn the_next_text_is_said_through_a_new_output_with_the_voice_and_the_pace_that_the_person_chose() {
    let _chosen = Chosen::set(Prefs { voice: "en-gb-hazel".into(), pace: Pace::Fast, anywhere: false });
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    fake.plays_to("the headset");
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Cut)]);

    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(asked(&fake), ["list", "open", "say through 1", "silence", "close", "open", "say through 2"]);
    let hazel = Some("en-gb-hazel".to_string());
    assert_eq!(fake.voices_said_with(), [hazel.clone(), hazel], "the voice that was chosen on both outputs, and not the one that a new output starts with");
    assert_eq!(fake.paces_of(1), [Pace::Fast]);
    assert_eq!(fake.paces_of(2), [Pace::Fast], "the new output reads at the pace that was chosen, and not at the PC's own");
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn an_output_that_the_pc_left_while_nothing_was_said_is_replaced_before_the_next_text_and_silences_nothing() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Finished)]);

    fake.plays_to("the headset");
    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(asked(&fake), ["list", "open", "say through 1", "close", "open", "say through 2"], "nothing was being said, so nothing was silenced");
    assert_eq!(fake.outputs(), 1);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn a_reading_that_begins_over_an_output_that_the_pc_left_gets_the_new_one_before_its_first_text() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    fake.plays_to("the headset");
    voice.prepare();
    probe.settle();
    assert_eq!(asked(&fake), ["list", "open", "list", "close", "open"], "the output is made again where the first text is not waiting for it");
    assert_eq!(fake.outputs(), 1);

    let first = id(1);
    assert_eq!(voice.speak(first, FIRST, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said_through(), [2]);
    assert_eq!(fake.opens(), 2, "and none is made for the text");
}

#[test]
fn an_output_that_is_gone_cuts_what_was_being_said_and_the_next_reply_waits_for_one_to_come_back() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    // The only output of the PC is turned off.
    fake.loses_the_output();
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Cut)]);
    assert_eq!(fake.silences(), 1);
    assert_eq!(fake.outputs(), 0);

    // There is nowhere to say the next reply: it is told as not said, which is what the window shows, and nothing is sent to the engine.
    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Failed(NoVoice::Unavailable))]);
    assert_eq!(fake.said(), [FIRST]);
    assert!(!voice.busy());

    // Headphones are plugged in: the reply after that is said, with nothing restarted.
    fake.gets_an_output("the headphones");
    let third = id(3);
    assert_eq!(voice.speak(third, THIRD, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), [FIRST, THIRD]);
    assert_eq!(fake.said_through(), [1, 2]);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(third, Spoke::Finished)]);
    assert_eq!(fake.outputs(), 1);
}

#[test]
fn an_output_that_cannot_be_made_for_the_moment_costs_one_text_and_is_tried_again_for_the_next() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    fake.plays_to("the headset");
    fake.cannot_open(Fault::Failed("the device is busy".into()));
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Cut)]);

    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Failed(NoVoice::Failed("the device is busy".into())))]);
    assert_eq!(fake.opens(), 2);

    fake.opens_again();
    let third = id(3);
    assert_eq!(voice.speak(third, THIRD, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.opens(), 3, "it was tried again for the next reply");
    assert_eq!(fake.said(), [FIRST, THIRD]);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(third, Spoke::Finished)]);
}

#[test]
fn a_text_that_the_person_stopped_is_not_told_or_said_again_when_the_output_changes_after_it() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    voice.stop(first);
    fake.plays_to("the headset");
    probe.settle();
    assert!(voice.poll().is_empty(), "a text that was stopped is told as nothing, and not as cut");
    assert!(!voice.busy());
    assert!(!voice.audible());
    assert_eq!(fake.silences(), 1, "it was silenced once, when the person stopped it");
    assert_eq!(fake.said(), [FIRST]);

    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), [FIRST, SECOND], "the next text is said once, and the one that was stopped is not said again");
    assert_eq!(fake.said_through(), [1, 2]);
    assert_eq!(fake.silences(), 1);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn a_text_that_takes_the_place_of_one_that_is_stale_is_said_once_through_the_new_output() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    fake.plays_to("the headset");
    let second = id(2);
    // The room may look at the output before it is given this text or after, and the outcome is the same.
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), [FIRST, SECOND]);
    assert_eq!(fake.said_through(), [1, 2], "the text that took its place was not said through the output that the PC had left");
    assert_eq!(fake.silences(), 1, "the old output was silenced once");
    assert_eq!(fake.outputs(), 1);
    assert_eq!(fake.opens(), 2);
    fake.finish();
    probe.settle();
    let told = voice.poll();
    assert!(told.contains(&(second, Spoke::Finished)), "{told:?}");
    assert!(told.iter().all(|(of, how)| (*of == second && *how == Spoke::Finished) || (*of == first && *how == Spoke::Cut)), "the first is told as cut, if at all, and the second by its own end: {told:?}");
}

#[test]
fn a_text_that_was_let_go_of_while_the_new_output_was_being_made_is_not_said() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Finished)]);

    fake.plays_to("the headset");
    fake.hold_the_open();
    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    fake.wait_until_opening();
    // The text is let go of while the output is made: the person stopped it, or a reply took its place.
    voice.stop(second);
    fake.release();
    probe.settle();
    assert_eq!(fake.said(), [FIRST], "it is not said through the output that was made for it");
    assert_eq!(fake.silences(), 0, "and there is nothing to silence");
    assert_eq!(fake.outputs(), 1, "the output that was made is kept for the next text");
    assert!(voice.poll().is_empty());
    assert!(!voice.busy());
    assert!(!voice.audible());

    let third = id(3);
    assert_eq!(voice.speak(third, THIRD, ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), [FIRST, THIRD]);
    assert_eq!(fake.said_through(), [1, 2]);
    assert_eq!(fake.opens(), 2, "the next text is said through the output that was already made");
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(third, Spoke::Finished)]);
}

#[test]
fn what_the_old_output_says_late_is_nobodys_and_the_next_text_is_told_by_its_own_end() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    let old = fake.live().expect("the text is being said");
    fake.plays_to("the headset");
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Cut)]);

    let second = id(2);
    assert_eq!(voice.speak(second, SECOND, ""), Ok(()));
    probe.settle();
    // The engine tells, late, that the first text ended: it is not the text that is being said.
    fake.tell_late(old);
    probe.settle();
    assert!(voice.poll().is_empty());
    assert!(voice.busy(), "the second text is still being said");
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn a_text_that_ended_as_the_pc_changed_its_output_is_told_as_it_ended() {
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    // The engine has told that the text ended and the PC plays to another output, before the room asked: what ended is not cut.
    fake.finish();
    fake.plays_to("the headset");
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Finished)]);
    assert_eq!(fake.silences(), 0);
    assert!(!voice.busy());
}

#[test]
fn an_output_that_windows_cannot_ask_about_is_never_taken_for_one_that_moved() {
    // Windows could not say where the PC played to when the output was made, and says it now.
    let fake = Fake::default();
    fake.cannot_tell_where_it_plays();
    let (mut voice, probe, first) = begun(&fake);
    fake.plays_to("the headset");
    probe.settle();
    assert!(voice.poll().is_empty());
    assert!(voice.audible(), "what is being said goes on");
    assert_eq!(fake.silences(), 0);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Finished)]);

    // Windows could say where the PC played to when the output was made, and cannot now.
    let fake = Fake::default();
    let (mut voice, probe, first) = begun(&fake);
    fake.cannot_tell_where_it_plays();
    probe.settle();
    assert!(voice.poll().is_empty());
    assert!(voice.audible(), "what is being said goes on");
    assert_eq!(fake.silences(), 0);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Finished)]);
    assert_eq!(fake.opens(), 1);
}

#[test]
fn an_output_has_moved_when_windows_names_another_one_or_none_and_has_not_when_it_cannot_say() {
    let at = |name: &str| Endpoint::At(name.to_string());
    let rows = [
        (at("speakers"), at("speakers"), false, "the same output"),
        (at("speakers"), at("headset"), true, "another output"),
        (at("speakers"), Endpoint::Nowhere, true, "the output went away"),
        (Endpoint::Nowhere, at("speakers"), true, "an output came where there was none"),
        (Endpoint::Nowhere, Endpoint::Nowhere, false, "there was none, and there is none"),
        (at("speakers"), Endpoint::Unknown, false, "Windows cannot say now"),
        (Endpoint::Unknown, at("speakers"), false, "Windows could not say then"),
        (Endpoint::Nowhere, Endpoint::Unknown, false, "there was none, and Windows cannot say now"),
        (Endpoint::Unknown, Endpoint::Nowhere, false, "Windows could not say then, and there is none"),
        (Endpoint::Unknown, Endpoint::Unknown, false, "Windows could not say either time"),
    ];
    for (was, now, moved, why) in rows {
        assert_eq!(was.moved_to(&now), moved, "{why}: {was:?} then, {now:?} now");
    }
}

#[test]
fn moving_during_open_discards_deferred_text_and_a_late_stop_cannot_cut_the_next_reader() {
    for prepare in [true, false] {
        switch_during_open(prepare);
    }
}

fn switch_during_open(prepare: bool) {
    let fake = Fake::default();
    let (mut voice, probe) = super::voice_over(&fake);
    let peer = Fake::default();
    let (mut other, other_probe) = ready_over(&peer);
    let pending = id(1);
    let next = id(1);
    other.speak(pending, "Independent passage", "en").unwrap();
    other_probe.settle();

    fake.hold_the_open();
    if prepare { voice.prepare(); }
    voice.speak(pending, "Waiting for output", "en").unwrap();
    fake.wait_until_opening();
    fake.plays_to("USB monitor");
    fake.release();
    probe.settle();
    assert!(fake.said().is_empty());
    assert_eq!(fake.outputs(), 0);
    assert_eq!(voice.poll(), [(pending, Spoke::Cut)]);
    assert!(!voice.busy() && !voice.audible());

    voice.speak(next, "Revised result", "en").unwrap();
    voice.stop(pending);
    probe.settle();
    assert!(voice.audible() && other.audible());
    assert_eq!(fake.said_through(), [2]);
    fake.finish();
    peer.finish();
    probe.settle();
    other_probe.settle();
    assert_eq!(voice.poll(), [(next, Spoke::Finished)]);
    assert_eq!(other.poll(), [(pending, Spoke::Finished)]);
}
