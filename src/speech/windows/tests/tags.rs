//! Languages, and what the codes of Windows say.

use super::super::{Slow, Tag, Trouble};

#[test]
fn a_tag_reads_the_ways_that_a_language_is_written() {
    for (text, name) in [
        ("ru-RU", "ru-RU"),
        ("ru_RU", "ru-RU"),
        ("RU-ru", "ru-RU"),
        ("ru", "ru"),
        ("en-US-u-ca-gregory", "en-US"),
        ("ru_RU.UTF-8", "ru-RU"),
        ("de-DE@euro", "de-DE"),
        ("zh-Hans-CN", "zh-CN"),
        ("  en-GB ", "en-GB"),
        ("es-419", "es-419"),
    ] {
        assert_eq!(Tag::parse(text).map(|tag| tag.to_string()).as_deref(), Some(name), "{text}");
    }
    for text in ["", "auto", "x", "1234", "-", "   "] {
        assert_eq!(Tag::parse(text), None, "{text:?} names no language: the system's own is meant");
    }
    assert_eq!(Tag::parse("en-US").unwrap().region(), Some("US"));
    assert_eq!(Tag::parse("ru").unwrap().region(), None);
}

#[test]
fn a_recognizer_is_as_near_as_its_language_and_region_are() {
    let (ru_ru, ru, en_us, en_gb) = (Tag::parse("ru-RU").unwrap(), Tag::parse("ru").unwrap(), Tag::parse("en-US").unwrap(), Tag::parse("en-GB").unwrap());
    assert_eq!(ru_ru.closeness(&ru_ru), 2);
    assert_eq!(ru_ru.closeness(&ru), 1, "a recognizer for Russian takes Russian of a country");
    assert_eq!(en_us.closeness(&en_gb), 1);
    assert_eq!(en_us.closeness(&ru_ru), 0, "another language is never near");
    assert_eq!(ru.closeness(&ru), 2);
}

#[test]
fn sapi_names_the_language_of_a_recognizer_by_locale_numbers() {
    assert_eq!(Tag::from_lcid(0x0409), Tag::parse("en-US"));
    assert_eq!(Tag::from_lcid(0x0419), Tag::parse("ru-RU"));
    assert_eq!(Tag::from_lcid(0x19), Tag::parse("ru"), "a number of a language only names no region");
    assert_eq!(Tag::from_lcid(0x0c0c), Tag::parse("fr"), "a locale that is not listed is its language");
    assert_eq!(Tag::from_lcid(0x03ff), None, "a number that is not known names nothing");
    assert_eq!(Tag::from_sapi("409;9"), vec![Tag::parse("en-US").unwrap(), Tag::parse("en").unwrap()]);
    assert_eq!(Tag::from_sapi("419;19"), vec![Tag::parse("ru-RU").unwrap(), Tag::parse("ru").unwrap()]);
    assert_eq!(Tag::from_sapi("0x409;zz;409"), vec![Tag::parse("en-US").unwrap()], "a number that is not one is left out, and none is named twice");
    assert!(Tag::from_sapi("").is_empty());
}

#[test]
fn the_codes_that_windows_documents_for_speech_and_audio_are_worded_as_what_they_are() {
    let code = |value: u32| value as i32;
    assert_eq!(Trouble::from_code(code(0x8007_0005), "ru-RU"), Trouble::Denied);
    assert_eq!(Trouble::from_code(code(0x8007_0490), "ru-RU"), Trouble::NoDevice);
    assert_eq!(Trouble::from_code(code(0x8004_5509), "ru-RU"), Trouble::OnlineOff, "the privacy statement was not accepted");
    assert_eq!(Trouble::from_code(code(0x8004_503A), "ru-RU"), Trouble::NoLanguage("ru-RU".into()));
    assert_eq!(Trouble::from_code(code(0x8889_0004), "ru-RU"), Trouble::DeviceLost);
    assert_eq!(Trouble::from_code(code(0x8889_000A), "ru-RU"), Trouble::Busy);
    assert_eq!(Trouble::from_code(code(0x8889_000E), "ru-RU"), Trouble::Busy);
    let unknown = Trouble::from_code(code(0x8000_4005), "ru-RU");
    assert_eq!(unknown, Trouble::Engine(code(0x8000_4005)));
    assert!(unknown.say().contains("0x80004005"), "a code that has no words of its own is shown as it is, and is not worded as something else: {}", unknown.say());
}

#[test]
fn the_status_of_an_online_recognition_is_a_failure_only_where_it_is_one() {
    for status in [0, 5, 7, 8] {
        assert_eq!(Trouble::from_status(status, "en-US"), None, "status {status}: success, a stop by the person, or the quiet of a talk with no words");
    }
    assert_eq!(Trouble::from_status(1, "en-US"), Some(Trouble::NoLanguage("en-US".into())));
    assert_eq!(Trouble::from_status(4, "en-US"), Some(Trouble::Poor));
    assert_eq!(Trouble::from_status(9, "en-US"), Some(Trouble::Network));
    assert_eq!(Trouble::from_status(10, "en-US"), Some(Trouble::Unavailable));
    assert_eq!(Trouble::from_status(3, "en-US"), Some(Trouble::Engine(3)));
}

#[test]
fn every_trouble_has_words_of_its_own_that_say_what_to_do() {
    let all = [
        Trouble::Denied,
        Trouble::NoDevice,
        Trouble::DeviceLost,
        Trouble::Busy,
        Trouble::Unavailable,
        Trouble::NoLanguage("ru-RU".into()),
        Trouble::OnlineOff,
        Trouble::Network,
        Trouble::NoDictation("Recognizer".into()),
        Trouble::Poor,
        Trouble::Slow(Slow::Start),
        Trouble::Slow(Slow::Finish),
        Trouble::Slow(Slow::Whole),
        Trouble::Engine(-1),
        Trouble::Start("no thread".into()),
    ];
    let words: Vec<String> = all.iter().map(Trouble::say).collect();
    for (at, said) in words.iter().enumerate() {
        assert!(!said.trim().is_empty());
        assert!(!words[..at].contains(said), "two troubles say the same: {said}");
    }
    assert!(Trouble::Denied.say().contains("Privacy"), "a refusal says where it is undone");
    assert!(Trouble::NoLanguage("ru-RU".into()).say().contains("ru-RU"));
    assert!(Trouble::Start("no thread".into()).say().contains("no thread"));
}
