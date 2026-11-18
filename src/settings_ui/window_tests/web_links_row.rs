//! The row `Open web links in` of the Terminal page: where a click on a web link in a pane opens it, the browser of the system (as a link always went) or a tab of Cursio's own
//! Browser. Two words that write the key `web_links` and nothing else, in the card of the links that open other programs and before that row.

use super::*;
use crate::config::WebLinks;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_where_web_links_open_and_a_press_picks_a_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("links: open web in system"), "a link goes to the browser of the system until it is told otherwise: {line}");
    super::cursor_rows::into_view(cx, handle, &view, "terminal-web-links-system");
    let boxes = drawn(cx, handle);
    for name in ["terminal-web-links-system", "terminal-web-links-cursio", "settings-row-open-web-links-in"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("link")).collect::<Vec<_>>());
    }
    assert!(
        boxes.at("settings-row-open-web-links-in").y < boxes.at("settings-row-links-that-open-apps").y,
        "the web, which is what most links are, comes before the links that open other programs"
    );
    click(cx, handle, "terminal-web-links-cursio");
    click(cx, handle, "terminal-web-links-system");
    assert_eq!(*picked.borrow(), [Pick::WebLinks(WebLinks::Cursio), Pick::WebLinks(WebLinks::System)], "a press on a word writes that word's key, and nothing else");
    drop(_guard);
    let cursio = Config::parse("[terminal]\nweb_links = \"cursio\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &cursio);
    assert!(said(cx, &view).contains("links: open web in cursio"), "{}", said(cx, &view));
}

/// The rows that the search lists for what was typed.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

#[gpui_kit::test]
fn the_row_is_found_by_the_words_that_a_person_looks_for_it_by(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for words in ["web links", "open web links", "browser", "url", "default browser"] {
        let titles = search_titles(cx, handle, &view, words);
        assert!(titles.contains(&(Page::Terminal, "Open web links in")), "a search for {words:?} finds the row on the Terminal page: {titles:?}");
    }
}
