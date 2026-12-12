//! The switch `Cursor trail` of the Terminal page (build186, l3): a row in the Cursor group that is off until it is turned on, a press that picks the one key
//! and nothing else, a row that stands whatever the blink says (the trail is for a cursor that jumps, and needs no blink), and a search that finds it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_cursor_group_has_a_trail_switch_that_is_off_and_a_press_turns_it_on_and_picks_only_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["cursor-trail", "settings-row-cursor-trail"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.starts_with("cursor-")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "cursor-trail");
    click(cx, handle, "cursor-trail");
    assert_eq!(*picked.borrow(), [Pick::CursorTrail(true)], "off by default, so a press turns it on, and nothing else is picked");
}

#[gpui_kit::test]
fn a_trail_that_is_on_is_turned_off_by_a_press(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\ncursor_trail = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "cursor-trail");
    click(cx, handle, "cursor-trail");
    assert_eq!(*picked.borrow(), [Pick::CursorTrail(false)]);
}

// Mended to the new fact (a row that waits on a switch that is off is not drawn): the pin was that the trail's switch is not dim where the fade's is; the fade's row is left out then, and this says the same
// of the two rows in the words of the new rule: the trail's stands.
#[gpui_kit::test]
fn the_row_stands_while_the_blink_is_off_because_a_trail_needs_no_blink(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\ncursor_blink = \"off\"\n").unwrap());
    let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
    assert!(titles.contains(&"Cursor trail") && !titles.contains(&"Fade"), "the trail's row stands whatever the blink says, where the fade's is left out: {titles:?}");
}

#[gpui_kit::test]
fn a_search_for_the_trail_finds_its_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["cursor trail", "jump", "streak"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Cursor trail"), "searching for {query:?} finds `Cursor trail` on Terminal: {hits:?}");
    }
}

#[gpui_kit::test]
fn the_page_says_the_three_new_rows_in_words_for_a_script(cx: &mut TestAppContext) {
    crate::links::apps::reset();
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let line = said(cx, &view);
    assert!(line.contains("cursor: shape auto, blink off, fade on, trail off"), "the trail is said last, off to begin with: {line}");
    assert!(line.contains("links: open apps ask, trusted none"), "the setting of the links that open apps and the list of the trusted kinds: {line}");
    drop(guard);
    let turned = Config::parse("[terminal]\ncursor_trail = true\napp_links = \"never\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &turned);
    let line = said(cx, &view);
    assert!(line.contains("fade on, trail on"), "{line}");
    assert!(line.contains("links: open apps never"), "{line}");
}
