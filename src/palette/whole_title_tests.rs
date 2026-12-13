//! A command whose title is the typed whole stands first in the palette, above the rows that only have those words in their keywords or in their
//! second line, whatever the case of what was typed and whether a space follows it. The list is the real one (`Command::ALL`), so that a command
//! that is added later is held to the same.

use super::*;

fn nothing_picked() -> One {
    One { sources: Sources::default(), recent: Vec::new() }
}

/// The title of the first row that the one search lists for `typed`.
fn first_for(entries: &[Entry], typed: &str) -> Option<String> {
    rows_for(entries, &nothing_picked(), typed).1.first().map(|row| row.entry.title.clone())
}

/// A row that has no title of its own and has the words of `label` where the ranker also looks: in its keywords and in its second line.
fn row_that_only_has_the_words(label: &str) -> Entry {
    Entry { title: "Quiet row".to_string(), keywords: label.to_lowercase(), detail: Some(label.to_string()), ..Entry::command(Command::NewTab) }
}

#[test]
fn every_title_typed_whole_finds_its_command_first() {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    for command in Command::ALL {
        assert_eq!(first_for(&entries, command.label()).as_deref(), Some(command.label()), "typed {:?}", command.label());
    }
}

#[test]
fn a_title_of_one_word_is_first_whatever_its_case_and_a_space_after_it_and_above_rows_that_only_have_the_word() {
    let single: Vec<&Command> = Command::ALL.iter().filter(|command| !command.label().contains(' ')).collect();
    assert!(!single.is_empty(), "no command is named by one word");
    // The titles of several words that are shortest and longest stand in the table too, so that the table is not only the short ones.
    let mut several: Vec<&Command> = Command::ALL.iter().filter(|command| command.label().contains(' ')).collect();
    several.sort_by_key(|command| command.label().len());
    let table: Vec<&Command> = single.into_iter().chain(several.first().copied()).chain(several.last().copied()).collect();
    let mut entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    entries.extend(table.iter().map(|command| row_that_only_has_the_words(command.label())));
    for command in table {
        let label = command.label();
        for typed in [label.to_string(), label.to_lowercase(), label.to_uppercase(), format!("{label} ")] {
            assert_eq!(first_for(&entries, &typed).as_deref(), Some(label), "typed {typed:?}");
        }
    }
}
