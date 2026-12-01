//! A tab moved to another project by words (b4266): the page that the palette's `Move tab to project...` and the line `Move to project...` of a tab's menu both open, and the two commands
//! that go to the project before or after the tab's own. Real clicks and real commands, in windows of GPUI's test platform with stand-in panes (tab N, counting from 1, holds the pane numbered N;
//! `open` keeps tab places with the project of that number, `/tmp/move-project-N`). Where the tabs land is `tabs/join_tests.rs`.

use super::heading_drop_window_tests::{choose, kept};
use super::move_tab_tests::{listed, open, row};
use super::plus_door_tests::right_press;
use super::popover_kit as kit;
use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::steps::settle;
use gpui_kit::TestAppContext;

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// The command is run as a pick of the palette runs it (or as a key that a person gave it runs it), and the window draws what followed.
fn run(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn projects(of: &[Option<&str>]) -> Vec<Option<String>> {
    of.iter().map(|project| project.map(str::to_string)).collect()
}

/// The names of the rows that the page of the projects draws, in the order they stand in.
fn page(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) -> Vec<String> {
    kit::drawn(cx, handle, "palette-move-to-project-")
}

/// The line that the pane of the tab in front says in its corner, if it says one: what a move tells the person it did.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs.get(ws.active).map(|tab| tab.focused)?;
        ws.panes.get(&pane).and_then(|pane| pane.note.as_ref().map(|note| note.text.clone()))
    })
}

fn pick(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, row: usize) {
    kit::click(cx, handle, "palette-move-to-project-", &format!("palette-move-to-project-{row}"));
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_page_lists_the_other_projects_in_the_order_of_the_headings_and_a_pick_moves_the_tab(cx: &mut TestAppContext) {
    // Projects 0, 1, 2, 1: the list has project 0 (pane 1), project 1 (panes 2 and 4) and project 2 (pane 3). The tab in front is the first.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2, 1], 0, true);
    assert!(offered(cx, &view, Command::MoveTabToProject), "the window has projects that the tab in front is not in");
    let moved = cx.update(|cx| {
        let ws = view.read(cx);
        ws.tab_named(ws.tabs[ws.active].id, cx)
    });
    run(cx, handle, &view, Command::MoveTabToProject);
    assert_eq!(page(cx, handle), ["palette-move-to-project-0", "palette-move-to-project-1"], "a row for each other project, and none for the project the tab is in");
    pick(cx, handle, 1);
    // The second row is project 2: the tab stands after its only tab and is kept with it, and the page is gone.
    assert_eq!(row(cx, &view), vec![2, 3, 1, 4]);
    assert_eq!(kept(cx, &view), projects(&[Some("1"), Some("2"), Some("2"), Some("1")]), "by place now: panes 2, 3, 1 and 4, so the moved tab (third) is kept with project 2");
    assert_eq!(listed(cx, handle, &view), vec![2, 4, 3, 1], "the list shows it under the heading of project 2");
    cx.update(|cx| assert!(view.read(cx).palette.is_none(), "the page is closed once a project is picked"));
    let line = said(cx, &view).expect("a line says that the tab moved");
    assert!(line.contains("move-project-2") && line.contains(&moved), "it names the tab that moved and the project it went to: {line}");
}

#[gpui_kit::test]
fn a_window_with_one_project_has_nowhere_to_move_a_tab_and_the_command_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0, 0], 0, true);
    assert!(!offered(cx, &view, Command::MoveTabToProject), "the palette does not list it with no other project");
    assert!(!offered(cx, &view, Command::MoveTabToPreviousProject) && !offered(cx, &view, Command::MoveTabToNextProject));
    // A key that a person gave it is pressed all the same: it says why nothing opens, and nothing moves.
    let before = (row(cx, &view), kept(cx, &view));
    run(cx, handle, &view, Command::MoveTabToProject);
    cx.update(|cx| assert!(view.read(cx).palette.is_none(), "no page opens"));
    assert_eq!((row(cx, &view), kept(cx, &view)), before);
}

