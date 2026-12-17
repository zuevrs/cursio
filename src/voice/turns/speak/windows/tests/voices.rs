//! What SAPI says of a voice, read as the facts that choose one: the locale numbers of a token, the voices that come of a list of tokens, and the voice that is chosen from them for English and for
//! Cyrillic. These are plain functions on text, so the same is true on every platform.

use super::super::catalog::{Token, voice_of};
use crate::voice::turns::NoVoice;
use crate::voice::turns::speak::{Choice, Voice, choose};

fn language_of(listed: &str) -> Option<String> {
    voice_of(&Token { id: "token", name: "Voice", languages: listed, default: false }).map(|voice| voice.language)
}

#[test]
fn the_locale_numbers_of_a_token_name_its_language_and_place() {
    for (listed, tag) in [
        ("409", "en-US"),
        ("809", "en-GB"),
        ("C09", "en-AU"),
        ("c09", "en-AU"),
        ("419", "ru-RU"),
        ("422", "uk-UA"),
        ("C0A", "es-ES"),
        ("407", "de-DE"),
        ("40C", "fr-FR"),
        ("804", "zh-CN"),
        ("0x419", "ru-RU"),
        (" 419 ", "ru-RU"),
        ("409;9", "en-US"),
        ("9;409", "en"),
        ("zz;419", "ru-RU"),
    ] {
        assert_eq!(language_of(listed).as_deref(), Some(tag), "{listed}");
    }
}

#[test]
fn a_place_that_is_not_in_the_table_is_its_language_alone() {
    // English of the Caribbean and Russian of Moldova: the languages are known, these places are not.
    assert_eq!(language_of("2409").as_deref(), Some("en"));
    assert_eq!(language_of("819").as_deref(), Some("ru"));
    // What Windows puts above the sixteen bits of a locale is the order of sorting, and says nothing of the language.
    assert_eq!(language_of("10409").as_deref(), Some("en-US"));
}

#[test]
fn a_token_that_names_no_language_that_is_known_is_no_voice() {
    for listed in ["", ";", "zz", "FFFF", "0", "400", "7F"] {
        assert_eq!(language_of(listed), None, "{listed:?}");
    }
}

#[test]
fn a_voice_keeps_what_its_token_said_of_it() {
    let voice = voice_of(&Token { id: "the-token-id", name: "Microsoft Irina Desktop", languages: "419", default: true }).expect("a voice");
    assert_eq!(voice.id, "the-token-id");
    assert_eq!(voice.name, "Microsoft Irina Desktop");
    assert!(voice.preferred, "it is the voice that the PC itself uses");
    assert!(!voice.skip, "no voice of Windows is made for fun");
}

fn installed() -> Vec<Voice> {
    [("TTS_EN_DAVID", "Microsoft David Desktop", "409", true), ("TTS_EN_HAZEL", "Microsoft Hazel Desktop", "809", false), ("TTS_RU_IRINA", "Microsoft Irina Desktop", "419", true), ("TTS_ODD", "An odd one", "zzz", false)]
        .into_iter()
        .filter_map(|(id, name, languages, default)| voice_of(&Token { id, name, languages, default }))
        .collect()
}

#[test]
fn a_voice_that_cannot_be_told_by_language_is_not_offered() {
    let voices = installed();
    assert_eq!(voices.len(), 3);
    assert!(voices.iter().all(|voice| voice.id != "TTS_ODD"));
}

#[test]
fn english_is_read_by_the_english_voice_and_cyrillic_by_the_russian_one() {
    let voices = installed();
    assert_eq!(choose("The build was checked first.", "", &voices), Ok(Choice::Voice { id: "TTS_EN_DAVID".into() }));
    assert_eq!(choose("Сначала проверили сборку.", "", &voices), Ok(Choice::Voice { id: "TTS_RU_IRINA".into() }));
    // The person's own place goes with their own language.
    assert_eq!(choose("The build was checked first.", "en-GB", &voices), Ok(Choice::Voice { id: "TTS_EN_HAZEL".into() }));
    // Nothing in a text of numbers says a language: the PC's own voice reads it.
    assert_eq!(choose("12 34 56", "", &voices), Ok(Choice::System));
}

#[test]
fn a_language_that_no_installed_voice_speaks_is_not_read_by_another() {
    let english: Vec<Voice> = installed().into_iter().filter(|voice| voice.language.starts_with("en")).collect();
    assert_eq!(choose("Сначала проверили сборку.", "", &english), Err(NoVoice::Language("ru".into())));
    assert_eq!(choose("The build was checked first.", "", &[]), Err(NoVoice::Unavailable));
}
