//! The row `Thread text size` of the Agents page behind More: how big the agent's words are in a Thread, apart from the window, `Normal` (the file says nothing) or a step under or over it. It stands right
//! after the rows about how the lines of a Thread are set (`Wrap long lines`, and before `Diff view`), says in one line what it changes and what it leaves alone, picks `Pick::ThreadText` on a press, and
//! opens the fold when the file says a step that is not Normal. That the search finds the row is the lock-step test of `searchable_of`; what a Thread does with it is
//! `chat_ui/window_tests/text_size.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::ThreadText;

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_the_row_thread_text_size_after_the_wrap_with_words_that_say_what_it_leaves_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            assert_eq!(titles.iter().filter(|seen| **seen == "Thread text size").count(), 1, "one row, titled Thread text size: {titles:?}");
            let wrap = titles.iter().position(|title| *title == "Wrap long lines").expect("the row of the wrap is there");
            assert_eq!(titles.get(wrap + 1), Some(&"Thread text size"), "the size stands right after the wrap: {titles:?}");
            assert_eq!(titles.get(wrap + 2), Some(&"Diff view"), "and the diff view after it: {titles:?}");
            let says = rows.iter().find(|row| row.title == "Thread text size").and_then(|row| row.detail.as_ref()).map(|(line, _)| line.to_string()).unwrap_or_default();
            for word in ["agent", "window", "messages", "code", "field"] {
                assert!(says.contains(word), "the words under the title say {word}: {says}");
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_step_picks_it_and_what_it_writes_is_what_a_thread_reads(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-thread-text-large");
    assert!(boxes.has("settings-row-thread-text-size"), "the row's title is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.contains("text")).collect::<Vec<_>>());
    for word in ["settings-thread-text-small", "settings-thread-text-normal", "settings-thread-text-large"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("thread-text")).collect::<Vec<_>>());
    }
    // The file says nothing, which is Normal: a press on Large picks it.
    click(cx, handle, "settings-thread-text-large");
    assert_eq!(*picked.borrow(), [Pick::ThreadText(ThreadText::Large)]);
    let written = crate::config_edit::apply("", &Pick::ThreadText(ThreadText::Large).changes()).expect("the pick makes a file");
    assert!(written.contains("thread_text = \"large\""), "the key and its word: {written}");
    assert_eq!(Config::parse(&written).expect("the file reads").thread_text(), ThreadText::Large);
    // The file says large: a press on Normal picks that, and the file it makes reads Normal.
    let large = Config { thread_text: Some(ThreadText::Large), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&large, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-thread-text-normal");
    click(cx, handle, "settings-thread-text-normal");
    assert_eq!(picked.borrow().last(), Some(&Pick::ThreadText(ThreadText::Normal)));
    let back = crate::config_edit::apply(&written, &Pick::ThreadText(ThreadText::Normal).changes()).expect("the pick makes a file");
    assert_eq!(Config::parse(&back).expect("the file reads").thread_text(), ThreadText::Normal);
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_says_a_step_and_stays_shut_for_one_that_says_normal() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(opens("thread_text = \"large\"") && opens("thread_text = \"small\""), "a step is not as it starts");
    assert!(!opens("thread_text = \"normal\""), "a file that says what is so moves nothing");
    assert!(!opens(""), "an empty file moves nothing");
}
