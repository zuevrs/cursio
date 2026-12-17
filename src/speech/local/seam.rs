//! Where the recognizer on this computer meets what a PC decides for speech (`speech::windows::decide`): the one place that says what it adds to the facts of the PC, and what happens to a
//! person who chose it.
//!
//! The rule is the one of `ready`: a person who chose the recognizer on this computer gets it, or the reason that it is not there, and never the system's own recognizer and never the online dictation
//! of Windows in its place. A person who did not choose it is decided for exactly as before: the facts of the PC are passed to `decide` as they are, and nothing of this recognizer is in them.
//!
//! Whoever wires the PC's microphone (`WindowsMic`) asks `decide_with` for the way, opens `LocalEar` when `is_ours` says the way is this recognizer, and its own recognizer otherwise.

use super::ready::{Need, Readiness};
use crate::speech::windows::{self, Facts, Missing, Offline, Policy, Tag, Takes, Way};

/// The id that this recognizer has among the recognizers of the PC: what `Way::OnThisPc` carries when it is the one that was decided.
pub const ID: &str = "cursio-local-engine";

/// What this recognizer is among the recognizers of a PC, where it is ready: one that takes free speech in the languages of the model, and none where it is not.
pub fn entry(readiness: &Readiness) -> Option<Offline> {
    readiness.is_ready().then(|| {
        let model = super::pins::MODEL;
        Offline { id: ID.to_string(), name: model.name.to_string(), languages: model.languages.iter().filter_map(|code| Tag::parse(code)).collect(), takes: Takes::Dictation }
    })
}

/// Whether the way that was decided is this recognizer.
pub fn is_ours(way: &Way) -> bool {
    matches!(way, Way::OnThisPc { recognizer, .. } if recognizer == ID)
}

/// Why there is no way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// The recognizer on this computer was chosen and is not ready: what stands in its way.
    Local(Need),
    /// The PC's own decision (the person did not choose this recognizer): what is missing.
    Windows(Missing),
}

