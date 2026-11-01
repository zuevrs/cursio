//! The row `Extended palette` on the Terminal page (`extended_palette`, build118 t3): a switch that is off until the file or a press says on, the sentence
//! under its title in the words of the page, the line `describe` says for a script, a press that writes the key and nothing else, and a search that
//! finds the row by the words a person has for it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_the_extended_palette_and_a_press_turns_it_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette off"), "it is off until it is turned on: {line}");
    let boxes = drawn(cx, handle);
    for name in ["extended-palette", "settings-row-extended-palette"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("palette")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "extended-palette");
    click(cx, handle, "extended-palette");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPalette(true)], "a press on the switch of a row that is off turns it on, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("[terminal]\nextended_palette = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("extended palette on"));
    into_view(cx, handle, &view, "extended-palette");
    click(cx, handle, "extended-palette");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPalette(false)]);
}

#[gpui_kit::test]
fn the_row_stands_under_the_padding_colour_in_the_group_of_the_pane_s_colours(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let boxes = into_view(cx, handle, &view, "extended-palette");
    let (padding, extended) = (boxes.at("settings-row-padding-colour"), boxes.at("settings-row-extended-palette"));
    // `settings-row-*` is the title of a row (one line in a row that is taller), so the titles of two rows that follow one another are a row apart.
    assert!(extended.y > padding.bottom() - 1.0, "the row is under the padding colour: {padding:?} {extended:?}");
    assert!(extended.y - padding.y < 100.0, "and the next row of the group, with nothing between: {padding:?} {extended:?}");
}

#[gpui_kit::test]
fn the_sentence_of_the_row_is_one_short_line_in_the_words_of_the_page(cx: &mut TestAppContext) {
    use super::super::terminal_page::EXTENDED_PALETTE;
    let _ = cx;
    assert!(EXTENDED_PALETTE.0.chars().count() <= 72, "a sentence that does not wrap in the page: {:?}", EXTENDED_PALETTE.0);
    assert!(!EXTENDED_PALETTE.0.ends_with('.'), "the page's sentences have no full stop");
    assert!(EXTENDED_PALETTE.0.contains("256") || EXTENDED_PALETTE.0.contains("16 to 255"), "{:?}", EXTENDED_PALETTE.0);
    assert!(EXTENDED_PALETTE.0.contains("xterm"), "it says what it is instead of: {:?}", EXTENDED_PALETTE.0);
}

#[gpui_kit::test]
fn a_search_for_the_256_colours_finds_the_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["extended palette", "256 colours", "colour cube", "palette generate", "ansi ramp"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Extended palette"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
