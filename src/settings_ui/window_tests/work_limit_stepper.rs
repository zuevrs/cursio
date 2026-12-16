//! Settings, Agents: the row `Threads working at once`, on the tab Workers & access in view, beside `Workers per agent` and not under it (`max_working_threads`): off until a person asks for a number; the
//! plus writes one, the minus at one takes the key out; no fold opens for a file that says a number (the row is in view); a search finds the row by what a person would type.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_row_starts_off_and_the_plus_asks_for_one_and_the_minus_has_nothing_below_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    assert!(said(cx, &view).contains("work limit: off\n"), "nothing is limited until a person asks: {}", said(cx, &view));
    let boxes = into_view(cx, handle, &view, "work-limit-up");
    for name in ["work-limit-down", "work-limit-up", "settings-row-threads-at-once"] {
        assert!(boxes.has(name), "{name} is on the Agents page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("work")).collect::<Vec<_>>());
    }
    let (each, row) = (boxes.at("agent-each-up"), boxes.at("settings-row-threads-at-once"));
    assert!(row.y > each.y, "the row stands beside the cap on what one agent starts, a row of its own under the cap's row and not in it: {each:?} {row:?}");
    click(cx, handle, "work-limit-down");
    assert!(picked.borrow().is_empty(), "there is nothing below off: a press on the minus writes nothing: {:?}", picked.borrow());
    click(cx, handle, "work-limit-up");
    assert_eq!(*picked.borrow(), [Pick::MostWorking(Some(1))], "the first press asks for one Thread at a time, and nothing else is written");
}

#[gpui_kit::test]
fn a_number_in_the_file_is_in_view_on_its_tab_and_the_plus_and_the_minus_step_it_by_one(cx: &mut TestAppContext) {
    let two = Config::parse("max_working_threads = 2\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &two);
    let (picked, _listening) = listen(cx, &view);
    // Mended to the NEW fact (the tabs): the row is in view on the tab Workers & access, so a limit that was set is not behind a line to be found, and More stays shut.
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)), "More has nothing that is set");
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    assert!(said(cx, &view).contains("work limit: 2\n"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "work-limit-down");
    click(cx, handle, "work-limit-up");
    click(cx, handle, "work-limit-down");
    assert_eq!(*picked.borrow(), [Pick::MostWorking(Some(3)), Pick::MostWorking(Some(1))]);
}

#[gpui_kit::test]
fn a_zero_in_the_file_is_no_limit_and_leaves_more_shut_as_a_file_with_no_key_does(cx: &mut TestAppContext) {
    let zero = Config::parse("max_working_threads = 0\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &zero);
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)), "no limit is what the page starts as");
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    assert!(said(cx, &view).contains("work limit: off\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_minus_at_one_turns_the_limit_off_and_the_plus_stops_at_sixteen(cx: &mut TestAppContext) {
    let one = Config::parse("max_working_threads = 1\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &one);
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    into_view(cx, handle, &view, "work-limit-down");
    click(cx, handle, "work-limit-down");
    assert_eq!(*picked.borrow(), [Pick::MostWorking(None)], "one is the least: the minus below it is no limit, which takes the key out");
    drop(_guard);
    let most = Config::parse("max_working_threads = 16\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &most);
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    into_view(cx, handle, &view, "work-limit-up");
    click(cx, handle, "work-limit-up");
    assert!(picked.borrow().is_empty(), "sixteen is the most the stepper goes to: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_row_stands_right_after_the_cap_on_what_one_agent_starts_and_says_in_one_short_line_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    // Mended to the NEW fact (the tabs): the rows are in view on the tab Workers & access and no fold holds them.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Agents, window, cx))).expect("the window is open");
    assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Workers & access has no fold");
    let titles: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    let each = titles.iter().position(|title| *title == "Workers per agent").expect("the cap on what one agent starts");
    assert_eq!(titles.iter().position(|title| *title == "Threads at once"), Some(each + 1), "one row, beside the cap and not under it: {titles:?}");
    let Some(Item::Row(row)) = items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "Threads at once")) else { unreachable!() };
    let help = row.detail.as_ref().map(|detail| detail.0.to_string()).unwrap_or_default();
    assert!(!help.is_empty() && help.chars().count() <= 90 && !help.contains('\n') && !help.ends_with('.'), "one short line of help, with no full stop, and not {help:?}");
    assert!(help.contains("Queue"), "the line says where a message past the limit waits: {help:?}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["threads working", "work at once", "concurrency", "limit threads", "max working threads"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Agents && *title == "Threads at once"), "{query:?}: {found:?}");
    }
}
