//! The bar has no button to split (`fix99_bar_split_buttons_out`), and splitting is what is left of it. The two buttons that `t1` of `build65`
//! put before the search (`bar-split-right` and `bar-split-down`) took 56 points of the strip's room; he was asked on 2026-10-27 (the form
//! `split_buttons`) and chose to take them out ("Убрать кнопки из панели (останутся меню и клавиши)"). What stays is pinned here, each way as
//! a person uses it: the keys ⌘D and ⇧⌘D through the app's own key map, the two items of the Shell menu, and the two buttons that a pane's own
//! head has (the way with the mouse that is outside the menu bar); the palette's rows are pinned in `palette.rs` and the head's `...` menu
//! rows (a head too narrow for its buttons) in `pane_view.rs`. The windows are GPUI's test platform; `header_split_gui.sh` runs the same in
//! the real window.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with the one tab of `panes` panes side by side, the tabs along the top or in the list as `layout` says.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, panes: &[PaneId]) -> Scene {
    let panes = panes.to_vec();
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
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
                ws.config.tabs = layout;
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
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

/// His answer of 2026-10-27 (the form `split_buttons`, "Убрать кнопки из панели"): the bar has no button to split, whatever the width and
/// wherever the tabs are. The 56 points they took are the strip's again, so the right side begins with the search. What a pane's own head
/// has (`pane-split-right`) is another name and stays: this reads only the names that begin with `bar-split`.
#[gpui_kit::test]
fn the_bar_has_no_button_to_split_at_any_width_in_the_strip_or_in_the_list(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, workspace) = open(cx, 1000.0, layout, &[1]);
        for width in [1000.0, 700.0, 579.0, 578.0, 560.0, 481.0, 480.0, 479.0, 420.0, 360.0] {
            resize_to(cx, handle, width);
            let all = boxes(cx, handle);
            let drawn: Vec<&String> = all.keys().filter(|name| name.starts_with("bar-split")).collect();
            assert!(drawn.is_empty(), "{layout:?} at {width}: the bar draws {drawn:?}");
            // The menu and the search are always drawn: the bar's own, or the list's where the list stands in the layout (MENDED to the new fact of his A858, `research95`, rule 8: the
            // list's head holds the search and its foot the one menu from 480 points up, and the bar holds neither; before, they were the bar's, or the search was a line of that menu
            // where the buttons stood over the head of a card that had no room for it, which design34 had mended once; `glass_head_window_tests` reads the same rule in both looks).
            let away = cx.update(|cx| workspace.read(cx).bar_away.borrow().clone());
            let in_the_list = layout == TabsLayout::Vertical && width >= crate::sidebar::WINDOW_LEAST;
            let (menu, search) = if in_the_list { ("side-more", "side-search") } else { ("bar-more", "palette") };
            assert!(all.contains_key(menu), "{layout:?} at {width}: the menu is drawn, at the list's foot or in the bar");
            assert!(all.contains_key(search), "{layout:?} at {width}: the search is drawn, in the list's head or in the bar");
            assert!(!away.contains(&"palette"), "{layout:?} at {width}: and the menu has no line for it: {away:?}");
            assert_eq!(all.contains_key("bar-more"), !in_the_list, "{layout:?} at {width}: the bar's own menu button stands only where the list does not");
        }
    }
}

/// What the panes of the tab in front are, as a shape: `|` for a split into columns, `-` for rows, a number for a pane.
fn shape(node: &Node) -> String {
    match node {
        Node::Leaf(id) => id.to_string(),
        Node::Split { axis: Axis::Columns, first, second, .. } => format!("({}|{})", shape(first), shape(second)),
        Node::Split { axis: Axis::Rows, first, second, .. } => format!("({}-{})", shape(first), shape(second)),
    }
}

/// The panes that a split made are of a server that does not exist: the window is told so, as the other tests of the tabs tell it.
fn forget_the_server(workspace: &Entity<Workspace>, cx: &mut TestAppContext) {
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            for id in ws.tabs.iter().flat_map(|tab| tab.root.leaves()) {
                ws.session.unregister(id);
            }
        })
    });
}

