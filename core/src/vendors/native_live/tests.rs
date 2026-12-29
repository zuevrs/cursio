//! What stands between the voice call of an agent and a control that promises it: six things that all have to be shown, for the system that the person is on, with a place where each can be found
//! again, and nothing that stops the surface for good. Nothing is shown for any agent today, so none is allowed on any system, and each test below says what it would take.

use super::*;
use crate::vendors::by_key;
use serde_json::{json, Value};

const SYSTEMS: [&str; 3] = ["macos", "windows", "linux"];
const FIXTURE: &str = include_str!("../fixtures/native_call.json");

const LOOKED_AT: [VendorId; 3] = [VendorId::Codex, VendorId::Omp, VendorId::Claude];

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("the fixture is JSON")
}

fn entry(need: Need, os: Option<&'static str>, versions: &'static [&'static str]) -> Shown {
    Shown { need, os, versions, source: "a page that a test made up" }
}

/// Everything shown for one system, as a person who had shown it would leave it. A test's own, made up: nothing like it ships.
fn everything(os: &'static str) -> Vec<Shown> {
    vec![
        entry(Need::Entitlement, None, &[]),
        entry(Need::Spend, None, &[]),
        entry(Need::Compatibility, Some(os), &["1.2.3"]),
        entry(Need::Media, Some(os), &[]),
        entry(Need::Device, Some(os), &[]),
        entry(Need::Account, Some(os), &[]),
    ]
}

fn record(refusal: Option<Refusal>, shown: Vec<Shown>) -> Record {
    Record { agent: VendorId::Codex, refusal, shown: shown.leak() }
}

#[test]
fn nothing_is_shown_for_any_agent_so_no_call_is_allowed_on_any_system() {
    for agent in LOOKED_AT {
        let record = record_of(agent).expect("an agent that was looked at has a record");
        assert!(record.shown.is_empty(), "{agent:?} shows something: the fixture and this test say what, and where it can be found");
        for os in SYSTEMS {
            assert_eq!(allowed(agent, os), Some(false), "{agent:?} on {os}");
            // The same six are missing on every system: what a person must show to change this.
            assert_eq!(record.missing(os), Need::ALL.to_vec(), "{agent:?} on {os}");
        }
    }
    // An agent that nobody looked at has no record, and an unknown call is no call.
    for id in VendorId::ALL {
        if !LOOKED_AT.contains(&id) {
            assert!(record_of(id).is_none(), "{id:?}");
            assert_eq!(allowed(id, "macos"), None, "{id:?}");
        }
    }
}

#[test]
fn each_agent_stands_where_it_was_read_to_stand() {
    assert_eq!(record_of(VendorId::Codex).map(|record| record.refusal), Some(None));
    assert_eq!(record_of(VendorId::Omp).and_then(|record| record.refusal), Some(Refusal::PresentsAsAnotherClient));
    assert_eq!(record_of(VendorId::Claude).and_then(|record| record.refusal), Some(Refusal::NoPublicSurface));
}

#[test]
fn a_call_is_allowed_only_when_all_six_are_shown_for_the_system_and_each_is_needed() {
    let complete = record(None, everything("macos"));
    assert!(complete.allows("macos"));
    assert!(complete.missing("macos").is_empty());
    assert_eq!(complete.versions("macos"), ["1.2.3"]);
    // What was shown on a Mac is shown for no other system, except what is a statement in print: the run, the component, the microphone and the account.
    for other in ["windows", "linux"] {
        assert!(!complete.allows(other), "{other}");
        assert_eq!(complete.missing(other), [Need::Compatibility, Need::Media, Need::Device, Need::Account], "{other}");
        assert!(complete.versions(other).is_empty(), "{other}");
    }
    for need in Need::ALL {
        let without: Vec<Shown> = everything("macos").into_iter().filter(|shown| shown.need != need).collect();
        let short = record(None, without);
        assert!(!short.allows("macos"), "{need:?} was not needed");
        assert_eq!(short.missing("macos"), [need]);
    }
}

#[test]
fn a_showing_counts_only_with_a_place_to_find_it_a_system_to_hold_on_and_a_version_to_cover() {
    // A mark with no place where it can be found again is not a showing.
    let mut unplaced = everything("macos");
    for shown in &mut unplaced {
        shown.source = "   ";
    }
    assert_eq!(record(None, unplaced).missing("macos"), Need::ALL.to_vec(), "a mark with no place was taken for a showing");
    // A compatibility that names no version covers none.
    let mut unversioned = everything("macos");
    unversioned[2].versions = &[];
    assert_eq!(record(None, unversioned).missing("macos"), [Need::Compatibility]);
    // A run, a component, a microphone and an account are one on one system: with none named they count for none.
    let mut unplaced_on_a_system = everything("macos");
    for shown in &mut unplaced_on_a_system {
        shown.os = None;
    }
    assert_eq!(record(None, unplaced_on_a_system).missing("macos"), [Need::Compatibility, Need::Media, Need::Device, Need::Account]);
}

#[test]
fn what_stops_a_surface_for_good_stops_it_whatever_is_shown() {
    for refusal in [Refusal::PresentsAsAnotherClient, Refusal::NoPublicSurface] {
        let stopped = record(Some(refusal), everything("macos"));
        assert!(stopped.missing("macos").is_empty());
        assert!(!stopped.allows("macos"), "{refusal:?}");
    }
}

#[test]
fn the_fixture_says_what_the_records_say_of_each_agent() {
    let fixture = fixture();
    assert_eq!(fixture["codex"]["refusal"], Value::Null);
    assert_eq!(fixture["omp"]["refusal"], "presents_as_another_client");
    assert_eq!(fixture["claude"]["refusal"], "no_public_surface");
    // No version of Codex went through a whole call, in the fixture and in the record, on any system: a showing adds its versions to both, or this fails.
    assert_eq!(fixture["codex"]["versions_run"], json!([]));
    for os in SYSTEMS {
        assert!(record_of(VendorId::Codex).expect("a record").versions(os).is_empty(), "{os}");
    }
}

#[test]
fn the_fixture_names_the_adapter_version_that_each_card_pins() {
    // The interface of an adapter is read at the version that the card pins. A card that moves to another version is read again before the fixture is changed to match it, and not after.
    let fixture = fixture();
    for key in ["codex", "claude"] {
        let line = by_key(key).expect("a card").spec().default_acp_command.expect("an adapter line");
        let package = line.split_whitespace().skip(1).find(|word| !word.starts_with('-')).expect("a package");
        let (name, version) = package.rsplit_once('@').expect("a pinned version");
        assert_eq!(fixture[key]["adapter"]["package"], name, "{key}");
        assert_eq!(
            fixture[key]["adapter"]["pinned"], version,
            "{key}: the card pins another version than the one the fixture was read at; read what the adapter says of calls at the new one, then change both"
        );
    }
}
