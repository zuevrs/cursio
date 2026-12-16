//! The native call in the view of a session is read from the one record of what was shown (`vendors::native_live`), and only a record that shows everything makes it confirmed. The common route,
//! which is dictation and a conversation that Cursio holds itself, does not wait for it.

use super::super::voice::{native_call_from, native_call_on};
use super::*;
use crate::vendors::native_live::{Need, Record, Refusal, Shown};

const SYSTEMS: [&str; 3] = ["macos", "windows", "linux"];
const LOOKED_AT: [VendorId; 3] = [VendorId::Claude, VendorId::Codex, VendorId::Omp];

#[test]
fn the_three_agents_that_were_looked_at_are_recorded_as_unsupported_and_the_rest_are_unknown() {
    for os in SYSTEMS {
        for card in LOOKED_AT {
            assert_eq!(native_call_on(Some(card), os), Ability::Unsupported(Evidence::Recorded), "{card:?} on {os}");
        }
        for card in VendorId::ALL {
            if !LOOKED_AT.contains(&card) {
                assert_eq!(native_call_on(Some(card), os), Ability::Unknown, "{card:?} on {os}");
            }
        }
        assert_eq!(native_call_on(None, os), Ability::Unknown, "{os}");
    }
}

#[test]
fn only_a_record_that_allows_the_call_confirms_it_and_what_it_confirms_is_recorded_and_not_said() {
    assert_eq!(native_call_from(Some(true)), Ability::Confirmed(Evidence::Recorded));
    assert_eq!(native_call_from(Some(false)), Ability::Unsupported(Evidence::Recorded));
    assert_eq!(native_call_from(None), Ability::Unknown);
    // The record that says yes is one in which all six are shown for the system: a record of a test's own, made up, which ships nowhere.
    let shown: &'static [Shown] = Vec::leak(vec![
        Shown { need: Need::Entitlement, os: None, versions: &[], source: "a page that a test made up" },
        Shown { need: Need::Spend, os: None, versions: &[], source: "a page that a test made up" },
        Shown { need: Need::Compatibility, os: Some("macos"), versions: &["1.2.3"], source: "a run that a test made up" },
        Shown { need: Need::Media, os: Some("macos"), versions: &[], source: "a component that a test made up" },
        Shown { need: Need::Device, os: Some("macos"), versions: &[], source: "a device that a test made up" },
        Shown { need: Need::Account, os: Some("macos"), versions: &[], source: "an account that a test made up" },
    ]);
    let complete = Record { agent: VendorId::Codex, refusal: None, shown };
    assert_eq!(native_call_from(Some(complete.allows("macos"))), Ability::Confirmed(Evidence::Recorded));
    assert_eq!(native_call_from(Some(complete.allows("windows"))), Ability::Unsupported(Evidence::Recorded));
    let stopped = Record { agent: VendorId::Omp, refusal: Some(Refusal::PresentsAsAnotherClient), shown };
    assert_eq!(native_call_from(Some(stopped.allows("macos"))), Ability::Unsupported(Evidence::Recorded));
}

#[test]
fn the_common_route_stands_on_what_cursio_holds_itself_whatever_the_native_call_is() {
    for said in [claude_said(), codex_said(), omp_said()] {
        let view = view_of(&said, &Live::idle());
        assert_eq!(view.dictation, Ability::Confirmed(Evidence::Ours), "{}", said.agent);
        assert_eq!(view.conversation, Ability::Confirmed(Evidence::Ours), "{}", said.agent);
        assert_eq!(view.native_call, Ability::Unsupported(Evidence::Recorded), "{}", said.agent);
    }
}
