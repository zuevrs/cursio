//! The button that empties the search of Customize (`customize-search-clear`): it is drawn at the end of the well while there are words in the field, a press empties the field so that
//! the whole list is back, it goes with the words, and the keyboard stays in the field for the next ones. The home that the view looks at is a folder that the test made.

use super::tests::{Stand, type_search};
use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_search_of_customize_has_a_button_that_empties_it_while_there_are_words_in_it(cx: &mut TestAppContext) {
    let stand = Stand::new("search-clear");
    stand.skill(".claude", "review", "Reads a change before it is merged");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-search") && !boxes.has("customize-search-clear"), "nothing is typed, so there is nothing to clear");
    assert!(boxes.has("customize-row-skills-review") && boxes.has("customize-row-skills-pdf"));
    type_search(cx, handle, &view, "forms");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-search-clear"), "words are in the field");
    assert!(boxes.has("customize-row-skills-pdf") && !boxes.has("customize-row-skills-review"), "the words narrow the list");
    // The boxes are told in whole points, so a point and a half is what the same place can differ by.
    let (well, clear) = (boxes.at("customize-search"), boxes.at("customize-search-clear"));
    assert!(
        clear.x >= well.x + well.w / 2.0 && clear.right() <= well.right() + 1.5 && clear.y >= well.y - 1.5 && clear.bottom() <= well.bottom() + 1.5,
        "the button is inside the well, at its right end: {clear:?} {well:?}"
    );
    click(cx, handle, "customize-search-clear");
    let seen = said(cx, &view);
    assert!(seen.contains("customize search: \"\""), "the words are gone: {seen}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-row-skills-review") && boxes.has("customize-row-skills-pdf"), "the whole list is back");
    assert!(boxes.has("customize-search") && !boxes.has("customize-search-clear"), "the button goes with the words and the field stays");
    // The keyboard is in the field still: the next words narrow the list again.
    let focused = cx.update_window(handle, |_, window, cx| view.read(cx).customize_search_focus(cx).is_focused(window)).expect("the window is open");
    assert!(focused, "the keyboard is in the field after the press");
    type_search(cx, handle, &view, "review");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-row-skills-review") && !boxes.has("customize-row-skills-pdf"));
}
