//! The row `Bar when the list is away` is gone from the Appearance page (his A1163d, `settings_dups`): the list put away is one event and has the one row `Tab list`, and the bar follows the list. What stays is
//! the key (`chrome` since the toolbar has one word for every layout, with the older `chrome_when_list_away` still read: the palette's lines write it, `palette::toolbar_commands_tests`), the line `describe` gives a script,
//! and the way a person finds the row: a search for the old title or its words lands on `Tab list`, with the tabs at the side and with the strip along the top alike.

use super::cursor_rows::into_view;
use super::*;

/// The old row had a title, a choice of two words and a probe for each; none of them is on the page, with the tabs in a list at the side or along the top, and the row `Tab list` is.
#[gpui_kit::test]
fn the_appearance_page_has_no_row_for_the_bar_and_has_the_row_of_the_list(cx: &mut TestAppContext) {
    for tabs in ["vertical", "horizontal"] {
        let config = Config::parse(&format!("tabs = \"{tabs}\"\nchrome_when_list_away = \"always\"\n")).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        let boxes = into_view(cx, handle, &view, "model-under-threads");
        assert!(boxes.has("settings-row-tab-list") && boxes.has("settings-row-model-under-threads"), "{tabs}: the rows of the list are on the page");
        for name in ["chrome-when-list-away-always", "chrome-when-list-away-on-hover", "settings-row-bar-when-the-list-is-away"] {
            assert!(!boxes.has(name), "{tabs}: {name} is not on the page any more: {:?}", boxes.0.keys().filter(|name| name.contains("chrome") || name.contains("bar-when")).collect::<Vec<_>>());
        }
        drop(_guard);
    }
}

#[gpui_kit::test]
fn the_line_for_a_script_says_the_word_of_the_toolbar_with_the_tabs_along_the_top_too(cx: &mut TestAppContext) {
    let top = Config::parse("tabs = \"horizontal\"\nchrome_when_list_away = \"hover\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("toolbar: hover\n"), "the older key's word is the toolbar's, whatever the tabs are: {line}");
}

/// A person who looks for the old row by its title, or by what it was about, finds the row that took its place and no row of the old title: the words of the old row were given to `Tab list`.
#[gpui_kit::test]
fn a_search_for_the_old_title_or_its_words_finds_the_tab_list_row_with_the_tabs_at_the_side_and_along_the_top(cx: &mut TestAppContext) {
    const QUERIES: [&str; 5] = ["bar when the list is away", "top buttons", "on hover", "traffic lights", "chrome"];
    for tabs in ["vertical", "horizontal"] {
        let config = Config::parse(&format!("tabs = \"{tabs}\"\n")).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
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
            assert!(hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Tab list"), "{tabs}: searching for {query:?} finds the row `Tab list`: {hits:?}");
            assert!(!hits.iter().any(|(_, found, _)| *found == "Bar when the list is away"), "{tabs}: and no row of the old title: {hits:?}");
        }
        drop(_guard);
    }
}
