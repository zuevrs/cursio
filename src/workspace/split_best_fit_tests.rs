//! `Split pane best fit` (`build132_rex_small_parity`, b648; Rex's `Split Pane Best Fit`): ONE command that splits the pane that has the keyboard
//! to the right when it is at least as wide as it is tall, and down when it is taller. It makes no split of its own: it is the Split right or the
//! Split down that the shape of the pane chooses, so the rules of those two stay theirs (the new pane's folder, the keyboard going to the new
//! pane, a zoomed tab showing all its panes again). What is pinned here is the choice, in a window of GPUI's test platform: a wide pane, a tall
//! one, a square one and one a hair off square; a pane that is half of a window and not the window; a tab that is zoomed; a pane that floats;
//! and each way in (the palette's command, the item of the Shell menu), which are the one function.

use super::door_tests::{quiet_workspace, tab_of};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The words the palette shows for the command, in the case the palette's search ignores.
const WORDS: &str = "split pane best fit";

/// The command, found as a person finds it: by its words in the palette's list.
fn the_command() -> Command {
    Command::ALL.iter().copied().find(|command| command.title().eq_ignore_ascii_case(WORDS)).unwrap_or_else(|| panic!("`{WORDS}` is not a row of the palette"))
}

/// A window `width` by `height` points with the one tab of `panes` panes side by side, the tabs along the top, with the app's own keys and menus.
pub(super) fn open(cx: &mut TestAppContext, width: f32, height: f32, panes: &[PaneId]) -> Scene {
    let panes = panes.to_vec();
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Horizontal;
                tab_of(&mut ws, &panes, "work", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    settle(cx);
    (guard, handle, view)
}

/// Time passes for what eases in, and what was asked away from the window comes back.
pub(super) fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

/// What the panes of the tab in front are, as a shape: `|` for a split into columns, `-` for rows, a number for a pane.
pub(super) fn shape(node: &Node) -> String {
    match node {
        Node::Leaf(id) => id.to_string(),
        Node::Split { axis: Axis::Columns, first, second, .. } => format!("({}|{})", shape(first), shape(second)),
        Node::Split { axis: Axis::Rows, first, second, .. } => format!("({}-{})", shape(first), shape(second)),
    }
}

/// The shape of the tab in front, and the pane that has the keyboard.
pub(super) fn tab_now(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (String, PaneId) {
    cx.update(|cx| {
        let tab = &workspace.read(cx).tabs[0];
        (shape(&tab.root), tab.focused)
    })
}

/// The pane's rectangle as the window draws it now (the one the window's layout gives the pane that a split would divide).
pub(super) fn pane_rect(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) -> Rect {
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        let tab = &ws.tabs[0];
        tab.root.layout(ws.panes_area(window), GAP).rect_of(id).expect("the pane is in the tab")
    })
    .expect("the window is open")
}

/// The panes that a split made are of a server that does not exist: the window is told so, as the other tests of the tabs tell it.
pub(super) fn after_a_split(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            for id in ws.tabs.iter().flat_map(|tab| tab.root.leaves()) {
                ws.session.unregister(id);
            }
        })
    });
    settle(cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The keyboard is in the pane `id` as it is in use, so that the command goes by the pane's path to the window's actions.
pub(super) fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&id].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The command, run the way the palette runs it.
fn run_from_the_palette(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    let command = the_command();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    after_a_split(cx, handle, workspace);
}

/// The action that an item of the app's menu carries, as the menu bar would send it.
pub(super) fn menu_action(cx: &mut TestAppContext, menu_name: &str, item_name: &str) -> Box<dyn gpui_kit::Action> {
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let menu = menus.iter().find(|menu| menu.name.as_ref() == menu_name).unwrap_or_else(|| panic!("missing menu {menu_name}"));
    menu.items
        .iter()
        .find_map(|item| match item {
            gpui_kit::OwnedMenuItem::Action { name, action, .. } if name.as_str() == item_name => Some(action.boxed_clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing item {item_name} in {menu_name}"))
}

/// The command, sent the way the Shell menu sends it.
fn run_from_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    let action = menu_action(cx, "Shell", "Split Best Fit");
    cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx)).expect("the window is open");
    after_a_split(cx, handle, workspace);
}

/// The window's height that makes the pane `id` as tall as it is wide, plus `more` points, when the window is `from` points high now: the chrome
/// around the panes does not change with the height, so the height moves the pane's by as much.
fn height_for(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, from: f32, more: f32) -> f32 {
    let rect = pane_rect(cx, handle, workspace, id);
    from + (rect.w - rect.h) + more
}

/// The choice itself, with no window: columns for a wide or a square pane, rows for a taller one, and half a point of room for the float.
#[test]
fn the_choice_is_columns_for_a_wide_or_square_pane_and_rows_for_a_taller_one() {
    use super::tab_ops::best_fit;
    assert_eq!(best_fit(800.0, 400.0), Axis::Columns, "wide");
    assert_eq!(best_fit(400.0, 800.0), Axis::Rows, "tall");
    assert_eq!(best_fit(500.0, 500.0), Axis::Columns, "a square pane is split to the right");
    assert_eq!(best_fit(500.0, 500.4), Axis::Columns, "a hair taller than wide is still square");
    assert_eq!(best_fit(500.0, 501.0), Axis::Rows, "a point taller is taller");
    assert_eq!(best_fit(0.0, 0.0), Axis::Columns, "a pane with no room at all is a square one");
}

#[gpui_kit::test]
fn the_command_is_a_row_of_the_palette_with_no_key_and_a_line_of_the_shell_menu_after_split_down(cx: &mut TestAppContext) {
    let command = the_command();
    assert_eq!(command.shortcut(), None, "it has no key of its own");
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
    let down = names.iter().position(|name| *name == "Split Down").expect("Split Down is in the Shell menu");
    assert_eq!(names.get(down + 1), Some(&"Split Best Fit"), "it stands beside Split Right and Split Down: {names:?}");
}

