//! omp's voice commands, against what the bridge audits of its surface and what the fixture of native calls read of it (`vendors/fixtures/native_call.json`). omp has `live_start` and its sisters, and
//! the transport that they use tells the vendor's server that it is another program, so a call placed through them is a call made under another name: the surface is refused for good
//! (`native_live`), and the bridge speaks none of the commands. The count of commands that the fixture read is the count that the bridge audits, so that an audit of another version of omp is
//! also a reading of its voice commands again, and no polling is needed to know that something was added.

use super::omp_surface::{NOT_SPOKEN, SPOKEN};
use crate::vendors::{native_live, VendorId};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../vendors/fixtures/native_call.json");

fn omp() -> Value {
    serde_json::from_str::<Value>(FIXTURE).expect("the fixture is JSON")["omp"].clone()
}

fn names(list: &Value) -> Vec<String> {
    list.as_array().expect("a list").iter().map(|name| name.as_str().expect("a name").to_string()).collect()
}

#[test]
fn the_count_of_commands_that_the_fixture_read_is_the_count_that_the_bridge_audits() {
    assert_eq!(
        omp()["commands"].as_u64().map(|count| count as usize),
        Some(SPOKEN.len() + NOT_SPOKEN.len()),
        "the bridge audits another count of omp's commands than the fixture read: read its voice commands again at that version, then change both"
    );
}

#[test]
fn none_of_the_voice_commands_is_spoken_and_each_is_named_as_not_needed() {
    let omp = omp();
    for name in names(&omp["live_commands"]).into_iter().chain(names(&omp["dictation_commands"])) {
        assert!(!SPOKEN.contains(&name.as_str()), "{name} is spoken by the bridge: a call is placed through it, and nothing here may place one");
        let verdict = NOT_SPOKEN.iter().find(|(command, _)| *command == name).unwrap_or_else(|| panic!("{name} has no verdict in the audit"));
        assert!(verdict.1.starts_with("NOT NEEDED"), "{name}: {}", verdict.1);
    }
}

#[test]
fn the_name_that_its_transport_gives_is_why_the_surface_is_refused() {
    let omp = omp();
    assert_eq!(omp["originator"], "Codex Desktop");
    assert_eq!(omp["refusal"], "presents_as_another_client");
    assert_eq!(native_live::record_of(VendorId::Omp).and_then(|record| record.refusal), Some(native_live::Refusal::PresentsAsAnotherClient));
    // Whatever is shown of the rest, the call of omp is not allowed on any system.
    for os in ["macos", "windows", "linux"] {
        assert_eq!(native_live::allowed(VendorId::Omp, os), Some(false), "{os}");
    }
}
