//! Which way a capture takes, and what is said when there is none: the rules of `facts`, one at a time.

use super::super::{Consent, Facts, Mic, Missing, Next, Online, Policy, Takes, Trouble, Way, decide, notice};
use super::fake::{pc, recognizer, tag};

fn local() -> Policy {
    Policy { local_only: true, consent: None }
}

fn open_to_online() -> Policy {
    Policy { local_only: false, consent: Some(Consent::to(Consent::current())) }
}

/// A PC that has Russian only as online dictation: no recognizer on it for Russian, and one for English.
fn english_only_pc() -> Facts {
    pc()
}

#[test]
fn english_is_taken_on_this_pc_where_a_desktop_recognizer_has_it_and_nothing_else_is_asked() {
    for policy in [local(), Policy { local_only: false, consent: None }, open_to_online()] {
        let way = decide(&pc(), Some(&tag("en-US")), &policy).expect("a way");
        assert_eq!(way, Way::OnThisPc { recognizer: "MS-1033-80-DESK".into(), name: "Recognizer MS-1033-80-DESK".into(), language: tag("en-US") });
        assert!(!way.leaves_this_pc());
    }
}

#[test]
fn russian_where_this_pc_has_no_recognizer_for_it_is_the_exact_missing_capability_when_the_person_stays_on_this_pc() {
    let missing = decide(&english_only_pc(), Some(&tag("ru-RU")), &local()).expect_err("no way");
    assert_eq!(missing, Missing::OnThisPc { language: tag("ru-RU"), online_could: true });
    assert_eq!(missing.next(), Next::IntegrateLocalEngine(tag("ru-RU")), "what is routed is a local engine, and nothing is downloaded");
    let said = missing.say();
    assert!(said.contains("ru-RU") && said.contains("without a network") && said.contains("sends your voice to Microsoft"), "{said}");
}

#[test]
fn a_language_that_neither_this_pc_nor_online_dictation_has_is_told_so() {
    let mut facts = pc();
    facts.online.languages.retain(|language| language.language() != "ru");
    for policy in [local(), open_to_online()] {
        let missing = decide(&facts, Some(&tag("ru-RU")), &policy).expect_err("no way");
        match policy.local_only {
            true => assert_eq!(missing, Missing::OnThisPc { language: tag("ru-RU"), online_could: false }),
            false => assert_eq!(missing, Missing::Language { language: tag("ru-RU") }),
        }
        assert_eq!(missing.next(), Next::IntegrateLocalEngine(tag("ru-RU")));
        assert!(missing.say().contains("ru-RU"));
    }
}

#[test]
fn online_dictation_is_a_way_only_with_an_informed_yes_and_never_without_one() {
    let facts = english_only_pc();
    let ask = Policy { local_only: false, consent: None };
    let missing = decide(&facts, Some(&tag("ru-RU")), &ask).expect_err("no yes yet");
    assert_eq!(missing, Missing::Consent { language: tag("ru-RU") });
    assert_eq!(missing.next(), Next::AskConsent);
    // A yes to older words than the ones that are shown now is not one.
    let stale = Policy { local_only: false, consent: Some(Consent::to(Consent::current() + 1)) };
    assert_eq!(decide(&facts, Some(&tag("ru-RU")), &stale), Err(Missing::Consent { language: tag("ru-RU") }));
    let way = decide(&facts, Some(&tag("ru-RU")), &open_to_online()).expect("a way with the yes");
    assert_eq!(way, Way::Online { language: tag("ru-RU") });
    assert!(way.leaves_this_pc());
}

#[test]
fn a_yes_does_not_move_a_person_who_stays_on_this_pc() {
    let policy = Policy { local_only: true, consent: Some(Consent::to(Consent::current())) };
    assert!(matches!(decide(&english_only_pc(), Some(&tag("ru-RU")), &policy), Err(Missing::OnThisPc { .. })), "the setting to stay on this PC is stricter than a yes");
}

#[test]
fn this_pc_is_taken_before_online_dictation_even_with_a_yes() {
    let way = decide(&pc(), Some(&tag("en-US")), &open_to_online()).expect("a way");
    assert!(!way.leaves_this_pc(), "the voice stays where it can");
}

#[test]
fn the_default_policy_is_the_strict_one() {
    let policy = Policy::default();
    assert!(policy.local_only);
    assert_eq!(policy.consent, None);
}

