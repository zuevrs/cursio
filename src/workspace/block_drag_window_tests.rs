//! Tabs carried as one block over the strip (`b3347`, his A1065a: Rex Beta drags every marked tab as one block when one of them is dragged): the chosen tabs leave the row together
//! when one of them is taken up, ONE gap as wide as all of them stands where a drop would put them, and a drop puts them there together in the order they had, while the choice stays.
//! A tab that is not chosen is carried alone, as it always was. The pointer goes through the real input path, as in `drop_window_tests.rs`; the list's part of the same item is in
//! `list_gap_window_tests.rs`, and the numbers of where a block lands are `tabs/block_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Five tabs of one pane each, the panes `base` to `base + 4`, the first in front, drawn once.
fn open(cx: &mut TestAppContext, base: PaneId) -> Scene {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..5 {
            tab_of(&mut ws, &[base + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// The chips of the strip that are drawn, by name, with their boxes.
fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "tab-").into_iter().collect()
}

fn middle(chips: &BTreeMap<String, [f32; 4]>, name: &str) -> (f32, f32) {
    let [x, y, w, h] = *chips.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", chips.keys().collect::<Vec<_>>()));
    (x + w / 2.0, y + h / 2.0)
}

/// The tabs at `at` are chosen, the others are not: each is Cmd-clicked, and the tab in front, which the first click brings in, is let go of again unless it is one of them.
fn choose(cx: &mut TestAppContext, scene: &Scene, at: &[usize]) {
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            for ix in at {
                ws.choose_tab(*ix, false, window, cx);
            }
            if !at.contains(&0) {
                ws.choose_tab(0, false, window, cx);
            }
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.update(|cx| assert_eq!(scene.2.read(cx).chosen.ids().len(), at.len(), "exactly those tabs are chosen"));
}

/// The panes of the tabs in their order.
fn order(cx: &mut TestAppContext, scene: &Scene) -> Vec<PaneId> {
    cx.update(|cx| scene.2.read(cx).tabs.iter().flat_map(|tab| tab.root.leaves()).collect())
}

/// The chip `name` is taken up and carried a little way.
fn pick_up(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let start = middle(&chips(cx, handle), name);
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
}

#[gpui_kit::test]
fn the_chosen_tabs_leave_the_row_together_and_one_gap_as_wide_as_all_of_them_stands_where_they_would_land(cx: &mut TestAppContext) {
    let scene = open(cx, 9710);
    choose(cx, &scene, &[1, 2]);
    let before = chips(cx, scene.1);
    pick_up(cx, scene.1, "tab-1");
    let during = chips(cx, scene.1);
    assert!(!during.contains_key("tab-1") && !during.contains_key("tab-2"), "both chosen chips are out of the row: {:?}", during.keys().collect::<Vec<_>>());
    assert!(during.contains_key("tab-0") && during.contains_key("tab-3") && during.contains_key("tab-4"), "the others stay");
    let over = middle(&during, "tab-4");
    glide(cx, scene.1, over);
    settle(cx, scene.1);
    glide(cx, scene.1, over);
    let gap = spots(cx, scene.1, "tab-gap");
    assert_eq!(gap.len(), 1, "ONE gap stands in the row: {:?}", gap.keys().collect::<Vec<_>>());
    let wide = gap["tab-gap"][2];
    let together = before["tab-1"][2] + before["tab-2"][2] + (before["tab-2"][0] - before["tab-1"][0] - before["tab-1"][2]);
    assert!((wide - together).abs() <= 1.5, "the gap is as wide as the two chips and the space between them: {wide} for {together}");
    release(cx, scene.1, over);
    assert_eq!(order(cx, &scene), [9710, 9713, 9714, 9711, 9712], "the two went after the last tab, together and in the order they had");
    cx.update(|cx| assert_eq!(scene.2.read(cx).chosen.ids().len(), 2, "a drag does not let the choice go"));
    assert!(spots(cx, scene.1, "tab-gap").is_empty(), "the gap is gone");
    assert!(chips(cx, scene.1).contains_key("tab-4"), "and the chips are back in the row");
}

#[gpui_kit::test]
fn the_chosen_tabs_carried_back_stand_before_the_tab_they_are_let_go_on(cx: &mut TestAppContext) {
    let scene = open(cx, 9720);
    choose(cx, &scene, &[2, 3]);
    // The second of the two is the one that is taken up.
    pick_up(cx, scene.1, "tab-3");
    let over = middle(&chips(cx, scene.1), "tab-0");
    glide(cx, scene.1, over);
    settle(cx, scene.1);
    glide(cx, scene.1, over);
    release(cx, scene.1, over);
    assert_eq!(order(cx, &scene), [9722, 9723, 9720, 9721, 9724], "the two stand first, before the tab they were let go on");
}

#[gpui_kit::test]
fn a_tab_that_is_not_chosen_is_carried_alone_though_others_are_chosen(cx: &mut TestAppContext) {
    let scene = open(cx, 9730);
    choose(cx, &scene, &[1, 2]);
    let before = chips(cx, scene.1);
    pick_up(cx, scene.1, "tab-3");
    let during = chips(cx, scene.1);
    assert!(during.contains_key("tab-1") && during.contains_key("tab-2"), "the chosen chips stay in the row: {:?}", during.keys().collect::<Vec<_>>());
    assert!(!during.contains_key("tab-3"), "the one that was taken up leaves it");
    let over = middle(&during, "tab-0");
    glide(cx, scene.1, over);
    settle(cx, scene.1);
    glide(cx, scene.1, over);
    let wide = spots(cx, scene.1, "tab-gap")["tab-gap"][2];
    assert!((wide - before["tab-3"][2]).abs() <= 1.5, "the gap is as wide as that one chip: {wide} for {}", before["tab-3"][2]);
    release(cx, scene.1, over);
    assert_eq!(order(cx, &scene), [9733, 9730, 9731, 9732, 9734], "only that tab moved");
}

#[gpui_kit::test]
fn a_block_let_go_where_it_stood_moves_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, 9740);
    choose(cx, &scene, &[1, 2]);
    pick_up(cx, scene.1, "tab-1");
    // Let go over the gap that stands where the two were.
    let gap = spots(cx, scene.1, "tab-gap");
    let [x, y, w, h] = gap["tab-gap"];
    release(cx, scene.1, (x + w / 2.0, y + h / 2.0));
    assert_eq!(order(cx, &scene), [9740, 9741, 9742, 9743, 9744]);
    assert!(spots(cx, scene.1, "tab-gap").is_empty(), "the gap is gone");
}

#[gpui_kit::test]
fn the_chosen_tabs_let_go_on_the_chip_of_a_project_join_it_together_in_the_order_they_had(cx: &mut TestAppContext) {
    let scene = open(cx, 9750);
    let root = std::path::PathBuf::from("/tmp/block-project");
    // The first two tabs belong to the project, as the tabs that are folded into its chip do.
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            for ix in 0..2 {
                let id = ws.tabs[ix].id;
                ws.set_kept_with(id, Some(root.clone()), cx);
            }
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    choose(cx, &scene, &[3, 4]);
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            let id = ws.tabs[3].id;
            ws.drop_tab_on_project(id, &root, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(order(cx, &scene), [9750, 9751, 9753, 9754, 9752], "both stand after the project's tabs, the one that was first still first");
    cx.update(|cx| {
        let kept: Vec<bool> = scene.2.read(cx).tabs.iter().map(|tab| tab.kept_with.is_some()).collect();
        assert_eq!(kept, [true, true, true, true, false], "and both are kept with the project");
    });
}
