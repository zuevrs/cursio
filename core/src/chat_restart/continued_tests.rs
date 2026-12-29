//! What is kept on screen when a conversation is seeded again, where a Thread has gone on with another agent more than once
//! (`build80_thread_first_seams`, u2): the quiet note of each switch (`Continued with Codex · Summary`) stands between the agents, and the
//! first message after it reads as a card only with that note ahead of it, so a switch that is not kept turns the first pointer into a long
//! box of words and takes the first divider away. No other note is kept: the window's notices belong to the pane they were said in.

use super::*;
use crate::handoff::{CONTINUED, Where, first_prompt};
use std::path::Path;

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn note(text: &str, bad: bool) -> Item {
    Item::Note { text: text.to_string(), bad }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn footer() -> Item {
    Item::Footer { how: crate::chat::How::Fine, words: "done".to_string(), secs: 1 }
}

fn pointer() -> String {
    first_prompt("Alpha", "/work/app", Where::File(Path::new("/data/handoffs/one.md")))
}

#[test]
fn the_note_of_a_switch_stays_with_the_pointer_after_it_and_the_rows_around_them() {
    let items = vec![
        user("Refactor the parser"),
        said("Done."),
        footer(),
        note(&format!("{CONTINUED}Beta \u{b7} Summary"), false),
        user(&pointer()),
        said("Carrying on."),
        footer(),
    ];
    let seeded = seed(&items, items.len());
    assert_eq!(seeded.items, items, "the messages, the footers and the note of the switch all stay");
    assert_eq!(seeded.from, vec![0, 1, 2, 3, 4, 5, 6], "each kept row knows where it stood");
}

#[test]
fn a_cut_before_the_note_leaves_it_and_what_follows_out() {
    let items = vec![user("one"), said("a"), footer(), note(&format!("{CONTINUED}Beta"), false), user(&pointer()), said("b"), footer()];
    let seeded = seed(&items, 3);
    assert_eq!(seeded.items, vec![user("one"), said("a"), footer()], "a Thread taken back to before the switch has no note of it");
}

#[test]
fn other_notes_and_a_note_that_is_a_trouble_are_left_out_as_before() {
    let items = vec![
        user("Refactor the parser"),
        note("Something the window said", false),
        note(&format!("{CONTINUED}Beta \u{b7} Summary"), true),
        said("Done."),
        note("Went back to before this message. The agent was started again and told what was said before it", false),
        footer(),
    ];
    let seeded = seed(&items, items.len());
    assert_eq!(seeded.items, vec![user("Refactor the parser"), said("Done."), footer()]);
    assert_eq!(seeded.from, vec![0, 3, 5]);
}

#[test]
fn what_a_person_typed_that_begins_like_the_note_is_no_note() {
    let items = vec![user(&format!("{CONTINUED}Beta")), said("Done."), footer()];
    let seeded = seed(&items, items.len());
    assert_eq!(seeded.items, items, "a message is a message, kept as it was");
}
