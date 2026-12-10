//! A count of one line is a singular (the places that `counted_nouns.rs` did not reach): the rows of a card that stand for lines that are not shown, the head of a hunk and the line
//! under a long list of models were sentences with a hole in them, so one line read `1 unchanged lines`, `+1 lines` and `1 more models`.

use super::*;
use crate::i18n::Lang;

#[test]
fn the_rows_of_a_card_for_lines_that_are_not_shown_say_a_line_when_it_is_one_and_lines_when_it_is_any_other_count() {
    assert_eq!(rows::gap_words(&Detail::Skip(1)), Some("1 unchanged line".to_string()));
    assert_eq!(rows::gap_words(&Detail::More(1)), Some("1 more line".to_string()));
    assert_eq!(rows::gap_words(&Detail::Left(1)), Some("1 line left out".to_string()));
    assert_eq!(rows::gap_words(&Detail::Skip(2)), Some("2 unchanged lines".to_string()));
    assert_eq!(rows::gap_words(&Detail::More(2)), Some("2 more lines".to_string()));
    assert_eq!(rows::gap_words(&Detail::Left(2)), Some("2 lines left out".to_string()));
}

#[test]
fn the_head_of_a_hunk_and_the_end_of_a_list_of_models_say_one_in_the_singular_too() {
    assert_eq!(rich::skip_words(1), "+1 line");
    assert_eq!(rich::skip_words(2), "+2 lines");
    assert_eq!(model_search::more_words(1), "1 more model; type to narrow the list");
    assert_eq!(model_search::more_words(2), "2 more models; type to narrow the list");
}

#[test]
fn the_russian_rows_of_these_lines_are_counted_nouns_that_say_the_same_words_for_every_number() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for count in [1, 2, 5, 21] {
        assert_eq!(rows::gap_words(&Detail::Skip(count)), Some(format!("Неизменённых строк: {count}")));
        assert_eq!(rows::gap_words(&Detail::More(count)), Some(format!("Ещё строк: {count}")));
        assert_eq!(rows::gap_words(&Detail::Left(count)), Some(format!("Пропущено строк: {count}")));
        assert_eq!(rich::skip_words(count), format!("+{count} стр."));
        assert_eq!(model_search::more_words(count), format!("Ещё моделей: {count}; введите часть названия"));
    }
}
