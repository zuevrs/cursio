//! The line above the files that were found says how many they are, and where the rows are the best of more it says how many of how many, with the noun that goes with the whole:
//! `The best 20 of 21 files` is `Лучшие 20 из 21 файла` in Russian.

use super::*;
use crate::i18n::{self, Lang};

/// (the rows shown, all there are, still reading, what English says, what Russian says).
const TABLE: [(usize, usize, bool, &str, &str); 18] = [
    (0, 0, false, "0 files", "0 файлов"),
    (1, 1, false, "1 file", "1 файл"),
    (2, 2, false, "2 files", "2 файла"),
    (5, 5, false, "5 files", "5 файлов"),
    (11, 11, false, "11 files", "11 файлов"),
    (21, 21, false, "21 files", "21 файл"),
    (22, 22, false, "22 files", "22 файла"),
    (1_021, 1_021, false, "1,021 files", "1\u{a0}021 файл"),
    (20, 21, false, "The best 20 of 21 files", "Лучшие 20 из 21 файла"),
    (20, 22, false, "The best 20 of 22 files", "Лучшие 20 из 22 файлов"),
    (20, 25, false, "The best 20 of 25 files", "Лучшие 20 из 25 файлов"),
    (20, 101, false, "The best 20 of 101 files", "Лучшие 20 из 101 файла"),
    (20, 111, false, "The best 20 of 111 files", "Лучшие 20 из 111 файлов"),
    (200, 1_021, false, "The best 200 of 1,021 files", "Лучшие 200 из 1\u{a0}021 файла"),
    (21, 21, true, "21 files so far \u{b7} reading the rest\u{2026}", "21 файл пока \u{b7} читаем остальное\u{2026}"),
    (1, 1, true, "1 file so far \u{b7} reading the rest\u{2026}", "1 файл пока \u{b7} читаем остальное\u{2026}"),
    (20, 21, true, "The best 20 of 21 so far \u{b7} reading the rest\u{2026}", "Лучшие 20 из 21 пока \u{b7} читаем остальное\u{2026}"),
    (200, 1_021, true, "The best 200 of 1,021 so far \u{b7} reading the rest\u{2026}", "Лучшие 200 из 1\u{a0}021 пока \u{b7} читаем остальное\u{2026}"),
];

#[test]
fn the_line_over_what_was_found_takes_its_noun_by_the_whole_in_english_and_in_russian() {
    assert_eq!(i18n::lang(), Lang::En);
    for (shown, all, reading, english, _) in TABLE {
        assert_eq!(found_said(shown, all, reading, false), english, "{shown} of {all}, reading: {reading}");
    }
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (shown, all, reading, _, russian) in TABLE {
        assert_eq!(found_said(shown, all, reading, false), russian, "{shown} из {all}, reading: {reading}");
    }
}
