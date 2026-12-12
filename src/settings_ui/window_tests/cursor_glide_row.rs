//! The switch `Smooth cursor movement` of the Terminal page (`cursor_glide`): a row in the Cursor group that is off until it is turned on, a press that picks the one key and nothing else, a row that
//! stands whatever the blink says (the glide is for a cursor that moves, and needs no blink), a search that finds it, and a line of words for a script that says it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_cursor_group_has_a_smooth_movement_switch_that_is_off_and_a_press_turns_it_on_and_picks_only_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["cursor-glide", "settings-row-smooth-cursor-movement"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.starts_with("cursor-")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "cursor-glide");
    click(cx, handle, "cursor-glide");
    assert_eq!(*picked.borrow(), [Pick::CursorGlide(true)], "off by default, so a press turns it on, and nothing else is picked");
}

#[gpui_kit::test]
fn a_smooth_movement_that_is_on_is_turned_off_by_a_press(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\ncursor_glide = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "cursor-glide");
    click(cx, handle, "cursor-glide");
    assert_eq!(*picked.borrow(), [Pick::CursorGlide(false)]);
}

#[gpui_kit::test]
fn the_row_stands_while_the_blink_is_off_because_a_glide_needs_no_blink(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\ncursor_blink = \"off\"\n").unwrap());
    let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
    assert!(titles.contains(&"Smooth cursor movement"), "the glide's row stands whatever the blink says: {titles:?}");
}

#[gpui_kit::test]
fn a_search_for_the_glide_finds_its_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["smooth cursor", "glide", "caret"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Smooth cursor movement"),
            "searching for {query:?} finds `Smooth cursor movement` on Terminal: {hits:?}"
        );
    }
}

#[gpui_kit::test]
fn the_page_says_the_glide_in_words_for_a_script_after_the_preview(cx: &mut TestAppContext) {
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let line = said(cx, &view);
    assert!(line.contains(", glide off"), "the glide is said, off to begin with: {line}");
    drop(guard);
    let turned = Config::parse("[terminal]\ncursor_glide = true\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &turned);
    let line = said(cx, &view);
    assert!(line.contains(", glide on"), "{line}");
}
