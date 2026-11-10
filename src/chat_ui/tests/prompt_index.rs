//! The index of the person's messages (`prompt_index.rs`): which items are messages to walk to, and the row of the list that each one begins at. Pure:
//! no window and no agent.

use super::*;
use crate::chat_ui::carried::CONTINUED;
use crate::chat_ui::history_rail::marks_of;
use crate::chat_ui::prompt_index::{Prompt, PromptIndex};
use crate::handoff::{self, Where};
use std::path::Path;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

/// The rows of a list in which the item `n` is drawn in `blocks[n]` rows (a long answer is cut into a row for each block), numbered as
/// `ChatView::list_row_of` numbers them: from the first item that was built, and after one row that stands for the rows that were left out.
fn rows_of(blocks: &[usize], from: usize) -> impl Fn(usize) -> Option<usize> + '_ {
    move |ix| (ix >= from).then(|| usize::from(from > 0) + blocks[from..ix].iter().sum::<usize>())
}

/// The index of `items`, each drawn in one row, built whole.
fn index_of(items: &[Item]) -> PromptIndex {
    let blocks = vec![1; items.len()];
    PromptIndex::made_of(items, &marks_of(items), rows_of(&blocks, 0))
}

fn at(item: usize, row: usize) -> Prompt {
    Prompt { item, row: Some(row) }
}

#[test]
fn the_index_holds_what_the_person_wrote_and_the_row_each_message_begins_at() {
    // No message to walk to: an empty Thread, one that only the agent has spoken in, and notes.
    assert!(index_of(&[]).all().is_empty());
    assert!(index_of(&[said("hello"), Item::Note { text: "Switched model".into(), bad: false }, footer()]).all().is_empty());

    // One message.
    assert_eq!(index_of(&[user("hello")]).all(), [at(0, 0)]);

    // What is not a message of the person: one that is queued (it is not in the list yet), a prompt that repeats a failed try (no row of its own),
    // one with nothing in it, a quotation with no word of the person's own, and the pointer that a Thread was carried on with.
    let pointer = handoff::first_prompt("Claude Code", "/work/app", Where::File(Path::new("/data/handoffs/brief.md")));
    let items = vec![
        user("first"),
        Item::Footer { how: How::Failed, words: "failed".into(), secs: 1 },
        user("first"),
        Item::User { text: "later".into(), queued: true, files: Vec::new() },
        user("   \n "),
        user("> what the agent said\n>\n> and went on"),
        user("> what the agent said\n\nwhy is that?"),
        Item::User { text: "> what the agent said".into(), queued: false, files: vec!["/tmp/shot.png".into()] },
        Item::Note { text: format!("{CONTINUED}Codex"), bad: false },
        user(&pointer),
        user("and the last"),
    ];
    let seen: Vec<usize> = index_of(&items).all().iter().map(|prompt| prompt.item).collect();
    assert_eq!(seen, vec![0, 6, 7, 10], "the retry (2), the queued (3), the empty (4), the quotation (5) and the carried pointer (9) are left out");

    // A thousand messages: every one is there once, in order, at the row where its answer pushed it.
    let long: Vec<Item> = (0..1_000).flat_map(|n| [user(&format!("message {n}")), said(&format!("answer {n}"))]).collect();
    let all = index_of(&long);
    assert_eq!(all.all().len(), 1_000);
    assert!(all.all().iter().enumerate().all(|(n, prompt)| *prompt == at(2 * n, 2 * n)));

    // Rows are not items: an answer that is cut into forty blocks is forty rows, and the message after it begins after them all.
    let items = vec![user("one"), said("a very long answer"), user("two"), said("another"), user("three")];
    let blocks = [1, 40, 1, 3, 1];
    let marks = marks_of(&items);
    assert_eq!(PromptIndex::made_of(&items, &marks, rows_of(&blocks, 0)).all(), [at(0, 0), at(2, 41), at(4, 45)]);

    // A Thread that was built from its third item on has no row for the message before that: it is above every row there is, and the rows that
    // there are come after the one that stands for what was left out.
    let cut = PromptIndex::made_of(&items, &marks, rows_of(&blocks, 2));
    assert_eq!(cut.all(), [Prompt { item: 0, row: None }, at(2, 1), at(4, 5)]);
}
