//! Choosing local recognition no longer blocks system fallback. Online consent still applies.
use super::super::{Place, Ready, chosen_lack, local_reading, ready_from};
use crate::config::VoiceRecognizer;
use crate::speech::windows::tests::fake::pc;

#[test]
fn the_recognizer_choice_alone_is_no_refusal() {
    assert_eq!(chosen_lack(VoiceRecognizer::Local), None);
    assert_eq!(chosen_lack(VoiceRecognizer::System), None);
}

#[test]
fn fallback_uses_the_systems_language_and_consent_checks() {
    let reading = local_reading();
    assert_eq!(reading("en-US", true, false), Ok(Ready { place: Place::OnThisPc, language: "en-US".into() }));
    assert!(reading("ru-RU", false, false).is_err());
    assert_eq!(reading("ru-RU", false, true), ready_from(&pc(), "ru-RU", false, true));
}
