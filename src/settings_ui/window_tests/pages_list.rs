//! In a window that is wide but low the list of pages at the left scrolls, and it is taken to the page that is open (P3-17 of the third
//! audit: at 900 x 420 the list ended at Agents with no sign of the six pages under it, and after a jump from the search to Computers
//! the list stayed where it was, so the page that was open was not in it and no row was lit).
//!
//! Mended to the new fact (build242, item 3): the first page of the list is General now and was Appearance, and every `Page::General` below is the page
//! that these tests mean by the first one, at the top of the list. The first page is brought in with the name of its group, which stands over it
//! (item 2), so a jump back to it is a jump to the very top of the list.

use super::welcome_settings::narrow;
use super::*;

/// Where a page's row is, as the boxes of the last frame say.
fn row(boxes: &Drawn, page: Page) -> Spot {
    boxes.at(&format!("page-{}", page.name()))
}

fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> Drawn {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
    // One frame knows where each row stands, the next is the one that is brought to the page.
    drawn(cx, handle);
    drawn(cx, handle);
    drawn(cx, handle)
}

#[gpui_kit::test]
fn in_a_low_window_the_list_of_pages_is_taken_to_the_page_that_is_open_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // MENDED to the NEW fact (the calm list): the nine entries fit, and the pages that this test is about stand behind the fold `Advanced`, so the fold is open first.
    open_list_fold(cx, &view);
    let low = narrow(cx, handle, 900.0, 420.0);
    let link = low.at("open-config");
    // The pages under the room of the list are laid out below the file link, where nothing shows them. (Mended to the new fact, build33_update_notices,
    // u4: the last page is About now, Plugins is the one before it, and both are under the list.)
    assert!(row(&low, Page::Plugins).y >= link.y, "at 900 x 420 the pages at the foot are under the list: {:?} {link:?}", row(&low, Page::Plugins));
    assert!(row(&low, Page::About).y >= link.y, "at 900 x 420 the last page is under the list: {:?} {link:?}", row(&low, Page::About));
    assert!(row(&low, Page::General).bottom() <= link.y, "the first is in it");

    // A jump to the last page (what a result of the search does) takes the list to it: its row is in the list and over the file link.
    let after = go(cx, handle, &view, Page::About);
    let (about, link) = (row(&after, Page::About), after.at("open-config"));
    assert!(about.y >= 0.0 && about.bottom() <= link.y + 0.5, "the open page is in the list: {about:?} over the file link {link:?}");
    // The one before it comes in with a jump of its own.
    let after = go(cx, handle, &view, Page::Plugins);
    let (plugins, link) = (row(&after, Page::Plugins), after.at("open-config"));
    assert!(plugins.y >= 0.0 && plugins.bottom() <= link.y + 0.5, "{plugins:?} over the file link {link:?}");
    // Computers is in the middle of the list: a jump to it brings it in too.
    let after = go(cx, handle, &view, Page::Computers);
    let (computers, link) = (row(&after, Page::Computers), after.at("open-config"));
    assert!(computers.y >= 0.0 && computers.bottom() <= link.y + 0.5, "{computers:?} over the file link {link:?}");
    // And back to the first page, which is at the top of the list again.
    let back = go(cx, handle, &view, Page::General);
    assert!(row(&back, Page::General).y >= back.at("search").bottom() - 0.5, "{:?}", row(&back, Page::General));
    assert!(row(&back, Page::General).bottom() <= back.at("open-config").y);
}

#[gpui_kit::test]
fn in_a_window_that_is_high_enough_the_list_does_not_move(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let tall = narrow(cx, handle, 900.0, 900.0);
    let first = row(&tall, Page::General).y;
    let after = go(cx, handle, &view, Page::About);
    assert!(same(row(&after, Page::General).y, first), "all the pages fit: nothing scrolls ({first} -> {})", row(&after, Page::General).y);
    assert!(row(&after, Page::About).bottom() <= after.at("open-config").y);
}

#[test]
fn a_list_goes_on_above_when_it_was_taken_up_and_below_when_it_can_go_further() {
    assert_eq!(page_list_edges(0.0, 0.0), (false, false), "it fits");
    assert_eq!(page_list_edges(0.0, 120.0), (false, true), "at the top of a list that is longer");
    assert_eq!(page_list_edges(-60.0, 120.0), (true, true), "in the middle");
    assert_eq!(page_list_edges(-120.0, 120.0), (true, false), "at the foot");
    assert_eq!(page_list_edges(-0.5, 0.5), (false, false), "a half point is not a row that goes on");
}

#[gpui_kit::test]
fn the_list_of_pages_in_a_low_window_goes_on_below_at_first_and_above_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // MENDED to the NEW fact (the calm list): the nine entries fit a low window and say nothing of a list that goes on, so the fold `Advanced` is open first and the list is all of the pages.
    open_list_fold(cx, &view);
    narrow(cx, handle, 900.0, 420.0);
    let edges = |cx: &mut TestAppContext| {
        view.read_with(cx, |view, _| page_list_edges(f32::from(view.pages_scroll.offset().y), f32::from(view.pages_scroll.max_offset().y)))
    };
    assert_eq!(edges(cx), (false, true), "the first page is open and seven are under the last row that fits (six before the About page)");
    go(cx, handle, &view, Page::About);
    assert_eq!(edges(cx), (true, false), "the last page is open (About, since build33_update_notices, u4; Plugins was): the list was taken to its foot");
    go(cx, handle, &view, Page::General);
    assert_eq!(edges(cx), (false, true), "and back to the top");
    let tall = narrow(cx, handle, 900.0, 900.0);
    drop(tall);
    assert_eq!(edges(cx), (false, false), "a window that holds every page has nothing to say");
}
