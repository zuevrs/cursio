//! The rows of the pane's ground on the Terminal page (`ground`): the switch for a pane that takes the colour of a program that paints its
//! whole screen in one, a press that picks its key (off until the file or a press says on), the sentence under the title in the words of the
//! page, and a search that finds the row; and the choice of what the band round the cells is painted with (`padding_colour`).

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_matching_the_programs_background_and_a_press_turns_it_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("pane ground: match the program's background off"), "it is off until it is turned on: {line}");
    let boxes = drawn(cx, handle);
    for name in ["match-program-background", "settings-row-match-the-program-s-background"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("match")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "match-program-background");
    click(cx, handle, "match-program-background");
    assert_eq!(*picked.borrow(), [Pick::MatchProgramBackground(true)], "a press on the switch of a row that is off turns it on");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("[terminal]\nmatch_program_background = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("pane ground: match the program's background on"));
    into_view(cx, handle, &view, "match-program-background");
    click(cx, handle, "match-program-background");
    assert_eq!(*picked.borrow(), [Pick::MatchProgramBackground(false)]);
}

#[gpui_kit::test]
fn the_sentence_of_the_ground_row_is_one_short_line_in_the_words_of_the_page(cx: &mut TestAppContext) {
    use super::super::terminal_page::MATCH_BACKGROUND;
    let _ = cx;
    assert!(MATCH_BACKGROUND.0.chars().count() <= 72, "a sentence that does not wrap in the page: {:?}", MATCH_BACKGROUND.0);
    assert!(!MATCH_BACKGROUND.0.ends_with('.'), "the page's sentences have no full stop");
    assert!(MATCH_BACKGROUND.0.contains("program") && MATCH_BACKGROUND.0.contains("head"), "{:?}", MATCH_BACKGROUND.0);
}

#[gpui_kit::test]
fn a_search_for_the_programs_colour_finds_the_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["match program background", "editor colour", "vim padding", "alternate screen"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Match the program's background"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}

#[gpui_kit::test]
fn the_padding_colour_is_a_choice_of_two_that_says_background_until_the_file_says_extend(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("padding colour background"), "the page says what a file that says nothing has: {}", said(cx, &view));
    let boxes = drawn(cx, handle);
    for name in ["padding-colour-background", "padding-colour-extend", "settings-row-padding-colour"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("padding")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "padding-colour-extend");
    click(cx, handle, "padding-colour-extend");
    assert_eq!(*picked.borrow(), [Pick::PaddingColour(config::PaddingColour::Extend)], "a press on Extend picks it");
    drop(_guard);
    let on = Config::parse("[terminal]\npadding_colour = \"extend\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("padding colour extend"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "padding-colour-background");
    click(cx, handle, "padding-colour-background");
    assert_eq!(*picked.borrow(), [Pick::PaddingColour(config::PaddingColour::Background)], "and a press on Background picks it back");
}

#[gpui_kit::test]
fn the_sentence_of_the_padding_row_is_one_short_line_and_a_search_for_the_edge_finds_it(cx: &mut TestAppContext) {
    use super::super::terminal_page::PADDING_COLOUR;
    assert!(PADDING_COLOUR.0.chars().count() <= 72, "a sentence that does not wrap in the page: {:?}", PADDING_COLOUR.0);
    assert!(!PADDING_COLOUR.0.ends_with('.'), "the page's sentences have no full stop");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["padding colour", "band", "extend edge cells"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Padding colour"), "searching for {query:?} finds the row on Terminal: {hits:?}");
    }
}
