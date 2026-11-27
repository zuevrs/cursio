//! The page `Places` in its window (b2703): a block for each place of the table that the host checks (`plugin_host::places::TABLE`), the rows of each in the order of the table, the id and the
//! words of a place found by the search, and every row whole in the narrowest window. What the page is made of is read in `places_page_tests.rs`.

use super::welcome_settings::narrow;
use super::*;
use crate::plugin_host::places;

/// The page, opened as the window's first: the card has risen when this returns (its 120 ms arrival would put a box a fraction of a point off).
fn page(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Places, &Config::default());
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    (guard, handle, view)
}

/// The probe names of a place's rows, in the order of its block: how it is filled, the permission, and one for each limit.
fn probes_of(place: &places::Place) -> Vec<String> {
    let slug = place.id.replace('.', "-");
    let mut names = vec![format!("place-{slug}-fill"), format!("place-{slug}-permission")];
    names.extend((0..(place.limits)().len()).map(|at| format!("place-{slug}-limit-{at}")));
    names
}

#[gpui_kit::test]
fn the_page_has_a_block_for_each_place_of_the_table_in_its_order_with_the_word_it_asks_and_every_limit(cx: &mut TestAppContext) {
    let (_guard, handle, view) = page(cx);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("page-places"), "the page has its row in the list: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let mut over = f32::MIN;
    for place in &places::TABLE {
        for name in probes_of(place) {
            let spot = boxes.at(&name);
            assert!(spot.y > over, "{name} follows the one before it, in the order of the table: {spot:?} after {over}");
            over = spot.y;
        }
    }
    // The permission row of each place says the word, and the row of how it is filled says where.
    let told = said(cx, &view);
    assert!(told.contains("page: places\n"), "{told}");
    // Mended to the new fact (b2607): the table has the line under the field and the item of a pane's menu after the chip, and the page says every row of it.
    let ids = places::TABLE.iter().map(|place| place.id).collect::<Vec<_>>().join(", ");
    assert!(told.contains(&format!("  places: {ids}\n")) && ids.starts_with("thread.background, pane.chip, "), "the page says its places to a script, in the order of the table: {told}");
    assert!(told.contains("  place thread.background: filled by manifest [[backgrounds]]; permission places; limits 8\n"), "{told}");
    assert!(told.contains("  place pane.chip: filled by call; permission places; limits 7\n"), "{told}");
}

#[gpui_kit::test]
fn the_search_finds_a_place_by_its_id_by_how_it_is_filled_and_by_the_words_of_a_permission(cx: &mut TestAppContext) {
    let (_guard, handle, view) = page(cx);
    for (query, title) in [
        ("thread.background", "How thread.background is filled"),
        ("pane.chip", "How pane.chip is filled"),
        ("ui.place.set", "How pane.chip is filled"),
        ("backgrounds", "How thread.background is filled"),
        ("capabilities", "Permission for pane.chip"),
        ("permission", "Permission for thread.background"),
        ("parallax", "Parallax of a scene, on each axis"),
        ("tip", "Tip of the chip"),
        ("picture", "Size of a picture"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, found, ..)| *page == Page::Places && *found == title), "{query:?} finds {title:?} on the page: {found:?}");
    }
}

#[gpui_kit::test]
fn the_dump_of_another_page_says_nothing_of_the_places(cx: &mut TestAppContext) {
    let (_guard, handle, view) = page(cx);
    assert!(said(cx, &view).contains("  places: "), "the page is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Plugins, window, cx))).expect("the window is open");
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(!told.contains("  places: ") && !told.contains("  place "), "a page that is not open does not tell its rows: {told}");
}

#[gpui_kit::test]
fn in_the_narrowest_window_every_row_is_whole_and_the_words_under_a_title_stay_in_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = page(cx);
    let boxes = narrow(cx, handle, 560.0, 900.0);
    let body = boxes.at("settings-body");
    assert!(body.w < 560.0 && body.w > 300.0, "the page is drawn in the narrow window: {body:?}");
    for place in &places::TABLE {
        for name in probes_of(place) {
            let spot = boxes.at(&name);
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} is not whole in {body:?}");
        }
    }
}
