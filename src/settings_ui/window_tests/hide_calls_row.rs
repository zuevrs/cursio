//! The choice `Hide calls` on the Agents page behind More, right after `Calls in a Thread`: one row with the words that say what it does, four words that are a select (the page's
//! choices of four words or more are), a press on a word of its list that picks it (`Pick::HideCalls`), and the fold that opens when the file is not as it starts. That the search
//! finds it is the lock-step test of `searchable_of`, which this also reads the place of; what a Thread does with it is `chat_ui/window_tests/calls_hidden.rs`. Nothing is started and
//! nothing is written.

use super::keyboard_page::touch;
use super::*;
use crate::config::HideCalls;

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_the_row_right_after_the_calls_with_words_that_say_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            assert_eq!(titles.iter().filter(|seen| **seen == "Hide calls").count(), 1, "one row, titled Hide calls: {titles:?}");
            let calls = titles.iter().position(|title| *title == "Calls in a Thread").expect("the row of how calls are set is there");
            assert_eq!(titles.get(calls + 1), Some(&"Hide calls"), "it stands right after how the calls are set: {titles:?}");
            assert_eq!(titles.get(calls + 2), Some(&"New message at the top"), "and the new page follows: {titles:?}");
            let words = rows[calls + 1].detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default();
            for word in ["The ones that worked", "All:", "Answers only", "failed", "asks", "always stays"] {
                assert!(words.contains(word), "the words under the title say {word}: {words}");
            }
            // The search is given the row in the same place, and finds the fold it is behind.
            let planned = view.searchable_of(Page::Agents);
            let at = planned.iter().position(|(title, ..)| *title == "Hide calls").expect("the search has the row");
            assert_eq!(planned[at - 1].0, "Calls in a Thread");
            assert_eq!(planned[at].3, Some(ADVANCED_AGENTS), "behind More");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_four_words_are_a_select_and_a_word_taken_from_its_list_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "select-settings-hide-calls");
    assert!(boxes.has("settings-row-hide-calls"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("settings-hide-calls-off"), "the words are in a list that is shut, and not a track: {:?}", boxes.0.keys().filter(|name| name.contains("hide-calls")).collect::<Vec<_>>());
    for (row, pick) in [
        ("settings-hide-calls-the-ones-that-worked", HideCalls::Worked),
        ("settings-hide-calls-all", HideCalls::All),
        ("settings-hide-calls-answers-only", HideCalls::Answers),
        ("settings-hide-calls-off", HideCalls::Nothing),
    ] {
        touch(cx, handle, &view, "select-settings-hide-calls");
        assert!(drawn(cx, handle).has(row), "{row} is a row of the list that is open");
        click(cx, handle, row);
        assert_eq!(picked.borrow().last(), Some(&Pick::HideCalls(pick)), "{row}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each word taken");
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_moves_the_choice_and_stays_shut_for_one_that_says_what_is_so() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    for word in ["worked", "all", "answers"] {
        assert!(opens(&format!("hide_calls = \"{word}\"")), "{word} is not as it starts");
    }
    assert!(!opens("hide_calls = \"none\""), "a file that says what is so moves nothing");
}
