//! The three adapters that Claude Code, Codex and pi speak ACP through run at the exact version that was tried with the real agent
//! (fix153, t1; his word of 2026-10-30 22:1x: pin the version that was checked, and move it ourselves at a release).
//!
//! `npx -y PACKAGE` takes the newest release at every start, so a release of an adapter that nobody had read reached a person the day it was
//! published. A card's line now names the version, `npx -y PACKAGE@MAJOR.MINOR.PATCH`; what `adapters` installs and what the table of
//! `agents.rs` starts say the same. A version moves by a commit of ours (`docs/RELEASE.md`, "Moving an adapter's version"), and the commit
//! must bring the frame that was read with it: `fixtures/` holds the answer of each adapter at the version the card pins.

use super::*;

/// The package that an `npx` line runs: the first word after `npx` that is not a flag.
fn package_of(line: &str) -> Option<&str> {
    line.split_whitespace().skip(1).find(|word| !word.starts_with('-'))
}

/// A package word cut into its name and its version, read here by hand so that this test does not lean on the code it checks.
fn name_and_version(package: &str) -> (&str, Option<&str>) {
    match package.rfind('@') {
        Some(at) if at > 0 => (&package[..at], Some(&package[at + 1..])),
        _ => (package, None),
    }
}

/// Whether a version is `MAJOR.MINOR.PATCH`: three runs of digits and nothing else (no `latest`, no range, no `v`, no prerelease).
fn is_exact(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit()))
}

/// The cards that start their adapter through `npx`, with the line that does it.
fn through_npx() -> Vec<(&'static str, &'static str)> {
    all()
        .iter()
        .filter_map(|&id| {
            let spec = id.spec();
            let line = spec.default_acp_command?;
            (line.split_whitespace().next() == Some("npx")).then_some((spec.key, line))
        })
        .collect()
}

#[test]
fn every_card_that_starts_through_npx_names_the_exact_version_of_its_adapter() {
    let lines = through_npx();
    // A card of an adapter that is not run with `npx` is not touched: these three are the whole list, and a card that gains an `npx` line is a
    // choice of its own (the version that was tried, the frame that was read) and is named here.
    assert_eq!(lines.iter().map(|(key, _)| *key).collect::<Vec<_>>(), ["claude", "codex", "pi"], "{lines:?}");
    for (key, line) in lines {
        let package = package_of(line).unwrap_or_else(|| panic!("{key}: no package in {line:?}"));
        let (name, version) = name_and_version(package);
        assert!(!name.is_empty() && name != "@", "{key}: {package:?} has no name");
        let version = version.unwrap_or_else(|| panic!("{key}: {line:?} names no version: npm would take the newest at every start"));
        assert!(is_exact(version), "{key}: {line:?} names {version:?}, which is not MAJOR.MINOR.PATCH");
    }
}

#[test]
fn a_card_that_is_not_run_with_npx_is_not_given_a_version() {
    for &id in all() {
        let spec = id.spec();
        let Some(line) = spec.default_acp_command else { continue };
        if line.split_whitespace().next() == Some("npx") {
            continue;
        }
        assert!(!line.contains('@'), "{}: {line:?} is the agent's own program and has no package to pin", spec.key);
    }
}

/// The answer of each adapter that `fixtures/` keeps, with its card's key.
const FRAMES: [(&str, &str); 3] = [
    ("claude", include_str!("fixtures/claude.json")),
    ("codex", include_str!("fixtures/codex.json")),
    ("pi", include_str!("fixtures/pi.json")),
];

#[test]
fn the_version_a_card_pins_is_the_version_of_the_frame_that_was_read_for_its_adapter() {
    for (key, text) in FRAMES {
        let frame: serde_json::Value = serde_json::from_str(text).unwrap_or_else(|error| panic!("{key}: the frame is not JSON: {error}"));
        let line = by_key(key).expect("a card").spec().default_acp_command.expect("an adapter line");
        let (name, version) = name_and_version(package_of(line).expect("a package"));
        assert_eq!(frame["_facts"]["agent"].as_str(), Some(name), "{key}: the frame is of another package than the card runs");
        assert_eq!(
            frame["_facts"]["version"].as_str(),
            version,
            "{key}: the card pins {version:?} and its frame was read from {:?}: a version moves together with its frame (docs/RELEASE.md)",
            frame["_facts"]["version"]
        );
    }
}

#[test]
fn the_table_of_agents_starts_each_adapter_at_the_version_its_card_pins() {
    // Two places say how a Thread of these agents starts (the card, and the line of the table that the palette and the Sessions panel read), and
    // a version that moved in one and not in the other would run the old one from the other door.
    for (key, line) in through_npx() {
        let spec = by_key(key).expect("a card").spec();
        assert_eq!(crate::agents::chat_command_of(spec.display_name), Some(line), "{key}: `agents.rs` starts another line than the card");
    }
}

#[test]
fn a_package_word_that_carries_its_version_still_finds_the_card_of_its_agent() {
    // Helpers, `cursio acp` and the quirks of an adapter find the card by the word of the line that names the program, and that word is now
    // `claude-agent-acp@0.115.1`.
    for (word, want) in [
        ("@agentclientprotocol/claude-agent-acp@0.115.1", Some(VendorId::Claude)),
        ("claude-agent-acp@0.115.1", Some(VendorId::Claude)),
        ("@agentclientprotocol/codex-acp@2.13.0", Some(VendorId::Codex)),
        ("pi-acp@0.0.35", Some(VendorId::Pi)),
        ("\"pi-acp@0.0.35\"", Some(VendorId::Pi)),
        ("@agentclientprotocol/claude-agent-acp", Some(VendorId::Claude)),
        ("pi-acp", Some(VendorId::Pi)),
        // A name that is none of the cards' stays none, with or without a version.
        ("some-other-acp@1.0.0", None),
        ("@scope/some-other-acp@1.0.0", None),
        ("@", None),
        ("@0.1.0", None),
        ("", None),
    ] {
        assert_eq!(by_binary(word), want, "{word:?}");
    }
}
