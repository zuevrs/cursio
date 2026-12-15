//! What a screen reader and the keyboard find in Customize (`reader.rs`): the rows of a pill are the items of a list that the pill names, the press of a row is a button that says what the row
//! is and whether it is open, the arrows, Home and End walk the rows with the keyboard, the Tab key stops at one row of the list, and a list that is empty says why once it has stood so for half
//! a second. The home that the view looks at is a folder that the test made. The test platform has no reader, so the window is told that one is reading (`reader::hear`).

use super::tests::{Stand, type_search};
use super::*;
use crate::settings_ui::reader;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::{AnyWindowHandle, ElementId, Role, TestAppContext};
use std::time::Duration;

/// A home with three skills, whose rows the tests walk.
fn three_skills(name: &str) -> Stand {
    let stand = Stand::new(name);
    stand.skill(".claude", "review", "Reads a change before it is merged");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    stand.skill(".claude", "plan", "Plans the work in steps");
    stand
}

/// The ids of the rows that the page drew, from the top down: `customize-row-skills-NAME`, and not what stands beside a row (its switch, its link) under a longer name.
fn rows_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let boxes = drawn(cx, handle);
    let mut rows: Vec<(f32, String)> =
        boxes.0.iter().filter(|(name, _)| name.starts_with("customize-row-skills-") && name.split('-').count() == 4).map(|(name, spot)| (spot.y, name.clone())).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|row| row.1).collect()
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &'static str) {
    let keystroke = gpui_kit::Keystroke::parse(keys).expect("a key");
    cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(keystroke, cx)).expect("the window is open");
    drawn(cx, handle);
}

/// What the Tab key does: the keyboard goes to the next stop of the window, or with `back` to the one before it.
fn tab(cx: &mut TestAppContext, handle: AnyWindowHandle, back: bool) {
    cx.update_window(handle, move |_, window, cx| if back { window.focus_prev(cx) } else { window.focus_next(cx) }).expect("the window is open");
    drawn(cx, handle);
}

/// Where the keyboard is, by the name that the window says it by.
fn keyboard(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).map(|name| name.trim_end_matches(" (ring)").to_string()).expect("the window says where the keyboard is")
}

fn put_keyboard_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let stop = view.update(cx, |view, cx| view.stop(name, cx));
        window.focus(&stop, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_rows_of_a_pill_are_the_items_of_a_list_that_it_names_and_the_press_of_a_row_says_what_it_is_and_whether_it_is_open(cx: &mut TestAppContext) {
    let _stand = three_skills("reader-rows");
    let _heard = reader::hear();
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, _view) = crate::settings_ui::customize::tests::the_sheet(cx);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let nodes = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, _| {
            gpui_kit::base::test_support::snapshots(window)
                .iter()
                .filter_map(|node| Some((node.role()?, node.label().map(str::to_string), node.expanded(), node.path().to_vec())))
                .collect::<Vec<_>>()
        })
        .expect("the window is open")
    };
    let all = nodes(cx);
    let list = all.iter().find(|node| node.0 == Role::List && node.3.last() == Some(&ElementId::from("customize-list"))).unwrap_or_else(|| panic!("the rows are a list: {all:?}"));
    assert_eq!(list.1.as_deref(), Some(tr!("skills")), "the pill names it");
    // Only the items that `reader.rs` makes: a control of the kit may have an item of its own inside a row.
    let items = all
        .iter()
        .filter(|node| node.0 == Role::ListItem && node.3.starts_with(&list.3) && node.3.last().is_some_and(|id| id.to_string().starts_with("customize-item-")))
        .count();
    assert_eq!(items, 3, "one item for each skill: {all:?}");
    type Node = (Role, Option<String>, Option<bool>, Vec<ElementId>);
    let press = |all: &[Node]| {
        all.iter().find(|node| node.0 == Role::Button && node.3.last() == Some(&ElementId::from("customize-row-skills-review"))).cloned().expect("the press of the row is a button")
    };
    let shut = press(&all);
    assert!(shut.1.as_deref().is_some_and(|words| words.starts_with("review") && words.contains("Reads a change before it is merged")), "it says what the sighted row says: {shut:?}");
    assert_eq!(shut.2, Some(false), "a row that is shut says so");
    click(cx, handle, "customize-row-skills-review");
    drawn(cx, handle);
    assert_eq!(press(&nodes(cx)).2, Some(true), "and once it is pressed, that it is open");
}

