//! The look of parking a pane (`design44_park_calm`, his A788: «парк не красиво сделан») in a window: the row of chips along the foot with none, one and eight
//! parked panes, a press on a chip, the slot that is there only while a pane is carried and lights under the pointer, the chips one lane over it, and the keys
//! and probe names that were. GPUI's test window, the real key map, real clicks, and a pane or a chip carried by a press, a drag and a let go. The same drop
//! in the real window, with its pictures, is `park_gui.sh`; the moves are arithmetic pinned in `park/foot.rs` and `park/pile.rs` (a scripted run has no motion).

use super::park::foot;
use super::park_window_tests::{asks, at_work, drawn, leaves, open, parked, press, run, settle};
use super::popover_kit::{click, spots};
use super::*;
use crate::design;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, BorderStyle, TestAppContext};

/// The area the panes lie in, as the window last laid it out.
fn area(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rect {
    cx.update(|cx| view.read(cx).surface.get().panes)
}

/// The boxes (left, top, width, height) of the names that start with `prefix` and are chips, in the order of their panes.
fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(PaneId, [f32; 4])> {
    let mut found: Vec<(PaneId, [f32; 4])> = spots(cx, handle, "park-card-")
        .into_iter()
        .filter_map(|(name, at)| Some((name.strip_prefix("park-card-")?.parse().ok()?, at)))
        .collect();
    found.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    found
}

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// What the window painted in the box `inside` (a probe's box, which is inside the hairline of a thing that has one): its fill, whether its edge is
/// dashed, its corner, the width of its edge in points, and the colour of its edge. A thing that has a fill and an edge is painted as two quads of one
/// box, the fill first and the edge after it (the edge's own quad has no fill), so the fill is read from the first and the edge from the last.
fn painted_in(cx: &mut TestAppContext, handle: AnyWindowHandle, inside: [f32; 4], hairline: f32) -> (Option<Hsla>, bool, f32, f32, Hsla) {
    let (scale, quads) = cx.update_window(handle, |_, window, _| (window.scale_factor(), window.painted_quads())).expect("the window is open");
    let outer = [inside[0] - hairline, inside[1] - hairline, inside[2] + 2.0 * hairline, inside[3] + 2.0 * hairline];
    let here: Vec<_> = quads
        .iter()
        .filter(|quad| {
            let (x, y) = (points(quad.bounds.origin.x, scale), points(quad.bounds.origin.y, scale));
            let (w, h) = (points(quad.bounds.size.width, scale), points(quad.bounds.size.height, scale));
            (x - outer[0]).abs() < 0.6 && (y - outer[1]).abs() < 0.6 && (w - outer[2]).abs() < 0.6 && (h - outer[3]).abs() < 0.6
        })
        .collect();
    let (first, last) = (here.first().unwrap_or_else(|| panic!("nothing was painted in {outer:?}")), here.last().expect("one at least"));
    (first.background.as_solid(), last.border_style == BorderStyle::Dashed, points(last.corner_radii.top_left, scale), points(last.border_widths.top, scale), last.border_color)
}

/// Whether two colours are the same to the eye (a thousandth of each part).
fn alike(a: Hsla, b: Hsla) -> bool {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    (a.r - b.r).abs() < 0.004 && (a.g - b.g).abs() < 0.004 && (a.b - b.b).abs() < 0.004
}

/// The pointer moves to this point of the window (what a hover is told by), and the frame is drawn twice: what the pointer changed is drawn by the second.
fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The wheel is turned, or a finger swiped, over this point of the window by `across` points sideways (a positive number takes what is under it to the
/// right), and the frame is drawn twice.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), across: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(across), gpui_kit::px(0.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        };
        window.dispatch_event(gpui_kit::PlatformInput::Scroll(event), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A window of 1000 by 700 (the size the pictures are drawn at: the panes' area is 984 wide) of one tab with `count` panes (the first has the keyboard) in a
/// row.
fn crowd(cx: &mut TestAppContext, count: PaneId) -> super::park_window_tests::Scene {
    let ids: Vec<PaneId> = (1..=count).collect();
    let scene = open(cx, &[ids.as_slice()]);
    cx.update_window(scene.1, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, scene.1);
    scene
}

/// Where the row of `count` parked panes stands in the window's panes' area: its box, which a probe of the row does not tell once the row is taken
/// along (the probe of a thing that scrolls is where its content is).
fn row_box(cx: &mut TestAppContext, view: &Entity<Workspace>, count: usize, below: foot::Below) -> Rect {
    let area = area(cx, view);
    foot::plan(area, count, below).expect("a row").band
}

#[gpui_kit::test]
fn no_pane_parked_is_no_row_one_is_one_chip_and_eight_are_eight_in_a_row_that_is_taken_along(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 9);
    assert!(drawn(cx, handle, "park-").is_empty(), "nothing is parked: no row, no box, no name");
    // One pane parked: one chip, a chip tall, as the row's box is wide, from the left inset, on the line of the foot.
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(2, window, cx)));
    let seen = spots(cx, handle, "park-");
    let names: Vec<&String> = seen.keys().collect();
    for name in ["park-pile", "park-card-2", "park-mark-2"] {
        assert!(seen.contains_key(name), "{name} is drawn: {names:?}");
    }
    assert!(!seen.contains_key("park-more") && !seen.contains_key("park-pocket"), "no count, no slot: {names:?}");
    let area = area(cx, &view);
    let (pile, chip) = (seen["park-pile"], seen["park-card-2"]);
    // A probe tells the box inside the hairline round a chip, a point on each side.
    assert!((chip[2] - (foot::CHIP_W - 2.0)).abs() < 0.5 && (chip[3] - (foot::H - 2.0)).abs() < 0.5, "a chip of the bar's height: {chip:?}");
    assert!((chip[0] - 1.0 - (area.x + 12.0)).abs() < 0.5, "from the left inset of the floats: {chip:?} in {area:?}");
    assert!((chip[1] + chip[3] + 1.0 - (area.bottom() - 12.0)).abs() < 0.5, "on the line the floats' strip stands on: {chip:?} in {area:?}");
    assert!((pile[2] - (foot::CHIP_W)).abs() < 0.5 && (pile[3] - (foot::H + foot::HEADROOM)).abs() < 0.5, "the row's box holds the chip and its room to rise: {pile:?}");
    // The mark of the agent is the chip's first thing: a tile of the chip's height less its hairline and a few points of air.
    let mark = seen["park-mark-2"];
    assert!((mark[2] - (foot::H - 8.0)).abs() < 0.5 && (mark[3] - (foot::H - 8.0)).abs() < 0.5, "the mark is a tile: {mark:?}");
    assert!((mark[0] - chip[0]).abs() < 4.5 && (mark[1] + mark[3] / 2.0 - (chip[1] + chip[3] / 2.0)).abs() < 0.5, "at the chip's left, in the middle of its height: {mark:?} in {chip:?}");
    // Eight parked: eight chips in one row that is longer than the foot (1226 points of chips for 960 of room): the box is as wide as the foot lets, and the row
    // has been taken along to the newest chip, so the oldest is out of sight at the left and the newest ends at the box's right edge.
    run(cx, handle, &view, |ws, window, cx| {
        for pane in 3..=8 {
            assert!(ws.park_pane(pane, window, cx));
        }
        assert!(ws.park_pane(9, window, cx));
    });
    let seen = spots(cx, handle, "park-");
    let row = chips(cx, handle);
    assert_eq!(row.iter().map(|(pane, _)| *pane).collect::<Vec<_>>(), vec![2, 3, 4, 5, 6, 7, 8, 9], "eight chips, the oldest first");
    assert!(!seen.contains_key("park-more"), "eight are all of them: no count");
    let band = row_box(cx, &view, 8, foot::Below::Nothing);
    let (first, last) = (row[0].1, row[7].1);
    assert!(row.windows(2).all(|pair| (pair[0].1[1] - pair[1].1[1]).abs() < 0.5), "one row: {row:?}");
    assert!((band.w - (area.w - 24.0)).abs() < 0.5 && (seen["park-pile"][2] - band.w).abs() < 0.5, "the box is as wide as the foot lets: {band:?} in {area:?}");
    assert!(first[0] < band.x - 1.0, "the oldest chip is out of sight at the left, as the row is taken along to the newest: {first:?} in {band:?}");
    assert!((last[0] + last[2] + 1.0 - (band.x + band.w)).abs() < 1.0, "the newest ends at the box's right edge: {last:?} in {band:?}");
    // The wheel takes it back along: over a chip as well as between two, the first chip is at the left again and the newest is past the right edge.
    let over_chip = (last[0] + last[2] / 2.0, last[1] + last[3] / 2.0);
    wheel(cx, handle, over_chip, 4000.0);
    let row = chips(cx, handle);
    let (first, last) = (row[0].1, row[7].1);
    assert!((first[0] - 1.0 - band.x).abs() < 1.0, "the wheel over a chip took the row along to its start: {first:?} in {band:?}");
    assert!(last[0] + last[2] > band.x + band.w, "and the newest is past the edge now: {last:?} in {band:?}");
}

#[gpui_kit::test]
fn a_press_on_a_chip_deals_the_pane_back_and_the_others_stay_in_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 4);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.park_pane(pane, window, cx));
        }
    });
    click(cx, handle, "park-", "park-card-3");
    assert_eq!(parked(cx, &view), vec![2, 4], "the pane of the chip that was pressed is dealt, and no other");
    assert!(leaves(cx, &view, 0).contains(&3));
    let row: Vec<PaneId> = chips(cx, handle).into_iter().map(|(pane, _)| pane).collect();
    assert_eq!(row, vec![2, 4], "the row closes up over the place it left");
}

