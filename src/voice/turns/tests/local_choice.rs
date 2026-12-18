//! What a call says to a person who chose the recognizer on this computer (`voice.recognizer`, `local`): it does not hear calls yet, the system is not read for them, and what they chose is never
//! quietly taken by the system's recognizer or by a network. What a PC does for a person who did not choose it is `windows_limits`, and what its microphone then does is `windows_seam`.

use super::super::{Fix, Place, Ready, local_reading, ready_from};
use crate::speech::windows::tests::fake::pc;

#[test]
fn a_person_who_chose_the_recognizer_on_this_computer_is_told_that_it_does_not_hear_calls_yet() {
    let reading = local_reading();
    for (language, on_device, online) in [("", true, false), ("en-US", true, false), ("en-US", false, true), ("ru-RU", false, true), ("ru-RU", true, true)] {
        let lack = reading(language, on_device, online).expect_err("nothing else hears the call in its place");
        assert_eq!(lack.fix, Fix::OwnSettings, "the way out is the choice, in Cursio's own settings: {language:?}, {on_device}, {online}");
        assert!(lack.words.contains("this computer") && lack.words.contains("Settings, Dictation"), "{}", lack.words);
    }
}

#[test]
fn what_the_pc_could_do_for_anyone_else_is_not_put_in_its_place() {
    // The same PC, for a person who did not choose the recognizer on this computer, hears English on this PC and Russian online once they say yes.
    assert_eq!(ready_from(&pc(), "en-US", true, false), Ok(Ready { place: Place::OnThisPc, language: "en-US".into() }));
    assert_eq!(ready_from(&pc(), "ru-RU", false, true), Ok(Ready { place: Place::Microsoft, language: "ru-RU".into() }));
    // For the one who did, it is neither, with the yes or without it.
    let reading = local_reading();
    assert!(reading("en-US", true, false).is_err(), "the recognizer of the PC does not take its place");
    assert!(reading("ru-RU", false, true).is_err(), "and neither does online dictation, even with the yes");
}

#[test]
fn the_words_never_ask_for_a_yes_to_the_network_or_name_a_way_that_sends_the_voice() {
    let lack = local_reading()("ru-RU", false, true).expect_err("not heard");
    assert!(!lack.words.contains("Microsoft") && !lack.words.contains("online"), "{}", lack.words);
    assert_ne!(lack.fix, Fix::Consent, "no button of the strip gives the yes");
}
