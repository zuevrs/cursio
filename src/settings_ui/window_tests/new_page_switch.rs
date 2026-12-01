//! The switch `New message at the top` on the Agents page, behind More, the page that holds a Thread's own choices: one row, with the words that
//! say what it does and what off is, and a switch that is on until the file says it is not and writes its key (`Pick::NewPage`). That the search
//! finds it is the lock-step test of `searchable_of` and the script `new_page_switch_gui.sh`; what the switch does to a Thread is in
//! `chat_ui/window_tests/page_switch.rs` and that a Thread that is open takes it up is in `workspace/settings.rs`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (see `thinking_switch.rs`).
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

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_one_row_for_the_new_page_after_the_thinking_with_the_words_that_say_what_off_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "New message at the top").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner asked: {titles:?}");
            // Mended to the new fact (his A1163d): `Show thinking`, `Calls in a Thread` and `Hide calls` are one choice, `What a Thread shows`, and the new page follows it, as the other choice of a Thread.
            let shows = titles.iter().position(|title| *title == "What a Thread shows").expect("the choice of what a Thread shows is there");
            assert_eq!(at[0], shows + 1, "it comes right after the one choice of what a Thread shows: {titles:?}");
            let row = rows[at[0]];
            let hint = row.detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("A message you send rises to the top of the Thread and the answer grows under it. Off: the Thread stays at its end."),
                "its words say what it does, and what it is when it is off"
            );
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_not_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The switch is behind More, which is opened first (and stays open when the file is read again).
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-new-page");
    let switch = boxes.at("settings-new-page");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-new-message-at-the-top"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the page is on, so a press turns it off.
    click(cx, handle, "settings-new-page");
    assert_eq!(*picked.borrow(), [Pick::NewPage(false)]);
    // The file says it is off: a press turns it on.
    let off = Config { new_page: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-new-page");
    click(cx, handle, "settings-new-page");
    assert_eq!(*picked.borrow(), [Pick::NewPage(false), Pick::NewPage(true)]);
    // The file says it is on, in as many words: the same as saying nothing.
    let on = Config { new_page: Some(true), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-new-page");
    click(cx, handle, "settings-new-page");
    assert_eq!(picked.borrow().last(), Some(&Pick::NewPage(false)));
}

#[gpui_kit::test]
fn the_switch_does_not_move_the_choice_of_what_a_thread_shows_and_that_does_not_move_it(cx: &mut TestAppContext) {
    // Mended to the new fact (his A1163d): the thoughts are a word of the one choice `What a Thread shows` now, not a switch. Each key has its own control: the page that is off with the
    // choice at its start is the one that a file with `new_page = false` alone makes, and thoughts that are off leave the page on.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { new_page: Some(false), ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    page_down_to(cx, handle, &view, "select-settings-thread-calls");
    super::keyboard_page::touch(cx, handle, &view, "select-settings-thread-calls");
    click(cx, handle, "settings-thread-calls-no-thinking");
    assert_eq!(*picked.borrow(), [Pick::ThreadCalls(crate::config::ThreadCalls::NoThinking)], "the thoughts are shown while the page is off: a press on `No thinking` turns them off");
    let off = Config { thread_calls: Some(crate::config::ThreadCalls::NoThinking), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-new-page");
    click(cx, handle, "settings-new-page");
    assert_eq!(picked.borrow().last(), Some(&Pick::NewPage(false)), "the page is on while the thoughts are off: a press turns the page off");
}
