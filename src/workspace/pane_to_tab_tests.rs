//! A pane moved to another tab by words (b5118; Rex Beta's `Move Pane to Tab...`): the page of the other tabs that the palette's `Move pane to tab...` opens, the pick that moves the pane and goes there with it, and the
//! name typed that no tab has, which makes a tab of that name for the pane. Real keys and real commands, in windows of GPUI's test platform with stand-in panes. Nothing here pins a word of the window: what is
//! looked at is where the panes and tabs are afterwards, and the quiet line of a row is told by the function that makes it.

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_to_tab::target_detail;
use super::popover_kit::window;
use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs `tabs` (a name and the panes of its row), the tab at `front` in front and the app's keys.
fn scene(cx: &mut TestAppContext, tabs: &[(&str, &[PaneId])], front: usize) -> Scene {
    let tabs: Vec<(String, Vec<PaneId>)> = tabs.iter().map(|(name, panes)| (name.to_string(), panes.to_vec())).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (name, panes) in &tabs {
            tab_of(&mut ws, panes, name, window, cx);
        }
        ws.active = front;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// Three tabs: `solo` (pane 1), `pair` (panes 2 and 3) and `docs` (pane 4).
fn three(cx: &mut TestAppContext, front: usize) -> Scene {
    scene(cx, &[("solo", &[1]), ("pair", &[2, 3]), ("docs", &[4])], front)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The words are typed a letter at a time, as a hand does.
fn type_words(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    let keys: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, handle, &keys.join(" "));
}

/// What the open palette says it lists, as a script reads it.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

fn is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette.is_some())
}

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::MovePaneToTab)))
}

/// The command is run as a pick of the palette runs it (or as a key that a person gave it runs it), and the window draws what followed.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::MovePaneToTab, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// The tabs in the order of the row, each with its name and its panes.
fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(Option<String>, Vec<PaneId>)> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| (tab.name.clone(), tab.root.leaves())).collect())
}

fn named(list: &[(Option<String>, Vec<PaneId>)]) -> Vec<String> {
    list.iter().map(|(name, _)| name.clone().unwrap_or_default()).collect()
}

/// The pane that has the keyboard in the tab in front, and the place of that tab in the row.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

/// The line that the pane of the tab in front says in its corner, if it says one: what a refusal tells the person.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs.get(ws.active).map(|tab| tab.focused)?;
        ws.panes.get(&pane).and_then(|pane| pane.note.as_ref().map(|note| note.text.clone()))
    })
}

// ---- where the command is offered ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_command_is_not_offered_to_the_only_pane_of_the_only_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = scene(cx, &[("only", &[1])], 0);
    assert!(!offered(cx, &view), "one tab with one pane: nowhere to put it, and no tab to make for it");
}

#[gpui_kit::test]
fn the_command_is_offered_where_the_tab_has_company_for_the_pane_to_leave(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = scene(cx, &[("only", &[1, 2])], 0);
    assert!(offered(cx, &view), "one tab with two panes: a name typed makes a tab for the pane");
}

#[gpui_kit::test]
fn the_command_is_offered_where_there_is_another_tab_to_go_to(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = scene(cx, &[("one", &[1]), ("two", &[2])], 0);
    assert!(offered(cx, &view), "another tab to go to");
}

#[gpui_kit::test]
fn a_key_that_a_person_gave_it_says_why_nothing_opens_where_the_palette_would_not_list_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("only", &[1])], 0);
    let before = tabs(cx, &view);
    run(cx, handle, &view);
    assert!(!is_open(cx, &view), "no page opens");
    assert!(said(cx, &view).is_some(), "the pane says why in its corner");
    assert_eq!(tabs(cx, &view), before, "and nothing moves");
}

// ---- the page and a pick -----------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_page_lists_the_other_tabs_in_the_order_of_the_row_and_a_pick_moves_the_pane_and_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 1);
    assert_eq!(front(cx, &view), (1, 2), "pane 2 has the keyboard in `pair`");
    run(cx, handle, &view);
    let page = says(cx, &view);
    let (solo, docs) = (page.find("solo").expect(&page), page.find("docs").expect(&page));
    assert!(solo < docs && !page.contains("pair"), "the other tabs in the order of the row, and not the tab the pane is in: {page}");
    assert!(page.contains(&format!("[{}]", target_detail(1, false))), "a quiet line says how many panes a tab has, and says nothing of closing a tab the pane is not alone in: {page}");
    type_words(cx, handle, "docs");
    press(cx, handle, "enter");
    assert!(!is_open(cx, &view), "the page is closed once a tab is picked");
    assert_eq!(tabs(cx, &view), vec![(Some("solo".into()), vec![1]), (Some("pair".into()), vec![3]), (Some("docs".into()), vec![4, 2])], "pane 2 stands beside the pane of `docs`");
    assert_eq!(front(cx, &view), (2, 2), "and the window goes there with it, the pane with the keyboard");
}

