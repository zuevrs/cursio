//! The bar has no button to split (`fix99_bar_split_buttons_out`). The two that `t1` of `build65` put before the search (`bar-split-right` and
//! `bar-split-down`) took 56 points of the strip's room; he was asked on 2026-10-27 (the form `split_buttons`) and chose to take them out
//! ("Убрать кнопки из панели (останутся меню и клавиши)"). The windows are GPUI's test platform; `header_split_gui.sh` runs the same in the
//! real window.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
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
        let (_guard, handle, _workspace) = open(cx, 1000.0, layout, &[1]);
        for width in [1000.0, 700.0, 579.0, 578.0, 560.0, 481.0, 480.0, 479.0, 420.0, 360.0] {
            resize_to(cx, handle, width);
            let all = boxes(cx, handle);
            let drawn: Vec<&String> = all.keys().filter(|name| name.starts_with("bar-split")).collect();
            assert!(drawn.is_empty(), "{layout:?} at {width}: the bar draws {drawn:?}");
            assert!(all.contains_key("palette") && all.contains_key("bar-more"), "{layout:?} at {width}: the search and the menu are the bar's own");
        }
    }
}