#[gpui_kit::test]
fn the_arrows_home_and_end_walk_the_rows_and_go_round_at_the_ends(cx: &mut TestAppContext) {
    let _stand = three_skills("reader-keys");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let rows = rows_drawn(cx, handle);
    assert_eq!(rows.len(), 3, "{rows:?}");
    put_keyboard_on(cx, handle, &view, &rows[0]);
    assert_eq!(keyboard(cx, &view), rows[0]);
    key(cx, handle, "down");
    assert_eq!(keyboard(cx, &view), rows[1], "down goes to the next row");
    key(cx, handle, "end");
    assert_eq!(keyboard(cx, &view), rows[2], "End goes to the last");
    key(cx, handle, "down");
    assert_eq!(keyboard(cx, &view), rows[0], "down from the last comes round to the first, as every list of the window does");
    key(cx, handle, "up");
    assert_eq!(keyboard(cx, &view), rows[2], "and up from the first to the last");
    key(cx, handle, "home");
    assert_eq!(keyboard(cx, &view), rows[0], "Home goes to the first");
    key(cx, handle, "shift-down");
    assert_eq!(keyboard(cx, &view), rows[0], "a key with a modifier is not the list's");
}

#[gpui_kit::test]
fn the_tab_key_stops_at_one_row_of_the_list_and_not_at_each(cx: &mut TestAppContext) {
    let _stand = three_skills("reader-tab");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let rows = rows_drawn(cx, handle);
    put_keyboard_on(cx, handle, &view, &rows[1]);
    key(cx, handle, "down");
    assert_eq!(keyboard(cx, &view), rows[2]);
    tab(cx, handle, false);
    let after = keyboard(cx, &view);
    assert!(!rows.contains(&after), "Tab leaves the list from the row that the keyboard was on, and does not go to the next row: {after}");
    tab(cx, handle, true);
    assert_eq!(keyboard(cx, &view), rows[2], "and Shift+Tab comes back to the row that it left, not to the first");
}

/// Time goes by on the window's motion clock, which the quiet reads.
fn pass(ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
}

/// What the empty list says to a reader, if it has the node: its words.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| {
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .find(|node| node.role() == Some(Role::Status) && node.path().last() == Some(&ElementId::from("customize-empty-status")))
            .map(|node| node.label().unwrap_or_default().to_string())
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn an_empty_list_is_told_to_a_reader_after_half_a_second_of_quiet_and_again_when_the_words_change(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _stand = three_skills("reader-empty");
    let _heard = reader::hear();
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    assert_eq!(told(cx, handle), None, "a list with rows has nothing to say");
    type_search(cx, handle, &view, "zebra");
    drawn(cx, handle);
    assert_eq!(told(cx, handle).as_deref(), Some(""), "the node is there as the list empties, with no words in it yet");
    pass(499);
    drawn(cx, handle);
    assert_eq!(told(cx, handle).as_deref(), Some(""), "a search that is typed letter by letter is not said at each letter");
    pass(1);
    drawn(cx, handle);
    let first = told(cx, handle).expect("the node is there");
    assert!(first.contains("zebra"), "half a second after, it says why the list is empty: {first:?}");
    type_search(cx, handle, &view, "s");
    drawn(cx, handle);
    assert_eq!(told(cx, handle).as_deref(), Some(""), "a letter more is a new state, which is quiet for half a second again");
    pass(500);
    drawn(cx, handle);
    let second = told(cx, handle).expect("the node is there");
    assert!(second.contains("zebras"), "{second:?}");
    assert_ne!(first, second);
}

#[gpui_kit::test]
fn nothing_is_made_for_a_reader_of_an_empty_list_where_none_is_reading(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _stand = three_skills("reader-empty-quiet");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    type_search(cx, handle, &view, "zebra");
    pass(600);
    drawn(cx, handle);
    assert_eq!(told(cx, handle), None);
}
