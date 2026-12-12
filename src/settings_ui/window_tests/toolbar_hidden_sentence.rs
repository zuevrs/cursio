//! The row `Toolbar` of the Appearance page: with `Hidden` chosen, the sentence that says how the bar comes back (the palette's `Reveal toolbar`) is drawn under the row, where a person reads it, and not only
//! when the row is rested on. The two other choices keep their sentence as a tip on the name, so no line is drawn for them.

use super::*;
use crate::config::ChromeShows;

/// Whether the page draws the sentence of the row `Toolbar` under it, and the sentence the row has, with the window opened for `way`. The window is let go when this returns, so one test can ask for each way in turn.
fn toolbar_words(cx: &mut TestAppContext, way: ChromeShows) -> (bool, Option<String>) {
    let config = Config { chrome: Some(way), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let drawn_under = drawn(cx, handle).has("settings-words-toolbar");
    let sentence = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                flat_items(view.items(Page::Appearance, window, cx)).iter().find_map(|item| match item {
                    Item::Row(row) if row.title == "Toolbar" => Some(row.detail.as_ref().map(|(words, _)| words.to_string())),
                    _ => None,
                })
            })
        })
        .expect("the window is open")
        .expect("the page has the row");
    (drawn_under, sentence)
}

#[gpui_kit::test]
fn the_way_back_from_hidden_is_drawn_under_the_row_and_the_other_choices_draw_no_line(cx: &mut TestAppContext) {
    let (drawn_under, sentence) = toolbar_words(cx, ChromeShows::Hidden);
    assert!(drawn_under, "the sentence of Hidden is drawn under the row");
    assert!(sentence.is_some_and(|words| words.contains("Reveal toolbar")), "and it says how the bar comes back");
    for way in [ChromeShows::Always, ChromeShows::Hover] {
        let (drawn_under, sentence) = toolbar_words(cx, way);
        assert!(!drawn_under, "{way:?}: no sentence is drawn under the row");
        assert!(sentence.is_some(), "{way:?}: the sentence is still the tip on the name");
    }
}
