//! The fade at the edges of the list of tabs (`sidebar_fade.rs`): which edges fade, how far in from them a row is clear, and what a window of GPUI's test platform draws of it.
//! The list fades only where more rows continue past an edge, so a list at rest, or one that holds no more than its window shows, is drawn as it always was.
//!
//! The numbers are the module's own constants and the sizes of the rows are asked of `scale`, so that a test says what the rule is and not what a row measures today.

use super::fade::{Fade, RAMP, RAMP_SHARE, reveal_margin, scroll_to_show as turned_to};
use super::*;
use crate::config::TabsLayout;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::glass_ground_window_tests::picture;
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window that is tall against the ramp, as the list of a real window is.
const WINDOW: f32 = 400.0;
/// A row of the list, as tall as the list's tabs are.
fn row() -> f32 {
    crate::scale::row_height(crate::scale::Row::Tab)
}

#[test]
fn a_list_that_holds_no_more_than_its_window_shows_fades_nowhere() {
    let fade = Fade::of(0.0, WINDOW, 0.0);
    assert_eq!(fade.edges(), (false, false));
    for top in [0.0, 150.0, WINDOW - row()] {
        assert_eq!(fade.clearness(top, row()), 1.0, "a row at {top} of a list that fits is as clear as any");
    }
}

#[test]
fn at_the_top_of_a_list_that_goes_on_only_the_bottom_edge_fades() {
    let fade = Fade::of(0.0, WINDOW, 600.0);
    assert_eq!(fade.edges(), (false, true));
    assert_eq!(fade.clearness(0.0, row()), 1.0, "the first row stands at the top edge, where nothing continues above it");
    assert!(fade.clearness(WINDOW - row(), row()) < 1.0, "the last row that shows is in the ramp of the bottom edge");
}

#[test]
fn in_the_middle_of_a_list_both_edges_fade() {
    let fade = Fade::of(300.0, WINDOW, 600.0);
    assert_eq!(fade.edges(), (true, true));
    assert!(fade.clearness(300.0, row()) < 1.0, "the row at the top edge of the window");
    assert!(fade.clearness(300.0 + WINDOW - row(), row()) < 1.0, "the row at the bottom edge of the window");
    assert_eq!(fade.clearness(300.0 + WINDOW / 2.0, row()), 1.0, "a row between the ramps");
}

#[test]
fn at_the_end_of_a_list_only_the_top_edge_fades() {
    let fade = Fade::of(600.0, WINDOW, 600.0);
    assert_eq!(fade.edges(), (true, false));
    assert!(fade.clearness(600.0, row()) < 1.0);
    assert_eq!(fade.clearness(600.0 + WINDOW - row(), row()), 1.0, "the last row stands at the end, where nothing continues under it");
}

#[test]
fn a_fraction_of_a_point_from_an_end_is_at_that_end() {
    assert_eq!(Fade::of(0.5, WINDOW, 600.0).edges(), (false, true), "half a point down is no row past the top edge");
    assert_eq!(Fade::of(599.5, WINDOW, 600.0).edges(), (true, false), "and half a point short of the end is no row past the bottom one");
    assert_eq!(Fade::of(5.0, WINDOW, 600.0).edges(), (true, true), "a few points is a row's edge");
    // A scroll past the end (a list that shrank) is the end.
    assert_eq!(Fade::of(900.0, WINDOW, 600.0).edges(), (true, false));
}

#[test]
fn a_row_is_clear_a_ramp_in_from_an_edge_and_gone_at_it() {
    let fade = Fade::of(100.0, WINDOW, 600.0);
    let ramp = fade.ramp();
    assert_eq!(ramp, RAMP, "a window as tall as this has the ramp whole");
    // A row of no height is its middle: the point that is a ramp in is clear, and the edge itself is gone.
    assert_eq!(fade.clearness(100.0 + ramp, 0.0), 1.0);
    assert_eq!(fade.clearness(100.0, 0.0), 0.0);
    assert!((fade.clearness(100.0 + ramp / 2.0, 0.0) - 0.5).abs() < 1e-4, "half way in is half clear");
    // The same at the bottom edge, which is `WINDOW` under the top one.
    assert_eq!(fade.clearness(100.0 + WINDOW - ramp, 0.0), 1.0);
    assert_eq!(fade.clearness(100.0 + WINDOW, 0.0), 0.0);
    // A row past the edge is not seen at all, and no row is more than clear or less than gone.
    assert_eq!(fade.clearness(50.0, row()), 0.0);
    assert_eq!(fade.clearness(100.0 + WINDOW + 50.0, row()), 0.0);
}

