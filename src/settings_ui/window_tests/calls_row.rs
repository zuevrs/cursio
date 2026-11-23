//! The choice `Calls in a Thread` of the Agents page (`build120_thread_calm`, t5; his form `thread_calm`, Q2 A and its setting): two words in a pill, `Grouped`
//! and `Every call`, in the fold `More` next to `Show thinking`, a press that picks the other word (`Pick::ThreadCalls`, which writes `thread_calls`), and
//! words under the title that say what each does. That the search finds it is the lock-step test of `searchable_of`; what the choice does to a Thread
//! is in `chat_ui/window_tests/calls_grouped.rs`. Nothing is started and nothing is written.

use super::keyboard_page::touch;
use super::*;
use crate::config::ThreadCalls;

#[gpui_kit::test]
fn the_choice_is_a_row_of_more_that_stands_next_to_the_thoughts_and_says_what_each_word_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let titles: Vec<&str> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            let thoughts = titles.iter().position(|title| *title == "Show thinking").expect("the row of the thoughts");
            let calls: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Calls in a Thread").map(|(at, _)| at).collect();
            assert_eq!(calls, vec![thoughts + 1], "one row, right after the thoughts: {titles:?}");
            let Some(Item::Row(row)) = more.items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "Calls in a Thread")) else { unreachable!() };
            let words = row.detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default();
            for word in ["one line", "Every call", "row"] {
                assert!(words.contains(word), "the words under the title say {word}: {words}");
            }
        })
    })
    .unwrap();
}

// Mended to the new fact (b3269): four ways are a select (`controls::SELECT_FROM`), as `Hide calls` is, so a word is taken from its list and no longer pressed on a track.
#[gpui_kit::test]
fn a_word_taken_from_the_list_of_the_four_ways_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "select-settings-thread-calls");
    assert!(boxes.has("settings-row-calls-in-a-thread"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for (row, pick) in [
        ("settings-thread-calls-grouped", ThreadCalls::Grouped),
        ("settings-thread-calls-every-call", ThreadCalls::Every),
        ("settings-thread-calls-diff-focus", ThreadCalls::DiffFocus),
        ("settings-thread-calls-detailed", ThreadCalls::Detailed),
    ] {
        touch(cx, handle, &view, "select-settings-thread-calls");
        assert!(drawn(cx, handle).has(row), "{row} is a row of the list that is open");
        click(cx, handle, row);
        assert_eq!(picked.borrow().last(), Some(&Pick::ThreadCalls(pick)), "{row}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each word taken");
}
