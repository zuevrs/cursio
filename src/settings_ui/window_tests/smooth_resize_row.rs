//! The row `Smooth resizing` on the Terminal page (`smooth_resize`, b3500): a switch that is off until the file or a press says on, the line `describe` says for a script, a press that writes
//! the key and nothing else, and a search that finds the row by the words a person has for it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_smooth_resizing_that_is_off_and_a_press_turns_it_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("smooth resizing off"), "it is off until it is turned on: {line}");
    // MENDED to the new fact (`pack_settings_same_thing_twice_1129`): the row stands first in the card `Resizing`, below `Scrolling`, and not in the card of the panes, so the page is taken down to it
    // before it is looked for.
    into_view(cx, handle, &view, "smooth-resize");
    let boxes = drawn(cx, handle);
    for name in ["smooth-resize", "settings-row-smooth-resizing"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("smooth")).collect::<Vec<_>>());
    }
    // It is the first of the card `Resizing`, above the three that were always there, and the card of the panes has `Terminal anchoring` right after `Pane buttons at rest` now.
    let row = |title: &str| format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
    let (smooth, anchor, rewrap) = (boxes.at(&row("Smooth resizing")), boxes.at(&row("Anchor the last line while resizing")), boxes.at(&row("Re-wrap while resizing")));
    assert!(smooth.bottom() <= anchor.y + 1.0 && anchor.y < rewrap.y, "the order of the card: {smooth:?} {anchor:?} {rewrap:?}");
    let titles: Vec<&str> = cx.update(|cx| view.read(cx).searchable_plan(Page::Terminal).into_iter().map(|(title, ..)| title).collect());
    let at = |title: &str| titles.iter().position(|one| *one == title).unwrap_or_else(|| panic!("{title}: {titles:?}"));
    assert_eq!(at("Anchor the last line while resizing"), at("Smooth resizing") + 1, "the search lists the row where the page draws it: {titles:?}");
    assert_eq!(at("Terminal anchoring"), at("Pane buttons at rest") + 1, "nothing of the panes' card is left between them: {titles:?}");
    click(cx, handle, "smooth-resize");
    assert_eq!(*picked.borrow(), [Pick::SmoothResize(true)], "a press on the switch of a row that is off turns it on, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("[terminal]\nsmooth_resize = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("smooth resizing on"));
    into_view(cx, handle, &view, "smooth-resize");
    click(cx, handle, "smooth-resize");
    assert_eq!(*picked.borrow(), [Pick::SmoothResize(false)]);
}

#[gpui_kit::test]
fn a_search_for_what_the_row_does_finds_it_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["smooth resizing", "reflow", "flicker"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Smooth resizing"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
