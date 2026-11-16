//! The list of pages at a window 640 points high, taken to the end of its scroll: it ends on a whole row, the last page, inside the box that scrolls and over the way to the file, and no name of
//! a group or row of a page is cut in two by the foot of the list. The card of such a window is lower than the list of pages, so the list scrolls; what the wheel can take it to is its end.
//! (The list unscrolled is cut by its foot wherever a row falls there: that is what a scroll is, and the fade at the foot, `page_list_fades`, says that it goes on.)

use super::welcome_settings::narrow;
use super::*;

/// The row of a page as the last frame drew it.
fn row(boxes: &Drawn, page: Page) -> Spot {
    boxes.at(&format!("page-{}", page.name()))
}

/// The name of a group, as it is drawn over its first page.
fn name_of(group: &str) -> String {
    format!("settings-group-{}", group.to_lowercase())
}

#[gpui_kit::test]
fn at_640_points_the_list_of_pages_taken_to_its_end_has_its_last_row_whole_over_the_file_link_and_cuts_nothing_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let top = narrow(cx, handle, 900.0, 640.0);
    let longer = cx.update(|cx| f32::from(view.read(cx).pages_scroll.max_offset().y));
    assert!(longer > 1.0, "the list is longer than its place in the card of a window 640 high, so it scrolls: {longer}; the pages at the top: {:?}", row(&top, Page::General));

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

    // What the foot of the list cuts in two is neither a name of a group nor the row of a page: every one that begins over the foot ends over it.
    let names = ["Personal", "Work", "Agents", "Integrations", "Automation"].map(name_of);
    let mut cut = Vec::new();
    for (name, spot) in names.iter().map(|name| (name.clone(), end.at(name))).chain(listed.iter().map(|page| (format!("page-{}", page.name()), row(&end, *page)))) {
        if spot.y < viewport.1 - 1.0 && spot.bottom() > viewport.1 + 1.0 {
            cut.push((name, spot));
        }
    }
    assert!(cut.is_empty(), "the foot of the list cuts {cut:?}: {reading}");
}
