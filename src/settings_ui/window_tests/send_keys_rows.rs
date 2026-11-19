//! The two choices about the keys of a Thread's field, on the Agents page behind More, after the choices that a Thread has of its own: `Send a message with`
//! (`Return` or `Command-Return`, the key that sends: the other begins a new line) and `While the agent works` (`Queue` or `Steer`, what the key that sends does with a message
//! while a turn is at work). One row each with the words that say what it does, a pill of two words, a press that picks the other word (`Pick::SendWith`,
//! `Pick::SendWhileWorking`), the system's own words on a PC, and the fold that opens when the file is not as it starts. That the search finds them is the lock-step test
//! of `searchable_of`; what a Thread does with them is `chat_ui/window_tests/send_keys.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::{SendWhileWorking, SendWith};

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_the_two_rows_after_the_choices_of_a_thread_with_words_that_say_what_each_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            for title in ["Send a message with", "While the agent works"] {
                assert_eq!(titles.iter().filter(|seen| **seen == title).count(), 1, "one row, titled {title}: {titles:?}");
            }
            let carries = titles.iter().position(|title| *title == catalogue_page::more::SWITCH_CARRIES).expect("the row of what a switch carries is there");
            assert_eq!(titles.get(carries + 1), Some(&"Send a message with"), "the key that sends stands after the choices of a Thread's own: {titles:?}");
            assert_eq!(titles.get(carries + 2), Some(&"While the agent works"), "and what it does at work right after it: {titles:?}");
            let words_of = |title: &str| rows.iter().find(|row| row.title == title).and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            let sends = words_of("Send a message with");
            for word in ["Return sends", "Command-Return", "new line"] {
                assert!(sends.contains(word), "the words under the title say {word}: {sends}");
            }
            let works = words_of("While the agent works");
            for word in ["Queue", "waits for the turn to end", "Steer", "into the turn"] {
                assert!(works.contains(word), "the words under the title say {word}: {works}");
            }
        })
    })
    .unwrap();
}

#[test]
fn the_words_under_the_first_row_name_the_keys_of_the_system_it_runs_on() {
    let (mac, pc) = (catalogue_page::more::send_with_about_as(false), catalogue_page::more::send_with_about_as(true));
    assert!(mac.contains("Command-Return") && mac.contains("Shift-Return") && !mac.contains("Ctrl"), "{mac}");
    assert!(pc.contains("Ctrl-Enter") && pc.contains("Shift-Enter") && !pc.contains("Command") && !pc.contains("Return"), "{pc}");
}

#[gpui_kit::test]
fn a_press_on_the_key_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-send-with-return");
    assert!(boxes.has("settings-row-send-a-message-with"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for word in ["settings-send-with-return", "settings-send-with-command-return"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("send")).collect::<Vec<_>>());
    }
    // The file says nothing, which is Return: a press on Command-Return picks it.
    click(cx, handle, "settings-send-with-command-return");
    assert_eq!(*picked.borrow(), [Pick::SendWith(SendWith::CommandReturn)]);
    // The file says command-return: a press on Return picks that.
    let said = Config { send_with: Some(SendWith::CommandReturn), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-send-with-return");
    click(cx, handle, "settings-send-with-return");
    assert_eq!(picked.borrow().last(), Some(&Pick::SendWith(SendWith::Return)));
}

#[gpui_kit::test]
fn a_press_on_the_way_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-send-while-working-queue");
    assert!(boxes.has("settings-row-while-the-agent-works"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for word in ["settings-send-while-working-queue", "settings-send-while-working-steer"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("send")).collect::<Vec<_>>());
    }
    // The file says nothing, which is Queue: a press on Steer picks it.
    click(cx, handle, "settings-send-while-working-steer");
    assert_eq!(*picked.borrow(), [Pick::SendWhileWorking(SendWhileWorking::Steer)]);
    // The file says steer: a press on Queue picks that.
    let said = Config { send_while_working: Some(SendWhileWorking::Steer), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-send-while-working-queue");
    click(cx, handle, "settings-send-while-working-queue");
    assert_eq!(picked.borrow().last(), Some(&Pick::SendWhileWorking(SendWhileWorking::Queue)));
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_moves_either_key_and_stays_shut_for_one_that_says_what_is_so() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(opens("send_with = \"command-return\""), "the key that sends is not as it starts");
    assert!(opens("send_while_working = \"steer\""), "what it does at work is not as it starts");
    assert!(!opens("send_with = \"return\"\nsend_while_working = \"queue\""), "a file that says what is so moves nothing");
    assert!(!opens(""), "nor does an empty one");
}
