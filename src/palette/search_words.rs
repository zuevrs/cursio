//! What a row of the palette is found by besides the title it shows, once the window speaks another language than the one its code is
//! written in.
//!
//! Two things are English in the code and stay English as keys: the list of search words of a command, and its title. The window shows
//! the title in its language (`Entry::command` asks `tr!` for it) and finds the row by the words of its language, and a person who
//! types English words, as a person on a Russian window often does (a command of a shell, the name of a thing in a manual), must find the
//! row all the same:
//!
//! - the words of a list are the table's words for that list (a row of `i18n/ru.tsv` for each list: its English text is the key) and,
//!   where they differ, the English list after them (`found_by`);
//! - the title is held up to the query twice, as it is shown and as the code wrote it (`english_title`, and `goto::rank_keyed`).
//!
//! With English nothing changes: the words are the list as written, and no second title is given.

use super::{Choice, Entry};

/// The words that find a row: the words of the language for the list of English words `english` and, where the language has its own, the
/// English list too. The list is a text of the window (`tr_const!` where it is written), so a row of a table can give it in another
/// language; with a language that has no row for it, and with English, it is the list itself.
pub(super) fn found_by(english: &'static str) -> String {
    let said = tr!(english);
    if said == english { english.to_string() } else { format!("{said} {english}") }
}

/// The title of a row as the code wrote it, English, where the window shows it in another language: the second text that the search holds up
/// to a query (`goto::rank_keyed`), so that `new tab` finds the row that a Russian window shows as `Новая вкладка`. Only a row that is built
/// from a table in the code has one (a command, a command whose key is to be changed, a setup row); the title of the others is a name, a
/// path or a person's own words, which no language changes. None where the window speaks English.
pub(super) fn english_title(entry: &Entry) -> &'static str {
    if crate::i18n::english() {
        return "";
    }
    match &entry.choice {
        Choice::Command(command) | Choice::Rebind(command) => command.title(),
        Choice::Setup(setup) => setup.title(),
        _ => "",
    }
}
