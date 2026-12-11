//! The row `Close finished workers` on the Agents page, in the fold More of the page for every agent and right after `Workers open` (`helpers_close`): one row, with a sentence under the title that says
//! what the chosen time does, four words (never and three times, so a select, as the page's choices of four words or more are) of which the one taken from the list is picked (`Pick::HelpersClose`),
//! and the fold opens by itself where the file moves it. That the search finds it is the lock-step test of `searchable_of`, which this also reads the place of; what the window does with a tab is
//! `workspace/helper_close_window_tests.rs`. Nothing is started and nothing is written.

use super::keyboard_page::touch;
use super::*;
use crate::config::HelpersClose;

/// The sentence under the title of the row, for a window that opened on `file`.
fn sentence_for(cx: &mut TestAppContext, file: &str) -> String {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(file).expect("a file"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            // Mended to the new fact: the row stands in the fold More, so the fold is looked into as well.
            let row = items
                .iter()
                .flat_map(|item| match item {
                    Item::Advanced(group) => group.items.iter().collect::<Vec<_>>(),
                    other => vec![other],
                })
                .find_map(|item| match item {
                    Item::Row(row) if row.title == "Close finished workers" => Some(row),
                    _ => None,
                });
            row.and_then(|row| row.detail.as_ref().map(|(words, _)| words.to_string())).expect("the row has a sentence under its title")
        })
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_the_row_right_after_where_helpers_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            // Mended to the new fact: the rows of what hangs on the helpers are in the fold More, under their own title, and the row is looked for there.
            let titled = |item: &Item| if let Item::Row(row) = item { Some(row.title) } else { None };
            let titles: Vec<&str> = items
                .iter()
                .flat_map(|item| match item {
                    Item::Advanced(group) => group.items.iter().filter_map(titled).collect::<Vec<_>>(),
                    other => titled(other).into_iter().collect(),
                })
                .collect();
            assert_eq!(titles.iter().filter(|seen| **seen == "Close finished workers").count(), 1, "one row, titled Close finished workers: {titles:?}");
            let open = titles.iter().position(|title| *title == "Workers open").expect("the row of where helpers open is there");
            assert_eq!(titles.get(open + 1), Some(&"Close finished workers"), "it stands right after where helpers open, which it is the end of: {titles:?}");
            // The search is given the row in the same place, behind the fold More.
            let planned = view.searchable_of(Page::Agents);
            let at = planned.iter().position(|(title, ..)| *title == "Close finished workers").expect("the search has the row");
            assert_eq!(planned[at - 1].0, "Workers open");
            assert_eq!(planned[at].3, Some(ADVANCED_AGENTS), "behind the fold of the page");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_sentence_says_what_the_chosen_time_does_and_that_a_pinned_tab_stays(cx: &mut TestAppContext) {
    let never = sentence_for(cx, "");
    assert!(never.contains("stays until you close it"), "the way the window has been: {never}");
    for (word, time) in [("5m", "5 minutes"), ("30m", "30 minutes"), ("1h", "an hour")] {
        let said = sentence_for(cx, &format!("[orchestration]\nhelpers_close = \"{word}\"\n"));
        assert!(said.contains(time) && said.contains("closes") && said.contains("pinned"), "{word}: {said}");
        assert_ne!(said, never);
    }
    for sentence in [never, sentence_for(cx, "[orchestration]\nhelpers_close = \"30m\"\n")] {
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
        assert!(sentence.chars().count() <= 90, "a sentence that wraps once at most in the page: {sentence:?}");
    }
}

#[gpui_kit::test]
fn the_four_words_are_a_select_and_a_word_taken_from_its_list_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("helpers close: never\n"), "no tab is closed until the file says a time: {}", said(cx, &view));
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "select-helpers-close");
    assert!(boxes.has("settings-row-close-finished-workers"), "the row's title is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.contains("close")).collect::<Vec<_>>());
    assert!(!boxes.has("helpers-close-never"), "the words are in a list that is shut, and not a track: {:?}", boxes.0.keys().filter(|name| name.contains("helpers-close")).collect::<Vec<_>>());
    for (row, pick) in [
        ("helpers-close-after-5-minutes", HelpersClose::After5),
        ("helpers-close-after-30-minutes", HelpersClose::After30),
        ("helpers-close-after-an-hour", HelpersClose::After60),
        ("helpers-close-never", HelpersClose::Never),
    ] {
        touch(cx, handle, &view, "select-helpers-close");
        assert!(drawn(cx, handle).has(row), "{row} is a row of the list that is open");
        click(cx, handle, row);
        assert_eq!(picked.borrow().last(), Some(&Pick::HelpersClose(pick)), "{row}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each word taken");
}

#[gpui_kit::test]
fn the_chosen_word_is_the_one_the_page_tells_and_the_page_is_asked_what_the_file_says(cx: &mut TestAppContext) {
    for (word, close) in [("never", HelpersClose::Never), ("5m", HelpersClose::After5), ("30m", HelpersClose::After30), ("1h", HelpersClose::After60)] {
        let (_guard, _handle, view) = settings_window(cx, Page::Agents, &Config::parse(&format!("[orchestration]\nhelpers_close = \"{word}\"\n")).expect("a file"));
        assert!(said(cx, &view).contains(&format!("helpers close: {word}\n")), "{word}: {}", said(cx, &view));
        assert_eq!(cx.update(|cx| view.read(cx).config.orchestration.helpers_close), close);
    }
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_moves_the_choice_because_the_row_is_in_it() {
    // Mended to the new fact: the row is in the fold More, so a file that sets a time opens the fold (what a person set is never behind a line they have to find), and the word that is the default does not.
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    for word in ["5m", "30m", "1h"] {
        assert!(opens(&format!("[orchestration]\nhelpers_close = \"{word}\"\n")), "{word}: the row is in More, and More does not open for it");
    }
    assert!(!opens("[orchestration]\nhelpers_close = \"never\"\n"), "never is as an empty file says");
}
