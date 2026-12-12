//! Settings, Terminal, `Resizing`: the row about a pane whose width is dragged. `Re-wrap while resizing` is a choice of two words, Off and Cross-fade (`terminal.resize_rewrap`).
//! A press picks that key and writes nothing else, what the file then says is the look that a pane is given (`ResizeLook::of`), the readout says it, and the search finds the row
//! by what a person who sees the screen jump while a divider is dragged would type.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ResizeRewrap;
use crate::resize_look::ResizeLook;

#[gpui_kit::test]
fn a_press_on_each_word_picks_its_key_and_the_file_it_writes_gives_a_pane_the_look_it_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    for name in ["resize-rewrap-off", "resize-rewrap-cross-fade"] {
        let boxes = into_view(cx, handle, &view, name);
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("resiz")).collect::<Vec<_>>());
    }
    for (name, pick) in [
        ("resize-rewrap-off", Pick::ResizeRewrap(ResizeRewrap::Off)),
        ("resize-rewrap-cross-fade", Pick::ResizeRewrap(ResizeRewrap::CrossFade)),
    ] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&pick), "a press on {name}");
        // What the file says after the press, read back as the window reads it, and the look that a pane is then given.
        let written = crate::config_edit::apply("", &pick.changes()).unwrap();
        let terminal = Config::parse(&written).unwrap().terminal;
        let look = ResizeLook::of(&terminal);
        match pick {
            Pick::ResizeRewrap(how) => assert_eq!((terminal.resize_rewrap, look.rewrap), (how, how), "{written}"),
            other => panic!("{other:?} is not the pick of this row"),
        }
        assert_eq!(written.lines().filter(|line| line.contains('=')).count(), 1, "a press writes its key and only it: {written}");
    }
    assert_eq!(picked.borrow().len(), 2, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_what_the_file_has(cx: &mut TestAppContext) {
    for (text, says) in [("", "re-wrap cross-fade"), ("[terminal]\nresize_rewrap = \"off\"\n", "re-wrap off")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("pane resize: {says}\n")), "{text:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["re-wrap", "reflow", "cross-fade", "resize-rewrap"] {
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
            hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == "Re-wrap while resizing"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
