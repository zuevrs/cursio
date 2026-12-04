//! The page of the two interface styles lists them by names that are said in the words of the window, as the Settings, the sheet of Customize and the menu of the app say them: a Russian window
//! reads `Классический` and `Стеклянный` there, not the English text of the code.

use super::*;
use crate::config::InterfaceStyle;
use crate::i18n::Lang;

fn titles() -> [String; 2] {
    [Entry::style(InterfaceStyle::Classic, false).title, Entry::style(InterfaceStyle::Glass, true).title]
}

#[test]
fn the_two_styles_are_listed_by_the_names_that_the_window_says_them_by() {
    assert_eq!(titles(), ["Classic", "Glass"]);
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(titles(), ["Классический", "Стеклянный"]);
}
