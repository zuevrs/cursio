//! How the browser stands, in the words of the window (`i18n_other_a`, his A1033): a sentence that is a text of a `const` is asked for where it
//! is said, one with a name or a place in it is the row of the table with that put in, and `problem` carries the first as a whole sentence.
//! The program that is run and the variable that names one are not words of a language. With Russian forced the tests read the real
//! `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn with_english_how_the_browser_stands_is_what_the_code_wrote() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(Standing::NotFound.sentence(), "No Chromium browser was found on this computer");
    assert_eq!(Standing::Chosen { path: PathBuf::from("/opt/brave/brave") }.sentence(), "The browser you chose is used: /opt/brave/brave");
    let problem = Standing::NotFound.problem().expect("no browser, a thing to do");
    assert!(problem.starts_with("No Chromium browser was found on this computer. Install Google Chrome (https://www.google.com/chrome/)"), "{problem}");
    assert!(problem.ends_with("CURSIO_BROWSER=/path/to/it also says which to run"), "{problem}");
}

#[test]
fn with_russian_a_sentence_of_a_const_and_one_with_a_place_in_it_are_rows_of_the_table() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    // The text of a `const`, asked for where the sentence is said.
    assert_eq!(Standing::NotFound.sentence(), "Браузер на основе Chromium на этом компьютере не найден");
    // A sentence with the place put in; the place is a path and stays as it is.
    assert_eq!(Standing::Chosen { path: PathBuf::from("/opt/brave/brave") }.sentence(), "Используется выбранный вами браузер: /opt/brave/brave");
    // `problem` puts the sentence of the const, in the words of the window, at the head of its own sentence; the variable is named as it is.
    let problem = Standing::NotFound.problem().expect("no browser, a thing to do");
    assert!(problem.starts_with("Браузер на основе Chromium на этом компьютере не найден. "), "{problem}");
    assert!(problem.contains("CURSIO_BROWSER=/path/to/it"), "{problem}");
}

#[test]
fn what_decides_how_the_browser_stands_does_not_follow_the_language() {
    let stands = |standing: Standing| (standing.word(), standing.needs_attention());
    let english = [Standing::NotFound, Standing::NotOnThisSystemYet, Standing::Chosen { path: PathBuf::from("/a") }].map(stands);
    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!([Standing::NotFound, Standing::NotOnThisSystemYet, Standing::Chosen { path: PathBuf::from("/a") }].map(stands), english);
    assert_eq!(WINDOWS_PROGRAMS.iter().map(|(_, name)| *name).collect::<Vec<_>>(), ["Google Chrome", "Microsoft Edge", "Brave", "Vivaldi"], "the names that a person calls a browser by are the products'");
}
