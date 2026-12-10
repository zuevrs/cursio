//! The ranges of the thirteen cards (`tested_versions`) held to the real recordings that the tests of this crate read: every card has a sound range, every real screen and every real
//! fixture lies inside the range of its card, and the agents that moved on since (Devin, Droid, Grok, Cursor Agent) stand where their ranges put them. The order itself is told and
//! tested beside the comparator (`tested_versions.rs`). No agent runs and nothing is read from the disk but the fixtures that are in the tree.

use super::real_screens_tests::{KEPT_FOR_A_TEST, SCREENS, STREAMS};
use super::tested_versions::{Standing, TestedVersions};
use super::*;
use crate::update_version::{is_dated_build, short};

/// Where `installed` stands against the range of an agent's card, as a caller of the card asks it.
fn standing_of(spec: &VendorSpec, installed: &str) -> Standing {
    spec.tested_versions.map_or(Standing::Unknown, |range| range.standing(installed))
}

#[test]
fn a_card_that_has_no_range_gives_no_standing() {
    let card = VendorId::Tenth.spec();
    assert!(card.tested_versions.is_none());
    for installed in ["1.0.0", "2026.11.05-86047df", ""] {
        assert_eq!(standing_of(card, installed), Standing::Unknown, "{installed}");
    }
}

#[test]
fn every_agent_that_ships_has_a_sound_range() {
    assert_eq!(all().len(), 13, "a fourteenth agent brings its own range and a line in the lists of this file");
    for &id in all() {
        let spec = id.spec();
        let range = spec.tested_versions.unwrap_or_else(|| panic!("{} has no tested_versions", spec.key));
        assert!(range.is_sound(), "{}: {} to {}", spec.key, range.oldest, range.newest);
        assert_eq!(range.standing(range.oldest), Standing::Inside, "{}: the oldest end is inside its own range", spec.key);
        assert_eq!(range.standing(range.newest), Standing::Inside, "{}: the newest end is inside its own range", spec.key);
        // What the agent prints for itself is read as it is: an end that carries a word or a space is a card that says more than a version.
        for end in [range.oldest, range.newest] {
            assert_eq!(end, end.trim(), "{}: {end:?}", spec.key);
            assert!(!end.starts_with(['v', 'V']), "{}: {end}", spec.key);
        }
    }
}

/// Whether a version of a real recording is inside the range of its card. A capture of the old Cursor Agent is named by its DAY alone (`cursor-agent-2026.11.05_...`), where the card names the
/// whole build that `--version` prints, so for a range of builds the day is what is held (`YYYY.MM.DD`, which is told as text).
fn inside_the_range(range: TestedVersions, version: &str) -> bool {
    if is_dated_build(range.newest) {
        short(range.oldest) <= version && version <= short(range.newest)
    } else {
        range.standing(version) == Standing::Inside
    }
}

/// Holds one real recording (`what` names it) of the agent keyed `key`, made on `version`, to the range of that agent's card.
fn assert_held(what: &str, key: &str, version: &str) {
    let id = by_key(key).unwrap_or_else(|| panic!("{what}: no card is keyed `{key}`"));
    let range = id.spec().tested_versions.unwrap_or_else(|| panic!("{what}: its card has no range"));
    assert!(
        inside_the_range(range, version),
        "{what} is a real recording of version {version}, outside the range {} to {} of its card: a capture of another version moves the range with it",
        range.oldest,
        range.newest
    );
}

#[test]
fn the_range_of_a_card_holds_every_real_recording_that_the_tests_read() {
    assert!(SCREENS.len() > 100 && !STREAMS.is_empty() && !KEPT_FOR_A_TEST.is_empty(), "the tables of the real recordings are read whole");
    for screen in SCREENS {
        assert_held(&screen.label(), screen.key, screen.version);
    }
    for stream in STREAMS {
        assert_held(&stream.stem(), stream.key, stream.version);
    }
    for &name in KEPT_FOR_A_TEST {
        // `opencode-2.4.5_110x33_typed.txt`: the agent, a hyphen before the first digit of its version, then the size and the state after an underscore.
        let head = name.split('_').next().unwrap_or(name);
        let cut = head
            .char_indices()
            .find(|&(at, c)| c == '-' && head[at + 1..].starts_with(|next: char| next.is_ascii_digit()))
            .map(|(at, _)| at)
            .unwrap_or_else(|| panic!("{name}: no agent and version in the file name"));
        assert_held(name, &head[..cut], &head[cut + 1..]);
    }
}

#[test]
fn the_range_of_a_card_holds_the_program_that_each_real_fixture_names() {
    // The fixtures that are the answer of a real `session/new` and say which program gave it (`_facts.program`: the program's name and its version).
    for (key, fixture) in [
        ("claude", include_str!("fixtures/claude.json")),
        ("codex", include_str!("fixtures/codex.json")),
        ("omp", include_str!("fixtures/omp.json")),
        ("dsh", include_str!("fixtures/dsh.json")),
    ] {
        let facts: serde_json::Value = serde_json::from_str(fixture).expect("a fixture is JSON");
        let program = facts["_facts"]["program"].as_str().unwrap_or_else(|| panic!("{key}: no program in the fixture"));
        let version = program.split_whitespace().nth(1).expect("the program and its version").trim_end_matches(',');
        let range = by_key(key).expect("a card").spec().tested_versions.expect("a range");
        assert_eq!(range.standing(version), Standing::Inside, "{key}: the fixture was read from `{program}`");
    }
}

#[test]
fn devin_droid_grok_and_cursor_have_the_standing_that_their_ranges_give() {
    let of = |key: &str, installed: &str| standing_of(by_key(key).expect("a card").spec(), installed);
    // Devin 3000.16.16 is on some disks and nothing real was run on it (a mention of its number in a list of what was not run is no check).
    assert_eq!(of("devin", "3000.16.16"), Standing::Newer);
    assert_eq!(of("devin", "3000.14.30821"), Standing::Inside);
    // Droid 1.30.0 was out when 1.28.0 was the newest run; the whole table of cells ran on 1.25.0.
    assert_eq!(of("droid", "1.30.0"), Standing::Newer);
    assert_eq!(of("droid", "1.25.0"), Standing::Inside);
    // The unified program says `2.x` under the name of Grok and is a day-named build under the name of Cursor Agent: above Grok's range and with no order against Cursor Agent's.
    assert_eq!(of("grok", "2.0.9"), Standing::Newer);
    assert_eq!(of("cursor", "2.0.9"), Standing::Unknown);
    assert_eq!(of("cursor", "2026.12.02-5c6ebdc"), Standing::Newer);
}
