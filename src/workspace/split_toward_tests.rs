//! `Split left` and `Split up` (Rex Beta's `pane.split.left` and `pane.split.up`): the two splits that put the new pane BEFORE the one that has the keyboard, to
//! its left or above it, where Split right and Split down put it after. Each is the split of the same pane with the new pane taken to the other side of
//! it, so what Split right and Split down do (the new pane's folder, the keyboard going to the new pane, a zoomed tab showing all its panes again, a pane that
//! floats) is theirs and stays. What is pinned here is the place of the new pane in the tab's tree, a pane that stands among others, a zoomed tab, the keys
//! and the three ways in (the palette's command, the item of the Shell menu, the chord). The window is GPUI's test platform.

use super::split_best_fit_tests::{after_a_split, give_the_keyboard, menu_action, open, pane_rect, settle, tab_now};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The two stand-in panes of the tests that need a pane among others. A stand-in numbered 2 shares its number with the first pane that a split makes in these windows, and the
/// tree and the layout then name two panes by one number (a test with panes 1 and 2 read the same rectangle for both): so they are 1 and 7, and each test says that the new pane is neither.
const FIRST: PaneId = 1;
const SECOND: PaneId = 7;

/// The command, run the way the palette runs it, and the panes that it made told they have no server (as every test of a split does).
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    after_a_split(cx, handle, workspace);
}

#[gpui_kit::test]
fn the_commands_are_rows_of_the_palette_and_lines_of_the_shell_menu_after_split_best_fit(cx: &mut TestAppContext) {
    for (command, name) in [(Command::SplitLeft, "Split pane left"), (Command::SplitUp, "Split pane up")] {
        assert!(Command::ALL.contains(&command), "{name} is listed by the palette");
        assert_eq!(command.title(), name);
        assert!(!command.opens_a_list(), "{name} runs at once");
    }
    let (_guard, _handle, _workspace) = open(cx, 1000.0, 700.0, &[1]);
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let shell = menus.iter().find(|menu| menu.name.as_ref() == "Shell").expect("the Shell menu");
    let names: Vec<&str> = shell
        .items
        .iter()
        .filter_map(|item| match item {
            gpui_kit::OwnedMenuItem::Action { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let best = names.iter().position(|name| *name == "Split Best Fit").expect("Split Best Fit is in the Shell menu");
    assert_eq!(names.get(best + 1), Some(&"Split Left"), "they stand beside the other splits: {names:?}");
    assert_eq!(names.get(best + 2), Some(&"Split Up"), "{names:?}");
}

/// Rex gives Split left a chord of its own and Split up the one that a Terminal pane already has for `Select last output`: here the left one has it and the
/// up one has none, so that no chord does two things where both can be pressed (`keymap::edit_tests` pins that for every pair).
#[test]
fn split_left_has_a_chord_of_its_own_and_split_up_has_none() {
    assert!(Command::SplitLeft.shortcut().is_some(), "Split left has its chord");
    assert_eq!(Command::SplitUp.shortcut(), None, "Split up keeps the chord of the Terminal's `Select last output`, so it has none");
}

#[gpui_kit::test]
fn split_left_puts_the_new_pane_before_the_pane_that_had_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, 700.0, &[1]);
    give_the_keyboard(cx, handle, &workspace, 1);
    run(cx, handle, &workspace, Command::SplitLeft);
    let (now, focused) = tab_now(cx, &workspace);
    assert_ne!(focused, 1, "the keyboard is in the new pane, as a split gives it");
    assert_eq!(now, format!("({focused}|1)"), "the new pane is the first of two columns");
}

#[gpui_kit::test]
fn split_up_puts_the_new_pane_above_the_pane_that_had_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, 700.0, &[1]);
    give_the_keyboard(cx, handle, &workspace, 1);
    run(cx, handle, &workspace, Command::SplitUp);
    let (now, focused) = tab_now(cx, &workspace);
    assert_ne!(focused, 1, "the keyboard is in the new pane");
    assert_eq!(now, format!("({focused}-1)"), "the new pane is the first of two rows");
}

