//! `schedule list` is given no word, and `schedule history` one name at most. A word that was dropped made the list or the history of another question look like the answer: `history a b`
//! showed the runs of `a` and said nothing of `b`.

use super::*;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn a_word_after_list_and_a_second_name_after_history_are_refused() {
    assert_eq!(list(&words(&["nightly"])), Err("usage: cursio schedule list [--json]".to_string()));
    assert_eq!(history(&words(&["a", "b"])), Err("usage: cursio schedule history [NAME] [--json] [-n COUNT]".to_string()));
}
