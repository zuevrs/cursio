//! The number of files that the card of a tab says are changed is a counted noun in the forms of the window's language: one file, two files, five, eleven, twenty-one.

use super::*;
use crate::i18n::{self, Lang};

fn said(dirty: u32) -> String {
    let branch = Branch { name: "main".into(), dirty, is_default: true, ..Branch::default() };
    card(&Facts { branch: Some(branch), ..Facts::default() }, 0).into_iter().find(|row| row.label == CHANGES).map(|row| row.value).unwrap_or_default()
}

#[test]
fn in_english_the_files_that_changed_are_one_file_or_many_and_a_thousand_has_its_comma() {
    for (dirty, words) in [(1, "1 file changed"), (2, "2 files changed"), (11, "11 files changed"), (999, "999 files changed"), (1_000, "1,000 files changed"), (u32::MAX, "4,294,967,295 files changed")] {
        assert_eq!(said(dirty), words);
    }
    assert_eq!(said(0), "", "a folder with nothing changed has no row");
}

#[test]
fn in_russian_the_files_that_changed_take_the_form_that_their_count_takes() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let table = [
        (1, "1 файл изменён"),
        (2, "2 файла изменено"),
        (4, "4 файла изменено"),
        (5, "5 файлов изменено"),
        (11, "11 файлов изменено"),
        (12, "12 файлов изменено"),
        (21, "21 файл изменён"),
        (22, "22 файла изменено"),
        (25, "25 файлов изменено"),
        (101, "101 файл изменён"),
        (111, "111 файлов изменено"),
    ];
    for (dirty, words) in table {
        assert_eq!(said(dirty), words);
    }
}