#[test]
fn a_row_is_as_clear_as_its_middle_not_its_top() {
    let fade = Fade::of(100.0, WINDOW, 600.0);
    let at = 100.0 + fade.ramp() / 2.0;
    assert!((fade.clearness(at - row() / 2.0, row()) - fade.clearness(at, 0.0)).abs() < 1e-4, "a tall row is placed by its middle");
}

#[test]
fn the_clearness_only_falls_toward_an_edge() {
    let fade = Fade::of(100.0, WINDOW, 600.0);
    let mut before = 0.0_f32;
    // Walking down from the top edge, a row gets clearer until it is clear, and walking on to the bottom edge it falls again.
    for step in 0..=(WINDOW as u32 / 4) {
        let clear = fade.clearness(100.0 + step as f32 * 4.0, 0.0);
        if step as f32 * 4.0 <= WINDOW / 2.0 {
            assert!(clear >= before - 1e-6, "clearer going in from the top edge: {before} then {clear}");
        } else {
            assert!(clear <= before + 1e-6, "less clear going out to the bottom edge: {before} then {clear}");
        }
        before = clear;
    }
}

#[test]
fn a_short_window_has_a_share_of_its_height_for_a_ramp_so_the_two_never_meet() {
    assert_eq!(Fade::of(10.0, 10.0 * RAMP, 5000.0).ramp(), RAMP, "a tall window has the ramp whole");
    let short = Fade::of(10.0, 30.0, 5000.0);
    assert!((short.ramp() - 30.0 * RAMP_SHARE).abs() < 1e-4, "a short one has its share: {}", short.ramp());
    assert!(2.0 * short.ramp() < 30.0, "the two ramps leave a middle that is clear");
    assert_eq!(short.clearness(10.0 + 15.0, 0.0), 1.0, "the middle of the short window is clear");
    assert_eq!(Fade::of(10.0, 0.0, 5000.0).clearness(10.0, 0.0), 1.0, "a window of no height has nothing to fade");
}

/// The row that the list is turned to (a key, a click, a door) is put outside the band where the rows fade, with a little air, so that it is whole and clear; a window too short to hold
/// the row between two margins gives the row what room there is.
#[test]
fn a_row_that_the_list_turns_to_is_put_outside_the_ramp_and_always_fits() {
    for view in [120.0, 400.0, 900.0] {
        let ramp = Fade::of(10.0, view, 5000.0).ramp();
        let margin = reveal_margin(view, row());
        assert!(margin > ramp, "in a window {view} tall the row stands outside the ramp, with air: {margin} against {ramp}");
    }
    for view in [20.0, 40.0, 60.0, 80.0, 400.0] {
        let margin = reveal_margin(view, row());
        assert!(margin >= 0.0 && (view < row() || view - 2.0 * margin >= row() - 1e-4), "in a window {view} tall the row fits between the two margins: {margin}");
    }
    assert_eq!(reveal_margin(row(), row()), 0.0, "a window that is only as tall as a row has no room for a margin");
}

#[test]
fn the_list_is_turned_to_a_row_by_the_least_that_puts_it_clear_of_the_ramp_at_the_edge_it_comes_in_at() {
    let (view, height) = (WINDOW, row());
    let margin = reveal_margin(view, height);
    let near = |got: Option<f32>, want: Option<f32>, why: &str| match (got, want) {
        (None, None) => {}
        (Some(got), Some(want)) => assert!((got - want).abs() < 1e-3, "{why}: {got} against {want}"),
        (got, want) => panic!("{why}: {got:?} against {want:?}"),
    };
    // The list stands 200 down: a row's place is told from the top of the window.
    near(turned_to(margin + 1.0, height, view, -200.0), None, "a row in the clear is left where it is");
    near(turned_to(view - margin - height, height, view, -200.0), None, "and so is one that ends exactly at the margin");
    near(turned_to(view - margin - height + 12.0, height, view, -200.0), Some(-212.0), "a row whole at the foot but inside the ramp comes up until it is outside it");
    near(turned_to(10.0, height, view, -200.0), Some(-200.0 + (margin - 10.0)), "a row whole at the top but inside the ramp comes down until it is outside it");
    near(turned_to(view + 100.0, height, view, -200.0), Some(-200.0 - (100.0 + height + margin)), "a row far under comes in with the margin under it");
    near(turned_to(-200.0, height, view, -200.0), Some(0.0), "the first row of the list comes to the top of the list, which no turn goes above");
}

