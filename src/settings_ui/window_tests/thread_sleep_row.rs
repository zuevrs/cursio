//! The choice `Let idle tabs sleep` on the Agents page, on the tab Thread in view, in the group of the sessions: one row with the words that say what
//! it does, three words in a pill (`Off`, `After 10 minutes`, `After 30 minutes`), a press that picks its word (`Pick::ThreadSleep`), and no
//! fold to open when the file is not as it starts. That the search finds it is the lock-step test of `searchable_of`; that a Thread takes it
//! up is in `workspace/asleep_watch_tests.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::ThreadSleep;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (as the other switch tests do).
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
fn the_tab_thread_has_one_row_for_letting_idle_threads_sleep_with_words_that_say_what_it_does(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Idle tabs sleep").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner said: {titles:?}");
            // DELETED (rule 8, a pin of look): where the row stood among its neighbours. More is cut into parts now (Undo, Thread, Messages, Sessions), and the row stands in its own part.
            let row = rows[at[0]];
            let hint = row.detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            let says = hint.as_ref().map(|(words, _)| words.clone()).unwrap_or_default();
            assert!(says.contains("save memory") && says.contains("next message"), "its words say what it does and what brings it back: {says}");
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pill_has_the_three_words_and_a_press_on_one_that_is_not_chosen_picks_its_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let boxes = page_down_to(cx, handle, &view, "settings-thread-sleep-off");
    assert!(boxes.has("settings-row-idle-tabs-sleep"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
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
fn the_pill_is_in_view_on_the_tab_thread_whatever_the_file_says_and_no_fold_opens_for_a_choice_that_is_not_the_start(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the pill is not behind a line that has to be found, so a choice that is not the start is no reason to open More, and the tab with the list does not draw it.
    for (what, config) in [
        ("nothing", Config::default()),
        ("30m in as many words", Config { thread_sleep: Some(ThreadSleep::After30), ..Config::default() }),
        ("10m", Config { thread_sleep: Some(ThreadSleep::After10), ..Config::default() }),
        ("off", Config { thread_sleep: Some(ThreadSleep::Off), ..Config::default() }),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        assert!(!drawn(cx, handle).has("settings-thread-sleep-off"), "{what}: the tab with the list has no such pill");
        let boxes = super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
        assert!(!more_is_open(cx, &view), "{what}: no fold is open");
        assert!(boxes.has("settings-thread-sleep-off"), "{what}: the pill is drawn on the tab Thread");
    }
}
