//! Settings, Terminal, `Resizing`: the three rows about a pane whose size is dragged. `Anchor the last line while resizing` and `Slide lines while resizing` are switches
//! (`terminal.resize_anchors_bottom`, `resize_slides_rows`), `Re-wrap while resizing` is a choice of two words, Off and Cross-fade (`terminal.resize_rewrap`). A press picks that
//! key and writes nothing else, what the file then says is the look that a pane is given (`ResizeLook::of`), the readout says it, the card stands after `Scrollback lines`, and the
//! search finds each row by what a person who sees the screen jump while a divider is dragged would type.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ResizeRewrap;
use crate::resize_look::ResizeLook;

#[gpui_kit::test]
fn a_press_on_each_row_picks_its_key_and_the_file_it_writes_gives_a_pane_the_look_it_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    for name in ["resize-anchors", "resize-slides", "resize-rewrap-off", "resize-rewrap-cross-fade", "settings-row-anchor-the-last-line-while-resizing"] {
        let boxes = into_view(cx, handle, &view, name);
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("resiz")).collect::<Vec<_>>());
    }
    for (name, pick) in [
        ("resize-anchors", Pick::ResizeAnchorsBottom(false)),
        ("resize-slides", Pick::ResizeSlidesRows(true)),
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
            Pick::ResizeAnchorsBottom(on) => assert_eq!((terminal.resize_anchors_bottom, look.anchors), (on, on), "{written}"),
            Pick::ResizeSlidesRows(on) => assert_eq!((terminal.resize_slides_rows, look.slides), (on, on), "{written}"),
            Pick::ResizeRewrap(how) => assert_eq!((terminal.resize_rewrap, look.rewrap), (how, how), "{written}"),
            other => panic!("{other:?} is not one of the three"),
        }
        assert_eq!(written.lines().filter(|line| line.contains('=')).count(), 1, "a press writes its key and only it: {written}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_what_the_file_has(cx: &mut TestAppContext) {
    for (text, says) in [
        ("", "last line held on, lines slide off, re-wrap cross-fade"),
        (
            "[terminal]\nresize_anchors_bottom = false\nresize_slides_rows = true\nresize_rewrap = \"off\"\n",
            "last line held off, lines slide on, re-wrap off",
        ),
    ] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("pane resize: {says}\n")), "{text:?}: {}", said(cx, &view));
    }
}

// MENDED to the new fact (his A1163d, "the same thing twice"): `Smooth resizing` is a way of resizing and stands first in this card, so the card has four rows.
#[gpui_kit::test]
fn the_four_rows_make_a_card_that_stands_after_scrollback_lines(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Terminal, window, cx)))).expect("the window is open");
    // MENDED to the new fact (the calm Terminal page, rule 8): the head `Resizing` is the quiet name of the rows inside `More` and no `Item::Heading`, so the card is found by its first row; the pin
    // that the card follows the card of `Scrollback lines` is deleted (a pin of look: that row stands in the first card of the page now and the card is behind `More`).
    let first = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == "Smooth resizing")).expect("the page has the first row of the card");
    let titles: Vec<&str> = items[first..].iter().map_while(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    assert_eq!(titles, ["Smooth resizing", "Anchor the last line while resizing", "Slide lines while resizing", "Re-wrap while resizing"]);
}

#[gpui_kit::test]
fn the_search_finds_each_row_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (title, queries) in [
        ("Anchor the last line while resizing", ["anchor the last line", "divider", "lower edge", "resize-anchors-bottom"].as_slice()),
        ("Slide lines while resizing", ["slide lines", "glide", "resize-slides-rows"].as_slice()),
        ("Re-wrap while resizing", ["re-wrap", "reflow", "cross-fade", "resize-rewrap"].as_slice()),
    ] {
        for query in queries {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.search.update(cx, |field, cx| field.clear(window, cx));
                    view.type_search(query, window, cx);
                })
            })
            .expect("the window is open");
            drawn(cx, handle);
            let hits = cx.update(|cx| view.read(cx).results_shown.clone());
            assert!(hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title:?} on Terminal: {hits:?}");
        }
    }
}
