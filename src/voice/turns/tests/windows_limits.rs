//! What a conversation can be held with on a PC, read from what the PC lists (`ready_from`) before anyone speaks: where the voice is recognized, or exactly what is missing and what the strip can do
//! about it. Russian and English are the two that matter here: English is what a stock PC has on it, Russian is not, and a language that the PC cannot take on this PC is never quietly taken by
//! another way.

use super::super::{Fix, Lack, Place, Ready, lack_of, ready_from};
use crate::speech::windows::tests::fake::{pc, recognizer, tag};
use crate::speech::windows::{Facts, Mic, Missing, Takes, Trouble};

fn with_russian() -> Facts {
    let mut facts = pc();
    facts.offline.push(recognizer("MS-1049-80-DESK", &["ru-RU", "ru"], Takes::Dictation));
    facts
}

fn lack(result: Result<Ready, Lack>) -> Lack {
    result.expect_err("something is missing")
}

#[test]
fn english_on_a_pc_with_an_english_recognizer_is_heard_on_this_pc() {
    assert_eq!(ready_from(&pc(), "en-US", true, false), Ok(Ready { place: Place::OnThisPc, language: "en-US".into() }));
    assert_eq!(ready_from(&pc(), "", true, false), Ok(Ready { place: Place::OnThisPc, language: "en-US".into() }), "no language is Windows' own");
    assert_eq!(ready_from(&pc(), "en-US", false, false), Ok(Ready { place: Place::OnThisPc, language: "en-US".into() }), "the way on this PC comes first whatever else is allowed");
}

#[test]
fn russian_on_a_pc_with_a_russian_recognizer_is_heard_on_this_pc() {
    assert_eq!(ready_from(&with_russian(), "ru-RU", true, false), Ok(Ready { place: Place::OnThisPc, language: "ru-RU".into() }));
}

#[test]
fn russian_on_a_pc_that_has_none_says_what_is_missing_and_that_online_dictation_could_hear_it() {
    let lack = lack(ready_from(&pc(), "ru-RU", true, false));
    assert_eq!(lack.fix, Fix::OwnSettings, "the way out is in Cursio's own settings: turn off staying on this PC, and say yes");
    assert!(lack.words.contains("ru-RU") && lack.words.contains("without a network"), "{}", lack.words);
    assert!(lack.words.contains("Microsoft"), "the person is told that this way sends the voice to Microsoft: {}", lack.words);
    assert!(lack.words.contains("turn off On this PC"), "and what to do: {}", lack.words);
    assert_eq!(lack, lack_of(&Missing::OnThisPc { language: tag("ru-RU"), online_could: true }));
}

#[test]
fn staying_on_this_pc_is_stricter_than_a_yes_to_hearing_online() {
    let lack = lack(ready_from(&pc(), "ru-RU", true, true));
    assert_eq!(lack.fix, Fix::OwnSettings);
}

#[test]
fn russian_by_windows_online_dictation_is_offered_only_with_the_yes() {
    let lack = lack(ready_from(&pc(), "ru-RU", false, false));
    assert_eq!(lack.fix, Fix::Consent, "the strip asks, in the words of the notice");
    assert!(lack.words.contains("Microsoft"), "{}", lack.words);
    assert_eq!(ready_from(&pc(), "ru-RU", false, true), Ok(Ready { place: Place::Microsoft, language: "ru-RU".into() }), "and with it the place says where the voice goes");
}

#[test]
fn online_dictation_that_windows_has_switched_off_is_not_used_and_the_switch_is_what_is_offered() {
    let mut facts = pc();
    facts.online.switched_on = Some(false);
    let lack = lack(ready_from(&facts, "ru-RU", false, true));
    assert_eq!(lack.fix, Fix::OnlineSwitch);
    assert_eq!(lack.words, Trouble::OnlineOff.say(), "Windows' own words already say where the switch is");
}

#[test]
fn a_microphone_that_is_missing_or_refused_is_what_the_conversation_says_first() {
    let mut facts = pc();
    facts.microphone = Mic::NoDevice;
    let lack_of_one = lack(ready_from(&facts, "en-US", true, false));
    assert_eq!(lack_of_one.fix, Fix::Sound);
    assert!(lack_of_one.words.starts_with(&Trouble::NoDevice.say()) && lack_of_one.words.contains("Connect or turn on a microphone"), "{}", lack_of_one.words);

    facts.microphone = Mic::Denied;
    let refused = lack(ready_from(&facts, "en-US", true, false));
    assert_eq!(refused.fix, Fix::Microphone);
    assert_eq!(refused.words, Trouble::Denied.say(), "Windows' own words say which switch to turn on, and are not said twice");
}

#[test]
fn a_language_that_neither_the_pc_nor_windows_online_dictation_has_is_one_to_add_to_windows() {
    let anywhere = lack(ready_from(&pc(), "ja-JP", false, true));
    assert_eq!(anywhere.fix, Fix::Languages);
    assert!(anywhere.words.contains("ja-JP") && anywhere.words.contains("Add ja-JP to Windows"), "{}", anywhere.words);
    let on_this_pc = lack(ready_from(&pc(), "ja-JP", true, false));
    assert_eq!(on_this_pc.fix, Fix::Languages);
    assert!(on_this_pc.words.contains("does not have it either"), "{}", on_this_pc.words);
}

#[test]
fn a_pc_that_does_not_say_its_own_language_leaves_the_choice_to_the_person() {
    let mut facts = pc();
    facts.system_language = None;
    let lack = lack(ready_from(&facts, "", true, false));
    assert_eq!(lack.fix, Fix::OwnSettings);
    assert!(lack.words.contains("choose one in the dictation settings") && lack.words.contains("Choose the language"), "{}", lack.words);
}

#[test]
fn every_way_that_is_missing_has_words_and_a_way_to_mend_it() {
    let language = tag("ru-RU");
    for (missing, fix) in [
        (Missing::Microphone(Trouble::Denied), Fix::Microphone),
        (Missing::Microphone(Trouble::NoDevice), Fix::Sound),
        (Missing::Microphone(Trouble::Busy), Fix::Words),
        (Missing::NoLanguage, Fix::OwnSettings),
        (Missing::OnThisPc { language: language.clone(), online_could: true }, Fix::OwnSettings),
        (Missing::OnThisPc { language: language.clone(), online_could: false }, Fix::Languages),
        (Missing::Language { language: language.clone() }, Fix::Languages),
        (Missing::OnlineOff { language: language.clone() }, Fix::OnlineSwitch),
        (Missing::Consent { language }, Fix::Consent),
    ] {
        let lack = lack_of(&missing);
        assert_eq!(lack.fix, fix, "{missing:?}");
        assert!(lack.words.starts_with(&missing.say()), "what is missing comes first: {missing:?}");
        assert!(!lack.words.trim().is_empty());
    }
}
