//! The row on the tab Thread of the Agents page, which says whether a Thread shows the card of the windows that the agent looks at: `Show the windows the agent looks at` (key
//! `computer_card`). A switch that is on until the file says it is off; it says in a line where the card stands and what off does, picks its own pick on a press, and has no fold to open when the file
//! turns it off (it is in view). That the search finds it is the lock-step test of `searchable_of`; what a Thread draws is `chat_ui/window_tests/computer_card.rs`. Nothing is started and nothing is written.

use super::*;

#[gpui_kit::test]
fn the_tab_thread_has_the_row_of_the_windows_with_words_that_say_what_it_is(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            // DELETED (rule 8, a pin of look): that the row stood right after the two pin rows. The tab Thread is cut into groups now, and the row stands in the group of the reading.
            assert_eq!(titles.iter().filter(|title| **title == "Computer windows").count(), 1, "one row, titled Computer windows: {titles:?}");
            let says = rows.iter().find(|row| row.title == "Computer windows").and_then(|row| row.detail.as_ref()).map(|(line, _)| line.to_string()).unwrap_or_default();
            // MENDED to the new fact: the sentence no longer says what Off does, the switch shows it. DELETED (rule 8, a pin of a word): that it says Thread, which the shorter sentence leaves out.
            for word in ["card", "window"] {
                assert!(says.contains(word), "the words under the title say {word}: {says}");
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_off_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-computer-card");
    assert!(boxes.has("settings-row-computer-windows"), "the row's title is named for the scripts: {:?}", boxes.0.keys().filter(|key| key.contains("windows")).collect::<Vec<_>>());
    // The file says nothing: it is on, so a press turns it off.
    click(cx, handle, "settings-computer-card");
    assert_eq!(*picked.borrow(), [Pick::ComputerCard(false)]);
    // What that pick writes is the key `computer_card`, and a config that reads it back has no card.
    let written = crate::config_edit::apply("", &Pick::ComputerCard(false).changes()).expect("the pick makes a file");
    assert!(written.contains("computer_card = false"), "the key and its word: {written}");
    assert!(!Config::parse(&written).expect("the file reads").computer_card());
    // The file says it is off: a press turns it on.
    let off = Config { computer_card: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-computer-card");
    click(cx, handle, "settings-computer-card");
    assert_eq!(picked.borrow().last(), Some(&Pick::ComputerCard(true)));
}

#[test]
fn no_fold_of_the_agents_page_opens_for_a_file_that_leaves_the_card_out_because_the_row_is_in_view_on_the_tab_thread() {
    // Mended to the NEW fact (the tabs): the row is in view, so off opens no fold.
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(!opens("computer_card = false"), "off is in view on its tab");
    assert!(!opens("computer_card = true"), "a file that says what is so moves nothing");
    assert!(!opens(""), "an empty file moves nothing");
}
