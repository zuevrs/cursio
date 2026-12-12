//! The one row of the extended palette stands on the Appearance page, after the block of the looks (b5001, his A1119, then his A1394: one row, not a row in the card of each strip), and the Terminal page has
//! none; a search that finds it takes the page to the row and lights it. DELETED, as the picture it pinned is gone: that each of two rows stood inside the card of its own strip, under the strip, at every width of
//! the window (a look; the rows are not in the cards any more).

use super::*;
use std::time::Duration;

/// The probe of the row and its switch.
const ROW: (&str, &str) = ("settings-row-extended-palette", "extended-palette");

#[gpui_kit::test]
fn the_terminal_page_has_no_such_row_and_the_search_does_not_list_it_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.has(ROW.0) && !boxes.has(ROW.1), "the Terminal page draws nothing of the extended palette now");
    let planned: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Terminal)).into_iter().map(|(title, ..)| title).collect();
    let on_appearance: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance)).into_iter().map(|(title, ..)| title).collect();
    assert!(!planned.contains(&"Extended palette"), "not in the search table of the Terminal page: {planned:?}");
    assert!(on_appearance.contains(&"Extended palette"), "in the search table of the Appearance page: {on_appearance:?}");
}

#[gpui_kit::test]
fn a_search_for_it_takes_the_page_to_the_row_and_lights_that_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("Extended palette", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let hits = cx.update(|cx| view.read(cx).results_shown.clone());
    let at = hits.iter().position(|(page, found, _)| *page == Page::Appearance && *found == "Extended palette").unwrap_or_else(|| panic!("the row is found on Appearance: {hits:?}"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(Duration::from_millis(500));
    let boxes = drawn(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Appearance, "the search went to the Appearance page");
    let (lit, row) = (boxes.at("settings-lit"), boxes.at(ROW.0));
    assert!(lit.middle() > row.y - 1.0 && lit.middle() < row.bottom() + 1.0, "the light {lit:?} is on the row {row:?}");
}