#[gpui_kit::test]
fn the_keys_that_were_are_the_keys_that_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 3);
    run(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 1;
        ws.focus_current(window, cx);
    });
    press(cx, handle, "ctrl-shift-down");
    assert_eq!(parked(cx, &view), vec![1], "the key parks the pane that has the keyboard");
    assert_eq!(chips(cx, handle).len(), 1, "and its chip is in the row");
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_some(), "the other key fans the cards"));
    assert!(drawn(cx, handle, "park-pile").is_empty(), "the hand has the foot: the row gives way to it");
    assert!(drawn(cx, handle, "park-hand-card-").contains(&"park-hand-card-1".to_string()));
    press(cx, handle, "escape");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_none()));
    assert_eq!(chips(cx, handle).len(), 1, "the row is back when the cards are put away");
    press(cx, handle, "ctrl-shift-up");
    press(cx, handle, "enter");
    assert!(parked(cx, &view).is_empty(), "Return deals the picked card back, and with none parked the row is gone");
    assert!(drawn(cx, handle, "park-").is_empty());
}

#[gpui_kit::test]
fn a_chip_rises_two_points_under_the_pointer_and_falls_when_it_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 3);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(2, window, cx)));
    let rest = chips(cx, handle)[0].1;
    move_to(cx, handle, rest[0] + rest[2] / 2.0, rest[1] + rest[3] - 1.0);
    let lifted = chips(cx, handle)[0].1;
    assert!((rest[1] - lifted[1] - foot::RISE).abs() < 0.5, "it rose {} points: {rest:?} to {lifted:?}", rest[1] - lifted[1]);
    assert_eq!((rest[0], rest[2], rest[3]), (lifted[0], lifted[2], lifted[3]), "it rose and did no other thing");
    // The pointer is at the chip's lower edge, where the rise moved the chip's own box away from it: the chip is not let go.
    let held = chips(cx, handle)[0].1;
    assert_eq!(held, lifted, "it stays up for as long as the pointer is on the place it stands in");
    move_to(cx, handle, rest[0] + rest[2] / 2.0, 300.0);
    assert_eq!(chips(cx, handle)[0].1, rest, "it falls when the pointer leaves");
}

