//! The way back of a turn stays with the turn when a Thread goes on with another agent in its own pane (`build80_thread_first_seams`, u2): the line under a turn
//! that changed files (`1 file changed`, with its `Undo`) is the Thread's one way back, and the checkpoint behind it is the session's own, kept in the repository
//! under the session's scope, so it is as good after the switch as before. A Thread that is taken back to before a message is seeded as it always was.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn footer() -> Item {
    Item::Footer { how: crate::chat::How::Fine, words: "done".to_string(), secs: 1 }
}

fn checkpoint(turn: u32, files: usize) -> Item {
    Item::Checkpoint { turn, scope: "chat-alpha-1".to_string(), root: "/work/app".to_string(), files }
}

#[test]
fn a_switch_keeps_the_line_that_takes_a_turn_back_where_files_changed_and_a_rewind_does_not() {
    let items = vec![user("edit the readme"), said("Done."), footer(), checkpoint(1, 3), user("and the lexer"), said("Done too."), footer(), checkpoint(2, 0)];
    let kept = seed_for_switch(&items);
    assert_eq!(
        kept.items,
        vec![user("edit the readme"), said("Done."), footer(), checkpoint(1, 3), user("and the lexer"), said("Done too."), footer()],
        "the turn that changed files keeps its way back; the one that changed none has no line to keep"
    );
    assert_eq!(kept.from, vec![0, 1, 2, 3, 4, 5, 6], "each kept row knows where it stood");

    let rewound = seed(&items, items.len());
    assert!(rewound.items.iter().all(|item| !matches!(item, Item::Checkpoint { .. })), "a Thread taken back to before a message is seeded as it was: {:?}", rewound.items);
}
