//! The palette lists `Close other tabs` and `Close tabs to the right` only where a press would close a tab, as the menu of a tab presses its two lines only where they would (`closes_some`): not in a
//! window of one tab, not where every other tab is pinned, and the second not at the last tab, which has none after it. Along the top and in the list at the side.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Three tabs along the top or at the side, the first in front.
fn three_tabs(cx: &mut TestAppContext, layout: TabsLayout) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        for id in 0..3_u32 {
            tab_of(&mut ws, &[7400 + id], &format!("close {id}"), window, cx);
        }
        ws.active = 0;
        ws
    })
}

/// Whether the palette lists `Close other tabs` and `Close tabs to the right`, with the tab at `front` in front and the tabs that `pinned` says pinned.
fn offered(cx: &mut TestAppContext, scene: &Scene, front: usize, pinned: [bool; 3]) -> (bool, bool) {
    let (_, handle, workspace) = scene;
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.active = front;
            for (tab, pin) in ws.tabs.iter_mut().zip(pinned) {
                tab.pinned = pin;
            }
        })
    });
    let entries = cx.update_window(*handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
    let has = |command: Command| entries.iter().any(|entry| entry.choice == Choice::Command(command));
    (has(Command::CloseOtherTabs), has(Command::CloseTabsToTheRight))
}

#[gpui_kit::test]
fn the_palette_lists_the_lines_that_close_other_tabs_only_where_a_press_would_close_one(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let scene = three_tabs(cx, layout);
        let none = [false; 3];
        assert_eq!(offered(cx, &scene, 0, none), (true, true), "{layout:?}: the first of three has two others and both are after it");
        assert_eq!(offered(cx, &scene, 1, none), (true, true), "{layout:?}: the middle one has one on each side");
        assert_eq!(offered(cx, &scene, 2, none), (true, false), "{layout:?}: the last has others but none after it");
        // The pinned tabs are left by both lines.
        assert_eq!(offered(cx, &scene, 0, [false, true, true]), (false, false), "{layout:?}: every other tab is pinned");
        assert_eq!(offered(cx, &scene, 0, [false, true, false]), (true, true), "{layout:?}: the one that is not pinned is closed");
        assert_eq!(offered(cx, &scene, 2, [true, true, false]), (false, false), "{layout:?}: the last tab, and the others pinned");
        assert_eq!(offered(cx, &scene, 1, [false, false, true]), (true, false), "{layout:?}: the one after is pinned, the one before is not");
        // A window of one tab has no other.
        cx.update(|cx| scene.2.update(cx, |ws, _| ws.tabs.truncate(1)));
        assert_eq!(offered(cx, &scene, 0, none), (false, false), "{layout:?}: a window of one tab");
    }
}
