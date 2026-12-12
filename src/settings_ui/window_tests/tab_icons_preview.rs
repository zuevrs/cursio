//! The picture of a tab's marks under the heading `Icons` of the Appearance page (b3327): it is drawn, with a card for each of three panes, between the heading and the first row that chooses
//! the marks, and it is there with every choice of `Tab icon colour`, which it follows (`settings_ui::tab_icons_preview`; what each choice does to the cards is in that file's own tests).

use super::*;
use crate::config::TabIconColour;

/// Whether a box lies inside another, to within a point.
fn inside(inner: Spot, outer: Spot) -> bool {
    inner.x >= outer.x - 1.0 && inner.y >= outer.y - 1.0 && inner.x + inner.w <= outer.x + outer.w + 1.0 && inner.bottom() <= outer.bottom() + 1.0
}

#[gpui_kit::test]
fn the_icons_group_has_one_picture_of_a_stack_of_three_cards_above_the_rows_that_choose_it(cx: &mut TestAppContext) {
    // Mended to the NEW fact: the row of the colour rule hangs on `Agent icons` and is drawn only where they are in colour.
    let in_colour = Config { agent_icons: crate::config::AgentIcons::Colour, ..Config::default() };
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &in_colour);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("tab-icons-preview"), "the page has the picture; what is drawn of it: {:?}", boxes.0.keys().filter(|name| name.contains("icons")).collect::<Vec<_>>());
    let picture = boxes.at("tab-icons-preview");
    for depth in 0..3 {
        let card = boxes.at(&format!("tab-icons-preview-{depth}"));
        assert!(inside(card, picture), "card {depth} lies in the picture: {card:?} in {picture:?}");
    }
    assert!(!boxes.has("tab-icons-preview-3"), "three panes are three cards");
    // It stands over the first row of the group and not under it, and the rows that follow it are still there.
    let first_row = boxes.at("agent-icons-plain");
    assert!(picture.bottom() <= first_row.y + 0.5, "the picture ends at {} and the first row's choice begins at {}", picture.bottom(), first_row.y);
    // Mended to the new fact (b3482, the stack of 2026-11-24, rule 8): `Shell icons` has four words and four words are a chip with a list under it (`controls::SELECT_FROM`), so the
    // row is the chip `select-shell-icons`, and `shell-icons-plain` is drawn only while the list is open.
    for name in ["agent-icons-colour", "select-tab-icon-colour", "select-shell-icons"] {
        assert!(boxes.has(name), "{name} is still a row of the group");
    }
}

#[gpui_kit::test]
fn the_picture_is_there_for_each_choice_of_tab_icon_colour(cx: &mut TestAppContext) {
    for rule in [TabIconColour::Always, TabIconColour::ActivePanes, TabIconColour::ActiveTabs, TabIconColour::Never] {
        let config = Config { tab_icon_colour: rule, ..Config::default() };
        let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &config);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("tab-icons-preview-0") && boxes.has("tab-icons-preview-2"), "{rule:?}: the stack is drawn");
    }
}