/// A frame is drawn after a split, so that the pane it made is in the tree that the path of the next key is read from.
fn after_a_split(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    forget_the_server(workspace, cx);
    settle(cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The tab in front: its panes, and the one that has the keyboard.
fn tab_now(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Node, PaneId) {
    cx.update(|cx| {
        let tab = &workspace.read(cx).tabs[0];
        (tab.root.clone(), tab.focused)
    })
}

/// The keyboard is in the pane `id` as it is in use, so that a key, or an item of the menu, goes by the pane's path to the window's keys.
fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&id].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A split to the right and then one down, each made the way `split(cx, down)` makes it (a key, a menu item, a command, a button): the
/// first makes two panes in columns and the keyboard goes to the new one, the second splits THAT pane into rows.
fn right_then_down(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, mut split: impl FnMut(&mut TestAppContext, bool)) {
    split(cx, false);
    after_a_split(cx, handle, workspace);
    let (root, new) = tab_now(cx, workspace);
    assert_eq!(root.leaves().len(), 2, "{}", shape(&root));
    assert!(matches!(root, Node::Split { axis: Axis::Columns, .. }), "split to the right: columns, {}", shape(&root));
    assert_ne!(new, 1, "the keyboard went to the new pane");
    split(cx, true);
    after_a_split(cx, handle, workspace);
    let (root, focused) = tab_now(cx, workspace);
    assert_eq!(root.leaves().len(), 3, "{}", shape(&root));
    let rows = format!("({new}-{focused})");
    assert!(shape(&root).contains(&rows), "the pane that had the keyboard is split into rows: {} ({rows})", shape(&root));
}

/// The action that an item of the app's menu carries, as the menu bar would send it.
fn menu_action(cx: &mut TestAppContext, menu_name: &str, item_name: &str) -> Box<dyn gpui_kit::Action> {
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

/// ⌘D and ⇧⌘D, through the real key map of the app, are the first way to split that is left now: they split the pane that has the keyboard
/// and give the keyboard to the new pane, as they did before the buttons came and while they stood in the bar.
#[gpui_kit::test]
fn the_keys_split_the_pane_that_has_the_keyboard_and_the_keyboard_goes_to_the_new_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    give_the_keyboard(cx, handle, &workspace, 1);
    right_then_down(cx, handle, &workspace, |cx, down| cx.simulate_keystrokes(handle, if down { "cmd-shift-d" } else { "cmd-d" }));
}

/// The items Split Right and Split Down of the Shell menu send the actions of the two keys, so the menu bar splits the same pane the same way.
#[gpui_kit::test]
fn the_shell_menu_has_split_right_and_split_down_and_they_split_as_the_keys_do(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    give_the_keyboard(cx, handle, &workspace, 1);
    right_then_down(cx, handle, &workspace, |cx, down| {
        let action = menu_action(cx, "Shell", if down { "Split Down" } else { "Split Right" });
        cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx)).expect("the window is open");
    });
}

/// The palette's rows run `run_command`, the one function that the keys' actions and the menu's call too: the command splits the same pane
/// the same way, and the rows are in the palette's list with their keys said.
#[gpui_kit::test]
fn the_palettes_two_commands_split_as_the_keys_do_and_are_still_in_its_list(cx: &mut TestAppContext) {
    for (command, title, keys) in [(Command::SplitRight, "Split right", "⌘D"), (Command::SplitDown, "Split down", "⇧⌘D")] {
        assert!(Command::ALL.contains(&command), "{title} is a row of the palette");
        assert_eq!((command.title(), command.shortcut()), (title, Some(keys)));
    }
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    right_then_down(cx, handle, &workspace, |cx, down| {
        let command = if down { Command::SplitDown } else { Command::SplitRight };
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    });
}

/// The way with the mouse that is outside the menu bar: the head of a pane has its own two buttons, and a press on one splits THAT pane (it
/// takes the keyboard first) and gives the keyboard to the new one. A head too narrow for them has the same two rows in its `...` menu
/// (`pane_view`'s `button_rows`, pinned there).
#[gpui_kit::test]
fn the_head_of_a_pane_has_its_own_two_buttons_and_a_press_on_each_splits_that_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    let all = boxes(cx, handle);
    assert!(all.contains_key("pane-split-right-1") && all.contains_key("pane-split-down-1"), "{:?}", all.keys().collect::<Vec<_>>());
    right_then_down(cx, handle, &workspace, |cx, down| {
        let focused = tab_now(cx, &workspace).1;
        click(cx, handle, "", &if down { format!("pane-split-down-{focused}") } else { "pane-split-right-1".to_string() });
    });
}
