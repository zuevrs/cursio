//! The words that a Thread leaves for the preview of a pane that comes back (`thread_at_once::words_of`): a prompt that another agent sent has its mark in front of its words
//! (`control::tagged`), which the preview does not say.

use super::thread_at_once::words_of;
use crate::chat::Item;

#[test]
fn the_preview_of_a_prompt_that_another_agent_sent_says_its_words_and_not_its_mark() {
    let items = vec![
        Item::User { text: "[cursio: from pane 3 (lead)] review the parser".into(), queued: false, files: Vec::new() },
        Item::Said("Looking at it.".into()),
        Item::User { text: "and the lexer".into(), queued: false, files: Vec::new() },
    ];
    let rows: Vec<(bool, String)> = words_of(&items).into_iter().map(|row| (row.user, row.text)).collect();
    assert_eq!(rows, [(true, "review the parser".to_string()), (false, "Looking at it.".to_string()), (true, "and the lexer".to_string())]);
}
