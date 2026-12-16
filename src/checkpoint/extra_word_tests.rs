//! `save`, `list` and `prune` get what they need by options. A word after them was dropped, and the command went on as if it had not been typed: `save before-refactor` made a
//! checkpoint called `manual`, `list pane-3` listed every scope and `prune 5` pruned by the usual numbers and not by 5.

use super::*;

fn cli_of(words: &[&str]) -> Cli {
    parse_cli(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>()).unwrap()
}

#[test]
fn a_word_after_save_list_or_prune_is_refused_and_says_which_option_takes_it() {
    for (sub, word, option) in [("save", "before-refactor", "--label before-refactor"), ("list", "pane-3", "--scope pane-3"), ("prune", "5", "--keep TURNS")] {
        let said = takes_no_word(sub, &cli_of(&[word])).unwrap_err();
        assert!(said.starts_with(&format!("{sub} takes no word, and {word} is not wanted")) && said.contains(option), "{sub}: {said}");
    }
}

#[test]
fn what_each_verb_does_take_is_let_through() {
    for (sub, words) in [
        ("save", &["--label", "x", "--json"][..]),
        ("list", &["--scope", "pane-3"]),
        ("prune", &["--keep", "5", "--days", "2", "--dry-run"]),
        ("diff", &["3"]),
        ("diff", &["3-end", "4-start"]),
        ("undo", &["3"]),
        ("undo", &["3-before-undo", "3-after-undo"]),
    ] {
        assert_eq!(takes_no_word(sub, &cli_of(words)), Ok(()), "{sub} {words:?}");
    }
}