// ---- what a window draws ------------------------------------------------------------------------------------------

/// The window lock of a test of this file, with the clock pinned: the process's flag for motion is turned down while it is held and given back when it ends, well or not.
pub(super) struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

pub(super) type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window with `tabs` tabs in the vertical list, the first in front, and no motion, so that the plate stands under its row in the frame that is drawn.
pub(super) fn open(cx: &mut TestAppContext, tabs: u32) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let held = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                for n in 0..tabs {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(1));
    while std::time::Instant::now() < until {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        if !crate::widgets::moves() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    (held, handle, view)
}

/// The list scrolled `by` design points from its top, and drawn.
fn scroll_to(cx: &mut TestAppContext, scene: &Scene, by: f32) {
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, _| ws.sidebar.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-by))));
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// What the window says of the list.
fn said(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update_window(scene.1, |_, _, cx| scene.2.update(cx, |ws, cx| ws.describe_sidebar(cx))).expect("the window is open")
}

/// The alpha that the plate under the row in front was painted with, or none when none was painted.
fn plate_alpha(cx: &mut TestAppContext, scene: &Scene) -> Option<f32> {
    let boxes = spots(cx, scene.1, "side-");
    let plate = *boxes.get("side-plate")?;
    let drawn = picture(cx, scene.1);
    drawn
        .quads
        .iter()
        .find(|quad| {
            let (left, top, width, height) = drawn.within(quad.bounds);
            [left, top, width, height].iter().zip(plate).all(|(a, b)| (a - b).abs() <= 1.5)
        })
        .and_then(|quad| quad.background.as_solid())
        .map(|fill| fill.a)
}

#[gpui_kit::test]
fn a_list_that_fits_its_window_says_no_fade_and_draws_its_plate_whole(cx: &mut TestAppContext) {
    let scene = open(cx, 3);
    assert!(!said(cx, &scene).contains("fades"), "three tabs fit: {}", said(cx, &scene));
    assert!(plate_alpha(cx, &scene).is_some_and(|alpha| alpha > 0.0), "the plate is drawn");
}

#[gpui_kit::test]
fn a_long_list_fades_where_it_goes_on_and_the_plate_of_a_row_at_the_edge_goes_with_its_row(cx: &mut TestAppContext) {
    let scene = open(cx, 40);
    // At its top the list goes on under its bottom edge and not over its top one.
    assert!(said(cx, &scene).contains("list fades: below\n"), "at the top: {}", said(cx, &scene));
    let whole = plate_alpha(cx, &scene).expect("the plate of the first row is drawn at the top, where nothing fades");
    assert!(whole > 0.0);

    // A few points down, the first row's middle is in the ramp of the top edge: the list says both edges fade, and the plate under that row is fainter than it was.
    // MENDED to the new fact (rule 8): the first row of a list with no heading stands a little under the top of the list's length (the room that keeps it clear of the head's buttons), so the
    // "few points down" is counted from the row's own top, which the window says, and the test pins no gap.
    let boxes = spots(cx, scene.1, "side-");
    scroll_to(cx, &scene, boxes["side-tab-0"][1] - boxes["side-list"][1] + 6.0);
    assert!(said(cx, &scene).contains("list fades: above and below\n"), "a few points down: {}", said(cx, &scene));
    let faint = plate_alpha(cx, &scene).expect("a plate that is only fainter is still drawn");
    assert!(faint < whole * 0.8, "the plate fades with its row at the top edge: {faint} against {whole}");

    // Far down the row in front is out of the window altogether, and the list still fades at both edges.
    scroll_to(cx, &scene, 5.0 * row());
    assert!(said(cx, &scene).contains("list fades: above and below\n"), "in the middle: {}", said(cx, &scene));

    // At the very end the bottom edge is clear.
    scroll_to(cx, &scene, 100_000.0);
    assert!(said(cx, &scene).contains("list fades: above\n"), "at the end: {}", said(cx, &scene));
}

