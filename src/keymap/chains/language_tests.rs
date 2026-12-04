//! The hint of a prefix in the language of the window (`i18n_other_a`, his A1033): the words of a choice are the text of the table's row,
//! asked for where the choice is made, and the one line for the four arrows keeps the English `Focus pane` as its key. With Russian forced
//! the test reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

fn tmux() -> Armed {
    Armed::of(&KeysConfig { prefix: Some("ctrl-b".to_string()), ..KeysConfig::default() })
}

#[test]
fn the_four_arrows_are_one_line_in_the_words_of_the_window_and_stay_in_the_order_up_down_left_right() {
    assert_eq!(i18n::lang(), Lang::En);
    let english = tmux().choices();
    let focus = english.iter().find(|choice| choice.words == "Focus pane").expect("the four arrows are one line");
    assert_eq!(focus.keys, ARROWS, "up, down, left, right");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let russian = tmux().choices();
    assert_eq!(russian.len(), english.len(), "no line is lost or doubled by the words");
    let focus = russian.iter().find(|choice| choice.words == "Фокус на панель").expect("the family is found by its words in Russian too");
    assert_eq!(focus.keys, ARROWS, "the arrows are put in order for the line that stands for the family, whatever its words are");
    assert!(russian.iter().all(|choice| choice.words != "Focus pane"));
    // What is pressed is the same in every language: only the words of a line follow it.
    let keys = |lines: &[Choice]| lines.iter().map(|choice| choice.keys.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&russian), keys(&english));
}
