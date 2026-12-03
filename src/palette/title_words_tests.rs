//! A query of several words that are the words of a title in another order (`tab new` for `New tab`, `projects fold` for `Fold other projects`): the row is found and stands above
//! the rows that have only the letters or only some of the words, and the words of its title are drawn in the accent, so that the person sees why it is there.

use super::*;

fn all_commands() -> Vec<Entry> {
    Command::ALL.iter().copied().map(Entry::command).collect()
}

#[test]
fn new_tab_is_first_for_tab_new_and_its_words_are_the_letters_in_the_accent() {
    let entries = all_commands();
    let hits = rank(&entries, "tab new");
    let first = hits.first().expect("some row has the words");
    assert_eq!(entries[first.entry].choice, Choice::Command(Command::NewTab));
    // `New tab`: the three letters of `New` and the three of `tab`.
    assert_eq!(first.matched, vec![0, 1, 2, 4, 5, 6]);
}

#[test]
fn fold_other_projects_is_found_by_its_words_in_the_other_order() {
    let entries = all_commands();
    let hits = rank(&entries, "projects fold");
    let first = hits.first().expect("some row has the words");
    assert_eq!(entries[first.entry].choice, Choice::Command(Command::FoldAllProjects));
    assert_eq!(entries[first.entry].title, "Fold other projects");
    // `Fold` and `projects`, and not `other`.
    assert_eq!(first.matched, vec![0, 1, 2, 3, 11, 12, 13, 14, 15, 16, 17, 18]);
}

#[test]
fn the_marks_of_a_title_that_has_the_query_as_typed_are_the_letters_of_the_query() {
    // The whole query is in the title in order: the letters that it finds are drawn, as they were, and the words are not looked for.
    assert_eq!(title_marks("new tab", "New tab"), vec![0, 1, 2, 4, 5, 6]);
}

#[test]
fn a_word_that_no_word_of_the_title_begins_marks_nothing() {
    assert!(word_marks("tab zzz", "New tab").is_empty());
}
