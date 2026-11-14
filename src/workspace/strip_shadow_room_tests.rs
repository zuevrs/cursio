//! The room the strip's box has past its tabs (`bar::SHADOW_ROOM`, `fix406`): the picked tab's pill casts a shadow, the strip clips what it holds to its box, and a box that hugged the
//! tabs cut that shadow off hard at the first chip and at the last. The room must not be read as room for tabs: the strip's name stays at the strip's own place, the room the layout reads
//! is the strip and the free space after it, the list of all tabs is not drawn while the tabs fit (it takes 48 points and moves the plus), and while the strip scrolls it has no room
//! at its edges, where tabs that are scrolled out of sight would stand in it. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// What a shadow of the picked pill needs on each side: it falls 2 points and blurs 7 (`design::picked_look`).
const SHADOW: f32 = 9.0;
/// How far the rounding of a layout to whole points may move an edge.
const ROUNDING: f32 = 0.51;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window `width` points wide with a tab for each name (the first in front) in a strip of the layout `Horizontal`, the switch of the fill as asked.
fn open(cx: &mut TestAppContext, fill: bool, names: &[String], width: f32) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let names = names.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, name) in names.iter().enumerate() {
            tab_of(&mut ws, &[9500 + n as PaneId], name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = TabsLayout::Horizontal;
        ws.config.tabs_fill = fill;
        ws
    });
    resize(cx, handle, width);
    (guard, handle, view, clock)
}

fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// Time passes past every glide of the window, and the frames that measure the strip and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "tab-strip");
    }
}

fn names(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("tab {n}")).collect()
}

/// What the strip's box clips to, as the last frame drew it: its left edge and its right edge, and how far the strip scrolls, and the room that the strip's layout reads.
struct Clip {
    left: f32,
    right: f32,
    scrolls: f32,
    room: f32,
}

fn clip_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Clip {
    cx.update(|cx| {
        let ws = view.read(cx);
        let bounds = ws.tab_scroll.bounds();
        Clip {
            left: f32::from(bounds.origin.x),
            right: f32::from(bounds.origin.x + bounds.size.width),
            scrolls: f32::from(ws.tab_scroll.max_offset().x),
            room: ws.strip_room(),
        }
    })
}

/// The boxes of what the strip and the bar after it draw, each as `[x, y, width, height]`.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) -> Boxes {
    let all = spots(cx, handle, "");
    let get = |name: &str| *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()));
    Boxes {
        first: get("tab-0"),
        last: get(&format!("tab-{}", count - 1)),
        strip: get("tab-strip"),
        plus: get("new-tab"),
        free: get("strip-free"),
        list: all.get("tabs-all").copied(),
    }
}

struct Boxes {
    first: [f32; 4],
    last: [f32; 4],
    strip: [f32; 4],
    plus: [f32; 4],
    free: [f32; 4],
    list: Option<[f32; 4]>,
}

/// The tabs fit: the box reaches past the first and the last by the room of the shadow, and nothing else moved: no list of all tabs, the plus one gap after the last tab (where it stood with the
/// box hugging the tabs: x 461, 856 and 260 in the three windows below), the strip's name at the strip's own place, the room the layout reads the strip and the free space after it.
#[gpui_kit::test]
fn tabs_that_fit_have_room_for_the_shadow_and_the_plus_and_the_room_do_not_move(cx: &mut TestAppContext) {
    let scenes: [(&str, bool, Vec<String>, f32); 3] = [
        ("three tabs", false, names(3), 1000.0),
        ("four tabs that fill the room", true, names(4), 1100.0),
        ("one tab", false, vec!["pi".to_string()], 1000.0),
    ];
    for (label, fill, tab_names, width) in scenes {
        let (_guard, handle, view, _clock) = open(cx, fill, &tab_names, width);
        let (at, clip) = (boxes(cx, handle, tab_names.len()), clip_of(cx, &view));
        let gap = crate::design::rhythm::BETWEEN_THINGS;
        assert!(at.list.is_none(), "{label}: the list of all tabs is drawn while the tabs fit: {:?}", at.list);
        assert!(clip.scrolls <= 2.0, "{label}: the room made the strip scroll by {}", clip.scrolls);
        assert!(
            (at.plus[0] - (at.last[0] + at.last[2]) - gap).abs() <= ROUNDING,
            "{label}: the plus is not one gap after the last tab: plus {:?}, last {:?}",
            at.plus,
            at.last
        );
        assert!(
            (at.strip[0] - at.first[0]).abs() <= ROUNDING && (at.strip[0] + at.strip[2] - (at.last[0] + at.last[2])).abs() <= ROUNDING,
            "{label}: the strip is named at its own place, from the first tab to the last: strip {:?}, first {:?}, last {:?}",
            at.strip,
            at.first,
            at.last
        );
        assert!(
            (clip.room - (at.strip[2] + at.free[2])).abs() <= ROUNDING,
            "{label}: the room the layout reads is {} and the strip and the free space are {} and {}",
            clip.room,
            at.strip[2],
            at.free[2]
        );
        assert!(
            clip.left <= at.first[0] - SHADOW + 0.01,
            "{label}: the box begins at {} and the first tab at {}: less than {SHADOW} points for the shadow",
            clip.left,
            at.first[0]
        );
        assert!(
            clip.right >= at.last[0] + at.last[2] + SHADOW - 0.01,
            "{label}: the box ends at {} and the last tab at {}: less than {SHADOW} points for the shadow",
            clip.right,
            at.last[0] + at.last[2]
        );
    }
}

