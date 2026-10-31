//! The Output lenses section of the Terminal page: a switch for each of the three lenses over a command block's output, a sentence under each title
//! that says what the switch is for and that a lens starts only when asked, a press that picks the key, a line that says which doors there are, and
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

#[gpui_kit::test]
fn the_sentences_say_what_the_switch_is_for_and_that_a_lens_starts_only_when_asked(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(said(cx, &view).contains("output lenses: json on, stack frames on, long output on"), "{}", said(cx, &view));
    use super::super::terminal_page::{LENS_FRAMES, LENS_JSON, LENS_LONG};
    for sentence in [LENS_JSON.0, LENS_FRAMES.0, LENS_LONG.0] {
        assert!(sentence.contains("only when asked"), "the row says that a lens starts only when asked: {sentence:?}");
        assert!(!sentence.ends_with('.') && sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
    }
    assert!(LENS_LONG.0.contains("palette command"), "the long output's row says that the palette's command goes too: {}", LENS_LONG.0);
    assert!(!LENS_JSON.0.contains("palette"), "and the others have none: {}", LENS_JSON.0);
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
