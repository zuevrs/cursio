//! The two words under a message that the Thread cuts at its third line, `Show more` and (once it is open) `Show less` (`fold_label` in `src/chat_ui/rows.rs`, the
//! button `msg-fold-N`), in a Russian window. With Russian forced the test reads the real `i18n/ru.tsv`.

use super::*;

#[test]
fn a_russian_window_says_the_words_under_a_message_that_is_cut_in_russian() {
    assert_eq!((text("Show more"), text("Show less")), ("Show more", "Show less"), "an English window says the text of the code");
    let _speaking = forced::speak(Lang::Ru);
    assert_eq!(text("Show more"), "Показать больше");
    assert_eq!(text("Show less"), "Показать меньше");
}
