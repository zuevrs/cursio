//! A count said "of" a whole (`200 of 1,432 files`) takes its noun by the whole and not by the part: `of 21 files` is `из 21 файла` in Russian, and the form is told by the last
//! digits of the whole (21, 22, 25, 101, 111), as it is for a count that stands alone.

use super::*;
use crate::i18n::{self, Lang};

/// (the part, the whole, what English says, what Russian says): the thousands are told apart in both numbers, with a no-break space in Russian.
const TABLE: [(usize, usize, &str, &str); 14] = [
    (1, 2, "1 of 2 files", "1 из 2 файлов"),
    (1, 4, "1 of 4 files", "1 из 4 файлов"),
    (1, 5, "1 of 5 files", "1 из 5 файлов"),
    (1, 11, "1 of 11 files", "1 из 11 файлов"),
    (1, 21, "1 of 21 files", "1 из 21 файла"),
    (1, 22, "1 of 22 files", "1 из 22 файлов"),
    (1, 25, "1 of 25 files", "1 из 25 файлов"),
    (1, 101, "1 of 101 files", "1 из 101 файла"),
    (1, 111, "1 of 111 files", "1 из 111 файлов"),
    (200, 1_021, "200 of 1,021 files", "200 из 1\u{a0}021 файла"),
    (200, 1_432, "200 of 1,432 files", "200 из 1\u{a0}432 файлов"),
    (3_000, 3_001, "3,000 of 3,001 files", "3\u{a0}000 из 3\u{a0}001 файла"),
    (3_000, 3_012, "3,000 of 3,012 files", "3\u{a0}000 из 3\u{a0}012 файлов"),
    (3_000, 12_000_021, "3,000 of 12,000,021 files", "3\u{a0}000 из 12\u{a0}000\u{a0}021 файла"),
];

#[test]
fn a_part_of_a_cut_list_is_said_with_the_noun_that_goes_with_the_whole() {
    assert_eq!(i18n::lang(), Lang::En);
    for (shown, whole, english, _) in TABLE {
        assert_eq!(ship_view::changes_count_words(shown, whole - shown), english, "{shown} of {whole}");
    }
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (shown, whole, _, russian) in TABLE {
        assert_eq!(ship_view::changes_count_words(shown, whole - shown), russian, "{shown} из {whole}");
    }
}

#[test]
fn a_whole_list_says_its_count_and_one_file_more_than_is_kept_is_told() {
    assert_eq!(ship_view::changes_count_words(0, 0), "0 files");
    assert_eq!(ship_view::changes_count_words(3_000, 0), "3,000 files");
    assert_eq!(ship_view::changes_count_words(3_000, 1), "3,000 of 3,001 files");
}
