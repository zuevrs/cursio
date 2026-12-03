//! The row `Tab position` on the Appearance page (`TabsPlace`: the keys `tabs`, `strip_at` and `tabs_side`; the row was `Tab list side`, `tabs_side`, build187, b673, a choice of two, Left and Right). MENDED to the new fact
//! (his A1039f, 2026-11-21, «у них можно даже снизу табы показывать»): it is ONE choice of four words, Top, Bottom, Left and Right, that writes the layout and the place of that layout and nothing more (a choice
//! of four words is a list under a chip, as every choice of four is: `controls::SELECT_FROM`), the sentence under the title, the line `describe` gives a script, the place of the row and a search that finds it by the words
//! a person has. The two rows about the tabs that name a place say the place the tabs stand at: `Tab position` and
//! `Tab list` (MENDED to the new fact, his A980b: the second is the one row that took the place of `Sidebar swipe` and `Auto-hide the tab list`). MENDED again (his A1119, 2026-11-26): the four words
//! are four cards, a small window for each place with the word under it, that stand on the page and are pressed where they stand; the chip and its list are gone. MENDED again (his A1163d, 2026-11-29): the row is the
//! second of the page, under `Theme`, where the row `Tabs` (Horizontal | Vertical) stood, and no second row says where the tabs stand (`tab_position_cards.rs` pins that).

use super::cursor_rows::into_view;
use super::*;
use crate::config::TabsPlace;

/// The choice is four cards that stand on the page: take the page to the card and press it.
fn pick_place(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, word: &str) {
    let name = format!("tabs-side-{word}");
    into_view(cx, handle, view, &name);
    click(cx, handle, &name);
}

#[gpui_kit::test]
fn the_appearance_page_has_one_row_for_the_place_with_four_words_and_a_press_on_a_word_writes_that_place(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("tabs side: left\n") && line.contains("tabs place: left\n"), "the list is at the left until the file says otherwise: {line}");
    let boxes = drawn(cx, handle);
    for name in ["tabs-side-top", "tabs-side-bottom", "tabs-side-left", "tabs-side-right", "settings-row-tab-position"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("side") || name.contains("position")).collect::<Vec<_>>());
    }
    for gone in ["settings-row-tab-list-side", "strip-at-top", "strip-at-bottom", "select-tabs-side"] {
        assert!(!boxes.has(gone), "{gone}: the place is ONE row of four cards, and the row that was `Tab list side` is this one");
    }
    // A choice of four places: each is a card on the page already, and a press on one writes that place.
    pick_place(cx, handle, &view, "right");
    assert_eq!(*picked.borrow(), [Pick::TabsPlace(TabsPlace::Right)], "a press on a word writes that place, and nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let right = Config::parse("tabs = \"vertical\"\ntabs_side = \"right\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &right);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tabs side: right\n") && said(cx, &view).contains("tabs place: right\n"));
    pick_place(cx, handle, &view, "left");
    assert_eq!(*picked.borrow(), [Pick::TabsPlace(TabsPlace::Left)]);
}

#[gpui_kit::test]
fn the_strip_has_its_two_places_in_the_same_row_and_the_line_for_a_script_says_where_the_tabs_stand(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &top);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tabs place: top\n"), "{}", said(cx, &view));
    pick_place(cx, handle, &view, "bottom");
    assert_eq!(*picked.borrow(), [Pick::TabsPlace(TabsPlace::Bottom)], "the strip goes to the bottom by the same row");
    drop(_guard);
    let bottom = Config::parse("tabs = \"horizontal\"\nstrip_at = \"bottom\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &bottom);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tabs place: bottom\n"), "{}", said(cx, &view));
    pick_place(cx, handle, &view, "top");
    assert_eq!(*picked.borrow(), [Pick::TabsPlace(TabsPlace::Top)]);
    pick_place(cx, handle, &view, "left");
    assert_eq!(picked.borrow().last(), Some(&Pick::TabsPlace(TabsPlace::Left)), "and the list by the same row");
}

#[gpui_kit::test]
fn the_line_for_a_script_still_says_that_there_is_no_list_to_put_on_a_side_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\ntabs_side = \"right\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("tabs side: right (the tabs are along the top: no list to put on a side)"), "{line}");
}

