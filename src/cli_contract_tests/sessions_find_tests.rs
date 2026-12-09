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

/// The notes say what three changes did, each under its own heading: the edge's block page that is sent again and `--find` in alpha.5, and the clock and zone of
/// a limit that the rotation of accounts reads in alpha.4, the version before it (the commit is two days older than alpha.4's cut, its notes missed it, and it was
/// put into them afterwards: it is a fact of that version). Mended to the new fact at alpha.6's cut: the newest section is alpha.6's, which tells none of the three
/// (they are older), so the places of the test are the second and the third section where they were the first and the second. Mended again at alpha.7's cut,
/// whose section tells none of the three either: the places are now the third (alpha.5's: the block page and `--find`) and the fourth (alpha.4's: the clock of a limit). Mended again at alpha.8's cut, whose section tells none of the three either: the places are now the fourth (alpha.5's) and the fifth (alpha.4's). Mended again at alpha.9's cut, whose section tells none of the three either: the places are now the fifth (alpha.5's) and the sixth (alpha.4's). Mended again at alpha.10's cut, whose section tells none of the three either: the places are now the sixth (alpha.5's) and the seventh (alpha.4's). Mended again at alpha.11's cut, whose section tells none of the three either: the places are now the seventh (alpha.5's) and the eighth (alpha.4's).
#[test]
fn the_changelog_has_a_line_for_the_edge_block_the_find_and_the_clock_of_a_limit() {
    let text = include_str!("../../CHANGELOG.md");
    let versions: Vec<&str> = text.split("\n## ").collect();
    let group = |version: usize, name: &str| -> &str {
        let top: &str = versions.get(version).copied().unwrap_or_else(|| panic!("no version {version} in CHANGELOG.md"));
        let start = top.find(&format!("### {name}\n")).unwrap_or_else(|| panic!("no group `{name}` in version {version}"));
        top[start..].split("\n### ").next().unwrap()
    };
    assert!(group(7, "Thread").contains("A Cloudflare block page"), "the Thread group has no line for the block page of an edge network");
    assert!(group(8, "Agents").contains("`resets 6:20pm (Asia/Calcutta)`) now gives the real reset time to the rotation of accounts"), "the Agents group has no line for the clock of a limit that the rotation reads");
    assert!(group(7, "The command line").contains("`cursio sessions --find WORDS`"), "the command line group has no line for sessions --find");
}
