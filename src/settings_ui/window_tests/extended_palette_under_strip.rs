//! The two switches of the extended palette stand under the strip they belong to (b5001, his A1119, «as Rex draws them»): `Extended palette in light themes` in the card of the Light strip and
//! `... in dark themes` in the card of the Dark strip, on the Appearance page, and the Terminal page has neither. They are rows of those cards: inside the card, under the strip, at any width the app has;
//! a search that finds one takes the page to the block and lights the row where the card draws it.

use super::welcome_settings::narrow;
use super::*;
use std::time::Duration;

/// The title, the probe of the row, the switch and the side of each: Light first, as the strips are.
const BOTH: [(&str, &str, &str, &str); 2] = [
    ("Extended palette in light themes", "settings-row-extended-palette-in-light-themes", "extended-palette-light", "light"),
    ("Extended palette in dark themes", "settings-row-extended-palette-in-dark-themes", "extended-palette-dark", "dark"),
];

#[gpui_kit::test]
fn each_row_is_inside_the_card_of_its_strip_and_under_it_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    for width in super::theme_pair_fit::WIDTHS {
        let boxes = narrow(cx, handle, width, 900.0);
        for (_, row, switch, side) in BOTH {
            let (card, strip, row, switch) = (boxes.at(&format!("theme-modes-card-{side}")), boxes.at(&format!("theme-carousel-{side}")), boxes.at(row), boxes.at(switch));
            assert!(row.y >= strip.bottom() - 1.0, "{width} wide, {side}: the row {row:?} stands under the strip {strip:?}");
            assert!(
                row.x >= card.x - 1.0 && row.right() <= card.right() + 1.0 && row.bottom() <= card.bottom() + 1.0,
                "{width} wide, {side}: the row {row:?} is inside the card {card:?} of its mode"
            );
            // The probe of a row is its words; the switch stands to the right of them, in the card and on the height of the row.
            assert!(
                switch.x >= row.right() - 1.0 && switch.right() <= card.right() + 1.0 && switch.middle() > row.y && switch.middle() < row.bottom(),
                "{width} wide, {side}: the switch {switch:?} is in the card {card:?}, to the right of the words of its row {row:?} and on its height"
            );
        }
        let (light, dark) = (boxes.at("theme-modes-card-light"), boxes.at("theme-modes-card-dark"));
        assert!(dark.y >= light.bottom() - 1.0, "{width} wide: the Dark card {dark:?} is under the Light card {light:?}, rows and all");
    }
}

#[gpui_kit::test]
fn the_terminal_page_has_neither_row_and_the_search_does_not_list_them_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let boxes = drawn(cx, handle);
    for (_, row, switch, _) in BOTH {
        assert!(!boxes.has(row) && !boxes.has(switch), "{row}: the Terminal page draws nothing of the extended palette now");
    }
    let planned: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Terminal)).into_iter().map(|(title, ..)| title).collect();
    let on_appearance: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance)).into_iter().map(|(title, ..)| title).collect();
    for (title, ..) in BOTH {
        assert!(!planned.contains(&title), "{title}: not in the search table of the Terminal page: {planned:?}");
        assert!(on_appearance.contains(&title), "{title}: in the search table of the Appearance page: {on_appearance:?}");
    }
}

#[gpui_kit::test]
fn a_search_for_one_takes_the_page_to_the_block_and_lights_that_row_inside_its_card(cx: &mut TestAppContext) {
    for (title, _, _, side) in BOTH {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(title, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        let at = hits.iter().position(|(page, found, _)| *page == Page::Appearance && *found == title).unwrap_or_else(|| panic!("{title:?} is found on Appearance: {hits:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        drawn(cx, handle);
        crate::widgets::advance_clock(Duration::from_millis(500));
        let boxes = drawn(cx, handle);
        assert_eq!(cx.update(|cx| view.read(cx).page), Page::Appearance, "{title}: the search went to the Appearance page");
        let (lit, card) = (boxes.at("settings-lit"), boxes.at(&format!("theme-modes-card-{side}")));
        assert!(lit.middle() > card.y && lit.middle() < card.bottom(), "{title}: the light {lit:?} is on a row of the card {card:?} of its own mode");
    }
}
