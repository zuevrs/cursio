//! The Padding row of the Terminal page: a stepper whose arrows move the room round a pane's text by two points and stop at 0 and 48, a sentence
//! under its title, a line that says what it is set to, and a search that finds it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_padding_row_and_its_arrows_pick_the_next_even_step_and_stop_at_the_ends(cx: &mut TestAppContext) {
    // At the most the up arrow does nothing, at the least the down arrow does not, and the usual 12 walks both ways.
    // Mended to the NEW fact (pack_zone_s04, S4-IF18): the most is 48, as Rex Beta's field has it, and it was 24: the cases 24 and 23 stood at the old end.
    for (written, up, down) in [
        ("48", None, Some(46.0)),
        ("47", Some(48.0), Some(45.0)),
        ("24", Some(26.0), Some(22.0)),
        ("0", Some(2.0), None),
        ("12", Some(14.0), Some(10.0)),
        ("1", Some(3.0), Some(0.0)),
    ] {
        let config = Config::parse(&format!("[terminal]\npadding = {written}\n")).unwrap();
        let (guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (picked, _listening) = listen(cx, &view);
        let boxes = drawn(cx, handle);
        for name in ["terminal-padding-down", "terminal-padding-up", "settings-row-padding"] {
            assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("padding")).collect::<Vec<_>>());
        }
        for (name, want) in [("terminal-padding-up", up), ("terminal-padding-down", down)] {
            into_view(cx, handle, &view, name);
            let before = picked.borrow().len();
            click(cx, handle, name);
            let got = picked.borrow().get(before).cloned();
            assert_eq!(got, want.map(Pick::TerminalPadding), "{name} at {written}");
        }
        drop(guard);
    }
}

#[gpui_kit::test]
fn the_window_says_what_the_padding_is_and_the_sentence_is_in_the_words_of_the_page(cx: &mut TestAppContext) {
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(said(cx, &view).contains("pane room: padding 12 pt"), "{}", said(cx, &view));
    drop(guard);
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\npadding = 4\n").unwrap());
    assert!(said(cx, &view).contains("pane room: padding 4 pt"), "{}", said(cx, &view));
    drop(guard);
    // A number outside the range is shown as the room the panes will have (mended to the new range, 48: it was 24).
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\npadding = 99\n").unwrap());
    assert!(said(cx, &view).contains("pane room: padding 48 pt"), "{}", said(cx, &view));
    use super::super::terminal_page::PADDING;
    assert!(!PADDING.0.ends_with('.') && PADDING.0.chars().count() <= 72, "{:?}", PADDING.0);
    assert!(PADDING.0.contains("12 is as it always was"), "{}", PADDING.0);
}

#[gpui_kit::test]
fn a_search_for_padding_or_margin_finds_the_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["padding", "margin", "inset", "space around the text"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Padding"), "searching for {query:?} finds Padding on Terminal: {hits:?}");
    }
}
