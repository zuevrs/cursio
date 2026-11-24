//! The Selection rows of the Terminal page (`selection_rows`, `selection_look`): the switch for round corners, the two fields for the colour of the
//! fill and of the selected text, a press on Use (or Return in a field) that writes what was typed, Reset that gives both keys back to the look, a text
//! that is no colour (told under its field and written nowhere), a colour that does not read (told how it read), and a search that finds the rows.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ColourSetting;

/// Types into a field of the selection's colours, as a hand does after pressing it: the press gives it the keyboard, then the letters.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &'static str, text: &str) {
    into_view(cx, handle, view, name);
    click(cx, handle, name);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let field = if name == "selection-bg-field" { view.selection.bg.clone() } else { view.selection.fg.clone() };
            field.update(cx, |field, cx| field.type_text(text, window, cx));
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(crate::testkit::keys::parse(key).expect("a keystroke"), cx)).expect("the window is open");
}

#[gpui_kit::test]
fn the_terminal_page_has_the_selection_rows_and_a_press_on_round_corners_picks_the_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["selection-round", "selection-bg-field", "selection-fg-field", "selection-colours-use", "selection-colours-reset", "settings-row-round-selection-corners"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("selection")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "selection-round");
    click(cx, handle, "selection-round");
    assert_eq!(*picked.borrow(), [Pick::SelectionRound(true)], "a press on the switch of a row that is off turns it on");
}

#[gpui_kit::test]
fn a_colour_typed_in_the_fill_and_pressed_on_use_is_picked_and_so_is_one_for_the_text_and_return_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    type_into(cx, handle, &view, "selection-bg-field", "#264f78");
    type_into(cx, handle, &view, "selection-fg-field", "FFF");
    into_view(cx, handle, &view, "selection-colours-use");
    click(cx, handle, "selection-colours-use");
    assert_eq!(
        *picked.borrow(),
        [Pick::SelectionBg(Some(ColourSetting([0x26, 0x4f, 0x78]))), Pick::SelectionFg(Some(ColourSetting([255, 255, 255])))],
        "the fill first and then the text, each as the colour that was typed"
    );
    // Return in a field is the same as Use. The fill now holds "#264f780", which is no colour: nothing is picked for it, the text under the field says
    // so, and the text's colour (which this window was not told is in the file yet) is picked again.
    picked.borrow_mut().clear();
    type_into(cx, handle, &view, "selection-bg-field", "0");
    press_key(cx, handle, "enter");
    drawn(cx, handle);
    assert_eq!(*picked.borrow(), [Pick::SelectionFg(Some(ColourSetting([255, 255, 255])))], "Return uses what is typed, and a text that is no colour is written nowhere");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("selection-bg-note"), "the note under the fill is there to be read");
    assert!(said(cx, &view).contains("selection: corners square, fill the look's own, text the cells' own"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_text_that_is_no_colour_is_told_under_its_field_and_the_other_field_is_still_used(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    type_into(cx, handle, &view, "selection-bg-field", "navy");
    type_into(cx, handle, &view, "selection-fg-field", "#ffffff");
    into_view(cx, handle, &view, "selection-colours-use");
    click(cx, handle, "selection-colours-use");
    assert_eq!(*picked.borrow(), [Pick::SelectionFg(Some(ColourSetting([255, 255, 255])))], "the colour that is one is used, the word is not");
    assert!(drawn(cx, handle).has("selection-bg-note"), "the word that is no colour is told under the fill");
}

#[gpui_kit::test]
fn a_colour_in_the_file_that_does_not_read_says_how_it_read_beside_its_field(cx: &mut TestAppContext) {
    // The pane's own background as the fill: it cannot be told from the pane, and the page says so (the look's own is what is drawn).
    let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
    let bg = theme.term.bg;
    let config = Config::parse(&format!("[terminal]\nselection_bg = \"#{:02x}{:02x}{:02x}\"\n", bg.r, bg.g, bg.b)).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("selection-bg-note"), "the note under the fill");
    let verdict = cx.update(|cx| {
        let view = view.read(cx);
        crate::selection_look::verdict(&crate::selection_look::Keys::of(&view.config.terminal), &view.theme.term)
    });
    assert!(verdict.fill_left_out.is_some(), "the verdict of the same keys is that the fill is left out: {verdict:?}");
    assert!(said(cx, &view).contains("fill #"), "the page says what the file says: {}", said(cx, &view));
}

#[gpui_kit::test]
fn reset_empties_both_fields_and_gives_both_keys_back_to_the_look(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\nselection_bg = \"#264f78\"\nselection_fg = \"#ffffff\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    let (bg, fg) = cx.update(|cx| (view.read(cx).selection.bg.read(cx).text().to_string(), view.read(cx).selection.fg.read(cx).text().to_string()));
    assert_eq!((bg.as_str(), fg.as_str()), ("#264f78", "#ffffff"), "the fields hold what the file says");
    into_view(cx, handle, &view, "selection-colours-reset");
    click(cx, handle, "selection-colours-reset");
    assert_eq!(*picked.borrow(), [Pick::SelectionBg(None), Pick::SelectionFg(None)]);
    let (bg, fg) = cx.update(|cx| (view.read(cx).selection.bg.read(cx).text().to_string(), view.read(cx).selection.fg.read(cx).text().to_string()));
    assert_eq!((bg.as_str(), fg.as_str()), ("", ""), "and both fields are empty");
}

#[gpui_kit::test]
fn the_sentence_of_the_round_row_is_one_short_line_and_a_search_for_the_selection_finds_both_rows(cx: &mut TestAppContext) {
    use super::super::selection_rows::SELECTION_ROUND;
    assert!(SELECTION_ROUND.0.chars().count() <= 72, "a sentence that does not wrap in the page: {:?}", SELECTION_ROUND.0);
    assert!(!SELECTION_ROUND.0.ends_with('.'), "the page's sentences have no full stop");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [("round corners", "Round selection corners"), ("selection colour", "Selection colours"), ("highlight fill", "Selection colours")] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title:?} on Terminal: {hits:?}");
    }
}

#[gpui_kit::test]
fn a_press_on_the_reversed_selection_row_picks_its_key_and_a_search_for_reverse_video_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["selection-reverse", "settings-row-reversed-selection"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("selection")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "selection-reverse");
    click(cx, handle, "selection-reverse");
    assert_eq!(*picked.borrow(), [Pick::SelectionReverse(true)], "a press on the switch of a row that is off turns it on");
    assert!(!said(cx, &view).contains("reversed"), "nothing is reversed until the file says so: {}", said(cx, &view));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("reverse video", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let hits = cx.update(|cx| view.read(cx).results_shown.clone());
    assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Reversed selection"), "a search finds the row on Terminal: {hits:?}");
}

#[gpui_kit::test]
fn a_file_that_reverses_the_selection_says_so_in_the_page_and_changes_nothing_else_it_says(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\nselection_round = true\nselection_reverse = true\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &config);
    // The line that a script reads is the one it always was, and the key has a line of its own.
    assert!(said(cx, &view).contains("selection: corners round, fill the look's own, text the cells' own\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("selection: reversed\n"), "{}", said(cx, &view));
}