#[gpui_kit::test]
fn the_slot_is_there_only_while_a_pane_is_carried_and_lights_under_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 3);
    // The colours are read as the slot stands, not on its way in or on its way to the accent: with less motion asked for it is at once what it will be.
    let less = LessMotion::asked(cx);
    assert!(drawn(cx, handle, "park-").is_empty(), "no slot at rest");
    // A pane is taken by its head and carried a little way, as a hand does it: that is what the window is told.
    let start = middle(cx, handle, "pane-drag-", "pane-drag-2");
    pick_up(cx, handle, "pane-drag-", "pane-drag-2");
    assert_eq!(cx.update(|cx| view.read(cx).carrying), Some(2), "the pane is carried");
    // The slot comes in over a moment: the first frames of it are a clear one.
    settle(cx, handle);
    let seen = spots(cx, handle, "park-");
    let slot = *seen.get("park-pocket").unwrap_or_else(|| panic!("the slot is drawn while a pane is carried: {:?}", seen.keys().collect::<Vec<_>>()));
    let area = area(cx, &view);
    let want = foot::slot_in(area);
    // The box inside the hairline: a point in on each side.
    assert!((slot[0] - 1.0 - want.x).abs() < 0.5 && (slot[2] + 2.0 - want.w).abs() < 0.5, "as wide as the area less the inset: {slot:?} for {want:?}");
    assert!((slot[3] + 2.0 - foot::H).abs() < 0.5, "a chip tall: {slot:?}");
    assert!((slot[1] + slot[3] + 1.0 - want.bottom()).abs() < 0.5, "along the foot, on the line of the floats' strip: {slot:?}");
    let theme = cx.update(|cx| view.read(cx).theme);
    let rest = crate::workspace::float::frame::float_fill(&theme);
    let (fill, dashed, corner, edge, line) = painted_in(cx, handle, slot, 1.0);
    assert!(dashed && edge > 0.9 && edge < 1.1, "a hairline dashed edge");
    assert_eq!(corner, design::R_CONTROL, "the corner of a thing that is pressed on its own: a strip of 28 is a control's");
    assert!(alike(fill.expect("a solid fill"), rest), "at rest it is the quiet fill: {fill:?}");
    let outline = theme.outline_of(rest);
    assert!(alike(line, outline), "and its edge is the outline that the field and the cards have, which a dashed line can be seen in: {line:?} for {outline:?}");
    // The pointer comes over the slot: no box says where the pane would land (it lands on no pane), and the slot fills with the accent at 12 per cent.
    let over = (slot[0] + slot[2] / 2.0, slot[1] + slot[3] / 2.0);
    drag_to(cx, handle, over);
    settle(cx, handle);
    drag_to(cx, handle, over);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.park.pocket.is_some_and(|(over, _)| over), "the slot knows it is over");
        assert!(ws.drop_look.at.is_none(), "and no zone of a pane is");
    });
    let seen = spots(cx, handle, "park-");
    let (fill, dashed, _, _, line) = painted_in(cx, handle, seen["park-pocket"], 1.0);
    let lit = crate::theme::over(design::drop_wash(&theme, design::DROP_PLACE_WASH), rest);
    assert!(dashed, "it is still dashed");
    assert!(alike(fill.expect("a solid fill"), lit), "lit: the accent at 12 per cent over the quiet fill: {fill:?}");
    let ring = crate::theme::over(design::drop_wash(&theme, design::DROP_PLACE_RING), outline);
    assert!(alike(line, ring), "and its edge takes the accent: {line:?} for {ring:?}");
    assert!(!alike(line, outline), "which is not the edge it had");
    // A point a hand's width over it is the pull: still the slot's. A point far above is a pane's.
    let pull = (over.0, want.y - foot::PULL + 1.0);
    drag_to(cx, handle, pull);
    cx.update(|cx| assert!(view.read(cx).park.pocket.is_some_and(|(over, _)| over), "within the pull it is still lit"));
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(1)).expect("pane 1 is laid out");
    let pane = (f32::from(crate::scale::px(rect.x + rect.w * 0.5)), f32::from(crate::scale::px(rect.y + rect.h * 0.5)));
    drag_to(cx, handle, pane);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.park.pocket.is_some_and(|(over, _)| !over), "over a pane it goes out");
        assert!(ws.drop_look.at.is_some(), "and the pane's zone is the one that takes the drop");
    });
    settle(cx, handle);
    let seen = spots(cx, handle, "park-");
    let (fill, ..) = painted_in(cx, handle, seen["park-pocket"], 1.0);
    assert!(alike(fill.expect("a solid fill"), rest), "back to the quiet fill: {fill:?}");
    // Back to the pane's own place, where it was taken, and let go: it lands on no pane, the carry is over, and with it the slot.
    drag_to(cx, handle, start);
    let_go(cx, handle, start);
    less.given_back(cx);
    assert_eq!(cx.update(|cx| view.read(cx).carrying), None, "nothing is carried");
    assert!(parked(cx, &view).is_empty(), "and nothing was parked");
    assert!(drawn(cx, handle, "park-").is_empty(), "no slot when nothing is carried");
}

