//! The row `Bar when the list is away` on the Appearance page (`chrome_when_list_away`, design40): two choices (Always, On hover) that write the word of the file and nothing
//! else, the line `describe` gives a script, the place of the row (after `Hide the tab list` and before `Model under Threads`, moving no row above it) and a search that finds it by the words a
//! person has. It is drawn, and found, only with the tabs in a list at the side: with the tabs along the top there is no list to put away and a choice could never act (his A1144d; the test at the foot).
//! The test of its sentence, which said why the choice does nothing while the tabs are along the top, is gone with that sentence: the row is not drawn there.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ChromeWhenListAway;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_bar_and_a_press_on_a_choice_writes_that_word(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\nchrome_when_list_away = \"always\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("chrome when list away: always\n"), "{line}");
    let boxes = drawn(cx, handle);
    for name in ["chrome-when-list-away-always", "chrome-when-list-away-on-hover", "settings-row-bar-when-the-list-is-away"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("chrome")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "chrome-when-list-away-on-hover");
    click(cx, handle, "chrome-when-list-away-on-hover");
    assert_eq!(*picked.borrow(), [Pick::ChromeWhenListAway(ChromeWhenListAway::Hover)], "a press on a choice writes the word of that choice, and nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let hover = Config::parse("tabs = \"vertical\"\nchrome_when_list_away = \"hover\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &hover);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("chrome when list away: hover\n"));
    into_view(cx, handle, &view, "chrome-when-list-away-always");
    click(cx, handle, "chrome-when-list-away-always");
    assert_eq!(*picked.borrow(), [Pick::ChromeWhenListAway(ChromeWhenListAway::Always)]);
}

#[gpui_kit::test]
fn the_line_for_a_script_says_that_there_is_no_list_to_put_away_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\nchrome_when_list_away = \"hover\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("chrome when list away: hover (the tabs are along the top: no list to put away)"), "{line}");
}

/// The row stands in the group of the list, after `Tab list` and before `Model under Threads`: no row above it moves.
#[gpui_kit::test]
fn the_row_stands_after_the_hiding_and_before_the_model_row(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let boxes = into_view(cx, handle, &view, "chrome-when-list-away-on-hover");
    // MENDED to the new fact (his A980b): the row that was `Auto-hide the tab list` is the one row `Tab list` (title box `settings-row-tab-list`).
    let (hide, bar, model) = (boxes.at("settings-row-tab-list"), boxes.at("settings-row-bar-when-the-list-is-away"), boxes.at("settings-row-model-under-threads"));
    assert!(bar.y > hide.bottom() - 1.0, "the row is under Tab list: {hide:?} {bar:?}");
    assert!(bar.bottom() < model.y + 1.0, "and before Model under Threads: {bar:?} {model:?}");
}

// MENDED to the new fact (his A1144d, rule 8): a window of a test has the strip along the top until the config says otherwise, and the row is not drawn nor found there any more (the test at the foot says so), so
// the search is made with the tabs in a list at the side, where the row is.
#[gpui_kit::test]
fn a_search_for_the_bar_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    for query in ["bar when the list is away", "top buttons", "on hover", "traffic lights", "chrome"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Bar when the list is away"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}

/// His A1144d (row 3 of `pack_top_bar_like_rex_1127`: «настройки я переключал»): with the tabs along the top there is no list to put away, so a choice on this row could never do anything and the page said so under a switch that did
/// nothing. A row that can never act is not drawn then, and a search does not find it (a row that is not there cannot be found); with the tabs at the side the row and its words are where they were. The three rows that say
/// `Does nothing while X is off` stay: they have a switch of their own that makes them act.
#[gpui_kit::test]
fn the_row_is_not_drawn_nor_found_by_a_search_while_the_tabs_are_along_the_top_and_both_come_back_with_the_tabs_at_the_side(cx: &mut TestAppContext) {
    const QUERIES: [&str; 4] = ["bar when the list is away", "top buttons", "traffic lights", "chrome"];
    for (tabs, there) in [("horizontal", false), ("vertical", true)] {
        let config = Config::parse(&format!("tabs = \"{tabs}\"\n")).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        // The rows on either side of it stand where the page has them, so that a missing row is not a page that was not scrolled.
        let boxes = into_view(cx, handle, &view, "model-under-threads");
        assert!(boxes.has("settings-row-model-under-threads") && boxes.has("settings-row-tab-list"), "{tabs}: the neighbours of the row are on the page");
        assert_eq!(boxes.has("settings-row-bar-when-the-list-is-away"), there, "{tabs}: the row is drawn only where there is a list to put away: {:?}", boxes.0.keys().filter(|name| name.contains("chrome") || name.contains("bar-when")).collect::<Vec<_>>());
        assert_eq!(boxes.has("chrome-when-list-away-on-hover"), there, "{tabs}: and so are its two choices");
        for query in QUERIES {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.search.update(cx, |field, cx| field.clear(window, cx));
                    view.type_search(query, window, cx);
                })
            })
            .expect("the window is open");
            drawn(cx, handle);
            let hits = cx.update(|cx| view.read(cx).results_shown.clone());
            assert_eq!(hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Bar when the list is away"), there, "{tabs}: a search for {query:?}: {hits:?}");
        }
        drop(_guard);
    }
}