#[test]
fn a_recognizer_that_only_follows_phrases_is_never_taken_for_dictation() {
    let mut facts = pc();
    facts.offline.push(recognizer("MS-1049-TELE", &["ru-RU", "ru"], Takes::Commands));
    let missing = decide(&facts, Some(&tag("ru-RU")), &local()).expect_err("commands are not dictation");
    assert_eq!(missing, Missing::OnThisPc { language: tag("ru-RU"), online_could: true });
    assert!(facts.dictation_for(&tag("ru-RU")).is_none());
    facts.offline.push(recognizer("MS-1049-80-DESK", &["ru-RU", "ru"], Takes::Dictation));
    assert!(matches!(decide(&facts, Some(&tag("ru-RU")), &local()), Ok(Way::OnThisPc { recognizer, .. }) if recognizer == "MS-1049-80-DESK"), "and a recognizer of dictation for it is taken once there is one");
}

#[test]
fn the_nearest_recognizer_is_taken_and_a_language_of_another_country_is_not_refused() {
    let mut facts = pc();
    facts.offline.insert(0, recognizer("MS-2057-80-DESK", &["en-GB", "en"], Takes::Dictation));
    let exact = decide(&facts, Some(&tag("en-US")), &local()).expect("a way");
    assert!(matches!(exact, Way::OnThisPc { recognizer, .. } if recognizer == "MS-1033-80-DESK"), "the recognizer of the same country is nearer than the first one listed");
    facts.offline.retain(|recognizer| recognizer.id != "MS-1033-80-DESK");
    let other = decide(&facts, Some(&tag("en-US")), &local()).expect("a way");
    assert!(matches!(other, Way::OnThisPc { recognizer, .. } if recognizer == "MS-2057-80-DESK"), "English of another country still hears English");
}

#[test]
fn online_dictation_that_windows_has_switched_off_is_told_as_that() {
    let mut facts = pc();
    facts.online.switched_on = Some(false);
    let missing = decide(&facts, Some(&tag("ru-RU")), &open_to_online()).expect_err("it is off");
    assert_eq!(missing, Missing::OnlineOff { language: tag("ru-RU") });
    assert_eq!(missing.next(), Next::TurnOnOnlineRecognition);
    // A switch that could not be read is no claim: the recognizer says when it is opened.
    facts.online.switched_on = None;
    assert!(decide(&facts, Some(&tag("ru-RU")), &open_to_online()).is_ok());
}

#[test]
fn the_microphone_comes_first_and_says_what_to_do() {
    let mut facts = pc();
    facts.microphone = Mic::Denied;
    let denied = decide(&facts, Some(&tag("en-US")), &local()).expect_err("refused");
    assert_eq!(denied, Missing::Microphone(Trouble::Denied));
    assert_eq!(denied.next(), Next::AllowMicrophone);
    facts.microphone = Mic::NoDevice;
    let none = decide(&facts, Some(&tag("en-US")), &local()).expect_err("none");
    assert_eq!(none.next(), Next::ConnectMicrophone);
    facts.microphone = Mic::Unknown;
    assert!(decide(&facts, Some(&tag("en-US")), &local()).is_ok(), "what could not be read is no claim");
}

#[test]
fn no_language_asked_is_the_language_that_windows_is_set_to() {
    let mut facts = pc();
    let way = decide(&facts, None, &local()).expect("a way");
    assert!(matches!(way, Way::OnThisPc { language, .. } if language == tag("en-US")));
    facts.system_language = None;
    let missing = decide(&facts, None, &local()).expect_err("no language");
    assert_eq!(missing, Missing::NoLanguage);
    assert_eq!(missing.next(), Next::ChooseLanguage);
}

#[test]
fn a_pc_that_lists_nothing_has_no_way_and_the_online_facts_default_to_no_claim() {
    let nothing = Facts { system_language: Some(tag("en-US")), ..Facts::default() };
    assert_eq!(nothing.online, Online::default());
    assert_eq!(decide(&nothing, None, &local()), Err(Missing::OnThisPc { language: tag("en-US"), online_could: false }));
}

#[test]
fn the_notice_that_a_yes_stands_for_says_where_the_voice_goes() {
    let words = notice();
    assert!(words.contains("Microsoft") && words.contains("online"), "{words}");
    assert!(Consent::to(Consent::current()).counts());
    assert!(!Consent::to(0).counts());
}
