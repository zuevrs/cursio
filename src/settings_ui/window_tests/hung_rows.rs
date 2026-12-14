//! The rows that hang on another setting (`hung.rs`), as the pages, the search and the palette meet them: while the setting a row hangs on stands the other way the row is not on its page, the search does not
//! find it and the palette has no door to it; with that setting right the row is on the page and both find it. What a row does when it is there is the business of the test file of its own topic.

use super::*;
use crate::settings_ui::{hung, rows};

/// The titles of the rows that `page` draws for the settings the window was opened with, the folds taken apart: what a person who opens `More` finds.
pub(super) fn row_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            flat_items(view.items(page, window, cx))
                .iter()
                .filter_map(|item| match item {
                    Item::Row(row) | Item::Pointer(row) => Some(row.title),
                    _ => None,
                })
                .collect()
        })
    })
    .expect("the window is open")
}

/// The words under the row called `title` on `page`, when the page draws the row (an empty string for a row that has none).
pub(super) fn row_detail(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page, title: &str) -> Option<String> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            flat_items(view.items(page, window, cx)).iter().find_map(|item| match item {
                Item::Row(row) if row.title == title => Some(row.detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default()),
                _ => None,
            })
        })
    })
    .expect("the window is open")
}

/// The ways the settings can stand for the rows of the table: as they come, with every master right, and with every master the other way.
fn ways() -> [(&'static str, Config); 3] {
    [("at the start", Config::default()), ("with every master right", hung::every_row_drawn()), ("with every master the other way", hung::every_row_left_out())]
}

#[gpui_kit::test]
fn a_row_of_the_table_is_on_its_page_exactly_while_the_setting_it_hangs_on_stands_right(cx: &mut TestAppContext) {
    let _guard = lock_window();
    for (way, config) in ways() {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for page in [Page::Terminal, Page::Appearance] {
            let titles = row_titles(cx, handle, &view, page);
            for row in hung::HUNG.iter().filter(|row| row.page == page) {
                assert_eq!(titles.contains(&row.title), (row.stands)(&config), "{way}: `{}` is on its page while what it hangs on stands right and not otherwise: {titles:?}", row.title);
            }
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn the_search_finds_a_row_that_hangs_on_a_setting_exactly_while_the_page_draws_it(cx: &mut TestAppContext) {
    let _guard = lock_window();
    for (way, config) in ways() {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for row in hung::HUNG {
            let found = cx.update(|cx| view.read(cx).found_rows(row.title));
            let found = found.iter().any(|hit| hit.page == row.page && hit.title == row.title);
            assert_eq!(found, (row.stands)(&config), "{way}: a search for `{}` finds the row exactly while its page draws it", row.title);
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[test]
fn the_palette_has_a_door_to_a_row_that_hangs_on_a_setting_exactly_while_the_page_draws_it() {
    let mut with_a_door = 0;
    for (way, config) in ways() {
        let doors = rows::listed_for(&config);
        for row in hung::HUNG {
            let in_the_table = rows::listed().iter().any(|door| door.page == row.page && door.title == row.title);
            let has_a_door = doors.iter().any(|door| door.page == row.page && door.title == row.title);
            assert_eq!(has_a_door, in_the_table && (row.stands)(&config), "{way}: the door to `{}` is there exactly while its page draws the row", row.title);
            with_a_door += usize::from(has_a_door);
        }
    }
    // Mended to the NEW fact (the pack of fewer rows): the rows that hung on the line round the pane in front, on the fade and on the sheet are controls of one row each now, so the table has fewer
    // rows that wait on a setting and the count of those with a door is six and was over ten.
    assert!(with_a_door > 4, "most rows of the table are rows that the palette opens Settings at: {with_a_door}");
}

#[gpui_kit::test]
fn a_door_to_a_row_that_the_page_does_not_draw_opens_the_page_and_lights_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    assert!(!hung::drawn(&Config::default(), Page::Terminal, "Overscroll"), "the row is not drawn while the scrolling is not smooth");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_setting_row(Page::Terminal, "Overscroll", Some("terminal"), window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(!told.contains("lit:"), "no row is lit where the page has no such row: {told}");
}
