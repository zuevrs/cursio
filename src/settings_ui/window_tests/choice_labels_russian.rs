//! Settings in Russian: the words of a choice (the words of a track, the rows of a list under a chip) are asked for through the table where they are made (`tr!`), and a word that was
//! written as a bare English literal shows in English in a Russian window although the table has a row for it. The window cannot tell the two apart by looking, so this reads what every
//! page built (`BUILT_LABELS`, the words of each `choices`) with the window speaking Russian, and holds each label up to the table: a label that the table would translate was not
//! translated, because a label that was is a Russian text, which no row has for its key (b4922). The line that a word of a track tells when it is rested on (`BUILT_TIPS`) is held to the table the same way.

use super::*;
use crate::i18n::{self, Lang};

/// The labels that a page may show as they are although the table has a row for them, each with the reason. THE TABLE ONLY SHRINKS: a label that is mended is taken out.
const SHOWN_IN_ENGLISH: &[(&str, &str, &str)] = &[];

#[gpui_kit::test]
fn no_word_of_a_choice_on_any_page_is_an_english_text_that_the_table_would_translate_in_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let everything_on = Config::parse("[notifications]\nenabled = true\n\n[voice]\nenabled = true\n\n[quick_terminal]\nenabled = true\n").expect("a config the test wrote");
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    BUILT_LABELS.with(|built| built.borrow_mut().clear());
    BUILT_TIPS.with(|built| built.borrow_mut().clear());
    for page in Page::ALL {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.items(page, window, cx);
            })
        })
        .expect("the window is open");
    }
    // The pages again with what a switch turns on listed too (the choices that only a page with dictation or the Quick Terminal on builds).
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let chosen = view.chosen;
            view.show(&everything_on, chosen, cx);
        })
    })
    .expect("the window is open");
    for page in Page::ALL {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.items(page, window, cx);
            })
        })
        .expect("the window is open");
    }
    let built: Vec<(String, Vec<String>)> = BUILT_LABELS.with(|built| built.borrow().clone());
    assert!(built.len() > 15, "the pages were built, in Russian: {} choices", built.len());
    assert!(built.iter().map(|(_, words)| words.len()).sum::<usize>() > 40, "and the choices have words");
    let mut faults: Vec<String> = Vec::new();
    for (id, words) in &built {
        for label in words {
            let asked: &'static str = Box::leak(label.clone().into_boxed_str());
            let answer = i18n::text(asked);
            if answer != label.as_str() && !SHOWN_IN_ENGLISH.iter().any(|(row, shown, _)| row == id && shown == label) {
                faults.push(format!("{id}: the word {label:?} is a text of the table (it is {answer:?} there), and it is shown as it is"));
            }
        }
    }
    faults.sort();
    faults.dedup();
    assert!(faults.is_empty(), "a word of a choice that is not asked for through `tr!` (or a row that is no longer needed in SHOWN_IN_ENGLISH):\n{}", faults.join("\n"));
    for (id, shown, why) in SHOWN_IN_ENGLISH {
        assert!(built.iter().any(|(row, words)| row == id && words.iter().any(|word| word == shown)), "{id} {shown:?} is in SHOWN_IN_ENGLISH ({why}) and no page builds it: take the line out");
    }
    // A tip is a text of the window like a label: one that the table has words for and that was handed over as it is stands in English when the word is rested on.
    let tips: Vec<(String, &'static str)> = BUILT_TIPS.with(|built| built.borrow().clone());
    assert!(!tips.is_empty(), "the pages were built with a word that tells a line when it is rested on");
    let untold: Vec<String> = tips
        .iter()
        .filter(|(_, tip)| i18n::text(*tip) != *tip)
        .map(|(id, tip)| format!("{id}: the tip {tip:?} is a text of the table (it is {:?} there), and it is shown as it is", i18n::text(*tip)))
        .collect();
    assert!(untold.is_empty(), "a tip of a word that is not asked for through `tr!`:\n{}", untold.join("\n"));
}