// ---- the row that the list scrolls to ---------------------------------------------------------------------------

/// The tab `ix` is chosen, as a number or the palette does, and the frames that the list follows it in are drawn.
fn choose(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// How far the row of tab `ix` stands under the top edge of the list's window and over its bottom edge, and how tall the window is, all in design points.
fn room_round(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> (f32, f32, f32) {
    let rows = spots(cx, scene.1, "side-tab-");
    let row = *rows.get(&format!("side-tab-{ix}")).unwrap_or_else(|| panic!("the row of tab {ix} is drawn: {:?}", rows.keys().collect::<Vec<_>>()));
    let window = cx.update(|cx| scene.2.read(cx).sidebar.scroll.bounds());
    let (top, bottom) = (f32::from(window.origin.y), f32::from(window.origin.y + window.size.height));
    let design = crate::scale::design;
    (design(row[1] - top), design(bottom - (row[1] + row[3])), design(f32::from(window.size.height)))
}

/// A row that the list scrolls to is a row that was brought into view, and a row that stands half gone at the edge is not (b4167): the tab that is chosen from far under the window stops
/// outside the band at the bottom edge where the rows fade, not at the edge itself.
#[gpui_kit::test]
fn a_tab_chosen_from_far_down_the_list_comes_in_clear_of_the_fade_at_the_bottom_edge(cx: &mut TestAppContext) {
    let scene = open(cx, 40);
    choose(cx, &scene, 25);
    assert!(said(cx, &scene).contains("list fades: above and below\n"), "the row is in the middle of a long list, where both edges fade: {}", said(cx, &scene));
    let (above, below, view) = room_round(cx, &scene, 25);
    let ramp = Fade::of(0.0, view, 5000.0).ramp();
    assert!(above > 0.0, "the row is in the window: {above} under its top edge");
    assert!(below >= ramp, "the row stands {below} over the bottom edge and the rows fade over the last {ramp} of it");
}

/// The same from the other side: the tab that is chosen from far over the window stops outside the band at the top edge.
#[gpui_kit::test]
fn a_tab_chosen_from_far_up_the_list_comes_in_clear_of_the_fade_at_the_top_edge(cx: &mut TestAppContext) {
    let scene = open(cx, 40);
    choose(cx, &scene, 30);
    choose(cx, &scene, 8);
    assert!(said(cx, &scene).contains("list fades: above and below\n"), "the row is in the middle of a long list, where both edges fade: {}", said(cx, &scene));
    let (above, below, view) = room_round(cx, &scene, 8);
    let ramp = Fade::of(0.0, view, 5000.0).ramp();
    assert!(below > 0.0, "the row is in the window: {below} over its bottom edge");
    assert!(above >= ramp, "the row stands {above} under the top edge and the rows fade over the first {ramp} of it");
}

/// The ends of the list are the places where nothing fades and the list cannot be turned past, so the margin does not push the first or the last row out of reach: the last tab is in the window at
/// the end of the list, which says that its bottom edge is clear, and the first brings the list back to its top.
#[gpui_kit::test]
fn the_first_and_the_last_tab_are_still_at_the_ends_of_the_list(cx: &mut TestAppContext) {
    let scene = open(cx, 40);
    choose(cx, &scene, 39);
    assert!(said(cx, &scene).contains("list fades: above\n"), "at the end of the list only the top edge fades: {}", said(cx, &scene));
    let (_, below, _) = room_round(cx, &scene, 39);
    assert!(below >= 0.0, "the last row is in the window: {below} over its bottom edge");
    choose(cx, &scene, 0);
    assert!(said(cx, &scene).contains("list fades: below\n"), "the first tab brought the list back to its top, where only the bottom edge fades: {}", said(cx, &scene));
    let (above, _, _) = room_round(cx, &scene, 0);
    assert!(above >= 0.0, "the first row is in the window: {above} under its top edge");
}
