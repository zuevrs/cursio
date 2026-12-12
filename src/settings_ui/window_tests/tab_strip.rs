//! The strip over the rows of the tab switches (b4156) as the Appearance page and the Rail page draw it: three sample tabs that stand in a row where the tabs stand along the top or the foot and in a column where
//! they stand at the left or the right edge, and that follow the switches of the settings they are made from. What is read here is where things stand and which of them are drawn, never how they look.

use super::*;
use crate::config::{StripAt, TabIconCount, TabsLayout, TabsSide};

/// The boxes of the three tabs of the strip.
fn tabs(boxes: &Drawn) -> [Spot; 3] {
    std::array::from_fn(|at| boxes.at(&format!("tab-icons-preview-tab-{at}")))
}

/// How many probes name the sign of work in the strip.
fn signs(boxes: &Drawn) -> usize {
    boxes.0.keys().filter(|name| name.starts_with("work-") && name.contains("tab-icons-preview")).count()
}

/// What `page` draws for `config`.
fn page(cx: &mut TestAppContext, page: Page, config: &Config) -> Drawn {
    let (_guard, handle, _view) = settings_window(cx, page, config);
    drawn(cx, handle)
}

/// The defaults with the tabs along the top, and `change` made to them.
fn along_the_top(change: impl FnOnce(&mut Config)) -> Config {
    let mut config = Config { tabs: TabsLayout::Horizontal, strip_at: StripAt::Top, ..Config::default() };
    change(&mut config);
    config
}

#[gpui_kit::test]
fn the_three_tabs_stand_in_a_row_along_the_top_and_in_a_column_at_an_edge(cx: &mut TestAppContext) {
    let row = tabs(&page(cx, Page::Appearance, &along_the_top(|_| {})));
    assert!(row[0].right() <= row[1].x + 0.5 && row[1].right() <= row[2].x + 0.5, "side by side: {row:?}");
    assert!(same(row[0].y, row[1].y) && same(row[1].y, row[2].y), "on one line: {row:?}");
    for side in [TabsSide::Left, TabsSide::Right] {
        let list = Config { tabs: TabsLayout::Vertical, tabs_side: side, ..Config::default() };
        let column = tabs(&page(cx, Page::Appearance, &list));
        assert!(column[0].bottom() <= column[1].y + 0.5 && column[1].bottom() <= column[2].y + 0.5, "{side:?}: one over the other: {column:?}");
        assert!(same(column[0].x, column[1].x) && same(column[1].x, column[2].x) && same(column[0].w, column[2].w), "{side:?}: as wide as each other: {column:?}");
    }
}

#[gpui_kit::test]
fn the_sign_of_work_the_word_and_the_x_are_drawn_as_the_switches_say(cx: &mut TestAppContext) {
    // `Tab status`, the dot: the sign of work stands at the corner of the agent's card while it is on, and no tab has it when it is off.
    assert_eq!(signs(&page(cx, Page::Appearance, &along_the_top(|config| config.tab_status = true))), 1);
    assert_eq!(signs(&page(cx, Page::Appearance, &along_the_top(|config| config.tab_status = false))), 0);
    // `Tab status`, the words: the word after the title of the strip's tab at work, whatever the mark does; a row of the list has none.
    assert!(page(cx, Page::Appearance, &along_the_top(|config| config.tab_words = Some(true))).has("tab-icons-preview-words"));
    assert!(!page(cx, Page::Appearance, &along_the_top(|config| config.tab_words = Some(false))).has("tab-icons-preview-words"));
    let list = Config { tabs: TabsLayout::Vertical, tab_words: Some(true), ..Config::default() };
    assert!(!page(cx, Page::Appearance, &list).has("tab-icons-preview-words"), "the list at an edge has no word after a title");
    // The x of the tab in front is drawn at rest, once, in the strip and in the list.
    for config in [along_the_top(|_| {}), list] {
        let boxes = page(cx, Page::Appearance, &config);
        let in_front = boxes.at("tab-icons-preview-tab-0");
        let close = boxes.at("tab-icons-preview-close");
        assert!(close.x >= in_front.x && close.right() <= in_front.right() + 0.5, "the x is inside the tab in front: {close:?} in {in_front:?}");
    }
}

#[gpui_kit::test]
fn the_stack_of_the_first_tab_follows_the_count_of_cards(cx: &mut TestAppContext) {
    let one = page(cx, Page::Appearance, &along_the_top(|config| config.tab_icon_count = TabIconCount(1)));
    assert!(one.has("tab-icons-preview-0") && !one.has("tab-icons-preview-1"), "one card");
    assert!(one.has("tab-icons-preview-more"), "and the panes that have no card are counted after it");
    let three = page(cx, Page::Appearance, &along_the_top(|config| config.tab_icon_count = TabIconCount(3)));
    assert!(three.has("tab-icons-preview-2") && !three.has("tab-icons-preview-3"), "three cards");
    assert!(!three.has("tab-icons-preview-more"), "every pane has its card");
}

#[gpui_kit::test]
fn the_tabs_of_a_strip_that_shares_its_room_are_one_width(cx: &mut TestAppContext) {
    let hugging = tabs(&page(cx, Page::Appearance, &along_the_top(|config| config.tabs_fill = false)));
    assert!(hugging[0].w > hugging[1].w + 10.0, "a tab is as wide as its words need: {hugging:?}");
    let sharing = tabs(&page(cx, Page::Appearance, &along_the_top(|config| config.tabs_fill = true)));
    assert!(same(sharing[0].w, sharing[1].w) && same(sharing[1].w, sharing[2].w), "equal parts of the room: {sharing:?}");
}

// MENDED to the new fact (his A1163d, "the same thing twice"): the rows of the group are in the card `Tab behaviour` of the Appearance page now, which has ONE strip, under `Icons`, over them; the Rail page drew
// the strip a second time over these rows and draws none. MENDED again: the words on tabs are one choice with the dot (`Tab status`, in the first card), so three rows of the group are left here.
#[gpui_kit::test]
fn the_appearance_page_has_the_strip_once_over_its_rows_of_tabs_and_the_rail_page_has_none(cx: &mut TestAppContext) {
    let boxes = page(cx, Page::Appearance, &Config::default());
    assert!(boxes.has("tab-icons-preview") && boxes.has("tab-icons-preview-tab-2"), "the page has the strip");
    let strip = boxes.at("tab-icons-preview");
    for name in ["tabs-fill", "tab-numbers", "tab-bounce"] {
        assert!(boxes.has(name), "{name} is still a row of the group");
    }
    let first = boxes.at("tabs-fill");
    assert!(strip.bottom() <= first.y + 0.5, "the strip ends at {} and the first switch of the group begins at {}", strip.bottom(), first.y);
    assert!(!page(cx, Page::Rail, &Config::default()).has("tab-icons-preview"), "the rail's page does not draw the strip");
}
