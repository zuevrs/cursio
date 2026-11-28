//! The names over the groups of the list of pages (`build242_settings_names_icons_general`, item 2): the word of a group stands over its first page, it is
//! a line and no row (a press on it does nothing), the rows are 24 high and 2 apart, and the whole list of eighteen pages stands in the biggest card, which
//! is `MOST_DOWN` high (it was 680), with nothing to scroll. A lower window scrolls it, and brings the first page of a group in with its name.
//! MENDED to the new fact (`build280_subscriptions_place`): the Subscriptions page is a row more, and with the names 20 high the list ended 10 points past the
//! file link under it (the About row was cut by the fold in the default window), so the name is 16 high (`GROUP_NAME_HEIGHT`, 20 points back in all).
//! MENDED again to the new fact (b2609): the Diagnostics page is one row more (32 points with its gap), and the list is as long as it was when the rows are 28
//! high and not 30 (`PAGE_ROW`: sixteen rows of 28 and the gaps are the fifteen of 30 and theirs), so that it still stands in the biggest card with nothing to scroll.
//! The pin is not loosened: the number in it is the row's new height.
//! MENDED again to the new fact (b2608): the page of macOS permissions is a row more, and with the rows 30 high the list ended 22 points past the file link, so the row is
//! 28 high (`PAGE_ROW`, 34 points back in all, 12 to spare).
//! With both pages in the list (the batch that brought the two together) the row is 26 high: seventeen rows of 26 and their gaps are 474 points, under the 478 that the fifteen of 30 took.
//! MENDED again to the new fact (b2703): the page of the places that a plugin may fill is the eighteenth row, and eighteen rows of 26 and their gaps are 502 points, past the 478, so the row is 24 high
//! (`PAGE_ROW`, the least that a hand needs: eighteen rows of 24 and their gaps are 466 points, 12 to spare). The pin is not loosened: the number in it is the row's new height.
//! MENDED again to the new fact (his A1148c): the settings are a window of their own, and the size that it opens at (`OPEN_DOWN`, 756: the card of the sheet was 731 and the list's last page was
//! half under the fade there) is the size the window is made at here, and the list is asked to stand in it with nothing to scroll; nothing is loosened.

use super::welcome_settings::narrow;
use super::*;
use super::super::{GROUP_NAME_HEIGHT, GROUP_ROOM, MARGIN, OPEN_ACROSS, OPEN_DOWN, PAGE_GAP, PAGE_ROW};

/// Two lengths that are the same to the eye: the boxes are read to a whole point (`probe::all`), so two edges may be a point apart without a fault.
/// (`same` allows two, which would let a gap of 2 points be none.)
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.01
}

/// The row of a page as the last frame drew it.
fn row(boxes: &Drawn, page: Page) -> Spot {
    boxes.at(&format!("page-{}", page.name()))
}

/// The probe name of the name of a group.
fn name_of(group: &str) -> String {
    format!("settings-group-{}", group.to_lowercase())
}

#[gpui_kit::test]
fn each_group_but_about_has_its_name_over_its_first_page_as_wide_as_the_rows_and_16_high(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    let listed = Page::listed_pages();
    let mut names = Vec::new();
    for (at, page) in listed.iter().enumerate() {
        let first_of_its_group = at == 0 || listed[at - 1].group() != page.group();
        // A group's name is one box, over the first page of the group; the group of About (Diagnostics and About, b2609) has none, and is named as its last page is.
        if first_of_its_group && page.group_name().is_some() {
            let (word, line) = (boxes.at(&name_of(page.group())), row(&boxes, *page));
            assert!(near(word.h, GROUP_NAME_HEIGHT), "the name of {} is {GROUP_NAME_HEIGHT} high: {word:?}", page.group());
            assert!(near(word.bottom() + PAGE_GAP, line.y), "{} stands right over {page:?}: {word:?} {line:?}", page.group());
            assert!(near(word.x, line.x) && near(word.w, line.w), "and is as wide as the rows: {word:?} {line:?}");
            names.push(page.group());
        }
    }
    assert_eq!(names, ["Personal", "Work", "Agents", "Integrations", "Automation"], "in the order of the list, the first group first");
    // And over no other page: five names are drawn in all, one for each group that has one.
    let mut drawn_names: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("settings-group-")).collect();
    drawn_names.sort();
    assert_eq!(drawn_names.len(), 5, "one name for each group, over its first page: {drawn_names:?}");
    assert!(!boxes.has("settings-group-about"), "About has no name over it");
}