/// A pane that stands among others is divided in its own place, whichever way it is split, and what is not the pane's is left alone.
#[gpui_kit::test]
fn a_pane_among_others_is_divided_in_its_own_place(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1200.0, 700.0, &[FIRST, SECOND]);
    give_the_keyboard(cx, handle, &workspace, SECOND);
    run(cx, handle, &workspace, Command::SplitLeft);
    let (now, focused) = tab_now(cx, &workspace);
    assert!(![FIRST, SECOND].contains(&focused), "the new pane has a number of its own: {now}");
    assert_eq!(now, format!("({FIRST}|({focused}|{SECOND}))"), "the second pane is divided, and the first is as it was");
    give_the_keyboard(cx, handle, &workspace, FIRST);
    run(cx, handle, &workspace, Command::SplitUp);
    let (now, focused_now) = tab_now(cx, &workspace);
    assert!(![FIRST, SECOND, focused].contains(&focused_now), "the second new pane has a number of its own: {now}");
    assert_eq!(now, format!("(({focused_now}-{FIRST})|({focused}|{SECOND}))"), "then the first one is divided into rows, new pane on top");
}

/// The tree keeps the share of the pane that was divided: the two halves are what the pane had, and the others have not moved.
#[gpui_kit::test]
fn the_new_pane_and_the_old_one_share_the_room_the_old_one_had_and_the_others_keep_theirs(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1200.0, 700.0, &[FIRST, SECOND]);
    let before = pane_rect(cx, handle, &workspace, FIRST);
    give_the_keyboard(cx, handle, &workspace, SECOND);
    run(cx, handle, &workspace, Command::SplitLeft);
    let (_, made) = tab_now(cx, &workspace);
    assert!(![FIRST, SECOND].contains(&made), "the new pane has a number of its own");
    let (new, old, other) = (pane_rect(cx, handle, &workspace, made), pane_rect(cx, handle, &workspace, SECOND), pane_rect(cx, handle, &workspace, FIRST));
    assert!(new.x < old.x, "the new pane is to the left of the old one: {new:?} {old:?}");
    assert!((new.w - old.w).abs() <= 1.0, "they are halves of one room: {new:?} {old:?}");
    assert!((other.w - before.w).abs() <= 1.0, "the pane that was not divided keeps its width: {other:?} {before:?}");
}

/// A zoomed tab shows all its panes again when it is split, as it does for Split right and Split down.
#[gpui_kit::test]
fn a_zoomed_tab_shows_all_its_panes_again_when_it_is_split_toward_a_side(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, 700.0, &[FIRST, SECOND]);
    give_the_keyboard(cx, handle, &workspace, SECOND);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].zoomed = Some(SECOND)));
    settle(cx);
    run(cx, handle, &workspace, Command::SplitLeft);
    let (now, focused) = tab_now(cx, &workspace);
    assert!(![FIRST, SECOND].contains(&focused), "the new pane has a number of its own: {now}");
    assert_eq!(now, format!("({FIRST}|({focused}|{SECOND}))"));
    assert!(cx.update(|cx| workspace.read(cx).tabs[0].zoomed.is_none()), "and the tab shows all its panes again");
}

#[gpui_kit::test]
fn the_shell_menu_items_split_as_the_palette_does(cx: &mut TestAppContext) {
    for (item, shape) in [("Split Left", "|1)"), ("Split Up", "-1)")] {
        let (_guard, handle, workspace) = open(cx, 1000.0, 700.0, &[1]);
        give_the_keyboard(cx, handle, &workspace, 1);
        let action = menu_action(cx, "Shell", item);
        cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx)).expect("the window is open");
        after_a_split(cx, handle, &workspace);
        let (now, focused) = tab_now(cx, &workspace);
        assert_eq!(now, format!("({focused}{shape}"), "{item}");
    }
}

/// The chord goes the same way in: pressed with the keyboard in a pane, it divides that pane.
#[gpui_kit::test]
fn the_chord_of_split_left_divides_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, 700.0, &[1]);
    give_the_keyboard(cx, handle, &workspace, 1);
    cx.simulate_keystrokes(handle, "cmd-shift-left");
    after_a_split(cx, handle, &workspace);
    let (now, focused) = tab_now(cx, &workspace);
    assert_eq!(now, format!("({focused}|1)"), "the chord split the pane to the left");
}
