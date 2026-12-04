//! What the Settings page says beside a selection colour that is not used, in the language of the window (`i18n_other_c`, his A1033): the two numbers are made to one place of the
//! decimals first, and the finished pieces are put into one sentence with two holes, so that the words of a table can say the sentence in the order of their language. With Russian
//! forced the test reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn a_colour_that_is_left_out_says_its_two_numbers_to_one_place_in_the_sentence_of_the_language() {
    let on_pane = LeftOut { read: 2.349, least: 3.0, against: Against::Pane };
    let text_on_pane = LeftOut { read: 1.04, least: 4.5, against: Against::PaneText };
    assert_eq!(on_pane.words(), "Reads 2.3 to 1 on the pane; needs 3.0. The look's own fill is used");
    assert_eq!(text_on_pane.words(), "The pane's text reads 1.0 to 1 on it; needs 4.5. The look's own fill is used");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(on_pane.words(), "Контраст 2.3 к 1 на панели, нужно 3.0. Используется заливка самой темы");
    // Mended to the new fact: the second sentence has its row now, and its two numbers are put in by their names, made to one place before.
    assert_eq!(text_on_pane.words(), "Контраст текста панели на нём 1.0 к 1, нужно 4.5. Используется заливка самой темы");
    // A sentence that has no row is English with its numbers put in, never the numbers of the English one: the holes are named, and the pieces are made before.
    let (read, least) = ("1.0", "4.5");
    let names: [(&str, &dyn std::fmt::Display); 2] = [("read", &read), ("least", &least)];
    assert_eq!(i18n::told("A flurb of {read} against {least}", &[], &names), "A flurb of 1.0 against 4.5");
}
