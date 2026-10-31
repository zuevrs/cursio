//! The Scrollbar row of the Terminal page: three choices of when the bar over a pane's history is drawn, the one the file says chosen, a press that
//! picks the other, a sentence under the title, a line that says what is chosen, and a search that finds the row.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ScrollbarSetting;

#[gpui_kit::test]
fn the_terminal_page_has_three_choices_for_the_scrollbar_and_a_press_on_each_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["terminal-scrollbar-automatic", "terminal-scrollbar-always", "terminal-scrollbar-never", "settings-row-scrollbar"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("scrollbar")).collect::<Vec<_>>());
    }
    for (name, pick) in [
        ("terminal-scrollbar-always", ScrollbarSetting::Always),
        ("terminal-scrollbar-never", ScrollbarSetting::Never),
        ("terminal-scrollbar-automatic", ScrollbarSetting::Automatic),
    ] {
        into_view(cx, handle, &view, name);
        let before = picked.borrow().len();
        click(cx, handle, name);
        assert_eq!(picked.borrow().get(before), Some(&Pick::TerminalScrollbar(pick)), "a press on {name}");
    }
}

#[gpui_kit::test]
fn the_window_says_which_choice_the_file_made_and_the_sentence_is_in_the_words_of_the_page(cx: &mut TestAppContext) {
    for (text, word) in [("", "automatic"), ("[terminal]\nscrollbar = \"always\"\n", "always"), ("[terminal]\nscrollbar = \"never\"\n", "never"), ("[terminal]\nscrollbar = \"bogus\"\n", "automatic")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("scrollbar: {word}")), "{text:?}: {}", said(cx, &view));
    }
    use super::super::terminal_page::SCROLLBAR;
    assert!(!SCROLLBAR.0.ends_with('.') && SCROLLBAR.0.chars().count() <= 72, "{:?}", SCROLLBAR.0);
}

#[gpui_kit::test]
fn a_search_for_the_scrollbar_finds_the_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["scrollbar", "scroll bar", "thumb", "history track"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Scrollbar"), "searching for {query:?} finds Scrollbar on Terminal: {hits:?}");
    }
}
