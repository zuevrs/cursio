//! The order of the buttons in the head and in the foot of the list of the vertical tabs (`list_buttons`): the head holds the button that puts the list away and the search, the foot the funnel, the one menu
//! and the plus. A window draws them in the order the setting says, at either edge of the window, and takes the other order when the setting moves; only the order moves, for the same buttons stand in
//! the same rows. A window of GPUI's test platform with two tabs in the list.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::{ListButtons, TabsLayout, TabsSide};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The buttons of the head, and of the foot, by the names the scripts know them by.
const HEAD: [&str; 2] = ["side-hide", "side-search"];
const FOOT: [&str; 3] = ["side-eye", "side-more", "new-tab"];

/// A window with two tabs in the list at the left, the order of the buttons as a file that says nothing has it.
fn open(cx: &mut TestAppContext) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                for n in 0..2 {
                    tab_of(&mut ws, &[9700 + n], &format!("tab {n}"), window, cx);
                }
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

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

/// The list is told of the file as the app tells every window of a change: the layout, the edge and the order.
fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, side: TabsSide, order: ListButtons) {
    let config = Config { tabs: TabsLayout::Vertical, tabs_side: side, list_buttons: order, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

fn at<'a>(seen: &'a BTreeMap<String, [f32; 4]>, name: &str) -> &'a [f32; 4] {
    seen.get(name).unwrap_or_else(|| panic!("{name} is drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()))
}

/// The names, from the left edge of the window to the right.
fn from_the_left(seen: &BTreeMap<String, [f32; 4]>, names: &[&'static str]) -> Vec<&'static str> {
    let mut found: Vec<(&'static str, f32)> = names.iter().map(|name| (*name, at(seen, name)[0])).collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.into_iter().map(|(name, _)| name).collect()
}

#[gpui_kit::test]
fn a_file_that_says_nothing_has_the_buttons_in_the_order_they_always_stood_at_either_edge(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    let seen = boxes(cx, handle);
    assert_eq!(from_the_left(&seen, &HEAD), ["side-hide", "side-search"], "the head: the button that puts the list away, then the search");
    assert_eq!(from_the_left(&seen, &FOOT), ["side-eye", "side-more", "new-tab"], "the foot: the funnel, the one menu, the plus");
    // A list at the right edge has its head as the mirror of that, with the button that puts it away at the window's edge; its foot is not mirrored.
    follow(cx, &workspace, TabsSide::Right, ListButtons::Standard);
    let seen = boxes(cx, handle);
    assert_eq!(from_the_left(&seen, &HEAD), ["side-search", "side-hide"], "the head of a list at the right edge");
    assert_eq!(from_the_left(&seen, &FOOT), ["side-eye", "side-more", "new-tab"], "the foot of a list at the right edge is the foot as it was");
}

#[gpui_kit::test]
fn reversed_turns_the_head_and_the_foot_round_at_either_edge_and_standard_brings_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    follow(cx, &workspace, TabsSide::Left, ListButtons::Reversed);
    let seen = boxes(cx, handle);
    assert_eq!(from_the_left(&seen, &HEAD), ["side-search", "side-hide"], "the head of a list at the left, turned round");
    assert_eq!(from_the_left(&seen, &FOOT), ["new-tab", "side-more", "side-eye"], "the foot, turned round: the plus first, the funnel last");
    // At the right edge the head that was the mirror is the other way round again, and the foot is turned round as it is at the left.
    follow(cx, &workspace, TabsSide::Right, ListButtons::Reversed);
    let seen = boxes(cx, handle);
    assert_eq!(from_the_left(&seen, &HEAD), ["side-hide", "side-search"], "the head of a list at the right, turned round");
    assert_eq!(from_the_left(&seen, &FOOT), ["new-tab", "side-more", "side-eye"], "and its foot");
    // The setting goes back and the list is drawn as it was, at both edges.
    follow(cx, &workspace, TabsSide::Right, ListButtons::Standard);
    let seen = boxes(cx, handle);
    assert_eq!((from_the_left(&seen, &HEAD), from_the_left(&seen, &FOOT)), (vec!["side-search", "side-hide"], vec!["side-eye", "side-more", "new-tab"]));
    follow(cx, &workspace, TabsSide::Left, ListButtons::Standard);
    let seen = boxes(cx, handle);
    assert_eq!((from_the_left(&seen, &HEAD), from_the_left(&seen, &FOOT)), (vec!["side-hide", "side-search"], vec!["side-eye", "side-more", "new-tab"]));
}

#[gpui_kit::test]
fn only_the_order_moves_the_same_buttons_stand_in_the_same_rows_between_the_same_ends(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    let before = boxes(cx, handle);
    follow(cx, &workspace, TabsSide::Left, ListButtons::Reversed);
    let after = boxes(cx, handle);
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    for name in HEAD.iter().chain(FOOT.iter()) {
        let (was, is) = (at(&before, name), at(&after, name));
        assert!(near(was[1], is[1]) && near(was[2], is[2]) && near(was[3], is[3]), "{name} keeps its row and its size: {was:?} then {is:?}");
    }
    // The head and the foot take the same room: the ends of each row are where they were.
    for names in [&HEAD[..], &FOOT[..]] {
        let ends = |seen: &BTreeMap<String, [f32; 4]>| {
            let lefts = names.iter().map(|name| at(seen, name)[0]);
            let rights = names.iter().map(|name| at(seen, name)[0] + at(seen, name)[2]);
            (lefts.fold(f32::MAX, f32::min), rights.fold(f32::MIN, f32::max))
        };
        let (was, is) = (ends(&before), ends(&after));
        assert!(near(was.0, is.0) && near(was.1, is.1), "{names:?} stand between the same ends: {was:?} then {is:?}");
    }
}
