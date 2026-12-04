//! What a card of the Board says of the files that are left to look over, in the language of the window (`i18n_rail_a`): the noun takes the form of its
//! count, and a count that was cut from a list (`50+`) is `at least` that many, so it takes the form of many whatever it reads. With Russian forced the
//! test reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::Lang;

/// What the card of a tray of the reviews says when it has said nothing of its own, for so many files.
fn said(files: usize, files_cut: bool) -> String {
    said_line(Column::ReviewReady, &Words { note: None, asked: None, doing: None, last: None, look: None, files, files_cut, trouble: None })
}

#[test]
fn the_files_to_look_over_are_said_in_the_form_of_their_count_and_a_cut_count_is_many() {
    assert_eq!(said(0, false), "Ready to look over");
    assert_eq!(said(1, false), "1 file to look over");
    assert_eq!(said(3, false), "3 files to look over");
    assert_eq!(said(1, true), "1+ files to look over", "a count that was cut is at least that many, and that is many");
    assert_eq!(said(1200, true), "1,200+ files to look over");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (files, words) in [(1, "1 файл на проверку"), (2, "2 файла на проверку"), (5, "5 файлов на проверку"), (21, "21 файл на проверку"), (22, "22 файла на проверку")] {
        assert_eq!(said(files, false), words);
    }
    assert_eq!(said(1, true), "1+ файлов на проверку", "at least one is many, in Russian too, and the plus is part of what the count reads");
    assert_eq!(said(21, true), "21+ файлов на проверку", "a cut count does not take the form that 21 would");
    // The line for no files had no row when this was written and was English still: mended to the new fact, which is the row that the Russian words of the window brought.
    assert_eq!(said(0, false), "Готово к просмотру");
}