/// The row stands under `Theme`, in the first card and in the place of the row `Tabs` (his A1163d), and Density, which the scripts of the suite click without scrolling, is no further down than the 543 points
/// they were written for (`tabs_hide_row.rs` pins the same for its row; a row that stands there and is taller than the two cards it took the place of pushes Density past them).
#[gpui_kit::test]
fn the_row_stands_under_the_theme_where_the_tabs_row_stood_and_moves_no_row_that_a_script_clicks(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let first = drawn(cx, handle);
    let (body, density) = (first.at("settings-body"), first.at("compact-layout"));
    assert!(density.bottom() - body.y <= 543.0, "Compact layout is where `scale_gui.sh` clicks it, in a page of 543: {density:?} in {body:?}");
    let boxes = into_view(cx, handle, &view, "tabs-side-top");
    // MENDED to the new fact (his A1163d): it was the row that stood between `Tab details` and `Tab list` (his A980b, A1039f); the row `Tabs`, whose place it takes, is gone, so it follows `Theme` with nothing
    // between and `Interface size` follows it. Its title box is `settings-row-tab-position`, and its choice is the four cards `tabs-side-*` (his A1119).
    let (theme, side, size) = (boxes.at("settings-row-theme"), boxes.at("settings-row-tab-position"), boxes.at("settings-row-interface-size"));
    assert!(side.y > theme.bottom() - 1.0, "the row is under Theme: {theme:?} {side:?}");
    assert!(side.y < size.y && size.y > side.bottom() - 1.0, "and before Interface size: {side:?} {size:?}");
}

#[gpui_kit::test]
fn the_sentences_are_short_lines_in_the_words_of_the_page_and_name_the_place_the_tabs_stand_at(cx: &mut TestAppContext) {
    use super::super::terminal_page::{on_hover_words, tabs_side_words};
    let _ = cx;
    for place in TabsPlace::ALL {
        let sentence = tabs_side_words(place);
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
    // MENDED to the new fact (his A1039f): the sentence did say that the row does nothing while the tabs are along the top; the strip has two places of its own now, so it says where each one is.
    let (top, bottom, left, right) = (tabs_side_words(TabsPlace::Top), tabs_side_words(TabsPlace::Bottom), tabs_side_words(TabsPlace::Left), tabs_side_words(TabsPlace::Right));
    assert!(top.contains("top") && !top.contains("bottom"), "{top:?}");
    assert!(bottom.contains("bottom") && !bottom.contains("top"), "{bottom:?}");
    assert_eq!(left, right, "the list's sentence is the same at either edge: it says which panel goes to the other");
    assert!(left.contains("Files and Changes"), "{left:?}");
    assert_ne!(top, bottom);
    assert_ne!(top, left);
    // The row that says how the tabs hide names the place: at the left it is the edge and the fingers, at the right the mirror, at the top and the bottom the pointer alone (the strip has no swipe).
    // MENDED (his A1212c, rule 8): this is the sentence under `On hover`, `on_hover_words` (it was the one sentence of the row, `tab_list_words`; each choice has its own now, and all twelve are one pattern: what the
    // tabs do, and what their button or pin does), and it keeps the edge and the swipe that comes from it.
    // MENDED to the new fact (his A980b): the swipe's sentence went with its row, and the one sentence of `Tab list` names the pointer's edge AND the fingers' way (swipe right at the left edge, so swipe LEFT at the
    // right one): at the left it says `left edge` and `swipe right` and never `right edge`, at the right the mirror. It is two lines in the page (his A1039f cut it from `...when the pointer touches the left edge or two
    // fingers swipe right`, three lines in the column that the short words `Always` and `On hover` leave it at 480 points); no full stop at the end is.
    let (left, right) = (on_hover_words(TabsPlace::Left), on_hover_words(TabsPlace::Right));
    assert!(left.contains("left edge") && left.contains("swipe right") && !left.contains("right edge"), "{left:?}");
    assert!(right.contains("right edge") && right.contains("swipe left") && !right.contains("left edge"), "{right:?}");
    let (top, bottom) = (on_hover_words(TabsPlace::Top), on_hover_words(TabsPlace::Bottom));
    assert!(top.contains("top edge") && !top.contains("bottom") && !top.contains("swipe"), "{top:?}");
    assert!(bottom.contains("bottom edge") && !bottom.contains("top") && !bottom.contains("swipe"), "{bottom:?}");
    for place in TabsPlace::ALL {
        assert!(!on_hover_words(place).ends_with('.'), "{place:?}");
    }
}

#[gpui_kit::test]
fn a_search_for_the_place_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The words of the old row, `Tab list side`, stay in the search words, so a person who looks for the side or for the traffic lights still finds the row that is `Tab position` now, and so does a person who
    // looks for the strip along the bottom.
    for query in ["tab position", "tab list side", "sidebar right", "mirror", "flip", "traffic lights", "bottom", "strip", "foot"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Tab position"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
        assert!(!hits.iter().any(|(_, found, _)| *found == "Tab list side"), "no row is called Tab list side any more: {hits:?}");
    }
}
