//! `ask_words_of` and the picks `Pick::CommitAsk` and `Pick::PullRequestAsk`: the words of the two asks of the Changes view that the Settings write into the table `[prompts]` (`git_commit`,
//! `git_pull_request`). What the asks do with the words is `workspace/git_asks.rs`; the block of the Settings is `settings_ui/window_tests/ask_words_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_words_are_trimmed_keep_their_lines_and_are_cut_at_the_most_at_a_whole_letter() {
    assert_eq!(ask_words_of("  Commit {branch}.  "), "Commit {branch}.");
    assert_eq!(ask_words_of("a\n\nb"), "a\n\nb", "the lines between the words are the person's own");
    assert_eq!(ask_words_of(" \n\t "), "", "nothing but spaces is no words");
    assert_eq!(ASK_WORDS_MOST, 1_000);
    assert_eq!(ask_words_of(&"x".repeat(ASK_WORDS_MOST + 50)).chars().count(), ASK_WORDS_MOST);
    // A family of emoji is one letter to the eye, and the cut never splits it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let cut = ask_words_of(&format!("{}{family}{family}", "y".repeat(ASK_WORDS_MOST - 3)));
    assert!(cut.chars().count() <= ASK_WORDS_MOST && !cut.ends_with('\u{200D}'), "{}", cut.chars().count());
}

#[test]
fn a_pick_writes_its_key_into_the_table_prompts_trimmed_once_and_the_table_reads_it_back() {
    for start in [TEMPLATE, ""] {
        let text = apply(start, &Pick::CommitAsk("  Commit {branch} in small steps.  ".to_string()).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.prompts.get("git_commit"), Some("Commit {branch} in small steps."), "{text}");
        assert!(config.prompts.problems.is_empty(), "{:?}", config.prompts.problems);
        assert_eq!(text.lines().filter(|line| line.starts_with("git_commit = ")).count(), 1, "{text}");
        // The other ask beside it, with a line in its words; the table is made once.
        let both = apply(&text, &Pick::PullRequestAsk("Open it against {base}.\nKeep it short.".to_string()).changes()).unwrap();
        let config = Config::parse(&both).unwrap();
        assert_eq!(config.prompts.get("git_commit"), Some("Commit {branch} in small steps."), "{both}");
        assert_eq!(config.prompts.get("git_pull_request"), Some("Open it against {base}.\nKeep it short."), "{both}");
        assert_eq!(both.lines().filter(|line| line.trim() == "[prompts]").count(), 1, "{both}");
        // The asks that have no block are not touched.
        assert!(["git_commit_push", "git_review", "git_fix_comments", "git_conflicts"].iter().all(|key| config.prompts.get(key).is_none()), "{both}");
        // Another pick of the same ask changes its one line and adds none.
        let again = apply(&both, &Pick::CommitAsk("Commit {branch}.".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().prompts.get("git_commit"), Some("Commit {branch}."), "{again}");
        assert_eq!(again.lines().filter(|line| line.starts_with("git_commit = ")).count(), 1, "{again}");
    }
}

#[test]
fn an_empty_text_takes_the_key_out_and_no_key_is_ever_written_empty() {
    let written = apply("", &Pick::CommitAsk("Commit it.".to_string()).changes()).unwrap();
    let both = apply(&written, &Pick::PullRequestAsk("Open it.".to_string()).changes()).unwrap();
    let back = apply(&both, &Pick::CommitAsk("   \n ".to_string()).changes()).unwrap();
    let config = Config::parse(&back).unwrap();
    assert_eq!(config.prompts.get("git_commit"), None, "{back}");
    assert_eq!(config.prompts.get("git_pull_request"), Some("Open it."), "the other ask keeps its words: {back}");
    assert!(config.prompts.problems.is_empty(), "no empty key is left to be a fault of the file: {:?} {back}", config.prompts.problems);
    assert!(!back.contains("git_commit"), "{back}");
    // The last key out takes the table with it.
    let none = apply(&back, &Pick::PullRequestAsk(String::new()).changes()).unwrap();
    assert!(!none.lines().any(|line| line.trim() == "[prompts]"), "{none:?}");
    assert_eq!(Config::parse(&none).unwrap().prompts.get("git_pull_request"), None);
}

#[test]
fn the_reference_says_that_the_settings_write_the_two_keys() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[prompts]` |")).expect("docs/REFERENCE.md has a row for the table [prompts]");
    assert!(row.contains("Commit and pull request asks") && row.contains("git_commit") && row.contains("git_pull_request"), "{row}");
}
