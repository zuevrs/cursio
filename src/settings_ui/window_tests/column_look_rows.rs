//! The two choices about how the lines of a Thread are set, on the Agents page behind More, after the keys of the field: `Thread width` (`Narrow`, `Normal` or `Wide`, the last with
//! no cap) and `Wrap long lines` (a switch, off until the file says so). One row each with the words that say what it does, a press that picks (`Pick::ThreadWidth`,
//! `Pick::WrapCode`), and the fold that opens when the file is not as it starts. That the search finds them is the lock-step test of `searchable_of`; what a Thread does with them is
//! `chat_ui/window_tests/column_look.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::ThreadWidth;

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_the_two_rows_after_the_keys_of_the_field_with_words_that_say_what_each_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            for title in ["Thread width", "Wrap long lines"] {
                assert_eq!(titles.iter().filter(|seen| **seen == title).count(), 1, "one row, titled {title}: {titles:?}");
            }
            // MENDED to the new fact (`queue_send_now`): the row `Send now on a waiting message` stands between the keys of the field and the width, so the width is counted from it.
            let keys = titles.iter().position(|title| *title == "Send now on a waiting message").expect("the row of what Send now does is there");
            assert_eq!(titles.get(keys + 1), Some(&"Thread width"), "the width stands after the keys of the field and what Send now does: {titles:?}");
            assert_eq!(titles.get(keys + 2), Some(&"Wrap long lines"), "and the wrap right after it: {titles:?}");
            let words_of = |title: &str| rows.iter().find(|row| row.title == title).and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            let width = words_of("Thread width");
            for word in ["messages", "field", "Wide", "whole pane"] {
                assert!(width.contains(word), "the words under the title say {word}: {width}");
            }
            let wrap = words_of("Wrap long lines");
            for word in ["code", "diff", "command printed", "Off", "scrolls along"] {
                assert!(wrap.contains(word), "the words under the title say {word}: {wrap}");
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_step_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-thread-width-narrow");
    assert!(boxes.has("settings-row-thread-width"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for word in ["settings-thread-width-narrow", "settings-thread-width-normal", "settings-thread-width-wide"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("width")).collect::<Vec<_>>());
    }
    // The file says nothing, which is Normal: a press on Wide picks it, and on Narrow too.
    click(cx, handle, "settings-thread-width-wide");
    click(cx, handle, "settings-thread-width-narrow");
    assert_eq!(*picked.borrow(), [Pick::ThreadWidth(ThreadWidth::Wide), Pick::ThreadWidth(ThreadWidth::Narrow)]);
    // The file says wide: a press on Normal picks that.
    let wide = Config { thread_width: Some(ThreadWidth::Wide), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&wide, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-thread-width-normal");
    click(cx, handle, "settings-thread-width-normal");
    assert_eq!(picked.borrow().last(), Some(&Pick::ThreadWidth(ThreadWidth::Normal)));
}

#[gpui_kit::test]
fn the_wrap_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-wrap-code");
    assert!(boxes.has("settings-row-wrap-long-lines"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: lines do not wrap, so a press turns it on.
    click(cx, handle, "settings-wrap-code");
    assert_eq!(*picked.borrow(), [Pick::WrapCode(true)]);
    // The file says it is on: a press turns it off.
    let on = Config { wrap_code: Some(true), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-wrap-code");
    click(cx, handle, "settings-wrap-code");
    assert_eq!(picked.borrow().last(), Some(&Pick::WrapCode(false)));
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_moves_either_key_and_stays_shut_for_one_that_says_what_is_so() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(opens("thread_width = \"wide\""), "the width is not as it starts");
    assert!(opens("thread_width = \"narrow\""), "the narrow step is not as it starts either");
    assert!(opens("wrap_code = true"), "the wrap is not as it starts");
    assert!(!opens("thread_width = \"normal\"\nwrap_code = false"), "a file that says what is so moves nothing");
}
