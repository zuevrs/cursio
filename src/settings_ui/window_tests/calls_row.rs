//! The choice `Calls in a Thread` of the Agents page (`build120_thread_calm`, t5; his form `thread_calm`, Q2 A and its setting): two words in a pill, `Grouped`
//! and `Every call`, in the fold `More` next to `Show thinking`, a press that picks the other word (`Pick::ThreadCalls`, which writes `thread_calls`), and
//! words under the title that say what each does. That the search finds it is the lock-step test of `searchable_of`; what the choice does to a Thread
//! is in `chat_ui/window_tests/calls_grouped.rs`. Nothing is started and nothing is written.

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

#[gpui_kit::test]
fn a_press_on_the_word_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-thread-calls-grouped");
    assert!(boxes.has("settings-row-calls-in-a-thread"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for word in ["settings-thread-calls-grouped", "settings-thread-calls-every-call"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("calls")).collect::<Vec<_>>());
    }
    // The file says nothing, which in a test is the rows of before: a press on Grouped picks it.
    click(cx, handle, "settings-thread-calls-grouped");
    assert_eq!(*picked.borrow(), [Pick::ThreadCalls(ThreadCalls::Grouped)]);
    // The file says grouped: a press on Every call picks that.
    let grouped = Config { thread_calls: Some(ThreadCalls::Grouped), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&grouped, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-thread-calls-every-call");
    click(cx, handle, "settings-thread-calls-every-call");
    assert_eq!(picked.borrow().last(), Some(&Pick::ThreadCalls(ThreadCalls::Every)));
}
