//! The words that ask an agent's program which version of it is installed (`VendorSpec::version_args`, the slice that the check and the row of a followed
//! update both read): the table as it is, and the rules that an agent cannot be added to the list without saying it, even if the word is `None`.
//! Pure: nothing here starts a program (the read is `update_check/read_again_tests.rs`).

use super::*;

/// The whole table, in the order of the cards. A fact about one more agent is a line in its card and a row here, over the line.
#[test]
fn every_card_says_how_its_program_is_asked_for_its_version_or_says_none() {
    const FLAG: Option<&[&str]> = Some(&["--version"]);
    const COMMAND: Option<&[&str]> = Some(&["version"]);
    let table: Vec<(&str, Option<&[&str]>)> = VendorId::ALL.iter().map(|vendor| (vendor.spec().key, vendor.spec().version_args)).collect();
    assert_eq!(
        table,
        [
            ("claude", FLAG),
            ("codex", FLAG),
            // Its `--help` does not list the flag; its program answers it, and the check has asked it so since the first notices.
            ("omp", FLAG),
            ("pi", FLAG),
            ("cursor", FLAG),
            ("opencode", FLAG),
            ("gemini", FLAG),
            // Mended to a deliberate change (2026-11-19): Grok's CLI reference lists the command `grok version`, and no page shows that its program takes the flag. SEEN on 1.0.89 (2026-11-21): `grok version` and `grok --version` print the same line; the word stays the command.
            ("grok", COMMAND),
            ("dsh", FLAG),
            // Mended to the new fact (the real Droid 1.17.0, 2026-11-21): `droid --version` printed `1.17.0` and nothing else, so the card names the flag. It was none while no saved page and no look named one.
            ("droid", FLAG),
            // Mended to the new fact (the real look at Hermes Agent 0.23.2): `hermes --version` prints `Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f`. The row said that no page that was
            // read says how its program prints its version.
            ("hermes", FLAG),
            // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21): `agy --version` printed `1.5.11` and nothing else (`agy version` is an error), so the card names the flag. It was none while no saved
            // page and no look named one.
            ("antigravity", FLAG),
            // Its help lists `devin version` as the same as `devin --version`.
            ("devin", FLAG),
        ]
    );
}

/// An agent that the notices can tell of (it has a feed) or can update (it has a line) has a version that can be read: the first is what the row
/// compares, and the second is what the row says after the line has ended.
#[test]
fn an_agent_that_has_a_feed_or_a_line_has_a_way_to_read_its_version() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        if spec.update_feed.is_told() || spec.update_line.is_some() {
            assert!(spec.version_args.is_some(), "{}: told of or updated, and its version cannot be read", spec.key);
        }
    }
}

/// The words are flags of the program itself: nothing that a shell or the program would take for more than a flag, and never a subcommand that does
/// something (a read of a version changes nothing and installs nothing). The one bare word is `version` of Grok: its CLI reference lists it as a command of
/// its own that tells the version, and no page shows that the program takes `--version` (mended to that fact, 2026-11-19; the program was SEEN to take both on 1.0.89, 2026-11-21).
#[test]
fn the_words_are_a_flag_of_the_program_and_nothing_else() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        let Some(words) = spec.version_args else { continue };
        assert!(!words.is_empty() && words.len() <= 2, "{}: {words:?}", spec.key);
        let the_commands_that_only_tell = spec.key == "grok" && words == ["version"];
        for word in words {
            assert!(the_commands_that_only_tell || (word.starts_with('-') && word.len() >= 2), "{}: {word:?} is a flag", spec.key);
            assert!(word.chars().all(|sign| sign.is_ascii_alphanumeric() || sign == '-'), "{}: {word:?}", spec.key);
            assert!(!matches!(*word, "update" | "upgrade" | "install" | "login"), "{}: a read of a version does nothing else", spec.key);
        }
    }
}