#[gpui_kit::test]
fn the_only_pane_of_a_tab_takes_the_tab_with_it_and_the_row_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 0);
    run(cx, handle, &view);
    let page = says(cx, &view);
    assert!(page.contains(&format!("[{}]", target_detail(2, true))), "the row of `pair` says that its two panes are joined by one that ends its tab: {page}");
    assert!(page.contains(&format!("[{}]", target_detail(1, true))), "and so does the row of `docs`: {page}");
    assert_ne!(target_detail(2, true), target_detail(2, false), "the words differ where the move ends a tab");
    type_words(cx, handle, "pair");
    press(cx, handle, "enter");
    let after = tabs(cx, &view);
    assert_eq!(named(&after), ["pair", "docs"], "the tab that the pane was all of is gone");
    let mut joined = after[0].1.clone();
    joined.sort_unstable();
    assert_eq!(joined, [1, 2, 3], "its pane stands among the panes of `pair`");
    assert_eq!(front(cx, &view).0, 0, "and the window is in `pair`");
}

#[gpui_kit::test]
fn the_palette_opens_the_page_with_its_own_keys_and_a_name_picks_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 1);
    press(cx, handle, "cmd-p");
    type_words(cx, handle, "move pane to tab");
    assert!(says(cx, &view).contains(&format!("> {}", Command::MovePaneToTab.label())), "the command is the row that is lit: {}", says(cx, &view));
    press(cx, handle, "enter");
    assert!(is_open(cx, &view), "a page is open");
    assert!(says(cx, &view).contains("solo") && says(cx, &view).contains("docs"), "it lists the other tabs: {}", says(cx, &view));
    press(cx, handle, "escape");
    press(cx, handle, "escape");
    assert!(!is_open(cx, &view), "Escape ends the search");
    assert_eq!(named(&tabs(cx, &view)), ["solo", "pair", "docs"], "and nothing moved");
}

// ---- a name that no tab has -----------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_name_typed_that_no_tab_has_makes_a_tab_of_that_name_after_the_one_the_pane_left(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 1);
    run(cx, handle, &view);
    // Blanks run together are one, as a tab's own rename has them.
    type_words(cx, handle, "build   logs");
    let page = says(cx, &view);
    assert!(page.contains("build logs"), "the row says the name that the tab will have: {page}");
    press(cx, handle, "enter");
    assert!(!is_open(cx, &view), "the page is closed");
    assert_eq!(
        tabs(cx, &view),
        vec![(Some("solo".into()), vec![1]), (Some("pair".into()), vec![3]), (Some("build logs".into()), vec![2]), (Some("docs".into()), vec![4])],
        "the pane is out of `pair` in a tab of its own, which stands after it"
    );
    assert_eq!(front(cx, &view), (2, 2), "and the window is in that tab, with the pane");
}

#[gpui_kit::test]
fn a_name_that_a_tab_has_moves_the_pane_to_that_tab_and_makes_no_second_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 1);
    run(cx, handle, &view);
    type_words(cx, handle, "docs");
    press(cx, handle, "enter");
    assert_eq!(named(&tabs(cx, &view)), ["solo", "pair", "docs"], "no tab was made: the lit row of the page is the tab that has the name");
}

#[gpui_kit::test]
fn one_pane_in_a_window_of_one_tab_with_company_makes_a_tab_by_a_name_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("work", &[1, 2])], 0);
    run(cx, handle, &view);
    assert!(is_open(cx, &view), "the page opens with no tab to list");
    type_words(cx, handle, "scratch");
    press(cx, handle, "enter");
    assert_eq!(tabs(cx, &view), vec![(Some("work".into()), vec![2]), (Some("scratch".into()), vec![1])], "the pane that had the keyboard is in a tab of its own");
}

#[gpui_kit::test]
fn a_pane_that_is_all_its_tab_has_makes_no_tab_of_a_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 0);
    run(cx, handle, &view);
    type_words(cx, handle, "scratch");
    assert!(says(cx, &view).contains("0 results"), "no tab matches and no row makes one: {}", says(cx, &view));
    press(cx, handle, "enter");
    assert_eq!(named(&tabs(cx, &view)), ["solo", "pair", "docs"], "Return on nothing makes nothing");
}

// ---- a page that is out of date ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_pane_or_a_tab_that_is_gone_since_the_page_opened_moves_nothing_and_a_pane_in_the_tab_is_left(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 1);
    let before = tabs(cx, &view);
    let tab_ids: Vec<u64> = cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.id).collect());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.move_pane_picked(2, 9999, window, cx);
            ws.move_pane_picked(99, tab_ids[2], window, cx);
            ws.move_pane_picked(2, tab_ids[1], window, cx);
            ws.move_pane_to_new_tab(99, "ghost", window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), before, "a tab that is gone, a pane that is gone, the tab the pane is in, and a pane that is gone for a new tab: none moves anything");
}

#[gpui_kit::test]
fn a_new_tab_asked_for_the_only_pane_of_a_tab_makes_none_and_renames_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx, 0);
    let before = tabs(cx, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.move_pane_to_new_tab(1, "renamed", window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), before, "it is in a tab of its own: that tab keeps its name");
}
