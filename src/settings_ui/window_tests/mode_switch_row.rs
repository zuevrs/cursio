//! The switch `Plan mode without asking` of the Tools page, the last row of More, under `Thread briefing`: one row with a line that says what it does, a switch that is off until the file says `true`, one
//! pick for a press on the switch or on the row's words, and a search that finds it by what a person types for it. What the key does to a request of an agent is in `acp/mode_switch.rs` and
//! `acp/tests/mode_switch.rs`.

use super::tools_calm::{press_on, tools_window};
use super::*;

const TITLE: &str = "Plan mode without asking";

/// More is open: pressed open where it is shut, and left as it is where it is open already (a page that is shown again keeps its folds).
fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    drawn(cx, handle);
    if said(cx, view).contains("more shut") {
        press_on(cx, handle, view, "settings-advanced-tools");
    }
    assert!(said(cx, view).contains("more open"), "{}", said(cx, view));
}

#[gpui_kit::test]
fn the_last_row_of_more_is_a_switch_with_a_line_that_says_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Tools, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == "tools")) else {
                panic!("the page has More");
            };
            let Some(Item::Row(row)) = more.items.last() else { panic!("the last of More is a row") };
            assert_eq!(row.title, TITLE);
            assert!(row.detail.as_ref().is_some_and(|(words, _)| !words.is_empty()), "a line under the title says what it does and where it stops");
            assert!(row.flip.is_some(), "a switch, so that a press on the row's words is a press on it");
            let titles: Vec<&str> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            assert_eq!(titles.iter().filter(|title| **title == TITLE).count(), 1, "one row: {titles:?}");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn it_is_under_more_and_the_page_at_rest_does_not_draw_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let rest = drawn(cx, handle);
    assert!(!rest.has("mode-switch"), "More is shut, so the page at rest is as it was");
    let open = press_on(cx, handle, &view, "settings-advanced-tools");
    assert!(open.has("mode-switch") && open.has("settings-row-plan-mode-without-asking"), "{:?}", open.0.keys().collect::<Vec<_>>());
    let switch = open.at("mode-switch");
    assert!(switch.w >= 24.0 && switch.h >= 24.0, "{switch:?}");
}

#[gpui_kit::test]
fn the_switch_is_off_until_the_file_says_true_and_a_press_picks_the_other_end_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    // The file says nothing: the switch is off, so a press turns it on.
    press_on(cx, handle, &view, "mode-switch");
    assert_eq!(*picked.borrow(), [Pick::AgentsMaySwitchMode(true)]);
    // A press on the row's words is a press on the switch, once.
    press_on(cx, handle, &view, "settings-row-plan-mode-without-asking");
    assert_eq!(*picked.borrow(), [Pick::AgentsMaySwitchMode(true), Pick::AgentsMaySwitchMode(true)], "the row's words are the switch's");
    // The file says it is on: a press turns it off.
    let on = Config { agents_may_switch_mode: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).expect("the window is open");
    super::tools_calm::agents_stand(cx, handle, &view);
    open_more(cx, handle, &view);
    drawn(cx, handle);
    press_on(cx, handle, &view, "mode-switch");
    assert_eq!(picked.borrow().last(), Some(&Pick::AgentsMaySwitchMode(false)));
    assert_eq!(picked.borrow().len(), 3, "a press picks once");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_types_for_it_and_opens_more(cx: &mut TestAppContext) {
    for query in ["enter plan mode", "switch mode", "without asking", "planning"] {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        let at = found
            .iter()
            .position(|(page, title, group)| *page == Page::Tools && *title == TITLE && *group == Some("tools"))
            .unwrap_or_else(|| panic!("{query:?} finds the row in More of the Tools page, and found {:?}", found.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect::<Vec<_>>()));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("more open"), "{query}: the result opens More: {}", said(cx, &view));
        assert!(boxes.has("mode-switch"), "{query}: the switch is drawn where the search went");
    }
}
