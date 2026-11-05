//! A head that stands for two starts is not drawn a second time when the list grows (`fix202_carry_shown_twice`, t3 flow c). Pure: the places of a Thread's
//! heads are read from its items and from the starts the log gives (`ChatLog::voice_starts`), no window and no agent.
//!
//! A Thread that went on with Codex, and then with OpenCode before anything was said to Codex, has three voices (Claude Code, Codex, OpenCode) and so three
//! starts, but Codex has no turn to stand over: its start and OpenCode's go to ONE head, over the first turn of OpenCode. When the person then says
//! something the list is set again from the new message on (`slots_from`, which keeps the places of the rows above), and it took the starts that the rows
//! above had used up to be as many as they had heads: two heads, so two starts, and the third was still wanted. The next turn of OpenCode was given a head of
//! its own, a second `OpenCode` over the same agent. The probes of a script showed it as `claude-code opencode opencode` and the picture showed it as well.

use crate::chat::{How, Item};
use crate::chat_ui::list_slots::{Slot, slots_from, slots_with_tree};
use crate::chat_tools;
use crate::handoff::{self, Where};
use std::path::Path;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn note(text: &str) -> Item {
    Item::Note { text: text.into(), bad: false }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

fn pointer(from: &str) -> String {
    handoff::first_prompt(from, "/work/app", Where::File(Path::new("/tmp/handoff.md")))
}

/// Claude Code said one turn, the Thread went on with Codex and, with nothing said to Codex, on with OpenCode; OpenCode answered the pointer and then the
/// person's words.
fn two_hops_the_first_not_spoken_to() -> Vec<Item> {
    vec![
        user("what is two plus two"),
        Item::Said("Claude says 1.".into()),
        footer(),
        note("Continued with Codex \u{b7} Everything"),
        user(&pointer("Claude Code")),
        note("Continued with OpenCode \u{b7} Everything"),
        user(&pointer("Codex")),
        Item::Said("OpenCode says 2.".into()),
        footer(),
        user("and times three"),
        Item::Said("OpenCode says 3.".into()),
        footer(),
    ]
}

fn heads_in(slots: &[Slot]) -> Vec<usize> {
    (0..slots.len()).filter(|&at| slots[at].head).collect()
}

#[test]
fn a_start_that_has_no_turn_gives_its_head_to_the_next_agent_and_the_list_that_grows_does_not_draw_it_again() {
    let items = two_hops_the_first_not_spoken_to();
    let tree = chat_tools::Tree::of(&items);
    // Claude Code from the first row, Codex from the note of its hop, OpenCode from the note of its own.
    let starts = [0, 3, 5];
    let full = slots_with_tree(&items, &starts, &tree);
    assert_eq!(heads_in(&full), vec![1, 7], "Claude Code over its answer, and ONE head over OpenCode's first turn for the two starts that were there");
    for from in 1..items.len() {
        let grown = slots_from(&items, &starts, &tree, from, &full[..from], None);
        assert_eq!(heads_in(&grown), vec![1, 7], "the list set again from row {from} has the same two heads");
        assert_eq!(grown, full, "the list set again from row {from} is the list set whole");
    }
}

#[test]
fn whatever_starts_a_head_took_the_list_set_from_any_row_is_the_list_set_whole() {
    let items = two_hops_the_first_not_spoken_to();
    let tree = chat_tools::Tree::of(&items);
    // Starts at the rows that begin an agent's turn, rows that have no turn of their own, a start twice in a row and one far past the end.
    for starts in [vec![0], vec![0, 3], vec![0, 3, 5], vec![0, 3, 5, 9], vec![0, 2, 4, 6, 8, 10], vec![3, 5], vec![0, 3, 5, 5, 9000]] {
        let full = slots_with_tree(&items, &starts, &tree);
        for from in 1..items.len() {
            let grown = slots_from(&items, &starts, &tree, from, &full[..from], None);
            assert_eq!(heads_in(&grown), heads_in(&full), "starts {starts:?}, set again from row {from}");
        }
    }
}
