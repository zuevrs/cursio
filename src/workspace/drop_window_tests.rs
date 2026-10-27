//! Carrying in a window (`t2`): a pane taken by its handle and a tab taken by its chip, with the real mouse. What the box says over the middle
//! and over a side of a pane, that a drop in the middle swaps the two panes, that the only pane of a tab dropped on another tab's chip joins
//! that tab, and that the strip opens a gap while a tab is carried. The look (colours, the glide) is `drop_preview_tests.rs` and
//! `glide_tests.rs`; the pictures and Escape are `tab_drag_gui.sh`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs of `tabs` (each a row of its panes), the first in front, drawn once.
fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> Scene {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (n, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// Time passes past every glide of the window, and a frame is drawn.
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

/// The pointer goes to the place with the button down, and a frame is drawn there.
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

/// The middle of the control `name` as it was drawn.
fn middle(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> (f32, f32) {
    let all = spots(cx, handle, prefix);
    let [x, y, w, h] = *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()));
    (x + w / 2.0, y + h / 2.0)
}

/// A place in pane `id`, `across` of its width and `down` of its height from its top left, in the window's own points.
fn in_pane(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId, across: f32, down: f32) -> (f32, f32) {
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(id)).unwrap_or_else(|| panic!("pane {id} is not laid out"));
    (f32::from(crate::scale::px(rect.x + rect.w * across)), f32::from(crate::scale::px(rect.y + rect.h * down)))
}

/// The pane's handle is taken and carried a little way: the carry has begun.
fn pick_up_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) -> (f32, f32) {
    let start = middle(cx, handle, "pane-drag-", &format!("pane-drag-{id}"));
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 9.0, start.1 + 9.0));
    start
}

fn leaves(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs[tab].root.leaves())
}

#[gpui_kit::test]
fn a_pane_carried_over_the_middle_of_another_shows_the_swap_box_and_a_drop_swaps_the_two(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    pick_up_pane(cx, handle, 2);
    let centre = in_pane(cx, &view, 1, 0.5, 0.5);
    glide(cx, handle, centre);
    settle(cx, handle);
    glide(cx, handle, centre);
    assert_eq!(cx.update(|cx| view.read(cx).carrying), Some(2), "the pane is carried");
    assert_eq!(drawn(cx, handle, "drop-box-"), vec!["drop-box-swap".to_string()], "the middle of a pane says swap, in a box of its own");
    // The box lies inside the pane, inset from its edges, so that it is not taken for a half.
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(1)).expect("pane 1 is laid out");
    let [x, _, w, _] = spots(cx, handle, "drop-box-")["drop-box-swap"];
    assert!(x > f32::from(crate::scale::px(rect.x)) + 1.0 && w < f32::from(crate::scale::px(rect.w)) - 2.0, "the swap box is inside the pane");
    release(cx, handle, centre);
    assert_eq!(leaves(cx, &view, 0), vec![2, 1], "the two changed places");
    assert!(drawn(cx, handle, "drop-box-").is_empty(), "nothing is shown once it is let go");
    assert_eq!(cx.update(|cx| view.read(cx).carrying), None);
}

#[gpui_kit::test]
fn over_a_side_the_box_is_that_half_and_a_drop_there_splits_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    pick_up_pane(cx, handle, 3);
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(1)).expect("pane 1 is laid out");
    // Pane 1 is the first third of the row. A drop on its lower edge puts pane 3 under it, which takes the lower half of it.
    let low = in_pane(cx, &view, 1, 0.5, 0.95);
    glide(cx, handle, low);
    settle(cx, handle);
    glide(cx, handle, low);
    assert_eq!(drawn(cx, handle, "drop-box-"), vec!["drop-box-bottom".to_string()]);
    let [_, y, _, h] = spots(cx, handle, "drop-box-")["drop-box-bottom"];
    let (top, whole) = (f32::from(crate::scale::px(rect.y)), f32::from(crate::scale::px(rect.h)));
    assert!(y > top + whole * 0.3 && y + h <= top + whole + 1.0, "the box is in the lower half of the pane: {y} {h} in {top} {whole}");
    release(cx, handle, low);
    cx.update(|cx| {
        let ws = view.read(cx);
        let (above, under) = (ws.layout.rect_of(1).expect("pane 1"), ws.layout.rect_of(3).expect("pane 3"));
        assert!(under.y > above.y && (under.x - above.x).abs() < 1.0, "pane 3 stands under pane 1: {above:?} {under:?}");
    });
}

#[gpui_kit::test]
fn the_only_pane_of_a_tab_dropped_on_another_tabs_chip_joins_that_tab_and_its_own_tab_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1], &[2]]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.active = 1;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    pick_up_pane(cx, handle, 2);
    let chip = middle(cx, handle, "drop-tab-", "drop-tab-0");
    glide(cx, handle, chip);
    settle(cx, handle);
    glide(cx, handle, chip);
    release(cx, handle, chip);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 1, "the tab of the pane that was carried is gone");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2]);
        assert_eq!(ws.tabs[0].focused, 2, "the pane that came has the keyboard");
    });
}

#[gpui_kit::test]
fn a_tab_carried_over_the_strip_opens_a_gap_where_a_drop_puts_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1], &[2], &[3], &[4]]);
    assert!(drawn(cx, handle, "tab-gap").is_empty(), "no gap when nothing is carried");
    let start = middle(cx, handle, "tab-", "tab-0");
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
    let over = middle(cx, handle, "tab-", "tab-2");
    glide(cx, handle, over);
    settle(cx, handle);
    glide(cx, handle, over);
    assert_eq!(drawn(cx, handle, "tab-gap"), vec!["tab-gap".to_string()], "a gap stands in the strip");
    release(cx, handle, over);
    let order: Vec<PaneId> = cx.update(|cx| view.read(cx).tabs.iter().flat_map(|tab| tab.root.leaves()).collect());
    assert_eq!(order, vec![2, 3, 1, 4], "the tab went to the third place");
    assert!(drawn(cx, handle, "tab-gap").is_empty(), "and the gap is gone");
}
