//! The row `Model under Threads` on the Appearance page (`list_rows`, `build138_thread_send_models` t3): a switch that is off until the file or a press says
//! `with_model`, the sentence under its title, the line `describe` gives a script, a press that writes the key and nothing else, the place of the row (in the
//! group of the tabs, after `Hide the tab list`) and a search that finds it by the words a person has.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ListRows;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_model_and_a_press_turns_it_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("list rows: title\n"), "it is off until it is turned on: {}", said(cx, &view));
    let boxes = drawn(cx, handle);
    for name in ["model-under-threads", "settings-row-model-under-threads"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("model")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "model-under-threads");
    click(cx, handle, "model-under-threads");
    assert_eq!(*picked.borrow(), [Pick::ListRows(ListRows::WithModel)], "a press on the switch of a row that is off turns it on, and writes nothing else");
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().list_rows, ListRows::WithModel, "{written}");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("list_rows = \"with_model\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("list rows: with_model\n"));
    into_view(cx, handle, &view, "model-under-threads");
    click(cx, handle, "model-under-threads");
    assert_eq!(*picked.borrow(), [Pick::ListRows(ListRows::Title)], "a press on a switch that is on turns it off");
}

/// The row stands in the group of the tabs, after `Tab list` (and `Bar when the list is away`) and before the tall rows of the window's style: a row nearer the top pushes Density down
/// past the 543 points that the scripts of the suite click without scrolling (`pages.rs` pins that).
#[gpui_kit::test]
fn the_row_stands_after_the_tab_list_row_and_moves_no_row_that_a_script_clicks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("tabs = \"vertical\"\n").unwrap());
    let first = drawn(cx, handle);
    let (body, density) = (first.at("settings-body"), first.at("density-compact"));
    assert!(density.bottom() - body.y <= 543.0, "Density is where `scale_gui.sh` clicks it, in a page of 543: {density:?} in {body:?}");
    let boxes = into_view(cx, handle, &view, "model-under-threads");
    // MENDED to the new fact (his A980b): the row that was `Auto-hide the tab list` is the one row `Tab list` (title box `settings-row-tab-list`).
    let (hide, model, import) = (boxes.at("settings-row-tab-list"), boxes.at("settings-row-model-under-threads"), boxes.at("import-terminal"));
    assert!(model.y > hide.bottom() - 1.0, "the row is under the other row about the list: {hide:?} {model:?}");
    assert!(model.bottom() < import.y, "and before the import, which is last on the page: {model:?} {import:?}");
}

#[gpui_kit::test]
fn the_sentence_is_one_short_line_in_the_words_of_the_page(cx: &mut TestAppContext) {
    use super::super::terminal_page::{MODEL_ROWS_ABOUT, MODEL_ROWS_WORDS};
    let _ = cx;
    assert_eq!(MODEL_ROWS_ABOUT, "The agent and its model under the name, in the tab list and in Sessions");
    assert!(MODEL_ROWS_ABOUT.chars().count() <= 72, "a sentence that does not wrap in the page: {MODEL_ROWS_ABOUT:?}");
    assert!(!MODEL_ROWS_ABOUT.ends_with('.'), "the page's sentences have no full stop: {MODEL_ROWS_ABOUT:?}");
    // The search knows the words of the row's title, of the line it adds and of the things a person says in looking for it.
    for word in ["model", "threads", "agent", "sonnet", "sessions", "vertical", "second line"] {
        assert!(MODEL_ROWS_WORDS.contains(word), "the search words have {word:?}: {MODEL_ROWS_WORDS}");
    }
}

#[gpui_kit::test]
fn a_search_for_the_model_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["model under threads", "second line agent", "sonnet", "thread rows"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Model under Threads"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
