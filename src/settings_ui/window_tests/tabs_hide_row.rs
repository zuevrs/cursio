//! The row `Auto-hide the tab list` on the Appearance page (`tabs_hide`, build124 t2; named `Hide the tab list` until fix434): a switch that is off until the file or a press says auto, the sentence
//! under its title (and what it says instead while the tabs are along the top), the line `describe` gives a script, a press that writes the key and
//! nothing else, the place of the row (in the group of the tabs, after `Sidebar swipe`) and a search that finds it by the words a person has.

use super::cursor_rows::into_view;
use super::*;
use crate::config::TabsHide;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_hiding_and_a_press_turns_it_on_and_off(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("tabs hide: never"), "it is off until it is turned on: {line}");
    let boxes = drawn(cx, handle);
    // Mended to the new fact (fix434): the row is named `Auto-hide the tab list`, so its title box is `settings-row-auto-hide-the-tab-list` and the old name's box is gone; the switch's own
    // probe `hide-tab-list` is the one the scripts press and does not change.
    for name in ["hide-tab-list", "settings-row-auto-hide-the-tab-list"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("hide")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("settings-row-hide-the-tab-list"), "the row has the name that says what it does now");
    into_view(cx, handle, &view, "hide-tab-list");
    click(cx, handle, "hide-tab-list");
    assert_eq!(*picked.borrow(), [Pick::TabsHide(TabsHide::Auto)], "a press on the switch of a row that is off turns it on, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tabs hide: auto\n"));
    into_view(cx, handle, &view, "hide-tab-list");
    click(cx, handle, "hide-tab-list");
    assert_eq!(*picked.borrow(), [Pick::TabsHide(TabsHide::Never)]);
}

#[gpui_kit::test]
fn the_line_for_a_script_says_that_there_is_no_list_to_hide_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\ntabs_hide = \"auto\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("tabs hide: auto (the tabs are along the top: no list to hide)"), "{line}");
}

/// The row stands in the group of the tabs, after the gesture of the list, and not straight under the `Tabs` pictures: a row there pushed Density 36
/// points down, past the 543 that the scripts of the suite click without scrolling (`pages.rs` pins that), and this is the place that moves none of them.
#[gpui_kit::test]
fn the_row_stands_after_the_swipe_in_the_group_of_the_tabs_and_moves_no_row_that_a_script_clicks(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let first = drawn(cx, handle);
    let (body, density) = (first.at("settings-body"), first.at("density-compact"));
    assert!(density.bottom() - body.y <= 543.0, "Density is where `scale_gui.sh` clicks it, in a page of 543: {density:?} in {body:?}");
    let boxes = into_view(cx, handle, &view, "hide-tab-list");
    // Mended to the new fact (build242, item 3): `New tab opens` is a row of General now, so the swipe is the row that the gesture follows, Tab details.
    assert!(!boxes.has("settings-row-new-tab-opens"), "New tab opens is a row of General, not of this page");
    let (details, swipe, hide, import) =
        (boxes.at("settings-row-tab-details"), boxes.at("settings-row-sidebar-swipe"), boxes.at("settings-row-auto-hide-the-tab-list"), boxes.at("import-terminal"));
    assert!(hide.y > swipe.bottom() - 1.0, "the row is under Sidebar swipe, the other way the list is shown: {swipe:?} {hide:?}");
    assert!(swipe.y > details.bottom() - 1.0 && swipe.y < hide.y, "after Tab details, with the swipe between: {details:?} {swipe:?} {hide:?}");
    assert!(hide.bottom() < import.y, "and before the import, which is last on the page: {hide:?} {import:?}");
}

#[gpui_kit::test]
fn the_sentence_says_what_the_switch_does_and_changes_with_the_layout(cx: &mut TestAppContext) {
    use super::super::terminal_page::{tabs_hide_words, tabs_hide_words_on};
    let _ = cx;
    let (with_list, without) = (tabs_hide_words(true), tabs_hide_words(false));
    // Mended to the new fact (fix434): the row was `It comes back when the pointer is at the left edge`, which did not say what comes back or why it was away; it is now what the
    // switch does (hidden until the pointer touches the edge, as the Dock is) and what the bar says meanwhile. That is two sentences, so they wrap in the page and the 72 letters of one
    // line are asked of the horizontal sentence only; the page's rule of no full stop at the end stays for both.
    let right = tabs_hide_words_on(true, crate::config::TabsSide::Right);
    // The Mac's line says the Dock and a PC's says a taskbar that hides itself (`os_words`), so the whole line is pinned on the Mac and its two ends on every system.
    #[cfg(target_os = "macos")]
    {
        assert_eq!(with_list, "Hidden until the pointer touches the left edge, like the Dock. The bar then names only the tab in front", "the sentence the owner asked for (A914d)");
        assert_eq!(right, "Hidden until the pointer touches the right edge, like the Dock. The bar then names only the tab in front", "a list at the right is touched at the right edge");
    }
    for (sentence, edge) in [(with_list, "left"), (right, "right")] {
        assert!(sentence.starts_with(&format!("Hidden until the pointer touches the {edge} edge, ")), "{sentence:?}");
        assert!(sentence.ends_with("The bar then names only the tab in front"), "{sentence:?}");
    }
    for sentence in [with_list, without] {
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
    assert!(without.chars().count() <= 72, "a sentence that does not wrap in the page: {without:?}");
    assert!(without.contains("Horizontal") && without.contains("no list"), "the row says why it does nothing: {without:?}");
    assert_ne!(with_list, without);
}

#[gpui_kit::test]
fn a_search_for_the_hiding_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The old name's words stay in the row's search words (fix434), so `hide the tab list` and `hide` still find the row that is `Auto-hide the tab list` now.
    for query in ["hide the tab list", "auto-hide the tab list", "autohide sidebar", "auto hide tabs", "left edge", "drawer", "hot edge", "hide"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Auto-hide the tab list"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
