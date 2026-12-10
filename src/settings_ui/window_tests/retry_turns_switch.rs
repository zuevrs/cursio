//! The switch `Retry when the server fails` on the Agents page, behind More, beside the other choices of a Thread (`build53_retry_after_failure`):
//! one row, right after `What a Thread shows`, with the words that say what it does and what off is, and a switch that is on until the file
//! says it is not and writes its key (`Pick::RetryTurns`). A file that says it is off opens More, as the other choices of a Thread do, and a
//! search finds the row. What the key does to a turn is in `acp/tests/retry_turns.rs`; the script is `thread_retry_gui.sh`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (as a script would).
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

fn is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_one_row_for_the_retry_right_after_what_a_thread_shows_with_the_words_that_say_what_off_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Retry when the server fails").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the task says: {titles:?}");
            let shows = titles.iter().position(|title| *title == catalogue_page::more::THREAD_SHOWS).expect("the row of what a Thread shows is there");
            assert_eq!(at[0], shows + 1, "it comes right after the choices of a Thread that are there: {titles:?}");
            let hint = rows[at[0]].detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("A turn that the service failed before the agent did anything is sent again, up to 3 times, after 8, 16 and 32 seconds. Off: you press Try again."),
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
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-retry-turns");
    let switch = boxes.at("settings-retry-turns");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-retry-when-the-server-fails"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the switch is on, so a press turns it off.
    click(cx, handle, "settings-retry-turns");
    assert_eq!(*picked.borrow(), [Pick::RetryTurns(false)]);
    // The file says it is off: a press turns it on.
    let off = Config { retry_failed_turns: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-retry-turns");
    click(cx, handle, "settings-retry-turns");
    assert_eq!(*picked.borrow(), [Pick::RetryTurns(false), Pick::RetryTurns(true)]);
}

#[gpui_kit::test]
fn the_switch_does_not_move_the_switches_beside_it_and_they_do_not_move_it(cx: &mut TestAppContext) {
    // Each key has its own switch: a file with `show_thoughts = false` alone leaves the retry on, and a press on the retry says only its own key.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { show_thoughts: Some(false), ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    page_down_to(cx, handle, &view, "settings-retry-turns");
    click(cx, handle, "settings-retry-turns");
    assert_eq!(*picked.borrow(), [Pick::RetryTurns(false)], "the retry is on while the thoughts are off: a press turns the retry off");
}

#[gpui_kit::test]
fn the_more_of_agents_opens_for_a_retry_that_is_off_and_stays_shut_for_the_default_said_in_words(cx: &mut TestAppContext) {
    {
        // (One window at a time: a window holds the lock of the tests until its guard goes, so the first is closed before the next is opened.)
        let said = Config::parse("retry_failed_turns = true").unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &said);
        assert!(!drawn(cx, handle).has("settings-retry-turns") && !is_open(cx, &view), "the default in as many words is no reason to open More");
    }
    let off = Config::parse("retry_failed_turns = false").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &off);
    let boxes = drawn(cx, handle);
    assert!(is_open(cx, &view), "More is open from the first frame for a retry that is off");
    assert!(boxes.has("settings-retry-turns"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_finds_the_row_behind_more_and_opens_the_fold_on_the_hit(cx: &mut TestAppContext) {
    for typed in ["retry", "overloaded", "try again", "server fails"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let rows = super::agent_list::found(cx, handle, &view, typed);
        let wanted = "agents/Retry when the server fails";
        let at = rows.iter().position(|row| row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("  advanced open: agents\n"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has("settings-retry-turns"), "{typed:?}: the switch is drawn after the hit opened More");
    }
}