/// The system's word for less motion, which is the process's: given back by the test that asked, before it is over.
struct LessMotion;

impl LessMotion {
    fn asked(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        LessMotion
    }

    fn given_back(self, cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
    }
}

#[gpui_kit::test]
fn while_the_slot_is_there_the_chips_stand_one_lane_over_it_and_come_down_after(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 3);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(2, window, cx)));
    let rest = chips(cx, handle)[0].1;
    let start = middle(cx, handle, "pane-drag-", "pane-drag-3");
    pick_up(cx, handle, "pane-drag-", "pane-drag-3");
    assert_eq!(cx.update(|cx| view.read(cx).carrying), Some(3), "the pane is carried");
    // The row makes way for the slot over a moment (`POCKET`): it is where it stands after that.
    settle(cx, handle);
    let seen = spots(cx, handle, "park-");
    let (up, slot) = (chips_of(&seen)[0].1, seen["park-pocket"]);
    // The air between two chips is between the chip and the slot (each box is a point in from its hairline, so the two points are in the gap as well).
    assert!(((slot[1] - 1.0) - (up[1] + up[3] + 1.0) - foot::GAP).abs() < 0.5, "the chip {up:?} stands over the slot {slot:?} by the air of a lane");
    assert!((rest[1] - up[1] - (foot::H + foot::GAP)).abs() < 0.5, "a lane higher than it stood: {rest:?} to {up:?}");
    let_go(cx, handle, start);
    assert_eq!(cx.update(|cx| view.read(cx).carrying), None, "the carry is over");
    assert_eq!(chips(cx, handle)[0].1, rest, "and the chip is back on the foot");
}

