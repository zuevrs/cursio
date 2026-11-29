//! What a screen reader is told of the choices on the pages of the Settings (`controls::announce_choice`): each card of the theme and of where the tabs stand, and each row of a list that is
//! open, says its words and whether it is the one that is chosen. GPUI's tree of the window for a screen reader cannot be read in a test, so what is read is the list of the choices that
//! were given to it while the frames were drawn (`controls::spoken_choices`). Nothing is started and nothing is written.

use super::cursor_rows::into_view;
use super::*;
use std::collections::BTreeSet;

/// The distinct `(words, chosen)` pairs that the frames since the last `forget_spoken` gave to a screen reader.
fn heard() -> BTreeSet<(String, bool)> {
    controls::spoken_choices().into_iter().collect()
}

#[gpui_kit::test]
fn the_cards_of_the_theme_and_of_the_tabs_say_which_one_is_chosen(cx: &mut TestAppContext) {
    let config = Config::default();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    controls::forget_spoken();
    drawn(cx, handle);
    let seen = heard();
    // The window starts on Auto, and the tabs are where the file puts them: four cards, one for each place (MENDED to the new fact, his A1163d: the cards Horizontal and Vertical are gone).
    use crate::config::TabsPlace::{Bottom, Left, Right, Top};
    let place = crate::config::TabsPlace::of(&config);
    let places = [("Top", Top), ("Bottom", Bottom), ("Left", Left), ("Right", Right)].map(|(words, at)| (words, place == at));
    for (words, chosen) in [("Dark", false), ("Light", false), ("Auto", true)].into_iter().chain(places) {
        assert!(seen.contains(&(words.to_string(), chosen)), "{words} says {chosen}: {seen:?}");
    }
    // The theme is Dark now: the card that was chosen says it is not, and the one that is chosen says it is.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Dark, cx))).unwrap();
    controls::forget_spoken();
    drawn(cx, handle);
    let seen = heard();
    assert!(seen.contains(&("Dark".to_string(), true)), "Dark is chosen now: {seen:?}");
    assert!(seen.contains(&("Auto".to_string(), false)), "and Auto is not: {seen:?}");
    assert!(!seen.contains(&("Auto".to_string(), true)), "two cards of the theme are not both chosen: {seen:?}");
    controls::forget_spoken();
}

#[gpui_kit::test]
fn the_rows_of_an_open_list_say_which_word_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    into_view(cx, handle, &view, "select-option-as-meta");
    controls::forget_spoken();
    drawn(cx, handle);
    let closed = heard();
    click(cx, handle, "select-option-as-meta");
    controls::forget_spoken();
    drawn(cx, handle);
    let open = heard();
    let said = |seen: &BTreeSet<(String, bool)>, word: &str| seen.contains(&(word.to_string(), true)) || seen.contains(&(word.to_string(), false));
    // The five words of the Option key's list: while it is shut its rows are not drawn, and when it is open each is said with whether it is the chosen.
    let words = ["Alt", "Special", "Left", "Right", "Auto"];
    assert!(!said(&closed, "Special"), "the shut list says nothing of its rows: {closed:?}");
    for word in words {
        assert!(said(&open, word), "{word} is said with whether it is the chosen: {open:?}");
    }
    assert!(words.iter().any(|word| open.contains(&(word.to_string(), true))), "and one of them is the chosen: {open:?}");
    controls::forget_spoken();
}
