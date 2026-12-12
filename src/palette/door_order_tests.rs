//! A command whose name begins with the typed words stands above the door to a row of the settings that the same words find (`door_order`).

use super::*;
use crate::settings_ui::Page;

const COMMAND: &str = "Next agent that waits, on any computer";

fn nothing_picked() -> One {
    One { sources: Sources::default(), recent: Vec::new() }
}

fn door(title: &'static str) -> Entry {
    Entry::setting_row(Page::Shortcuts, "Keyboard", title, None)
}

fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.entry.title.as_str()).collect()
}

/// The titles of the rows that stand in the group of the commands.
fn commands(rows: &[Row]) -> Vec<&str> {
    rows.iter().filter(|row| row.group == Kind::Command.heading()).map(|row| row.entry.title.as_str()).collect()
}

#[test]
fn the_command_is_above_the_door_that_has_the_same_words_and_the_door_is_the_next_line() {
    let entries = vec![door("Next agent that waits"), Entry::command(Command::NextWaiting)];
    let rows = search(&entries, &nothing_picked(), Narrow::All, "next agent that waits");
    assert_eq!(commands(&rows), [COMMAND, "Next agent that waits"], "the row's title is all of the words, and the command's begins with them");
    let rows = search(&entries, &nothing_picked(), Narrow::All, "next agent that wa");
    assert_eq!(commands(&rows), [COMMAND, "Next agent that waits"], "the last word half typed is the same");
}

#[test]
fn the_narrowed_list_of_commands_has_the_same_order() {
    let entries = vec![door("Next agent that waits"), Entry::command(Command::NextWaiting)];
    let rows = search(&entries, &nothing_picked(), Narrow::Commands, "next agent that waits");
    assert_eq!(titles(&rows), [COMMAND, "Next agent that waits"]);
}

#[test]
fn doors_that_score_better_do_not_crowd_the_command_out_of_the_three_rows_of_its_group() {
    // Four doors begin with `next`, and each is a better title for it than the long name of the command: the ranker had the command fifth.
    let mut entries: Vec<Entry> = ["Next", "Next tab", "Next pane", "Next agent that waits"].map(door).to_vec();
    entries.push(Entry::command(Command::NextWaiting));
    let rows = search(&entries, &nothing_picked(), Narrow::All, "next");
    assert_eq!(commands(&rows).first().copied(), Some(COMMAND), "{:?}", titles(&rows));
}

#[test]
fn the_doors_keep_the_order_they_had_under_the_command() {
    let entries = vec![door("Next agent that waits here"), door("Next agent that waits"), Entry::command(Command::NextWaiting)];
    let rows = search(&entries, &nothing_picked(), Narrow::All, "next agent that waits");
    assert_eq!(commands(&rows), [COMMAND, "Next agent that waits", "Next agent that waits here"]);
}

#[test]
fn nothing_moves_where_no_command_begins_with_the_words() {
    let entries = vec![door("Ligatures"), door("Line height"), door("Next agent that waits"), Entry::command(Command::NewTab), Entry::command(Command::SplitRight), Entry::command(Command::NextWaiting)];
    for query in ["ligatures", "line", "height", "tab", "split right", "waits", "agent that waits", "on any computer"] {
        let plain = goto::rank_keyed(query, entries.iter().map(keyed), usize::MAX, goto::Reach::Any);
        let expected: Vec<&str> = plain.best.iter().take(3).map(|found| entries[found.at].title.as_str()).collect();
        let rows = search(&entries, &nothing_picked(), Narrow::All, query);
        assert_eq!(commands(&rows).into_iter().take(3).collect::<Vec<_>>(), expected, "{query}");
    }
}
