//! The arrows for the panes of the tab in front (`t1`, `pane_keys.rs`): `⌃⌘` and an arrow moves a divider one step, `⌥⇧⌘` and an arrow moves the
//! pane that has the keyboard against the one that lies that way. Through the real key map of the app (`app::bind_keys`), in GPUI's test
//! window, with the keyboard in a pane as it is in use.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::{press_keys as press, settle};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab of the panes `ids` in a row, the keyboard in the pane `focused`, drawn once.
fn open(cx: &mut TestAppContext, ids: &[PaneId], focused: PaneId) -> Scene {
    let ids = ids.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "work", window, cx);
        ws.tabs[0].focused = focused;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).panes[&focused].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// The room of the first divider of the tab in front, as the last frame drew it: where it is along its axis.
fn divider_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| {
        let divider = workspace.read(cx).layout.dividers.first().expect("a divider").clone();
        match divider.axis {
            Axis::Columns => divider.rect.x,
            Axis::Rows => divider.rect.y,
        }
    })
}

fn leaves(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| workspace.read(cx).tabs[0].root.leaves())
}

/// How far one press moves the first divider of the tab in front: a twentieth of the room its split divides (Rex Beta's step is five per cent of the split;
/// it was a fixed 24 points, which is a twentieth of a window 480 points wide and a sliver of any other).
fn step_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| {
        let divider = workspace.read(cx).layout.dividers.first().expect("a divider").clone();
        let room = match divider.axis {
            Axis::Columns => divider.parent.w,
            Axis::Rows => divider.parent.h,
        };
        crate::layout::RESIZE_SHARE * (room - GAP)
    })
}

// Mended to the new fact: the step of the key is a share of the room of the split, not 24 points; the two lines that read `RESIZE_STEP` read `step_of`.
#[gpui_kit::test]
fn control_command_and_an_arrow_moves_the_divider_one_step_the_way_of_the_arrow(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    let start = divider_at(cx, &workspace);
    let step = step_of(cx, &workspace);
    assert!((step - 24.0).abs() > 4.0, "the window is wide enough for a twentieth to be told from the old 24 points: {step}");
    press(cx, handle, "cmd-ctrl-right");
    let right = divider_at(cx, &workspace);
    assert!((right - start - step).abs() <= 1.0, "a step to the right: {start} -> {right}, a step is {step}");
    press(cx, handle, "cmd-ctrl-left");
    press(cx, handle, "cmd-ctrl-left");
    let left = divider_at(cx, &workspace);
    assert!((start - left - step).abs() <= 1.0, "the divider went back and a step further: {start} -> {left}, a step is {step}");
    // The panes are the same panes in the same order.
    assert_eq!(leaves(cx, &workspace), [1, 2]);
}

#[gpui_kit::test]
fn the_pane_with_no_neighbour_that_way_moves_the_divider_on_its_other_side(cx: &mut TestAppContext) {
    // The pane at the right has the window's edge at its right: the arrow to the right pulls the divider on its left, so the pane shrinks,
    // and the arrow to the left pushes it, so the pane grows.
    let (_guard, handle, workspace) = open(cx, &[1, 2], 2);
    let start = divider_at(cx, &workspace);
    press(cx, handle, "cmd-ctrl-left");
    let grown = divider_at(cx, &workspace);
    assert!(grown < start, "the divider went left: {start} -> {grown}");
    press(cx, handle, "cmd-ctrl-right");
    press(cx, handle, "cmd-ctrl-right");
    assert!(divider_at(cx, &workspace) > start, "and right of where it began");
}

