//! The pairs of commands on one key (`edit::clashes`) are the list that reading each row against the rows after it gives, and the keys of a row are read once for the whole pass,
//! not again for every row before it: the Keyboard page asks for the pairs each time it is built. A command of the Prompt, the pane's own context where a shell waits for a command,
//! is read against the commands of the Terminal and of the window as well, which are live there too.

use super::edit::{self, Token};
use super::table::{self, Row};
use crate::config::KeysConfig;

fn keys(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// The pairs that `clashes` says, as the ids of the two commands and the key as the file writes it.
fn said(keys: &KeysConfig) -> Vec<(&'static str, &'static str, String)> {
    edit::clashes(keys).into_iter().map(|(a, b, key)| (a.id, b.id, key.unparse())).collect()
}

/// The plain reading of the table, which `clashes` has to agree with: each row against every row after it that can share the keyboard with it, the keys of both read at that moment.
fn row_against_the_rest(keys: &KeysConfig) -> Vec<(&'static str, &'static str, String)> {
    let chords_of = |row: &Row| -> Vec<_> {
        edit::tokens_of(row, keys).iter().filter_map(|token| if let Token::Chord(chord) = token { Some(edit::same_key(chord)) } else { None }).collect()
    };
    let mut found: Vec<(&'static str, &'static str, String)> = Vec::new();
    for (at, first) in table::all().iter().enumerate() {
        let mine = chords_of(first);
        for second in &table::all()[at + 1..] {
            if !first.contexts().any(|a| second.contexts().any(|b| edit::overlap(a, b))) || edit::take_turns(first.id, second.id) {
                continue;
            }
            let theirs = chords_of(second);
            for chord in mine.iter().filter(|chord| theirs.contains(chord)) {
                let pair = (first.id, second.id, chord.unparse());
                if !found.contains(&pair) {
                    found.push(pair);
                }
            }
        }
    }
    found
}

#[test]
fn the_clashes_of_a_file_are_the_list_that_reading_each_row_against_the_rest_gives_and_the_keys_of_a_row_are_read_once() {
    // A file with clashes of its own: one key given to two commands, a sign and the shifted key under it (one key), and a key that a row has twice.
    let given = keys(&[("split-right", &["cmd-t"]), ("find", &["cmd-}", "cmd-shift-]"]), ("find-next", &["cmd-shift-]"])]);
    for config in [KeysConfig::default(), given.clone()] {
        assert_eq!(said(&config), row_against_the_rest(&config), "the same pairs, each with the same key, in the same order");
    }
    let pairs = said(&given);
    assert!(pairs.iter().any(|(a, b, _)| *a == "split-right" || *b == "split-right"), "{pairs:?}");
    assert_eq!(pairs.iter().filter(|(a, b, _)| *a == "find" && *b == "find-next").count(), 1, "a key that a row has twice makes one pair: {pairs:?}");
    // What a pass over the rows costs is counted in reads of a row's keys: once for each row, and not once for each row that comes before it.
    let rows = table::all().len();
    let before = edit::rows_read();
    let _ = edit::clashes(&given);
    let reads = edit::rows_read() - before;
    assert!(reads <= rows, "the keys of {rows} rows were read {reads} times for one pass over them: a row is read once, and not again for every row before it");
}

#[test]
fn a_command_of_the_prompt_is_told_against_the_commands_that_are_live_where_a_shell_waits_and_takes_turns_only_with_find_next() {
    // `Prompt` is the context of a pane where a shell waits for a command (`view::terminal_context`): the pane's Terminal is around it and the window around that, so a key that
    // the Terminal or the window has is heard there too. A Thread is another sort of pane, and holds the keyboard where a Terminal does not.
    for other in ["Terminal", "Workspace"] {
        assert!(edit::overlap(table::PROMPT, other) && edit::overlap(other, table::PROMPT), "{other} is live where a shell waits");
    }
    assert!(!edit::overlap(table::PROMPT, "Chat") && !edit::overlap("Chat", table::PROMPT), "a pane shows a Thread or a Terminal");
    // Go to recent folder on the key of Find (a command of the window) and on the key of Clear screen (a command of the Terminal): a press at a prompt would meet both, and the pairs are told.
    let given = keys(&[("find", &["cmd-j"]), ("clear-screen", &["cmd-l"]), ("go-to-recent-directory", &["cmd-j", "cmd-l"])]);
    let pairs = said(&given);
    for (other, key) in [("find", "cmd-j"), ("clear-screen", "cmd-l")] {
        assert!(pairs.contains(&(other, "go-to-recent-directory", key.to_string())), "{other} and Go to recent folder on {key}: {pairs:?}");
    }
    assert_eq!(pairs, row_against_the_rest(&given), "the same pairs as the plain reading gives");
    // Find next has the key where a find bar is open, and the pane has no `Prompt` then: the two take turns on one key, whichever it is, and are no pair. Find previous does not.
    let turns = keys(&[("find-next", &["cmd-j"]), ("find-previous", &["cmd-l"]), ("go-to-recent-directory", &["cmd-j", "cmd-l"])]);
    let pairs = said(&turns);
    assert!(!pairs.iter().any(|(a, b, _)| [*a, *b].contains(&"find-next") && [*a, *b].contains(&"go-to-recent-directory")), "Find next takes turns with it: {pairs:?}");
    assert!(pairs.contains(&("find-previous", "go-to-recent-directory", "cmd-l".to_string())), "Find previous does not: {pairs:?}");
    assert_eq!(pairs, row_against_the_rest(&turns), "the same pairs as the plain reading gives");
    assert!(said(&KeysConfig::default()).is_empty(), "the table's own keys have no pair, the two on Find next's chord among them");
}
