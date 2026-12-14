//! The list of pages at a window 600 points high, taken to the end of its scroll: it ends on a whole row, the last page, inside the box that scrolls and over the way to the file, and no
//! row of a page or line of the fold is cut in two by the foot of the list. The card of such a window is lower than the list of pages, so the list scrolls; what the wheel can take it to is its end.
//! Mended to the new fact (one card for each agent): the Accounts page has no row in the list, so the list is a row shorter and no longer scrolls at 640 points; the window is 600 points high, where it does.
//! (The list unscrolled is cut by its foot wherever a row falls there: that is what a scroll is, and the fade at the foot, `page_list_fades`, says that it goes on.)
//! MENDED to the NEW fact (the calm list): the nine entries fit a window of this height without a scroll, so the test opens the window on a page that is behind the fold `Advanced`, which makes the
//! list all of its pages; the names of the groups that it also looked at are gone with the groups.

use super::welcome_settings::narrow;
use super::*;

/// The row of a page as the last frame drew it.
fn row(boxes: &Drawn, page: Page) -> Spot {
    boxes.at(&format!("page-{}", page.name()))
}

#[gpui_kit::test]
fn at_600_points_the_list_of_pages_taken_to_its_end_has_its_last_row_whole_over_the_file_link_and_cuts_nothing_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let top = narrow(cx, handle, 900.0, 600.0);
    let longer = cx.update(|cx| f32::from(view.read(cx).pages_scroll.max_offset().y));
    assert!(longer > 1.0, "the list is longer than its place in the card of a window 600 high, so it scrolls: {longer}; the pages at the top: {:?}", row(&top, Page::General));

    // The wheel takes the list as far as it goes: its end.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.pages_scroll.set_offset(gpui_kit::point(px(0.0), px(-longer)));
            cx.notify();
        })
    });
    drawn(cx, handle);
    drawn(cx, handle);
    let end = drawn(cx, handle);
    let (offset, most, viewport) = cx.update(|cx| {
        let scroll = &view.read(cx).pages_scroll;
        let bounds = scroll.bounds();
        (f32::from(scroll.offset().y), f32::from(scroll.max_offset().y), (crate::scale::design(f32::from(bounds.top())), crate::scale::design(f32::from(bounds.bottom()))))
    });
    let (search, link) = (end.at("search"), end.at("open-config"));
    let listed = Page::listed_pages();
    let last = *listed.last().expect("pages are listed");
    let (about, first) = (row(&end, last), row(&end, listed[0]));
    let reading = format!("scrolled to {offset} of {most}; the box of the list from {} to {}, the search {search:?}, the file link {link:?}, the last page {about:?}, the first {first:?}", viewport.0, viewport.1);

    // The last page is the last row of the list, and it is whole: inside the box that scrolls (which reports itself a half point in at each edge), under the search and over the file link.
    assert!(about.bottom() <= viewport.1 + 1.0, "the last page ends inside the box of the list: {reading}");
    assert!(about.bottom() <= link.y + 0.5, "the last page ends over the file link: {reading}");
    assert!(about.y >= search.bottom() - 0.5, "and begins under the search: {reading}");

    // What the foot of the list cuts in two is neither the line of the fold nor the row of a page: every one that begins over the foot ends over it.
    let mut cut = Vec::new();
    for (name, spot) in [("page-advanced".to_string(), end.at("page-advanced"))].into_iter().chain(listed.iter().map(|page| (format!("page-{}", page.name()), row(&end, *page)))) {
        if spot.y < viewport.1 - 1.0 && spot.bottom() > viewport.1 + 1.0 {
            cut.push((name, spot));
        }
    }
    assert!(cut.is_empty(), "the foot of the list cuts {cut:?}: {reading}");
}
