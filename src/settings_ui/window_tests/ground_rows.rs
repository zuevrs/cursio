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
fn the_padding_colour_is_a_choice_of_three_that_says_background_until_the_file_says_a_word_of_the_other_two(cx: &mut TestAppContext) {
    // Mended to the NEW fact (b3174): the choice has a third word, `extend-always`, and its pill is the third segment.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("padding colour background"), "the page says what a file that says nothing has: {}", said(cx, &view));
    let boxes = drawn(cx, handle);
    for name in ["padding-colour-background", "padding-colour-extend", "padding-colour-extend-always", "settings-row-padding-colour"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("padding")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "padding-colour-extend");
    click(cx, handle, "padding-colour-extend");
    assert_eq!(*picked.borrow(), [Pick::PaddingColour(config::PaddingColour::Extend)], "a press on Extend picks it");
    into_view(cx, handle, &view, "padding-colour-extend-always");
    click(cx, handle, "padding-colour-extend-always");
    assert_eq!(
        *picked.borrow(),
        [Pick::PaddingColour(config::PaddingColour::Extend), Pick::PaddingColour(config::PaddingColour::ExtendAlways)],
        "and a press on Extend always picks the third word"
    );
    drop(_guard);
    let on = Config::parse("[terminal]\npadding_colour = \"extend\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("padding colour extend"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "padding-colour-background");
    click(cx, handle, "padding-colour-background");
    assert_eq!(*picked.borrow(), [Pick::PaddingColour(config::PaddingColour::Background)], "and a press on Background picks it back");
    drop(_guard);
    let always = Config::parse("[terminal]\npadding_colour = \"extend-always\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &always);
    assert!(said(cx, &view).contains("padding colour extend-always"), "the third word is what the page says: {}", said(cx, &view));
}

#[gpui_kit::test]
fn the_head_has_its_own_row_under_the_programs_background_and_a_press_turns_it_off_and_on(cx: &mut TestAppContext) {
    // b3174: what the band takes and what the head takes are two switches. The head's is on, as the head always was, and a press on it picks off.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\nmatch_program_background = true\n").unwrap());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("match the program's background on, head on"), "{}", said(cx, &view));
    let boxes = into_view(cx, handle, &view, "match-program-head");
    for name in ["match-program-head", "settings-row-match-the-head", "match-program-background", "settings-row-match-the-program-s-background"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("match")).collect::<Vec<_>>());
    }
    let (background, head, colour) = (boxes.at("settings-row-match-the-program-s-background"), boxes.at("settings-row-match-the-head"), boxes.at("settings-row-padding-colour"));
    assert!(head.y > background.bottom() - 1.0 && colour.y > head.bottom() - 1.0, "the head's row is under the band's and over the padding colour: {background:?} {head:?} {colour:?}");
    click(cx, handle, "match-program-head");
    assert_eq!(*picked.borrow(), [Pick::MatchProgramHead(false)], "a press on the switch of a row that is on turns it off");
    drop(_guard);
    let off = Config::parse("[terminal]\nmatch_program_background = true\nmatch_program_head = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &off);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("match the program's background on, head off"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "match-program-head");
    click(cx, handle, "match-program-head");
    assert_eq!(*picked.borrow(), [Pick::MatchProgramHead(true)], "and a press on it turns it back on");
}

// Mended to the new fact (a row that waits on a switch that is off is not drawn): the head's row said that it does nothing while the band's switch is off, under a dimmed switch that still turned; it is not
// drawn then, and while the band's switch is on it says what it is for.
#[gpui_kit::test]
fn the_head_s_row_is_left_out_while_the_band_s_switch_is_off_and_says_what_it_is_for_while_it_is_on(cx: &mut TestAppContext) {
    use super::super::terminal_page::MATCH_HEAD;
    assert!(MATCH_HEAD.0.chars().count() <= 72 && !MATCH_HEAD.0.ends_with('.'), "one short line without a full stop: {:?}", MATCH_HEAD.0);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
    assert!(titles.contains(&"Match the program's background") && !titles.contains(&"Match the head"), "with the band's switch off the head's row is not drawn: {titles:?}");
    drop(_guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\nmatch_program_background = true\n").unwrap());
    assert_eq!(super::hung_rows::row_detail(cx, handle, &view, Page::Terminal, "Match the head").as_deref(), Some(MATCH_HEAD.0), "with it on the row says what it is for");
}

#[gpui_kit::test]
fn a_search_for_the_head_finds_its_row_and_the_third_word_of_the_padding_colour_is_found_by_its_name(cx: &mut TestAppContext) {
    // Mended to the new fact: the head's row is found while the band's switch is on (`hung_rows.rs` says that it is not found while it is off).
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("[terminal]\nmatch_program_background = true\n").unwrap());
    for (query, title) in [("match head", "Match the head"), ("head colour editor", "Match the head"), ("extend always", "Padding color"), ("lone cell", "Padding color")] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title} on Terminal: {hits:?}");
    }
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
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Padding color"), "searching for {query:?} finds the row on Terminal: {hits:?}");
    }
}
