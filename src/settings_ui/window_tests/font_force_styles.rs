//! Settings, Terminal, Terminal font, `Force bold and italic styles` (`font.force_styles`, b3497): a switch that is off until the file turns it on. A press picks its key, the
//! readout says what the file has, and the search finds the row by what a person who sees a bold that is not bold would type.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_switch_is_off_as_the_file_has_it_and_a_press_picks_the_key_both_ways(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["settings-row-force-bold-and-italic-styles", "font-force-styles"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("force") || name.contains("font")).collect::<Vec<_>>());
    }
    assert!(said(cx, &view).contains("force styles off,"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "font-force-styles");
    click(cx, handle, "font-force-styles");
    assert_eq!(*picked.borrow(), [Pick::FontForceStyles(true)]);
    drop(guard);
    let on = Config::parse("[font]\nforce_styles = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("force styles on,"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "font-force-styles");
    click(cx, handle, "font-force-styles");
    assert_eq!(*picked.borrow(), [Pick::FontForceStyles(false)]);
}

#[gpui_kit::test]
fn a_search_for_a_bold_that_is_not_bold_finds_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["force bold", "faux italic", "synthesize styles", "fake bold"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Force bold and italic styles"), "searching for {query:?} finds the row on Terminal: {hits:?}");
    }
}