#[gpui_kit::test]
fn a_wide_pane_is_split_to_the_right_and_a_tall_one_down(cx: &mut TestAppContext) {
    for (width, height, expected) in [(1000.0, 700.0, "(1|"), (1400.0, 600.0, "(1|"), (500.0, 900.0, "(1-"), (420.0, 1200.0, "(1-")] {
        let (_guard, handle, workspace) = open(cx, width, height, &[1]);
        give_the_keyboard(cx, handle, &workspace, 1);
        let rect = pane_rect(cx, handle, &workspace, 1);
        run_from_the_palette(cx, handle, &workspace);
        let (now, focused) = tab_now(cx, &workspace);
        assert!(now.starts_with(expected), "a pane {} by {} points: {now}", rect.w, rect.h);
        assert_ne!(focused, 1, "the keyboard went to the new pane, as a split gives it");
    }
}

#[gpui_kit::test]
fn a_square_pane_is_split_to_the_right_and_so_is_one_a_hair_taller_than_wide(cx: &mut TestAppContext) {
    for more in [0.0, 0.25] {
        let (_guard, handle, workspace) = open(cx, 700.0, 700.0, &[1]);
        let height = height_for(cx, handle, &workspace, 1, 700.0, more);
        resize_to(cx, handle, 700.0, height);
        give_the_keyboard(cx, handle, &workspace, 1);
        let rect = pane_rect(cx, handle, &workspace, 1);
        assert!((rect.h - rect.w - more).abs() < 0.01, "the pane is made {} by {} points for {more}", rect.w, rect.h);
        run_from_the_palette(cx, handle, &workspace);
        assert!(tab_now(cx, &workspace).0.starts_with("(1|"), "a pane {} by {} points is square: {}", rect.w, rect.h, tab_now(cx, &workspace).0);
    }
}

#[gpui_kit::test]
fn a_pane_a_good_deal_taller_than_wide_is_split_down_where_a_hair_is_still_square(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 700.0, 700.0, &[1]);
    let height = height_for(cx, handle, &workspace, 1, 700.0, 2.0);
    resize_to(cx, handle, 700.0, height);
    give_the_keyboard(cx, handle, &workspace, 1);
    run_from_the_palette(cx, handle, &workspace);
    assert!(tab_now(cx, &workspace).0.starts_with("(1-"), "two points taller than wide is taller: {}", tab_now(cx, &workspace).0);
}

/// The number of the stand-in pane that the two tests below divide. The session behind the test window counts the panes that a split makes up from 2, so a stand-in numbered 2 had the number of
/// the pane that its own split made, and the shape read `(1|(2-2))` for a split that put the new pane below the old, for one that put it above, and for a keyboard that stayed where it was: the
/// asserts that read the shape could not tell those apart. A number that the count does not reach tells the old pane from the new one.
const OLD: PaneId = 40;

/// The pane is judged, not the window: in a wide window two panes side by side are each tall, so the command divides the one that has the
/// keyboard into rows, and when that one is made wide again it is divided into columns.
#[gpui_kit::test]
fn the_pane_is_judged_and_not_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, 700.0, &[1, OLD]);
    let (first, second) = (pane_rect(cx, handle, &workspace, 1), pane_rect(cx, handle, &workspace, OLD));
    assert!(first.h > first.w && second.h > second.w, "two panes side by side in a window of 900 by 700 are tall: {first:?} {second:?}");
    give_the_keyboard(cx, handle, &workspace, OLD);
    run_from_the_palette(cx, handle, &workspace);
    let (now, focused) = tab_now(cx, &workspace);
    assert!(![1, OLD].contains(&focused), "the new pane has a number of its own, or the shape cannot tell it from the one it was made from: {now}");
    assert_eq!(now, format!("(1|({OLD}-{focused}))"), "the second pane is tall and is divided into rows, the new pane below it");
}

/// A zoomed tab shows all its panes again when it is split (the rule of the two commands), so the pane is judged where it will be: in its place
/// among the others, and not as the whole window that it fills while it is zoomed.
#[gpui_kit::test]
fn a_zoomed_pane_is_judged_by_its_place_among_the_others(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, 700.0, &[1, OLD]);
    give_the_keyboard(cx, handle, &workspace, OLD);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].zoomed = Some(OLD)));
    settle(cx);
    run_from_the_palette(cx, handle, &workspace);
    let (now, focused) = tab_now(cx, &workspace);
    assert!(![1, OLD].contains(&focused), "the new pane has a number of its own, or the shape cannot tell it from the one it was made from: {now}");
    assert_eq!(now, format!("(1|({OLD}-{focused}))"), "its place is tall, though it fills a wide window while it is zoomed, and the new pane is below it");
    assert!(cx.update(|cx| workspace.read(cx).tabs[0].zoomed.is_none()), "and the tab shows all its panes again, as a split does");
}

/// The Shell menu's item is the same command: it divides the same pane the same way, wide or tall.
#[gpui_kit::test]
fn the_shell_menu_item_splits_as_the_palette_does(cx: &mut TestAppContext) {
    for (width, height, expected) in [(1000.0, 700.0, "(1|"), (500.0, 900.0, "(1-")] {
        let (_guard, handle, workspace) = open(cx, width, height, &[1]);
        give_the_keyboard(cx, handle, &workspace, 1);
        run_from_the_menu(cx, handle, &workspace);
        let (now, _) = tab_now(cx, &workspace);
        assert!(now.starts_with(expected), "{width} by {height}: {now}");
    }
}
