//! `cursio sessions --find WORDS` is said where a person looks for what the command can do: the lines of `cursio --help` for `sessions`, the row of
//! `docs/REFERENCE.md`, the flags that the completions offer after the verb, and the notes of the version it came with.

/// The block of `cursio --help` that is about `sessions` names `--find` with its words, and the flags that go with it are ones that the command has.
#[test]
fn the_summary_of_sessions_in_the_usage_text_names_find_and_its_words() {
    let usage = crate::usage_of("sessions").expect("`cursio --help` has lines for sessions");
    assert!(usage.contains("cursio sessions --find WORDS"), "the summary of sessions does not name --find WORDS:\n{usage}");
    assert!(usage.contains("--find"), "{usage}");
}

/// A flag that the usage text gives a verb is a flag that the completions offer for it (the test of `main` says it for every verb; this is the one that
/// the `--find` line of `sessions` stands or falls with).
#[test]
fn the_completions_offer_find_after_sessions() {
    let sessions = crate::completions::VERBS.iter().find(|verb| verb.name == "sessions").expect("a verb sessions");
    assert!(sessions.flags.contains(&"--find"), "the completions of sessions: {:?}", sessions.flags);
}

/// The row of `cursio sessions` in the reference says what `--find` does and what goes with it.
#[test]
fn the_row_of_sessions_in_the_reference_says_what_find_does() {
    let page = include_str!("../../docs/REFERENCE.md");
    let row = page.lines().find(|line| line.starts_with("| `cursio sessions` |")).expect("docs/REFERENCE.md has a row for cursio sessions");
    for needle in ["`--find WORDS`", "three letters or more", "the search of the window", "`--product`", "`--root`"] {
        assert!(row.contains(needle), "the row of cursio sessions does not say {needle}: {row}");
    }
}

/// The notes of the version say what three changes of the version did (the edge's block page that is sent again, `--find`, and the clock and zone of a
/// limit that the rotation of accounts reads), each under its own heading.
#[test]
fn the_changelog_has_a_line_for_the_edge_block_the_find_and_the_clock_of_a_limit() {
    let text = include_str!("../../CHANGELOG.md");
    let top = text.split("\n## ").nth(1).expect("a first version in CHANGELOG.md");
    let group = |name: &str| -> &str {
        let start = top.find(&format!("### {name}\n")).unwrap_or_else(|| panic!("no group `{name}` in the first version"));
        top[start..].split("\n### ").next().unwrap()
    };
    assert!(group("Thread").contains("A Cloudflare block page"), "the Thread group has no line for the block page of an edge network");
    assert!(group("Agents").contains("`resets 6:20pm (Asia/Calcutta)`) now gives the real reset time to the rotation of accounts"), "the Agents group has no line for the clock of a limit that the rotation reads");
    assert!(group("The command line").contains("`cursio sessions --find WORDS`"), "the command line group has no line for sessions --find");
}
