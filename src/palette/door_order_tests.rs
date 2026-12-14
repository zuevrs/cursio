//! A command whose name begins with the typed words stands above the door to a row of the settings that the same words find (`door_order`).

use super::*;
use crate::settings_ui::Page;

const COMMAND: &str = "Go to the waiting agent on any computer";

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
    let entries = vec![door("Go to the waiting"), Entry::command(Command::NextWaiting)];
    let rows = search(&entries, &nothing_picked(), Narrow::All, "go to the waiting");
    assert_eq!(commands(&rows), [COMMAND, "Go to the waiting"], "the row's title is all of the words, and the command's begins with them");
    let rows = search(&entries, &nothing_picked(), Narrow::All, "go to the wai");
    assert_eq!(commands(&rows), [COMMAND, "Go to the waiting"], "the last word half typed is the same");
}

#[test]
fn the_narrowed_list_of_commands_has_the_same_order() {
    let entries = vec![door("Go to the waiting"), Entry::command(Command::NextWaiting)];
    let rows = search(&entries, &nothing_picked(), Narrow::Commands, "go to the waiting");
    assert_eq!(titles(&rows), [COMMAND, "Go to the waiting"]);
}

#[test]
fn doors_that_score_better_do_not_crowd_the_command_out_of_the_three_rows_of_its_group() {
    // Four doors begin with `go`, and each is a better title for it than the long name of the command: the ranker had the command fifth.
    let mut entries: Vec<Entry> = ["Go", "Go to a tab", "Go to a pane", "Go to the waiting"].map(door).to_vec();
    entries.push(Entry::command(Command::NextWaiting));
    let rows = search(&entries, &nothing_picked(), Narrow::All, "go");
    assert_eq!(commands(&rows).first().copied(), Some(COMMAND), "{:?}", titles(&rows));
}

#[test]
fn the_doors_keep_the_order_they_had_under_the_command() {
    let entries = vec![door("Go to the waiting here"), door("Go to the waiting"), Entry::command(Command::NextWaiting)];
    let rows = search(&entries, &nothing_picked(), Narrow::All, "go to the waiting");
    assert_eq!(commands(&rows), [COMMAND, "Go to the waiting", "Go to the waiting here"]);
}

#[test]
fn nothing_moves_where_no_command_begins_with_the_words() {
    let entries = vec![door("Ligatures"), door("Line height"), door("Go to the waiting"), Entry::command(Command::NewTab), Entry::command(Command::SplitRight), Entry::command(Command::NextWaiting)];
    for query in ["ligatures", "line", "height", "tab", "split right", "waiting", "the waiting agent", "any computer"] {
        let plain = goto::rank_keyed(query, entries.iter().map(keyed), usize::MAX, goto::Reach::Any);
        let expected: Vec<&str> = plain.best.iter().take(3).map(|found| entries[found.at].title.as_str()).collect();
        let rows = search(&entries, &nothing_picked(), Narrow::All, query);
        assert_eq!(commands(&rows).into_iter().take(3).collect::<Vec<_>>(), expected, "{query}");
    }
}

/// What `set ` lists where a row of a page is named by the words of a switch (`Done sound` is the line that picks the sound, `Enable done sound` the switch of its cell): the doors by their titles, and the one switch.
fn set_entries(doors: &[&'static str]) -> Vec<Entry> {
    let mut entries: Vec<Entry> = doors.iter().map(|title| Entry::setting_row(Page::Notifications, "Notifications", title, None)).collect();
    let facts = crate::settings_ui::switches::facts(&crate::config::Config::default());
    entries.extend(facts.iter().filter(|fact| fact.title == "Enable done sound").map(|fact| Entry::setting(&fact.id, &fact.title, fact.to, &fact.words, fact.page, fact.blocked)));
    entries
}

#[test]
fn in_set_the_switch_is_above_the_door_to_the_row_that_has_its_words() {
    let entries = set_entries(&["Done sound"]);
    assert_eq!(entries.len(), 2, "the door and the one switch");
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "done sound");
    assert_eq!(titles(&rows), ["Enable done sound", "Done sound"], "Return on the words of a setting sets it; the door to its page is the line under");
}

#[test]
fn in_set_no_door_moves_and_nothing_typed_is_the_tables_own_order() {
    let entries = set_entries(&["Sound check", "Sound volume", "Done sound"]);
    let at: Vec<usize> = (0..entries.len()).collect();
    let doors = |titles: Vec<&str>| -> Vec<String> { titles.into_iter().filter(|title| *title != "Enable done sound").map(str::to_string).collect() };
    for query in ["sound", "check", "volume", "sound check", "done sound"] {
        let ranked = goto::rank_table(query, at.iter().map(|&place| cand(&entries[place])), usize::MAX);
        let by_the_ranker = doors(ranked.best.iter().map(|found| entries[found.at].title.as_str()).collect());
        let rows = search(&entries, &nothing_picked(), Narrow::Settings, query);
        assert_eq!(doors(titles(&rows)), by_the_ranker, "{query}: the switch may move above a door, and the doors keep the order the ranker gave them");
    }
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "");
    assert_eq!(titles(&rows), ["Sound check", "Sound volume", "Done sound", "Enable done sound"], "nothing typed is the table's own order");
}
