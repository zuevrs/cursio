//! The switch `Cursor glow` of the Terminal page (b2511): a row in the Cursor group that is off until it is turned on, a press that picks the one key and nothing else, a switch that is whole
//! whatever the blink says (the glow is the light behind a cursor that is drawn solid, and needs no blink), a search that finds it, and a line of words for a script that says it.

use super::cursor_rows::{how_clear, into_view};
use super::*;

#[gpui_kit::test]
fn the_cursor_group_has_a_glow_switch_that_is_off_and_a_press_turns_it_on_and_picks_only_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["cursor-glow", "settings-row-cursor-glow"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.starts_with("cursor-")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "cursor-glow");
    click(cx, handle, "cursor-glow");
    assert_eq!(*picked.borrow(), [Pick::CursorGlow(true)], "off by default, so a press turns it on, and nothing else is picked");
}

#[gpui_kit::test]
fn a_glow_that_is_on_is_turned_off_by_a_press(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\ncursor_glow = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "cursor-glow");
    click(cx, handle, "cursor-glow");
    assert_eq!(*picked.borrow(), [Pick::CursorGlow(false)]);
}

#[gpui_kit::test]
fn the_switch_is_whole_while_the_blink_is_off_because_a_glow_needs_no_blink(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\ncursor_blink = \"off\"\n").unwrap());
    let clear = how_clear(cx, handle, &view, "cursor-glow");
    assert!(clear > 0.99, "the fade's switch is dim while the blink is off (it does nothing then), and the glow's is not: {clear}");
}

/// His A1013d (`pack_cards_text_walls_1119`): the words under the switch were THREE lines in this platform's column of 492 points (every character is 0.6 of its size wide here, 7.2 points at 12, about 1.4
/// times the app's face: two in the app), with the flash's clause about less motion that the rows of the trail and of the copy flash say too. They are two lines at most here: what the glow is and when it brightens.
#[gpui_kit::test]
fn the_words_under_the_glow_switch_are_two_lines_at_most(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &Config::default());
    let words = drawn(cx, handle).at("settings-words-cursor-glow");
    assert!(words.h <= 2.0 * DETAIL_LINE + 1.0, "the words are {} lines of {DETAIL_LINE} points, not two at most: {words:?}", (words.h / DETAIL_LINE).round());
}

#[gpui_kit::test]
fn a_search_for_the_glow_finds_its_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["cursor glow", "halo", "shine"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Cursor glow"), "searching for {query:?} finds `Cursor glow` on Terminal: {hits:?}");
    }
}

#[gpui_kit::test]
fn the_page_says_the_glow_in_words_for_a_script_after_the_trail(cx: &mut TestAppContext) {
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let line = said(cx, &view);
    assert!(line.contains("trail off, glow off"), "the glow is said after the trail, off to begin with: {line}");
    drop(guard);
    let turned = Config::parse("[terminal]\ncursor_glow = true\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &turned);
    let line = said(cx, &view);
    assert!(line.contains("trail off, glow on"), "{line}");
}
