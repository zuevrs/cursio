//! The name of the computer that the window is on, in the language of the window (`i18n_other_c`, his A1033): the word of the system is made first (`os_words::system_words`: a Mac's in a
//! test of the window, a PC's on Windows) and the table is asked for that word, so a row of the table is known by the Mac's English whatever the system. With Russian forced the test
//! reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn this_computer_is_the_word_of_the_system_and_a_russian_window_asks_the_table_for_it() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!((in_a_list(), in_a_sentence()), ("This Mac", "this Mac"));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!((in_a_list(), in_a_sentence()), ("Этот Mac", "этот Mac"));
}
