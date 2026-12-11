//! The Output lenses section of the Terminal page: a switch for each of the three lenses over a command block's output, one line under the heading
//! that says what the switches are for and that a lens starts only when asked, a press that picks the key, a line that says which doors there are, and
//! a search that finds the rows.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_switch_for_each_lens_and_a_press_turns_it_the_other_way(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["lens-json", "lens-stacktrace", "lens-long", "settings-row-format-json", "settings-row-fold-stack-frames", "settings-row-fold-long-output"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("lens") || name.contains("fold")).collect::<Vec<_>>());
    }
    let presses = [
        ("lens-json", Pick::LensJson(false)),
        ("lens-stacktrace", Pick::LensStacktrace(false)),
        ("lens-long", Pick::LensLong(false)),
    ];
    for (name, pick) in &presses {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(pick), "a press on {name}");
    }
    assert_eq!(picked.borrow().len(), presses.len(), "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_switch_that_is_off_in_the_file_is_turned_on_by_its_press(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\nlens_json = false\nlens_long = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("output lenses: json off, stack frames on, long output off"), "{line}");
    for (name, pick) in [("lens-json", Pick::LensJson(true)), ("lens-stacktrace", Pick::LensStacktrace(false)), ("lens-long", Pick::LensLong(true))] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&pick), "a press on {name}");
    }
}

/// MENDED to the new fact (his A1163d, "the same thing twice"): the three rows said ONE sentence under their titles, word for word, and a test held the words of it (a pin of the old look: taken out
/// with this commit, as the words of a row are a look). Each row has its title only. What stays is that it is one line and not three. MENDED again (the calm Terminal page, rule 8): the pins of the heading
/// `Output lenses` and of the line right under it are deleted (pins of look): the head is the quiet name of its rows inside `More` and `More` draws no line of a card.
#[gpui_kit::test]
fn the_card_says_once_what_a_lens_is_and_none_of_its_three_rows_says_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(said(cx, &view).contains("output lenses: json on, stack frames on, long output on"), "{}", said(cx, &view));
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Terminal, window, cx)))).expect("the window is open");
    let first = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == "Format JSON")).expect("the page has the first of the three rows");
    for (offset, title) in ["Format JSON", "Fold stack frames", "Fold long output"].into_iter().enumerate() {
        let Some(Item::Row(row)) = items.get(first + offset) else { panic!("{title} follows the rows before it") };
        assert_eq!(row.title, title, "the three rows follow one another, in order");
        assert!(row.detail.is_none(), "{title} has its title only, the card says the rest once: {:?}", row.detail.as_ref().map(|(words, _)| words.to_string()));
    }
}

#[gpui_kit::test]
fn a_search_for_a_lens_finds_its_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [
        ("format json", "Format JSON"),
        ("pretty print", "Format JSON"),
        ("stack trace", "Fold stack frames"),
        ("backtrace", "Fold stack frames"),
        ("long output", "Fold long output"),
        ("output lens", "Fold long output"),
    ] {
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
