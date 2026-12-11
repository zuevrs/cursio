//! The row `Project order` on the Appearance page (`project_order`): the order the projects stand in in the tab list, a choice of three words (By hand, Recent, Created) that is By hand until the file or a press says another. It stands
//! in the group of the tabs, right after `Model under Threads`; the sentence under its title is one short line in the words of the page; a press picks the word and writes the key and nothing else; and a search finds it by the
//! words a person has. What the list does with the word is `workspace/project_order_tests.rs`.

use super::cursor_rows::into_view;
use super::*;
use crate::config::ProjectOrder;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_order_of_the_projects_and_a_press_picks_a_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("tabs = \"vertical\"\n").unwrap());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "project-order-recent");
    for name in ["settings-row-project-order", "project-order-by-hand", "project-order-recent", "project-order-created"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("project")).collect::<Vec<_>>());
    }
    click(cx, handle, "project-order-recent");
    assert_eq!(*picked.borrow(), [Pick::ProjectOrder(ProjectOrder::Recent)], "a press on a word picks it, and writes nothing else");
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("project_order = \"recent\""), "the key and its word: {written}");
    assert_eq!(Config::parse(&written).unwrap().project_order, ProjectOrder::Recent, "{written}");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let created = Config::parse("tabs = \"vertical\"\nproject_order = \"created\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &created);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "project-order-by-hand");
    click(cx, handle, "project-order-by-hand");
    assert_eq!(*picked.borrow(), [Pick::ProjectOrder(ProjectOrder::Hand)], "a press on By hand picks it");
    let back = crate::config_edit::apply(&written, &picked.borrow()[0].changes()).unwrap();
    assert_eq!(Config::parse(&back).unwrap().project_order, ProjectOrder::Hand, "{back}");
}

/// The row stands in the group of the tabs, after `Model under Threads` and before the tall rows of the window's style and the import: a row nearer the top would push Density down past what the scripts of the suite
/// click without scrolling (`pages.rs` pins that).
#[gpui_kit::test]
fn the_row_stands_after_the_row_about_the_model_and_moves_no_row_that_a_script_clicks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("tabs = \"vertical\"\n").unwrap());
    let first = drawn(cx, handle);
    let (body, density) = (first.at("settings-body"), first.at("compact-layout"));
    // MENDED to the new fact (the calm Appearance page, as `pages.rs`): the switch ends 522 down a page of 520, and a script presses its middle, which is inside the page.
    assert!(density.middle() - body.y <= 520.0, "Compact layout is where the scripts click it, in a page of 520: {density:?} in {body:?}");
    let boxes = into_view(cx, handle, &view, "project-order-recent");
    let (model, order, import) = (boxes.at("settings-row-model-under-threads"), boxes.at("settings-row-project-order"), boxes.at("import-terminal"));
    assert!(order.y > model.bottom() - 1.0, "the row is under the row about the model: {model:?} {order:?}");
    assert!(order.bottom() < import.y, "and before the import, which is last on the page: {order:?} {import:?}");
}

#[gpui_kit::test]
fn the_sentence_is_one_short_line_in_the_words_of_the_page(cx: &mut TestAppContext) {
    use super::super::terminal_page::{PROJECT_ORDER_ABOUT, PROJECT_ORDER_WORDS};
    let _ = cx;
    assert_eq!(PROJECT_ORDER_ABOUT, "Which project the tab list shows first: by hand, last used or newest");
    assert!(PROJECT_ORDER_ABOUT.chars().count() <= 72, "a sentence that does not wrap in the page: {PROJECT_ORDER_ABOUT:?}");
    assert!(!PROJECT_ORDER_ABOUT.ends_with('.'), "the page's sentences have no full stop: {PROJECT_ORDER_ABOUT:?}");
    // The search knows the words of the row's title, of the three words it offers and of the things a person says in looking for it.
    for word in ["project order", "recent", "created", "newest", "by hand", "sort", "folder", "tab list"] {
        assert!(PROJECT_ORDER_WORDS.contains(word), "the search words have {word:?}: {PROJECT_ORDER_WORDS}");
    }
}

#[gpui_kit::test]
fn a_search_for_the_order_of_the_projects_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["project order", "sort projects", "newest folder", "recent projects"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Project order"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
