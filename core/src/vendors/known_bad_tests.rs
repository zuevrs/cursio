//! The card's list of versions that are known not to work (`fix164`, A3: `VendorSpec::known_bad`): what a row says, which window of versions it
//! covers, and which cards have one (pi's, Gemini CLI's for the versions in which a fault of its own was seen, and Antigravity's). The reading of a program's own `--version` against these rows is `catalogue_known_bad_tests.rs`'s.

use super::first_hour::KnownBad;
use super::*;

/// What the row of pi says: the text that its quirk (`silent_start_note`) had, moved into the card word for word.
const PI_WORDS: &str = "This pi may be too old to start. Replace it: npm uninstall -g @mariozechner/pi-coding-agent, then npm install -g @earendil-works/pi-coding-agent.";

/// What the same row types for the Update of the Agents page (`fix292_pi_card_honest`): the two steps of its words on ONE line.
const PI_FIX: &str = "npm uninstall -g @mariozechner/pi-coding-agent && npm install -g @earendil-works/pi-coding-agent";

#[test]
fn pi_has_the_row_that_its_quirk_was_and_only_gemini_and_antigravity_have_another() {
    // Mended to the new fact (fix292): the row also has the line that mends it, which the card's Update types; its words are as they were.
    assert_eq!(VendorId::Pi.spec().known_bad, &[KnownBad { from: "0.0.0", before: "1.0.0", words: PI_WORDS, fix_line: PI_FIX }]);
    for vendor in VendorId::ALL {
        // Mended to a deliberate change (2026-11-19): Gemini CLI has the one row of the versions in which its hooks were seen not to run over ACP (`gemini_tune_tests`; widened on 2026-12-08 from the one version to 0.66.0 through 0.72.1, the two real runs being its ends); no other card has one.
        // Mended again to a deliberate change (2026-11-28): Antigravity has the one row of the versions before 1.5.1, which offer Claude and GPT models only to editors that Google has allowed
        // (`antigravity_first_hour_tests`); no other card has one.
        if !matches!(vendor, VendorId::Pi | VendorId::Gemini | VendorId::Antigravity) {
            assert!(vendor.spec().known_bad.is_empty(), "{}: it is not known that a version of it does not work", vendor.spec().display_name);
        }
    }
    // The quirk is gone from the card: the note belonged to every pi, and a pi that starts at once was told that it may be too old.
    assert_eq!(VendorId::Pi.spec().acp_quirks.silent_start_note(), None);
}

#[test]
fn a_window_covers_from_its_start_to_just_before_its_end_and_nothing_that_is_not_a_version() {
    let window = KnownBad { from: "0.5.0", before: "1.0.0", words: "x", fix_line: "" };
    for inside in ["0.5.0", "0.5.1", "0.73.1", "0.99.99", "1.0.0-beta.1"] {
        assert!(window.covers(inside), "{inside} is in the window");
    }
    for outside in ["0.4.9", "0.0.1", "1.0.0", "1.3.0", "2.0.0", "10.0.0"] {
        assert!(!window.covers(outside), "{outside} is out of the window");
    }
    // What does not read as a version is outside every window: it is not asked about, and it is never guessed at.
    for not_a_version in ["", " ", "latest", "pi", "1..2", "v", "build 9"] {
        assert!(!window.covers(not_a_version), "{not_a_version:?}");
    }
}

#[test]
fn the_ends_of_every_row_are_versions_in_order_and_its_words_are_one_line() {
    for vendor in VendorId::ALL {
        for row in vendor.spec().known_bad {
            let (from, before) = (row.from, row.before);
            assert!(crate::update_version::is_newer(from, before), "{}: {from} is not below {before}", vendor.spec().display_name);
            assert!(!row.words.is_empty() && !row.words.contains(['\n', '\r']), "{}: {:?}", vendor.spec().display_name, row.words);
            assert!(row.words.ends_with('.'), "{}: the words are a sentence: {:?}", vendor.spec().display_name, row.words);
            assert!(
                !row.fix_line.contains(['\n', '\r']) && row.fix_line == row.fix_line.trim(),
                "{}: the line that mends is ONE line with no Return: {:?}",
                vendor.spec().display_name,
                row.fix_line
            );
        }
    }
}
