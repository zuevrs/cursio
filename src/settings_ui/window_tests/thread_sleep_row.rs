//! The choice `Let idle tabs sleep` on the Agents page, behind More, beside the other choices of a Thread: one row with the words that say what
//! it does, three words in a pill (`Off`, `After 10 minutes`, `After 30 minutes`), a press that picks its word (`Pick::ThreadSleep`), and the
//! fold that opens when the file is not as it starts. That the search finds it is the lock-step test of `searchable_of`; that a Thread takes it
//! up is in `workspace/asleep_watch_tests.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::ThreadSleep;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (as `new_page_switch.rs` does).
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

fn more_is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_one_row_for_letting_idle_threads_sleep_after_the_new_page_with_words_that_say_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Let idle tabs sleep").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner said: {titles:?}");
            // MENDED to the new fact (r115: `Retry when the server fails` of build53 came in between the new page's row and this one, so the
            // pin of build55 that said "right after the new page" was false on the merge): the three choices of a Thread's own stand together,
            // in this order, and this one is the last of them.
            let page = titles.iter().position(|title| *title == "New message at the top").expect("the row of the new page is there");
            // MENDED to the new fact (r115, build53): the choice `Retry when the server fails` stands between the new page's and this one, so the
            // choices of a Thread's own are three in a line and this one is the last of them.
            let retry = titles.iter().position(|title| *title == catalogue_page::more::RETRY_TURNS).expect("the row of the retry is there");
            assert_eq!(retry, page + 1, "the retry comes right after the new page: {titles:?}");
            assert_eq!(at[0], retry + 1, "it comes right after the other choices of a Thread's own: {titles:?}");
            let row = rows[at[0]];
            let hint = row.detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("An idle Thread or agent lets go of its program to save memory; your next message brings it back. It also happens sooner when many are idle."),
                "its words say what it does, what brings it back, and that a crowd of idle ones hastens it"
            );
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pill_has_the_three_words_and_a_press_on_one_that_is_not_chosen_picks_its_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = page_down_to(cx, handle, &view, "settings-thread-sleep-off");
    assert!(boxes.has("settings-row-let-idle-tabs-sleep"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for word in ["settings-thread-sleep-off", "settings-thread-sleep-after-10-minutes", "settings-thread-sleep-after-30-minutes"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // The file says nothing: it is half an hour, so a press on the other two picks them.
    click(cx, handle, "settings-thread-sleep-off");
    click(cx, handle, "settings-thread-sleep-after-10-minutes");
    assert_eq!(*picked.borrow(), [Pick::ThreadSleep(ThreadSleep::Off), Pick::ThreadSleep(ThreadSleep::After10)]);
    // The file says it is off: a press on half an hour picks that.
    let off = Config { thread_sleep: Some(ThreadSleep::Off), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-thread-sleep-off");
    click(cx, handle, "settings-thread-sleep-after-30-minutes");
    assert_eq!(picked.borrow().last(), Some(&Pick::ThreadSleep(ThreadSleep::After30)));
}

#[gpui_kit::test]
fn the_more_of_agents_opens_for_a_choice_that_is_not_the_start_and_stays_shut_for_the_start_in_as_many_words(cx: &mut TestAppContext) {
    for (what, config, opens) in [
        ("nothing", Config::default(), false),
        ("30m in as many words", Config { thread_sleep: Some(ThreadSleep::After30), ..Config::default() }, false),
        ("10m", Config { thread_sleep: Some(ThreadSleep::After10), ..Config::default() }, true),
        ("off", Config { thread_sleep: Some(ThreadSleep::Off), ..Config::default() }, true),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        let boxes = drawn(cx, handle);
        assert_eq!(more_is_open(cx, &view), opens, "{what}");
        assert_eq!(boxes.has("settings-thread-sleep-off"), opens, "{what}: the pill is drawn only while More is open");
    }
}
