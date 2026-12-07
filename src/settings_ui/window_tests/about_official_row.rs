//! The row `Official build` of the About page (`about_page.rs`, `update_check/official.rs`): it is a row of the page, the search finds it, it follows what the check found out and
//! stands off while the look for updates is off. The windows are GPUI's test platform: nothing is asked of GitHub and no record is read.

use super::about_page::{Tone, official_says};
use super::*;
use crate::update_check::official::{Standing, Verdict};

/// Every standing that the row can be in.
fn all_standings() -> Vec<Standing> {
    let mut all = vec![Standing::Off, Standing::NoKey, Standing::Waiting, Standing::Trouble, Standing::NotNewest];
    all.extend([Verdict::Verified, Verdict::Different, Verdict::NotCovered, Verdict::Unsigned, Verdict::Refused].map(Standing::Is));
    all
}

/// What the page says under the title of the row, as a search reads it.
fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    rows.into_iter().find(|row| row.0 == tr!("Official build")).expect("the row of the check is a row of the page").1
}

/// The window tells the page what the check found out, as it reads it from the record when the page is opened.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, standing: Standing) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.official = standing;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn the_page_has_the_row_and_the_search_finds_it_by_what_a_person_asks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-official"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    assert!(rows.iter().any(|row| row.0 == tr!("Official build")), "{rows:?}");
    for typed in ["official build", "checksum", "signature"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(typed, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found: Vec<&str> = cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).filter(|(page, _)| *page == Page::About).map(|(_, title)| title).collect());
        assert!(found.contains(&tr!("Official build")), "{typed:?} finds the row: {found:?}");
    }
}

#[gpui_kit::test]
fn each_standing_of_the_check_has_words_of_its_own_and_the_page_keeps_the_row_for_all_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let mut said = std::collections::HashSet::new();
    for standing in all_standings() {
        told(cx, &view, standing);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("about-official"), "{standing:?}: {:?}", boxes.0.keys().collect::<Vec<_>>());
        let line = detail(cx, &view);
        assert!(!line.is_empty() && said.insert(line.clone()), "{standing:?} has words that no other standing has: {line:?}");
    }
}

#[test]
fn only_a_verified_build_is_told_in_the_good_tone_and_only_one_that_is_not_the_published_one_in_the_bad() {
    for standing in all_standings() {
        let (detail, word, tone) = official_says(standing);
        assert!(!detail.is_empty() && !word.is_empty(), "{standing:?}");
        let expected = match standing {
            Standing::Is(Verdict::Verified) => Tone::Good,
            Standing::Is(Verdict::Different | Verdict::Refused) => Tone::Bad,
            _ => Tone::Plain,
        };
        assert_eq!(tone, expected, "{standing:?}");
    }
    // A build that was not checked is never said to be verified, whatever the reason, and a verified one never says it was not.
    let word_of = |standing| official_says(standing).1;
    for standing in all_standings() {
        if !matches!(standing, Standing::Is(Verdict::Verified)) {
            assert_ne!(word_of(standing), word_of(Standing::Is(Verdict::Verified)), "{standing:?}");
        }
    }
}

#[gpui_kit::test]
fn the_row_stands_off_while_the_look_for_updates_is_off(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, _handle, view) = settings_window(cx, Page::About, &off);
    assert_eq!(cx.update(|cx| view.read(cx).about.official), Standing::Off);
}

#[gpui_kit::test]
fn the_row_waits_for_the_first_answer_while_the_look_for_updates_is_on(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::About, &Config::default());
    assert_eq!(cx.update(|cx| view.read(cx).about.official), Standing::Waiting);
}