#[gpui_kit::test]
fn the_commands_to_the_previous_and_next_project_go_one_heading_and_stop_at_the_ends(cx: &mut TestAppContext) {
    // Projects 0, 1, 2 with the tab of project 1 in front.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 1, true);
    assert!(offered(cx, &view, Command::MoveTabToPreviousProject) && offered(cx, &view, Command::MoveTabToNextProject), "a project stands on each side of it");
    run(cx, handle, &view, Command::MoveTabToPreviousProject);
    assert_eq!(kept(cx, &view), projects(&[Some("0"), Some("0"), Some("2")]), "the tab joined project 0");
    assert!(!offered(cx, &view, Command::MoveTabToPreviousProject), "project 0 is the first: no project before it, and the command does not go round");
    let stays = (row(cx, &view), kept(cx, &view));
    run(cx, handle, &view, Command::MoveTabToPreviousProject);
    assert_eq!((row(cx, &view), kept(cx, &view)), stays, "pressed anyway it says that there is none, and moves nothing");
    // Project 1 has no tab left, so the project after project 0 is project 2.
    assert!(offered(cx, &view, Command::MoveTabToNextProject));
    run(cx, handle, &view, Command::MoveTabToNextProject);
    assert_eq!(kept(cx, &view), projects(&[Some("0"), Some("2"), Some("2")]));
    assert_eq!(row(cx, &view), vec![1, 3, 2], "after the last tab of project 2");
    assert!(!offered(cx, &view, Command::MoveTabToNextProject), "project 2 is the last, and the command does not go round to the first");
}

#[gpui_kit::test]
fn a_tab_of_no_project_stands_after_the_last_one_so_it_goes_up_and_not_down(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    // The first tab lets go of its project: its pane has no folder in a window of stand-ins, so it is in none.
    cx.update(|cx| view.update(cx, |ws, cx| ws.set_kept_with(ws.tabs[0].id, None, cx)));
    assert_eq!(kept(cx, &view)[0], None);
    assert!(!offered(cx, &view, Command::MoveTabToNextProject), "nothing is after the tabs of no project");
    assert!(offered(cx, &view, Command::MoveTabToPreviousProject), "the last project is before them");
    run(cx, handle, &view, Command::MoveTabToPreviousProject);
    assert_eq!(kept(cx, &view), projects(&[Some("1"), Some("2"), Some("2")]), "it joined the last project, which is project 2, and stands after its tab: the moved tab is the third");
}

#[gpui_kit::test]
fn the_line_of_the_menu_of_a_row_of_the_list_opens_the_page_and_the_pick_moves_that_tab(cx: &mut TestAppContext) {
    // Projects 0, 1, 2 with the tab of project 0 in front: the menu is asked on the tab of project 2, which is not the tab in front.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    right_press(cx, handle, "side-tab-2");
    let lines = kit::drawn(cx, handle, "tab-menu-");
    assert!(lines.contains(&"tab-menu-move-to-project".to_string()), "the menu of a row has the line while the window has another project: {lines:?}");
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-to-project");
    settle(cx, handle);
    assert_eq!(page(cx, handle), ["palette-move-to-project-0", "palette-move-to-project-1"], "the page of the palette: the projects 0 and 1, and not project 2, which the pressed tab is in");
    pick(cx, handle, 0);
    assert_eq!(kept(cx, &view), projects(&[Some("0"), Some("0"), Some("1")]), "the tab that was pressed went to project 0 (second by place now, after the tab in front); the tab in front did not move");
    assert_eq!(row(cx, &view), vec![1, 3, 2], "after the last tab of project 0, which is the one in front");
}

