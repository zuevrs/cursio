//! The row `Search engine` of the Browser's card on the Tools page (`browser_search`): what the address field searches with when what is typed is no address. It stands with the rows
//! of the browser after `Open browser panel` and not at the head of the page; the four engines are a list under a chip (a choice of four words, as every choice of four is), and a press
//! on a word writes that engine; a search finds the row by the words a person has for it, and what a script reads says the engine. What the engine does to the field is
//! `browser::stream::engine_tests`; nothing here pins a size, a colour or a word.

use super::cursor_rows::into_view;
use super::tools_calm::{press_on, tools_window};
use super::*;
use crate::config::SearchEngine;

/// What the search lists for `typed`: page, title and the fold the row is in.
fn hits(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str, Option<&'static str>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.clone())
}

#[gpui_kit::test]
fn the_row_stands_with_the_browsers_rows_in_their_card_and_a_press_on_a_word_of_its_list_writes_that_engine(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("  browser search: duckduckgo\n"), "the file names no engine, so the one that was always there: {}", said(cx, &view));
    // Mended to the new fact (the calm Tools page): the engine is one of the browser's seldom changed rows, behind `More`, which is shut when the page opens and is pressed open here.
    let rest = drawn(cx, handle);
    assert!(said(cx, &view).contains("more shut") && !rest.has("settings-row-search-engine"), "{}", said(cx, &view));
    let boxes = press_on(cx, handle, &view, "settings-advanced-tools");
    for name in ["settings-row-search-engine", "select-settings-browser-search"] {
        assert!(boxes.has(name), "{name} is in the browser's card: {:?}", boxes.0.keys().filter(|name| name.contains("browser") || name.contains("search")).collect::<Vec<_>>());
    }
    let (panel, engine, profile) = (boxes.at("settings-row-open-browser-panel"), boxes.at("settings-row-search-engine"), boxes.at("settings-row-browser-profile"));
    assert!(engine.y > panel.y && engine.y < profile.y, "after the panel and before the profile, with the rows of the browser: {panel:?} {engine:?} {profile:?}");

    // A choice of four words: the chip, and the words appear when it is pressed.
    into_view(cx, handle, &view, "select-settings-browser-search");
    click(cx, handle, "select-settings-browser-search");
    let open = drawn(cx, handle);
    for engine in SearchEngine::ALL {
        let name = format!("settings-browser-search-{}", engine.word());
        assert!(open.has(&name), "{name} is one of the four; what is: {:?}", open.0.keys().filter(|name| name.contains("browser-search")).collect::<Vec<_>>());
    }
    click(cx, handle, "settings-browser-search-google");
    assert_eq!(*picked.borrow(), [Pick::BrowserSearch(SearchEngine::Google)], "a press on a word writes that engine, and nothing else");
}

#[gpui_kit::test]
fn the_window_shows_the_engine_the_file_names_and_the_dump_and_the_search_say_it(cx: &mut TestAppContext) {
    let config = Config::parse("browser_search = \"brave\"\n").unwrap();
    let (_guard, handle, view) = tools_window(cx, &config);
    assert!(said(cx, &view).contains("  browser search: brave\n"), "{}", said(cx, &view));
    // A choice that is not the usual one opens nothing: the row is behind `More`, with the browser's other rows that a person seldom changes.
    assert!(said(cx, &view).contains("more shut"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("settings-row-search-engine"));
    drop(_guard);

    // Each of the words that a person has for the row finds it in the card, and the result draws the row where the search went.
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    for typed in ["search engine", "duckduckgo", "google", "bing", "address bar", "search the web"] {
        let found = hits(cx, handle, &view, typed);
        assert!(found.contains(&(Page::Tools, "Search engine", Some("tools"))), "{typed:?} does not find the row behind More: {found:?}");
    }
    let found = hits(cx, handle, &view, "search engine");
    let at = found.iter().position(|hit| *hit == (Page::Tools, "Search engine", Some("tools"))).expect("the row is found");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("more open"), "the result opens More, where the row is: {}", said(cx, &view));
    assert!(boxes.has("settings-row-search-engine"), "the row is drawn where the search went");
}

#[test]
fn the_reference_names_the_row_of_the_key() {
    let reference = include_str!("../../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `browser_search` |")).expect("REFERENCE.md has a row for browser_search");
    assert!(row.contains("Search engine"), "the row of the key says where it is set in Settings: {row}");
}