/// `chips`, from boxes that were read already.
fn chips_of(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<(PaneId, [f32; 4])> {
    let mut found: Vec<(PaneId, [f32; 4])> =
        seen.iter().filter_map(|(name, at)| Some((name.strip_prefix("park-card-")?.parse().ok()?, *at))).collect();
    found.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    found
}

#[gpui_kit::test]
fn the_chips_stand_one_lane_over_the_strip_of_the_floats_that_are_put_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 5);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(3, window, cx));
        assert!(ws.minimize_float(3, window, cx));
        assert!(ws.park_pane(5, window, cx));
    });
    let seen = spots(cx, handle, "float-");
    let strip = seen["float-strip"];
    let chip = chips(cx, handle)[0].1;
    assert!(chip[1] + chip[3] + 1.0 <= strip[1] - foot::GAP + 0.5, "the chip {chip:?} stands over the strip {strip:?} and clear of it by the air of a lane");
    assert!((strip[1] - (chip[1] + chip[3] + 1.0) - foot::GAP).abs() < 0.5, "and no further than that");
}

#[gpui_kit::test]
fn more_than_the_row_draws_are_a_count_that_opens_the_hand(cx: &mut TestAppContext) {
    let count = foot::MOST_CHIPS as PaneId + 2;
    let (_guard, handle, view) = crowd(cx, count + 1);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in 2..=count + 1 {
            assert!(ws.park_pane(pane, window, cx));
        }
    });
    let seen = spots(cx, handle, "park-");
    assert_eq!(chips_of(&seen).len(), foot::MOST_CHIPS, "the newest are drawn");
    assert!(seen.contains_key("park-more") && !seen.contains_key("park-card-2"), "and the oldest are the count: {:?}", seen.keys().take(4).collect::<Vec<_>>());
    // The count is the first thing of the row, and the row was taken along to the newest chip: the wheel, over the room above the chips, takes it back to the count.
    let band = row_box(cx, &view, count as usize, foot::Below::Nothing);
    assert!(seen["park-more"][0] < band.x, "the count is out of sight at the left: {:?} in {band:?}", seen["park-more"]);
    wheel(cx, handle, (band.x + band.w / 2.0, band.y + 2.0), 30000.0);
    let more = spots(cx, handle, "park-")["park-more"];
    assert!(more[0] >= band.x - 0.5, "the count is in sight: {more:?} in {band:?}");
    click(cx, handle, "park-", "park-more");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_some(), "the count opens the hand, where all of them are"));
    assert_eq!(drawn(cx, handle, "park-hand-card-").len(), count as usize);
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_chip_says_how_the_pane_stands_by_a_dot_in_the_colour_of_that_state_and_a_quiet_pane_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 4);
    run(cx, handle, &view, |ws, window, cx| {
        ws.panes[&2].terminal.update(cx, |terminal, _| terminal.status = Some(at_work()));
        ws.panes[&3].terminal.update(cx, |terminal, _| terminal.status = Some(asks()));
        for pane in [2, 3, 4] {
            assert!(ws.park_pane(pane, window, cx));
        }
    });
    let seen = spots(cx, handle, "park-dot-");
    let theme = cx.update(|cx| view.read(cx).theme);
    assert!(!seen.contains_key("park-dot-4"), "a pane that nothing is asked of and that is not at work has no dot: {:?}", seen.keys().collect::<Vec<_>>());
    for (pane, status) in [(2, mark::Status::Working), (3, mark::Status::Needs)] {
        let dot = *seen.get(&format!("park-dot-{pane}")).unwrap_or_else(|| panic!("the dot of {pane} is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
        assert!((dot[2] - 6.0).abs() < 0.5 && (dot[3] - 6.0).abs() < 0.5, "a small round dot: {dot:?}");
        let (fill, ..) = painted_in(cx, handle, dot, 0.0);
        assert!(alike(fill.expect("a solid dot"), status.colour(theme)), "{pane}: the dot is the DOT token of {status:?}: {fill:?}");
    }
    assert!(spots(cx, handle, "park-mark-").contains_key("park-mark-2"), "and every chip has its mark");
}

/// A press on a place, as the mouse makes it.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(event), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place with the button down, and a frame is drawn there.
fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let event = gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The button is let go at the place, and what the drop did is waited for.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(event), cx);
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

