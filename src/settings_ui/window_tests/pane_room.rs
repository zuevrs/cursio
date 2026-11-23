//! The two Padding rows of the Terminal page (b3174: Horizontal padding for the sides, Vertical padding under the last row): a stepper each, whose arrows
//! move the room round a pane's text by two points and stop at 0 and 48, a sentence under each title, a line that says what they are set to, and a search
//! that finds them.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_padding_row_for_each_number_and_its_arrows_pick_the_next_even_step_and_stop_at_the_ends(cx: &mut TestAppContext) {
    // At the most the up arrow does nothing, at the least the down arrow does not, and the usual 12 and 10 walk both ways.
    // Mended to the NEW fact (pack_zone_s04, S4-IF18): the most is 48, as Rex Beta's field has it, and it was 24: the cases 24 and 23 stood at the old end.
    // Mended again (b3174): there are two rows, one for each of the keys `padding_x` and `padding_y`, and each is moved by its own arrows.
    for (written, up, down) in [
        ("48", None, Some(46.0)),
        ("47", Some(48.0), Some(45.0)),
        ("24", Some(26.0), Some(22.0)),
        ("0", Some(2.0), None),
        ("12", Some(14.0), Some(10.0)),
        ("1", Some(3.0), Some(0.0)),
    ] {
        for axis in ["x", "y"] {
            let config = Config::parse(&format!("[terminal]\npadding_{axis} = {written}\n")).unwrap();
            let (guard, handle, view) = settings_window(cx, Page::Terminal, &config);
            let (picked, _listening) = listen(cx, &view);
            let boxes = drawn(cx, handle);
            let row = if axis == "x" { "settings-row-horizontal-padding" } else { "settings-row-vertical-padding" };
            for name in [format!("terminal-padding-{axis}-down"), format!("terminal-padding-{axis}-up"), row.to_string()] {
                assert!(boxes.has(&name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("padding")).collect::<Vec<_>>());
            }
            for (name, want) in [(format!("terminal-padding-{axis}-up"), up), (format!("terminal-padding-{axis}-down"), down)] {
                into_view(cx, handle, &view, &name);
                let before = picked.borrow().len();
                click(cx, handle, &name);
                let got = picked.borrow().get(before).cloned();
                let pick = |room: f32| if axis == "x" { Pick::TerminalPaddingX(room) } else { Pick::TerminalPaddingY(room) };
                assert_eq!(got, want.map(pick), "{name} at {written}");
            }
            drop(guard);
        }
    }
}

#[gpui_kit::test]
fn a_file_with_the_older_key_shows_both_rows_as_the_older_key_gave_them_and_a_press_on_one_moves_only_that_one(cx: &mut TestAppContext) {
    // `padding = 12` is what the panes always had: 12 at the sides and 10 under the last row, so the second row says 10 and its up arrow goes to 12.
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\npadding = 12\n").unwrap());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("pane room: padding 12 pt, vertical 10 pt"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "terminal-padding-y-up");
    click(cx, handle, "terminal-padding-y-up");
    assert_eq!(*picked.borrow(), [Pick::TerminalPaddingY(12.0)], "the arrow of the second row moves the second number and no other");
    drop(guard);
    // The new key says one number and the older key the other.
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\npadding = 20\npadding_x = 4\n").unwrap());
    assert!(said(cx, &view).contains("pane room: padding 4 pt, vertical 18 pt"), "{}", said(cx, &view));
    drop(guard);
}

#[gpui_kit::test]
fn the_window_says_what_the_padding_is_and_the_sentences_are_in_the_words_of_the_page(cx: &mut TestAppContext) {
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(said(cx, &view).contains("pane room: padding 12 pt, vertical 10 pt"), "{}", said(cx, &view));
    drop(guard);
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\npadding = 4\n").unwrap());
    assert!(said(cx, &view).contains("pane room: padding 4 pt, vertical 2 pt"), "{}", said(cx, &view));
    drop(guard);
    // A number outside the range is shown as the room the panes will have (mended to the new range, 48: it was 24).
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\npadding = 99\n").unwrap());
    assert!(said(cx, &view).contains("pane room: padding 48 pt, vertical 46 pt"), "{}", said(cx, &view));
    use super::super::terminal_page::{PADDING_X, PADDING_Y};
    for (words, usual) in [(PADDING_X.0, "12"), (PADDING_Y.0, "10")] {
        assert!(!words.ends_with('.') && words.chars().count() <= 72, "{words:?}");
        assert!(words.contains(&format!("{usual} is as it always was")), "{words}");
    }
}

#[gpui_kit::test]
fn a_search_for_padding_or_margin_finds_both_rows_on_the_terminal_page(cx: &mut TestAppContext) {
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
        for title in ["Horizontal padding", "Vertical padding"] {
            assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title} on Terminal: {hits:?}");
        }
    }
    // And each finds its own by the words that say which way it goes.
    for (query, title) in [("sides", "Horizontal padding"), ("bottom", "Vertical padding")] {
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
