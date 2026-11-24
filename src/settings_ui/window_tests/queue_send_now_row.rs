//! The row `Send now on a waiting message` of the Agents page, behind More, right after `While the agent works`: a pill of two words (`Stop and send`, `Steer`) that picks
//! `Pick::QueueSendNow`, one row of its title, and the fold that opens when the file is not as it starts. That the search finds it is the lock-step test of `searchable_of`; what a Thread
//! does with the choice is `chat_ui/window_tests/queue_send_now.rs` and `acp/tests/send_now_stopping.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::QueueSendNow;

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_one_row_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let titles: Vec<&str> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            assert_eq!(titles.iter().filter(|seen| **seen == catalogue_page::more::QUEUE_SEND_NOW).count(), 1, "one row of its title: {titles:?}");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_word_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-queue-send-now-steer");
    for name in ["settings-queue-send-now-stop-and-send", "settings-queue-send-now-steer"] {
        assert!(boxes.has(name), "{name} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("send-now")).collect::<Vec<_>>());
    }
    // The file says nothing, which is the stop: a press on Steer picks it.
    click(cx, handle, "settings-queue-send-now-steer");
    assert_eq!(*picked.borrow(), [Pick::QueueSendNow(QueueSendNow::Steer)]);
    // The file says steer: a press on the stop picks that.
    let said = Config { queue_send_now: Some(QueueSendNow::Steer), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-queue-send-now-stop-and-send");
    click(cx, handle, "settings-queue-send-now-stop-and-send");
    assert_eq!(picked.borrow().last(), Some(&Pick::QueueSendNow(QueueSendNow::Interrupt)));
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_says_steer_and_stays_shut_for_one_that_says_what_is_so() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(opens("queue_send_now = \"steer\""), "what Send now does is not as it starts");
    assert!(!opens("queue_send_now = \"interrupt\""), "a file that says what is so moves nothing");
    assert!(!opens(""), "nor does an empty one");
}
