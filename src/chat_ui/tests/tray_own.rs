//! The words and the count of the line of the agent's own in the tray (b2648). The data is the tray's own (`Tray::of`, one reading of a told list); what is new
//! is the line's words, and how many the line counts: the rows and what stands behind them, as the programs of the first list are counted.

use crate::chat_ui::tray::{self, Tray};
use crate::running::{Left, StopState};

fn left(pid: i32, since: u64, name: &str) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
}

#[test]
fn the_shut_line_names_the_group_and_says_how_many_are_in_it() {
    assert_eq!(tray::own_words(1), "The agent's own \u{b7} 1");
    assert_eq!(tray::own_words(3), "The agent's own \u{b7} 3");
    assert_eq!(tray::own_words(12), "The agent's own \u{b7} 12");
}

#[test]
fn the_line_counts_what_the_one_reading_of_a_told_list_holds_and_not_what_was_told() {
    // Nine were told: one of them twice (its number and the second it began in are the same), one with a number that no program has, one with a number
    // that would reach a group. Six are helpers: five rows and one behind them.
    let told = vec![
        left(10, 1, "node_repl"),
        left(10, 1, "node_repl"),
        left(0, 2, "nothing"),
        left(-4, 3, "a group"),
        left(11, 4, "context7-mcp"),
        left(12, 5, "hindsight"),
        left(13, 6, "rust-analyzer"),
        left(14, 7, "pyright"),
        left(15, 8, "marksman"),
    ];
    let own = Tray::of(&told);
    assert_eq!((own.rows.len(), own.more, own.count()), (5, 1, 6));
    assert_eq!(Tray::of(&[]).count(), 0);
    assert_eq!(Tray::of(&told[..1]).count(), 1);
}
