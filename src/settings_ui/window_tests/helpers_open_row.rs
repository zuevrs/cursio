//! The row `Workers open` on the Agents page, on the tab Workers & access in view, under the switch of the helpers it hangs on (`helpers_open`): two choices, In tabs and Beside the Manager,
//! that write the word of the file and nothing else; the sentence under the title says what the chosen one does; a file that moves it has no fold to open; a search finds the row by the words a person has.

use super::cursor_rows::into_view;
use super::*;
use crate::config::HelpersOpen;

#[gpui_kit::test]
fn the_row_has_two_choices_and_a_press_on_the_second_writes_beside_and_on_the_first_writes_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("helpers open: tab\n"), "a helper opens in a tab until the file says otherwise: {}", said(cx, &view));
    // Mended to the new fact: the row hangs on the helpers and stands with the caps under it; mended to the NEW fact (the tabs): on the tab Workers & access, in view.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    let boxes = into_view(cx, handle, &view, "helpers-open-beside-the-manager");
    for name in ["helpers-open-in-tabs", "helpers-open-beside-the-manager", "settings-row-workers-open"] {
        assert!(boxes.has(name), "{name} is on the Agents page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("helpers")).collect::<Vec<_>>());
    }
    let (caps, row) = (boxes.at("agent-each-up"), boxes.at("settings-row-workers-open"));
    assert!(row.y < caps.y, "the row is above the caps, both on the tab: {caps:?} {row:?}");
    click(cx, handle, "helpers-open-beside-the-manager");
    assert_eq!(*picked.borrow(), [Pick::HelpersOpen(HelpersOpen::Beside)], "a press on a choice writes the word of that choice, and nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let beside = Config::parse("[orchestration]\nhelpers_open = \"beside\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &beside);
    let (picked, _listening) = listen(cx, &view);
    // The row is in view on its tab, so what a person changed is not behind a line they have to find: there is no fold to open. Mended to the NEW fact (the tabs).
    assert!(said(cx, &view).contains("helpers open: beside\n") && !said(cx, &view).contains("advanced open: agents\n"), "{}", said(cx, &view));
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    into_view(cx, handle, &view, "helpers-open-in-tabs");
    click(cx, handle, "helpers-open-in-tabs");
    assert_eq!(*picked.borrow(), [Pick::HelpersOpen(HelpersOpen::Tab)]);
}

#[gpui_kit::test]
fn the_sentences_say_what_each_choice_does_and_are_not_one_sentence_twice(cx: &mut TestAppContext) {
    use super::super::teach_page::helpers_open_words;
    let _ = cx;
    let (tab, beside) = (helpers_open_words(HelpersOpen::Tab), helpers_open_words(HelpersOpen::Beside));
    assert_ne!(tab, beside);
    assert!(tab.contains("tab") && tab.contains("Manager"), "{tab:?}");
    assert!(beside.contains("beside") && beside.contains("Manager"), "{beside:?}");
    for sentence in [tab, beside] {
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
        assert!(sentence.chars().count() <= 90, "a sentence that wraps once at most in the page: {sentence:?}");
    }
}

#[gpui_kit::test]
fn a_search_for_where_helpers_open_finds_the_row_on_the_agents_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["helpers open", "helpers beside", "helper tabs", "helpers_open"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Agents && *found == "Workers open"),
            "searching for {query:?} finds the row on Agents: {hits:?}"
        );
    }
}