/// The way that follows from the facts of the PC and the person's choice. `wants_local` is `voice.recognizer = "local"`; `local` is what `ready::readiness` says.
pub fn decide_with(facts: &Facts, local: &Readiness, wants_local: bool, want: Option<&Tag>, policy: &Policy) -> Result<Way, Blocked> {
    if !wants_local {
        return windows::decide(facts, want, policy).map_err(Blocked::Windows);
    }
    let Some(ours) = entry(local) else {
        return Err(Blocked::Local(match local {
            Readiness::Needs(need) => need.clone(),
            // Chosen, and nothing in the way, and still no entry: not reachable (`entry` says none only where `Ready` is not), and told as the plainest thing.
            Readiness::Hidden(held) => Need::NotOffered(*held),
            Readiness::Ready => Need::LanguageNotTaken,
        }));
    };
    // Only this recognizer, on this PC only, whatever else the PC has and whatever has been allowed: the choice is not undone for another way.
    let alone = Facts { offline: vec![ours], ..facts.clone() };
    windows::decide(&alone, want, &Policy { local_only: true, ..*policy }).map_err(Blocked::Windows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::catalogue::Held;
    use crate::speech::windows::{Consent, Mic, Online};

    fn tag(text: &str) -> Tag {
        Tag::parse(text).expect("a tag")
    }

    /// A PC whose own recognizers are for English only, with the online dictation listing Russian and switched on.
    fn pc() -> Facts {
        Facts {
            offline: vec![Offline { id: "sapi-en".into(), name: "Windows English".into(), languages: vec![tag("en-US")], takes: Takes::Dictation }],
            online: Online { languages: vec![tag("ru-RU"), tag("en-US")], switched_on: Some(true) },
            microphone: Mic::Ready,
            system_language: Some(tag("en-US")),
        }
    }

    fn allowed() -> Policy {
        Policy { local_only: false, consent: Some(Consent::to(Consent::current())) }
    }

    #[test]
    fn a_person_who_did_not_choose_it_is_decided_for_exactly_as_before() {
        for facts in [pc(), Facts { microphone: Mic::Denied, ..pc() }, Facts { offline: Vec::new(), ..pc() }, Facts::default()] {
            for want in [Some(tag("ru-RU")), Some(tag("en-US")), None] {
                for policy in [Policy::default(), allowed()] {
                    let before = windows::decide(&facts, want.as_ref(), &policy).map_err(Blocked::Windows);
                    // Whatever the engine says of itself, it is not in the facts unless it was chosen.
                    for local in [Readiness::Ready, Readiness::Hidden(Held::NotStaged), Readiness::Needs(Need::ProgramMissing)] {
                        assert_eq!(decide_with(&facts, &local, false, want.as_ref(), &policy), before, "{local:?} {want:?} {policy:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_ready_recognizer_that_was_chosen_is_the_way_and_the_voice_stays_on_the_pc() {
        let way = decide_with(&pc(), &Readiness::Ready, true, Some(&tag("ru-RU")), &Policy::default()).expect("a way");
        assert!(is_ours(&way), "{way:?}");
        assert!(!way.leaves_this_pc());
        // Even where the PC has a recognizer of its own for the language, and the online dictation is allowed: what was chosen is what is used.
        let both = Facts { offline: vec![Offline { id: "sapi-ru".into(), name: "Windows Russian".into(), languages: vec![tag("ru-RU")], takes: Takes::Dictation }], ..pc() };
        let way = decide_with(&both, &Readiness::Ready, true, Some(&tag("ru-RU")), &allowed()).expect("a way");
        assert!(is_ours(&way), "{way:?}");
    }

    #[test]
    fn a_chosen_recognizer_that_is_not_ready_is_never_replaced_by_the_system_or_the_network() {
        let reasons = [Need::ProgramMissing, Need::Damaged, Need::Download { bytes: 10, have: 0, free: None }, Need::LanguageNotTaken, Need::NotOffered(Held::NotStaged)];
        for need in reasons {
            // The PC could dictate Russian online, and the person said yes to that: none of it is used.
            let said = decide_with(&pc(), &Readiness::Needs(need.clone()), true, Some(&tag("ru-RU")), &allowed());
            assert_eq!(said, Err(Blocked::Local(need.clone())), "{need:?}");
            let english = decide_with(&pc(), &Readiness::Needs(need.clone()), true, Some(&tag("en-US")), &allowed());
            assert_eq!(english, Err(Blocked::Local(need)), "the PC's English recognizer is not used for it either");
        }
        assert!(matches!(decide_with(&pc(), &Readiness::Hidden(Held::SystemHasIt), true, Some(&tag("ru-RU")), &allowed()), Err(Blocked::Local(_))));
    }

    #[test]
    fn a_microphone_that_is_not_there_is_still_told_by_the_pcs_own_words() {
        let facts = Facts { microphone: Mic::NoDevice, ..pc() };
        let said = decide_with(&facts, &Readiness::Ready, true, Some(&tag("ru-RU")), &Policy::default());
        assert!(matches!(said, Err(Blocked::Windows(Missing::Microphone(_)))), "{said:?}");
    }

    #[test]
    fn the_entry_is_there_only_where_it_is_ready_and_takes_the_languages_of_the_model() {
        assert_eq!(entry(&Readiness::Needs(Need::Verify)), None);
        assert_eq!(entry(&Readiness::Hidden(Held::NoResult)), None);
        let entry = entry(&Readiness::Ready).expect("an entry");
        assert_eq!(entry.takes, Takes::Dictation);
        for code in ["ru-RU", "en-US", "uk-UA", "de-DE"] {
            assert!(entry.languages.iter().any(|listed| tag(code).closeness(listed) > 0), "{code}");
        }
        assert!(!entry.languages.iter().any(|listed| tag("ja-JP").closeness(listed) > 0));
    }
}