/// The control `name` is taken and carried a little way: the carry has begun.
fn pick_up(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
    let start = middle(cx, handle, prefix, name);
    press_at(cx, handle, start);
    drag_to(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    drag_to(cx, handle, (start.0 + 9.0, start.1 + 9.0));
}

#[gpui_kit::test]
fn a_pane_carried_by_its_head_has_a_ghost_and_a_slot_that_lights_and_a_drop_on_it_parks_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 2);
    pick_up(cx, handle, "pane-drag-", "pane-drag-2");
    assert_eq!(cx.update(|cx| view.read(cx).carrying), Some(2), "the pane is carried");
    let seen = spots(cx, handle, "park-");
    let ghost = *seen.get("park-ghost").unwrap_or_else(|| panic!("a card follows the pointer: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!((ghost[3] - foot::H).abs() < 0.5, "the ghost is a chip tall: {ghost:?}");
    assert!(ghost[2] > foot::H, "and wider than it is tall: it has a name: {ghost:?}");
    assert!(seen.contains_key("park-pocket"), "the slot is there while the pane is carried");
    // The pointer goes onto the slot: it is lit, and the drop there parks the pane.
    let slot = foot::slot_in(area(cx, &view));
    let over = (slot.x + slot.w / 2.0, slot.y + slot.h / 2.0);
    drag_to(cx, handle, over);
    settle(cx, handle);
    drag_to(cx, handle, over);
    cx.update(|cx| assert!(view.read(cx).park.pocket.is_some_and(|(over, _)| over), "the pointer is over the slot"));
    let seen = spots(cx, handle, "park-");
    let theme = cx.update(|cx| view.read(cx).theme);
    let rest = crate::workspace::float::frame::float_fill(&theme);
    let (fill, ..) = painted_in(cx, handle, seen["park-pocket"], 1.0);
    assert!(!alike(fill.expect("a solid fill"), rest), "and it is lit: {fill:?}");
    let_go(cx, handle, over);
    assert_eq!(parked(cx, &view), vec![2], "the drop on the slot parked the pane");
    assert_eq!(leaves(cx, &view, 0), vec![1]);
    assert_eq!(cx.update(|cx| view.read(cx).carrying), None);
    let after = drawn(cx, handle, "park-");
    assert!(after.contains(&"park-card-2".to_string()) && !after.contains(&"park-pocket".to_string()), "its chip stands in the row and the slot is gone: {after:?}");
    assert!(!after.contains(&"park-ghost".to_string()), "and so is the ghost");
}

#[gpui_kit::test]
fn a_chip_carried_by_a_press_and_a_drag_has_a_ghost_and_no_slot_and_a_drop_on_a_pane_deals_it_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = crowd(cx, 2);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(2, window, cx)));
    pick_up(cx, handle, "park-", "park-card-2");
    assert_eq!(cx.update(|cx| view.read(cx).carrying), Some(2), "the chip is carried");
    let seen = spots(cx, handle, "park-");
    assert!(seen.contains_key("park-ghost"), "the same card follows the pointer: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("park-pocket"), "a pane that is parked has no slot to be dropped in");
    // A pointer over the place where the slot would stand lights nothing.
    let want = foot::slot_in(area(cx, &view));
    let there = (want.x + want.w / 2.0, want.y + 4.0);
    drag_to(cx, handle, there);
    settle(cx, handle);
    drag_to(cx, handle, there);
    cx.update(|cx| assert!(!view.read(cx).park.pocket.is_some_and(|(over, _)| over), "nothing is lit over the place of a slot that is not there"));
    // The left of the pane that is left: the pane is dealt there, left of it, and nothing is parked.
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(1)).expect("pane 1 is laid out");
    let left = (f32::from(crate::scale::px(rect.x + rect.w * 0.1)), f32::from(crate::scale::px(rect.y + rect.h * 0.5)));
    drag_to(cx, handle, left);
    settle(cx, handle);
    drag_to(cx, handle, left);
    let_go(cx, handle, left);
    assert_eq!(leaves(cx, &view, 0), vec![2, 1], "the pane was dealt to the left of the other");
    assert!(parked(cx, &view).is_empty());
    assert!(drawn(cx, handle, "park-").is_empty(), "no row, no slot, no ghost");
}
