//! The two choices about how the lines of a Thread are set, on the Agents page, on the tab Thread in view: `Thread width` (`Narrow`, `Normal` or `Wide`, the last with
//! no cap) and `Wrap long lines` (a switch, off until the file says so). One row each with the words that say what it does, a press that picks (`Pick::ThreadWidth`,
//! `Pick::WrapCode`), and no fold to open when the file is not as it starts. That the search finds them is the lock-step test of `searchable_of`; what a Thread does with them is
//! `chat_ui/window_tests/column_look.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::ThreadWidth;

#[gpui_kit::test]
fn the_tab_thread_has_the_two_rows_with_words_that_say_what_each_does(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the two rows are in view on the tab Thread and no fold holds them.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            for title in ["Thread width", "Wrap long lines"] {
                assert_eq!(titles.iter().filter(|seen| **seen == title).count(), 1, "one row, titled {title}: {titles:?}");
            }
            // DELETED (rule 8, a pin of look): that the width and the wrap stood after the keys of the field. The tab Thread is cut into groups now, and they stand in the group of the reading.
            let words_of = |title: &str| rows.iter().find(|row| row.title == title).and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            let width = words_of("Thread width");
            for word in ["messages", "field", "Wide", "whole pane"] {
                assert!(width.contains(word), "the words under the title say {word}: {width}");
            }
            assert!(!words_of("Wrap long lines").is_empty(), "the wrap row has words under its title");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_step_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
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
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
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
fn no_fold_of_the_agents_page_opens_for_a_file_that_moves_either_key_because_the_rows_are_in_view_on_the_tab_thread() {
    // Mended to the NEW fact (the tabs): the rows are in view, so a file that moves either key opens no fold.
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(!opens("thread_width = \"wide\""), "the width is in view");
    assert!(!opens("thread_width = \"narrow\""), "the narrow step is in view too");
    assert!(!opens("wrap_code = true"), "the wrap is in view");
    assert!(!opens("thread_width = \"normal\"\nwrap_code = false"), "a file that says what is so moves nothing");
}