#[gpui_kit::test]
fn the_rows_are_24_high_and_2_apart_and_a_name_takes_the_place_of_the_room_between_two_groups(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    let listed = Page::listed_pages();
    for page in &listed {
        assert!(near(row(&boxes, *page).h, PAGE_ROW), "{page:?} is a row of {PAGE_ROW}: {:?}", row(&boxes, *page));
    }
    for pair in listed.windows(2) {
        let between = row(&boxes, pair[1]).y - row(&boxes, pair[0]).bottom();
        let wanted = if pair[0].group() == pair[1].group() {
            PAGE_GAP
        } else if pair[1].group_name().is_some() {
            // The last row of a group, the gap, the name, the gap, the first row of the next.
            PAGE_GAP + GROUP_NAME_HEIGHT + PAGE_GAP
        } else {
            // The group of About has no name (its first page is Diagnostics, b2609), and the room of the old list is all that stands over it.
            PAGE_GAP + GROUP_ROOM + PAGE_GAP
        };
        assert!(near(between, wanted), "{:?} to {:?}: {between} apart, wanted {wanted}", pair[0], pair[1]);
    }
}

/// The pin of the item: the whole list, with the five names, stands in the window as it opens (`OPEN_DOWN`) and has nothing to scroll. If a row or a name is made taller, or one is added,
/// this is where it says that the list no longer fits.
#[gpui_kit::test]
fn the_whole_list_stands_in_the_window_as_it_opens_with_nothing_to_scroll(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // MENDED to the new fact (his A1148c): the size that the window opens at (`OPEN_DOWN`, 756, where the card of the sheet was `MOST_DOWN`, 731, which the test window's 1080 let it be)
    // is the window, so it is made that size and the list is asked to fit in it. (The first window the test gives is 1536 x 1080, a size that every list fits.)
    let boxes = narrow(cx, handle, OPEN_ACROSS, OPEN_DOWN);
    let body = boxes.at("settings-body");
    // The head holds the page's lead under the title (design51, his A835), so it is read off the drawn boxes: from the top of the title's row (28 high, 14 of room over it) to where the
    // page begins; the window is the head and the page between its margins.
    let title = boxes.at("settings-title");
    let head = body.y - (title.middle() - rhythm::TITLE_ROW / 2.0 - 14.0);
    let card = boxes.at("settings-card");
    assert!(near(card.h, OPEN_DOWN), "the window is as high as it opens, {OPEN_DOWN}: {card:?}");
    assert!(near(head + body.h, card.h - 2.0 * MARGIN), "the page is its head and its body between the window's margins: its head is {head} and its body {body:?}");
    let (first, about, link, search) = (boxes.at(&name_of("Personal")), row(&boxes, Page::About), boxes.at("open-config"), boxes.at("search"));
    assert!(about.bottom() <= link.y + 0.5, "About stands over the file link: {about:?} {link:?}");
    assert!(first.y >= search.bottom() - 0.5, "the first name stands under the search: {first:?} {search:?}");
    let (offset, longer) = cx.update(|cx| {
        let scroll = &view.read(cx).pages_scroll;
        (f32::from(scroll.offset().y), f32::from(scroll.max_offset().y))
    });
    assert!(longer <= 0.5, "the list is {longer} points longer than its place in the card");
    assert_eq!(page_list_edges(offset, longer), (false, false), "a list that fits has nothing to say at its edges");
}

