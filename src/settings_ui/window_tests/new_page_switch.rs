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
            let thinking = titles.iter().position(|title| *title == "Show thinking").expect("the row of the thinking is there");
            // Mended to the new fact (`build120_thread_calm`, t5): the choice of how the calls of a Thread are shown stands right after the thinking,
            // and the new page follows the two of them, as the other choice of a Thread.
            assert_eq!(titles.get(thinking + 1), Some(&"Calls in a Thread"), "the calls come right after the row of the thinking: {titles:?}");
            // Mended to the new fact (b2782: the row `Hide calls` stands right after how the calls are set, and it is about them): the new page follows the three of them.
            assert_eq!(titles.get(thinking + 2), Some(&"Hide calls"), "which calls are hidden comes right after how they are set: {titles:?}");
            assert_eq!(at[0], thinking + 3, "it comes after the thinking, the calls and the choice of which are hidden, the other choices of a Thread: {titles:?}");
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
fn the_switch_does_not_move_the_switch_of_the_thinking_and_the_thinking_does_not_move_it(cx: &mut TestAppContext) {
    // Each key has its own switch: the page that is off with the thoughts shown is the one that a file with `new_page = false` alone makes, and
    // the thoughts that are off leave the page on.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { new_page: Some(false), ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    page_down_to(cx, handle, &view, "settings-show-thoughts");
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(*picked.borrow(), [Pick::ShowThoughts(false)], "the thoughts are shown while the page is off: a press turns the thoughts off");
    let off = Config { show_thoughts: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-new-page");
    click(cx, handle, "settings-new-page");
    assert_eq!(picked.borrow().last(), Some(&Pick::NewPage(false)), "the page is on while the thoughts are off: a press turns the page off");
}
