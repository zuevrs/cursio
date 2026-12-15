//! The word under the list of Sessions that says how many rows the filter leaves out writes its count the way the counts above it are written: the thousands told apart, with a comma in
//! English and a no-break space in Russian.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn the_rows_that_the_filter_leaves_out_are_counted_with_their_thousands_told_apart() {
    // (the count, what English says, what Russian says).
    let table = [
        (1, "1 hidden", "Скрыто: 1"),
        (2, "2 hidden", "Скрыто: 2"),
        (999, "999 hidden", "Скрыто: 999"),
        (1_000, "1,000 hidden", "Скрыто: 1\u{a0}000"),
        (2_048, "2,048 hidden", "Скрыто: 2\u{a0}048"),
        (1_234_567, "1,234,567 hidden", "Скрыто: 1\u{a0}234\u{a0}567"),
    ];
    assert_eq!(i18n::lang(), Lang::En);
    for (count, english, _) in table {
        assert_eq!(session_hidden::hidden_words(count), english, "{count}");
    }
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, _, russian) in table {
        assert_eq!(session_hidden::hidden_words(count), russian, "{count}");
    }
}
