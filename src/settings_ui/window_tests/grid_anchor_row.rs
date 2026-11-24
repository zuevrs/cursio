//! The row `Terminal anchoring` of the Terminal page (`grid_anchor`, b3505, experimental): a choice of two words (a track of two) that says `top` until the file or a press says `bottom`, a press that
//! picks the one key and nothing else, the line `describe` says for a script, and a search that finds the row by the words a person has for it.

use super::cursor_rows::into_view;
use super::*;
use crate::config::GridAnchor;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_anchoring_that_says_top_and_a_press_on_bottom_picks_only_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("anchor top"), "top until it is changed: {line}");
    let boxes = drawn(cx, handle);
    for name in ["terminal-anchor-top", "terminal-anchor-bottom", "settings-row-terminal-anchoring"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("anchor")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "terminal-anchor-bottom");
    click(cx, handle, "terminal-anchor-bottom");
    assert_eq!(*picked.borrow(), [Pick::GridAnchor(GridAnchor::Bottom)], "a press on the word that is not chosen picks it, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let bottom = Config::parse("[terminal]\ngrid_anchor = \"bottom\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &bottom);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("anchor bottom"));
    into_view(cx, handle, &view, "terminal-anchor-top");
    click(cx, handle, "terminal-anchor-top");
    assert_eq!(*picked.borrow(), [Pick::GridAnchor(GridAnchor::Top)]);
}

#[gpui_kit::test]
fn a_search_for_what_the_row_does_finds_it_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["terminal anchoring", "pin text", "grid anchor"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Terminal anchoring"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