#[gpui_kit::test]
fn a_divider_stops_where_the_pane_beside_it_is_the_least_it_may_be(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    for _ in 0..80 {
        cx.simulate_keystrokes(handle, "cmd-ctrl-right");
        // Each press reads the arrangement of the frame that the person saw, so a frame is drawn between two.
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    settle(cx, handle);
    let (second, first) = cx.update(|cx| {
        let layout = &workspace.read(cx).layout;
        (layout.rect_of(2).expect("pane 2"), layout.rect_of(1).expect("pane 1"))
    });
    assert!(second.w >= crate::layout::MIN_PANE - 1.0, "the pane is not squeezed out: {second:?}");
    assert!(second.w <= crate::layout::MIN_PANE + 1.0, "and it has been taken to its least: {second:?} (the first has {first:?})");
    // One more press changes nothing, and the tab is still saved as it is (no change, no touch).
    let at = divider_at(cx, &workspace);
    press(cx, handle, "cmd-ctrl-right");
    assert_eq!(divider_at(cx, &workspace), at);
}

#[gpui_kit::test]
fn an_arrow_across_the_split_changes_nothing(cx: &mut TestAppContext) {
    // Two panes side by side have no divider above or below either of them.
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    let start = divider_at(cx, &workspace);
    for keys in ["cmd-ctrl-up", "cmd-ctrl-down", "cmd-alt-shift-up", "cmd-alt-shift-down"] {
        press(cx, handle, keys);
    }
    assert_eq!(divider_at(cx, &workspace), start);
    assert_eq!(leaves(cx, &workspace), [1, 2]);
}

#[gpui_kit::test]
fn a_lone_pane_has_nothing_to_resize_or_to_pass(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1], 1);
    for keys in ["cmd-ctrl-left", "cmd-ctrl-right", "cmd-ctrl-up", "cmd-ctrl-down", "cmd-alt-shift-left", "cmd-alt-shift-right"] {
        press(cx, handle, keys);
    }
    assert_eq!(leaves(cx, &workspace), [1]);
}

#[gpui_kit::test]
fn option_shift_command_and_an_arrow_moves_the_pane_past_its_neighbour_and_keeps_the_keyboard_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    press(cx, handle, "cmd-alt-shift-right");
    assert_eq!(leaves(cx, &workspace), [2, 1], "pane 1 passed pane 2");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[0].focused), 1, "the keyboard stays in the pane that moved");
    // Back with the arrow the other way.
    press(cx, handle, "cmd-alt-shift-left");
    assert_eq!(leaves(cx, &workspace), [1, 2]);
    // And down, where there is no pane below: nothing.
    press(cx, handle, "cmd-alt-shift-down");
    assert_eq!(leaves(cx, &workspace), [1, 2]);
}

#[gpui_kit::test]
fn the_move_is_the_one_rule_of_the_drag_and_the_menu_and_keeps_every_pane_running(cx: &mut TestAppContext) {
    // Three panes in a row: the middle one goes left past the first, and no pane is added or taken from the window by it.
    let (_guard, handle, workspace) = open(cx, &[1, 2, 3], 2);
    press(cx, handle, "cmd-alt-shift-left");
    let (panes, tabs, active) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.panes.len(), ws.tabs.len(), ws.active)
    });
    assert_eq!((panes, tabs, active), (3, 1, 0));
    let mut seen = leaves(cx, &workspace);
    seen.sort();
    assert_eq!(seen, [1, 2, 3]);
    assert_eq!(leaves(cx, &workspace)[0], 2, "it is first now");
}

#[gpui_kit::test]
fn a_zoomed_pane_has_no_neighbour_to_pass_and_no_divider_to_move(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.tabs[0].zoomed = Some(1);
        cx.notify();
    }));
    settle(cx, handle);
    let before = cx.update(|cx| workspace.read(cx).tabs[0].root.clone());
    for keys in ["cmd-ctrl-right", "cmd-alt-shift-right"] {
        press(cx, handle, keys);
    }
    let after = cx.update(|cx| workspace.read(cx).tabs[0].root.clone());
    assert_eq!(format!("{before:?}"), format!("{after:?}"), "nothing moved while a pane fills the tab");
}

// The same twelve arrows asked for by words (b5152): the palette's commands, and the three submenus of the Shell menu.

use crate::palette::{Choice, Command};

const ARROWS: [(Command, &str, &str); 12] = [
    (Command::FocusPaneLeft, "Focus pane left", "focus-pane-left"),
    (Command::FocusPaneRight, "Focus pane right", "focus-pane-right"),
    (Command::FocusPaneUp, "Focus pane up", "focus-pane-up"),
    (Command::FocusPaneDown, "Focus pane down", "focus-pane-down"),
    (Command::ResizePaneLeft, "Resize pane left", "resize-pane-left"),
    (Command::ResizePaneRight, "Resize pane right", "resize-pane-right"),
    (Command::ResizePaneUp, "Resize pane up", "resize-pane-up"),
    (Command::ResizePaneDown, "Resize pane down", "resize-pane-down"),
    (Command::MovePaneLeft, "Move pane left", "move-pane-left"),
    (Command::MovePaneRight, "Move pane right", "move-pane-right"),
    (Command::MovePaneUp, "Move pane up", "move-pane-up"),
    (Command::MovePaneDown, "Move pane down", "move-pane-down"),
];

