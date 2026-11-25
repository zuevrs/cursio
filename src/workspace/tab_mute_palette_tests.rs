//! `Mute tab` in the palette (b4152; Rex Beta has `Mute Tab` among the commands of its palette): the row that fits the tab in front, and ONE switch for the line of the tab's menu and the
//! row of the palette, so that what one does the other says. Window tests: the palette is opened and typed into as a person does it, and the menu is pressed through the real input path.
//! The state itself, and what it does to the notices, is `tab_mute_tests.rs`. The words of the row are read from the command and typed as they are: no test here pins a word of the window.

use super::float_window_tests::{open, run, settle};
use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The palette opened, and `words` typed into its one search: what it lists, as `describe` tells it.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, words: &str) -> String {
    run(cx, handle, workspace, |ws, window, cx| ws.toggle_palette(window, cx));
    let palette = workspace.read_with(cx, |ws, _| ws.palette.clone()).expect("the palette is open");
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text(words, window, cx))).expect("the window is open");
    settle(cx, handle);
    cx.update(|cx| palette.read(cx).describe(cx))
}

/// The title of the row that the keys are on.
fn lit(told: &str) -> &str {
    told.lines().find_map(|line| line.strip_prefix("  > ")).unwrap_or_default()
}

/// The words of the one command in each of the two states: what a tab that speaks is offered, and what a tab that is muted is offered.
fn words() -> (&'static str, &'static str) {
    (Command::MuteTab.title(), Command::MuteTab.title_while_on().expect("the one command says the state that it goes to"))
}

/// Return on the row that the keys are on, in the list that is open.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
}

fn front_is_muted(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    workspace.read_with(cx, |ws, _| ws.muted.is(ws.tabs[ws.active].id))
}

/// How many tabs that are not the one in front are muted.
fn others_muted(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().enumerate().filter(|(at, tab)| *at != ws.active && ws.muted.is(tab.id)).count())
}

#[gpui_kit::test]
fn the_palette_lists_the_row_that_fits_the_tab_in_front_and_a_press_of_it_mutes_the_tab_and_lets_it_speak_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1], &[2]]);
    let (mute, unmute) = words();
    let query = mute.to_lowercase();
    assert!(!front_is_muted(cx, &workspace));
    let told = typed(cx, handle, &workspace, &query);
    assert!(lit(&told).starts_with(mute), "a tab that speaks is offered the mute: {told}");
    assert!(!told.contains(unmute), "and not the row for letting it speak: {told}");
    pick(cx, handle);
    assert!(front_is_muted(cx, &workspace), "Return on the row mutes the tab in front");
    assert_eq!(others_muted(cx, &workspace), 0, "and no other tab");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "the list goes with the pick");
    let told = typed(cx, handle, &workspace, &query);
    assert!(lit(&told).starts_with(unmute), "a tab that is muted is offered to speak again, by the same command: {told}");
    pick(cx, handle);
    assert!(!front_is_muted(cx, &workspace), "the row lets the tab speak again");
    assert_eq!(others_muted(cx, &workspace), 0);
}

#[gpui_kit::test]
fn the_line_of_the_tabs_menu_and_the_row_of_the_palette_are_one_switch(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1], &[2]]);
    let (mute, _) = words();
    let query = mute.to_lowercase();
    let name = format!("tab-{}", workspace.read_with(cx, |ws, _| ws.active));
    // What the palette muted, the menu of the tab says, and its line lets the tab speak again.
    let told = typed(cx, handle, &workspace, &query);
    assert!(lit(&told).starts_with(mute), "{told}");
    pick(cx, handle);
    right_press(cx, handle, &name);
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.iter().any(|line| line == "tab-menu-unmute"), "the menu says what the palette did: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-unmute");
    assert!(!front_is_muted(cx, &workspace), "and its line is the way back");
    // What the menu let speak again, the palette offers to mute, and its row mutes the tab the menu's line would have.
    let told = typed(cx, handle, &workspace, &query);
    assert!(lit(&told).starts_with(mute), "the palette says what the menu did: {told}");
    pick(cx, handle);
    right_press(cx, handle, &name);
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.iter().any(|line| line == "tab-menu-unmute") && !lines.iter().any(|line| line == "tab-menu-mute"), "{lines:?}");
}
