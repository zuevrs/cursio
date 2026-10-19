//! The switch `Show thinking` on the Agents page, the page that holds a Thread's own choices: one row under its own heading, with its words, a
//! switch that is on until the file says it is not and writes its key, and a search that finds it by what a person would call it. What the
//! switch does to a Thread is in `chat_ui/window_tests/thoughts_off.rs`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again.
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// What is found for `text`: the rows, as `page/title`, the best first.
fn found_for(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(text, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let seen = said(cx, view);
    let results = seen.lines().find_map(|line| line.trim_start().strip_prefix("results: ")).unwrap_or_default();
    let results = results.rsplit_once(" (the keyboard is on").map_or(results, |(rows, _)| rows);
    results.split("; ").filter(|row| !row.is_empty()).map(str::to_string).collect()
}

#[gpui_kit::test]
fn the_agents_page_has_one_row_for_the_agents_thoughts_under_a_heading_of_the_thread_with_the_words_that_say_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let at: Vec<usize> = items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Row(row) if row.title == "Show thinking")).map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner asked");
            let Item::Row(row) = &items[at[0]] else { unreachable!() };
            let hint = row.detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("The agent's thoughts, folded in a line. Off: they are not shown."),
                "its words say what is shown, and what is not when it is off"
            );
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
            assert!(matches!(items[at[0] - 1], Item::Heading("In a Thread")), "under the heading that names the place of the choice");
            let rows = items.iter().filter(|item| matches!(item, Item::Row(_))).count();
            assert!(rows > 3, "among the rows of the page, not alone on it: {rows}");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_not_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-show-thoughts");
    let switch = boxes.at("settings-show-thoughts");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-show-thinking"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the thoughts are shown, so a press turns them off.
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(*picked.borrow(), [Pick::ShowThoughts(false)]);
    // The file says they are not shown: a press turns them on.
    let off = Config { show_thoughts: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-show-thoughts");
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(*picked.borrow(), [Pick::ShowThoughts(false), Pick::ShowThoughts(true)]);
    // The file says they are shown, in as many words: the same as saying nothing.
    let on = Config { show_thoughts: Some(true), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-show-thoughts");
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(picked.borrow().last(), Some(&Pick::ShowThoughts(false)));
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_words_a_person_has_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for word in ["show thinking", "thinking", "thoughts", "reasoning", "hide thinking"] {
        let found = found_for(cx, handle, &view, word);
        assert!(found.iter().any(|row| row == "agents/Show thinking"), "{word:?} finds the row: {found:?}");
    }
    let found = found_for(cx, handle, &view, "show thinking");
    assert_eq!(found.first().map(String::as_str), Some("agents/Show thinking"), "and it is the best of what is found for its own title: {found:?}");
}