/// The command, run the way the palette runs it.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn in_front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| workspace.read(cx).tabs[0].focused)
}

#[test]
fn the_twelve_arrows_are_rows_of_the_palette_that_show_the_keys_of_the_rows_of_the_table() {
    for (command, title, id) in ARROWS {
        assert!(Command::ALL.contains(&command), "{title} is listed by the palette");
        assert_eq!(command.title(), title);
        assert_eq!(command.bind_id(), Some(id), "{title} shows the key of the row {id}");
        assert!(crate::keymap::table::row_of(id).is_some(), "the table has the row {id}");
        assert!(!command.opens_a_list(), "{title} runs at once");
    }
}

#[gpui_kit::test]
fn the_arrows_asked_for_by_words_do_what_the_keys_do(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    run(cx, handle, &workspace, Command::FocusPaneRight);
    assert_eq!(in_front(cx, &workspace), 2, "the keyboard goes to the pane on the right");
    run(cx, handle, &workspace, Command::FocusPaneLeft);
    assert_eq!(in_front(cx, &workspace), 1, "and back");
    run(cx, handle, &workspace, Command::FocusPaneUp);
    assert_eq!(in_front(cx, &workspace), 1, "no pane lies above: the keyboard stays where it is");

    let start = divider_at(cx, &workspace);
    let step = step_of(cx, &workspace);
    run(cx, handle, &workspace, Command::ResizePaneRight);
    let right = divider_at(cx, &workspace);
    assert!((right - start - step).abs() <= 1.0, "a step to the right: {start} -> {right}, a step is {step}");
    run(cx, handle, &workspace, Command::ResizePaneLeft);
    assert!((divider_at(cx, &workspace) - start).abs() <= 1.0, "and a step back");

    run(cx, handle, &workspace, Command::MovePaneRight);
    assert_eq!(leaves(cx, &workspace), [2, 1], "the pane passes its neighbour on the right");
    assert_eq!(in_front(cx, &workspace), 1, "and keeps the keyboard");
    run(cx, handle, &workspace, Command::MovePaneLeft);
    assert_eq!(leaves(cx, &workspace), [1, 2], "and passes it again the other way");
}

#[gpui_kit::test]
fn the_palette_lists_the_arrows_where_the_tab_has_another_pane_and_not_where_it_has_none(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, &[1, 2], 1);
    let listed = |cx: &mut TestAppContext, command: Command| cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)));
    for (command, title, _) in ARROWS {
        assert!(listed(cx, command), "{title}: the tab has two panes");
    }
    // The pane that is the only one of its tab has no side to go to.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.tabs[0].root = crate::layout::Node::Leaf(1);
        ws.tabs[0].focused = 1;
        cx.notify();
    }));
    for (command, title, _) in ARROWS {
        assert!(!listed(cx, command), "{title}: the tab has one pane");
    }
}

#[gpui_kit::test]
fn the_shell_menu_has_the_arrows_as_three_submenus_of_four_lines_that_run_the_actions_of_the_keys(cx: &mut TestAppContext) {
    use gpui_kit::OwnedMenuItem;
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let shell = menus.iter().find(|menu| menu.name.as_ref() == "Shell").expect("the Shell menu");
    for (title, kind) in [("Focus Pane", "FocusPane"), ("Resize Pane", "ResizePane"), ("Move Pane", "MovePane")] {
        let found = shell.items.iter().find_map(|item| match item {
            OwnedMenuItem::Submenu(menu) if menu.name.as_ref() == title => Some(menu),
            _ => None,
        });
        let submenu = found.unwrap_or_else(|| panic!("{title} is a submenu of the Shell menu"));
        let said: Vec<String> = submenu
            .items
            .iter()
            .filter_map(|item| match item {
                OwnedMenuItem::Action { action, .. } => Some(action.name().rsplit("::").next().unwrap_or_default().to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(said, [format!("{kind}Left"), format!("{kind}Right"), format!("{kind}Up"), format!("{kind}Down")], "{title}");
    }
}