#[gpui_kit::test]
fn a_press_on_a_name_changes_no_page_and_picks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let before = said(cx, &view);
    assert!(before.contains("page: terminal\n"), "{before}");
    for name in ["settings-group-personal", "settings-group-work", "settings-group-agents", "settings-group-integrations", "settings-group-automation"] {
        click(cx, handle, name);
        assert_eq!(said(cx, &view), before, "a press on {name} changes nothing of the window");
    }
    assert!(picked.borrow().is_empty(), "and tells it nothing: {:?}", picked.borrow());
    let after = drawn(cx, handle);
    assert!(after.has("settings-group-work") && after.has("page-terminal"), "the list is as it was");
}

#[gpui_kit::test]
fn in_a_low_window_the_first_page_of_a_group_is_brought_in_with_its_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    narrow(cx, handle, 900.0, 420.0);
    let go = |cx: &mut TestAppContext, page: Page| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
        // One frame knows where each row stands, the next is the one that is brought to the page.
        drawn(cx, handle);
        drawn(cx, handle);
        drawn(cx, handle)
    };
    // The first page of each of the groups that have a name, and the group's name with it: both are in the list's own window, between the search and the file link.
    for (page, group) in [(Page::Projects, "Work"), (Page::Agents, "Agents"), (Page::Tools, "Integrations"), (Page::Schedules, "Automation")] {
        let after = go(cx, page);
        let (word, line, search, link) = (after.at(&name_of(group)), row(&after, page), after.at("search"), after.at("open-config"));
        assert!(word.y >= search.bottom() - 0.5 && line.bottom() <= link.y + 0.5, "{page:?} and the name {group} are in the list: {word:?} {line:?} between {search:?} and {link:?}");
    }
    // The last page has no name, and its row is in the list.
    let after = go(cx, Page::About);
    assert!(row(&after, Page::About).bottom() <= after.at("open-config").y + 0.5, "About is in the list: {:?}", row(&after, Page::About));
    // And back to the first page: the name of the first group is at the top.
    let back = go(cx, Page::General);
    assert!(back.at(&name_of("Personal")).y >= back.at("search").bottom() - 0.5, "the first name is at the top of the list: {:?}", back.at(&name_of("Personal")));
}

#[test]
fn the_group_names_and_the_places_of_the_children_of_the_list_are_what_the_list_draws() {
    use super::super::{Over, over_each, page_child_span};
    let listed = Page::listed_pages();
    let overs = over_each(&listed);
    assert_eq!(overs.len(), listed.len());
    // One over the first page of each group, a name for every group but About's, which has the room and no word (the room is over Diagnostics, its first page, b2609).
    let names: Vec<&str> = overs.iter().flatten().filter_map(|over| if let Over::Name(name) = over { Some(*name) } else { None }).collect();
    assert_eq!(names, ["Personal", "Work", "Agents", "Integrations", "Automation"]);
    let rooms = overs.iter().flatten().filter(|over| **over == Over::Room).count();
    assert_eq!(rooms, 1, "the room is the one over the group of About");
    assert_eq!((Page::About.group_name(), Page::Diagnostics.group_name()), (None, None));
    assert!(listed.iter().filter(|page| !matches!(page, Page::About | Page::Diagnostics)).all(|page| page.group_name() == Some(page.group())));
    // The children of the list, as the renderer lays them out: what is over a page, then the page.
    let mut children: Vec<Result<Over, Page>> = Vec::new();
    for (at, page) in listed.iter().enumerate() {
        children.extend(overs[at].map(Ok));
        children.push(Err(*page));
    }
    assert_eq!(children.len(), listed.len() + overs.iter().flatten().count());
    for (at, page) in listed.iter().enumerate() {
        let row = children.iter().position(|child| *child == Err(*page)).unwrap();
        // The block of the first page of a group begins at what stands over it, and that of any other page at the row itself.
        let first = if overs[at].is_some() { row - 1 } else { row };
        assert_eq!(page_child_span(*page), (first, row), "{page:?}");
    }
    assert_eq!(page_child_span(Page::General), (0, 1), "the first page is brought in with the first name, at the top of the list");
}