/// The strip scrolls: the list of all tabs is drawn, the box is the strip's own place (a tab scrolled out of sight would stand in a room, past the fade), and what the layout reads is as before.
#[gpui_kit::test]
fn a_strip_that_scrolls_has_no_room_at_its_edges(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, false, &names(40), 1000.0);
    let (at, clip) = (boxes(cx, handle, 40), clip_of(cx, &view));
    assert_eq!(drawn(cx, handle, "tabs-all"), vec!["tabs-all"], "forty tabs in 1000 points are listed");
    assert!(clip.scrolls > 2.0, "forty tabs scroll: {}", clip.scrolls);
    assert!(
        (clip.left - at.strip[0]).abs() <= ROUNDING && (clip.right - (at.strip[0] + at.strip[2])).abs() <= ROUNDING,
        "the box is the strip's place while it scrolls: box {} to {}, strip {:?}",
        clip.left,
        clip.right,
        at.strip
    );
    assert!((clip.room - (at.strip[2] + at.free[2])).abs() <= ROUNDING, "the room the layout reads is {}: strip {:?}, free {:?}", clip.room, at.strip, at.free);
    let list = at.list.expect("the list of all tabs is drawn");
    assert!((at.plus[0] - (list[0] + list[2]) - crate::design::rhythm::BETWEEN_THINGS).abs() <= ROUNDING, "the plus follows the list: {:?} after {:?}", at.plus, list);
}

/// The room follows the tabs: made narrower until the strip scrolls it goes and the list of all tabs comes, and made wide again the room is back, the list is gone and the plus
/// stands where it stood. A strip that lets go of what it judged by never settles, so the frames after the last one are the same.
#[gpui_kit::test]
fn the_room_comes_and_goes_with_the_fit_of_the_tabs_and_the_strip_settles(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, false, &names(4), 1000.0);
    let wide = (boxes(cx, handle, 4), clip_of(cx, &view));
    assert!(wide.0.list.is_none() && wide.1.left <= wide.0.first[0] - SHADOW + 0.01, "four tabs fit in 1000 points with room: {:?} {}", wide.0.first, wide.1.left);

    resize(cx, handle, 700.0);
    let narrow = (boxes(cx, handle, 4), clip_of(cx, &view));
    assert!(narrow.0.list.is_some() && narrow.1.scrolls > 2.0, "four tabs scroll in 700 points: {:?} {}", narrow.0.list, narrow.1.scrolls);
    assert!((narrow.1.left - narrow.0.strip[0]).abs() <= ROUNDING, "no room while it scrolls: box from {}, strip {:?}", narrow.1.left, narrow.0.strip);

    resize(cx, handle, 1000.0);
    let back = (boxes(cx, handle, 4), clip_of(cx, &view));
    assert!(back.0.list.is_none(), "the list of all tabs is gone when the tabs fit again: {:?}", back.0.list);
    assert!((back.0.plus[0] - wide.0.plus[0]).abs() <= ROUNDING, "the plus is where it was: {:?} and {:?}", back.0.plus, wide.0.plus);
    assert!((back.1.left - wide.1.left).abs() <= ROUNDING && (back.1.right - wide.1.right).abs() <= ROUNDING, "the room is back: {} to {} and {} to {}", back.1.left, back.1.right, wide.1.left, wide.1.right);
    settle(cx, handle);
    let after = (boxes(cx, handle, 4), clip_of(cx, &view));
    assert_eq!((after.0.plus, after.0.strip, after.1.left, after.1.right), (back.0.plus, back.0.strip, back.1.left, back.1.right), "the strip is not at rest");
}
