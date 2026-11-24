//! The row `Use Display P3` on the Terminal page (`display_p3`, b3498): a switch that is on until the file or a press says off, the line `describe` says for a script, a press that
//! writes the key and nothing else, a search that finds the row by the words a person has for it, and a Windows page that has no row for it (the colour space of a layer is a Mac's own call).

use super::cursor_rows::into_view;
use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_display_p3_that_is_on_and_a_press_turns_it_off_and_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("display p3 on"), "it is on until it is turned off: {line}");
    let boxes = drawn(cx, handle);
    for name in ["display-p3", "settings-row-use-display-p3"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("p3")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "display-p3");
    click(cx, handle, "display-p3");
    assert_eq!(*picked.borrow(), [Pick::DisplayP3(false)], "a press on the switch of a row that is on turns it off, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let off = Config::parse("[terminal]\ndisplay_p3 = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &off);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("display p3 off"));
    into_view(cx, handle, &view, "display-p3");
    click(cx, handle, "display-p3");
    assert_eq!(*picked.borrow(), [Pick::DisplayP3(true)]);
}

#[gpui_kit::test]
fn a_search_for_the_colour_space_finds_the_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["display p3", "wide gamut", "srgb", "colour space"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Use Display P3"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}

#[gpui_kit::test]
fn a_page_drawn_as_windows_draws_it_has_no_row_for_it_and_a_mac_has_one(cx: &mut TestAppContext) {
    for windows in [false, true] {
        let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &Config::default());
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 3000.0);
        let shown = boxes.0.keys().filter(|name| name.contains("p3")).collect::<Vec<_>>();
        assert_eq!(boxes.has("display-p3"), !windows, "the switch is drawn only where the Mac's layer is there to be told (windows: {windows}); drawn: {shown:?}");
        assert_eq!(boxes.has("settings-row-use-display-p3"), !windows, "and so is its title (windows: {windows}); drawn: {shown:?}");
    }
}