#[gpui_kit::test]
fn the_line_is_in_the_menu_of_a_tab_of_the_strip_too_and_is_not_there_with_one_project(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 1], 0, false);
    right_press(cx, handle, "tab-1");
    assert!(kit::drawn(cx, handle, "tab-menu-").contains(&"tab-menu-move-to-project".to_string()), "the strip's menu has it");
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-to-project");
    settle(cx, handle);
    assert_eq!(page(cx, handle), ["palette-move-to-project-0"], "one other project");
    pick(cx, handle, 0);
    assert_eq!(kept(cx, &view), projects(&[Some("0"), Some("0")]));
    // Both tabs are in project 0 now: no other project, so the line is not in the menu.
    right_press(cx, handle, "tab-1");
    let lines = kit::drawn(cx, handle, "tab-menu-");
    assert!(!lines.contains(&"tab-menu-move-to-project".to_string()), "with one project the line is not offered: {lines:?}");
    assert!(lines.contains(&"tab-menu-let-go".to_string()), "the menu is the menu it was, with its line that lets go of the project: {lines:?}");
}

#[gpui_kit::test]
fn the_menu_of_chosen_tabs_moves_them_together(cx: &mut TestAppContext) {
    // Projects 0, 1, 2, 1 with the tabs 0 and 2 chosen: both go to project 1, whose heading is the second row of the page.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2, 1], 0, true);
    choose(cx, handle, &view, &[0, 2]);
    right_press(cx, handle, "side-tab-0");
    assert!(kit::drawn(cx, handle, "tab-menu-").contains(&"tab-menu-move-to-project".to_string()), "the menu of the chosen tabs has the line");
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-to-project");
    settle(cx, handle);
    assert_eq!(page(cx, handle).len(), 3, "each project can take at least one of the tabs, so each is a row");
    pick(cx, handle, 1);
    assert_eq!(kept(cx, &view), projects(&[Some("1"); 4]), "both are kept with project 1");
    assert_eq!(row(cx, &view), vec![2, 4, 1, 3], "after the last tab of the project, in the order they had");
    let line = said(cx, &view).expect("a line says that the tabs moved");
    assert!(line.contains('2') && line.contains("move-project-1"), "the line counts the tabs that moved together and names the project: {line}");
}

#[gpui_kit::test]
fn the_line_counts_the_tabs_that_moved_and_not_the_chosen_ones_that_were_in_the_project_already(cx: &mut TestAppContext) {
    // Projects 0, 1, 2 with the tabs 0 and 1 chosen: the second is in project 1 already, so only the first comes to it, and the line names that one tab as a tab that went alone is named.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    let first = cx.update(|cx| {
        let ws = view.read(cx);
        ws.tab_named(ws.tabs[0].id, cx)
    });
    choose(cx, handle, &view, &[0, 1]);
    right_press(cx, handle, "side-tab-0");
    kit::click(cx, handle, "tab-menu-", "tab-menu-move-to-project");
    settle(cx, handle);
    assert_eq!(page(cx, handle).len(), 3, "each project can take one of the two tabs, so each is a row");
    pick(cx, handle, 1);
    assert_eq!(kept(cx, &view), projects(&[Some("1"), Some("1"), Some("2")]), "the first tab came to project 1, after the tab that is there, and the third stayed in project 2");
    let line = said(cx, &view).expect("a line says that a tab moved");
    assert!(line.contains(&first) && line.contains("move-project-1"), "it names the tab that moved and the project it went to, and does not count two: {line}");
}

#[gpui_kit::test]
fn the_field_of_the_page_names_the_tab_it_is_for_or_counts_the_tabs_that_go_together(cx: &mut TestAppContext) {
    // The page opens from the menu of any tab, and the list lights the tab in front, so what the field says must tell which tab goes: the one that was pressed, or how many go together.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    let (first, second) = cx.update(|cx| (view.read(cx).tabs[0].id, view.read(cx).tabs[1].id));
    let name = cx.update(|cx| view.read(cx).tab_named(second, cx));
    assert!(!name.is_empty(), "a tab has a name to say");
    assert!(cx.update(|cx| view.read(cx).move_page_words(second, cx)).contains(&name), "a tab that goes alone is named");
    choose(cx, handle, &view, &[0, 2]);
    let together = cx.update(|cx| view.read(cx).move_page_words(first, cx));
    assert!(together.contains('2') && !together.contains(&name), "a tab that is chosen goes with the others, which are counted and not named: {together}");
    assert!(cx.update(|cx| view.read(cx).move_page_words(second, cx)).contains(&name), "a tab that is not chosen goes alone and is named");
}
