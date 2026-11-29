//! What the box over the panes says while a pane is carried (`drop_preview.rs`, `t2`): which zone the pointer is in, where the carried pane
//! would land, how the box glides and fades, how the carried pane dims. The geometry is pure; the clock is told to `Look` and never read.

use super::drop_preview::{Look, Zone, area_of, half_box, landing, swap_box, zone_in, zone_in_with};
use super::float::Corner;
use super::glide::{DROP_BOX, DROP_IN, LIFT_DIM, LIFT_OPACITY};
use crate::design;
use crate::layout::{self, Axis, Node, PaneId, Rect, Side};
use std::time::{Duration, Instant};

const AREA: Rect = Rect { x: 12.0, y: 44.0, w: 1000.0, h: 600.0 };
const GAP: f32 = 8.0;

fn row(first: PaneId, second: PaneId) -> Node {
    Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(first)), second: Box::new(Node::Leaf(second)) }
}

#[test]
fn the_four_bands_and_the_middle_cover_a_pane_and_nothing_outside_it() {
    let (w, h) = (400.0, 200.0);
    assert_eq!(zone_in(w, h, 10.0, 100.0), Some(Zone::Beside(Side::Left)));
    assert_eq!(zone_in(w, h, 390.0, 100.0), Some(Zone::Beside(Side::Right)));
    assert_eq!(zone_in(w, h, 200.0, 10.0), Some(Zone::Beside(Side::Up)));
    assert_eq!(zone_in(w, h, 200.0, 190.0), Some(Zone::Beside(Side::Down)));
    assert_eq!(zone_in(w, h, 200.0, 100.0), Some(Zone::Swap));
    // Since build81 the four corners of a pane lie in front of the bands and pop the carried pane out (`float::model::corner_zones`); a
    // carried pane that may not pop out (a card of the pile) is told the bands as before: a corner belongs to the strip that takes the whole
    // height, as the bands do.
    assert_eq!(zone_in(w, h, 5.0, 5.0), Some(Zone::Float(Corner::TopLeft)));
    assert_eq!(zone_in(w, h, 395.0, 195.0), Some(Zone::Float(Corner::BottomRight)));
    assert_eq!(zone_in_with(false, w, h, 5.0, 5.0), Some(Zone::Beside(Side::Left)));
    assert_eq!(zone_in_with(false, w, h, 395.0, 195.0), Some(Zone::Beside(Side::Right)));
    // Outside the pane there is no zone.
    for (x, y) in [(-1.0, 100.0), (401.0, 100.0), (200.0, -1.0), (200.0, 201.0)] {
        assert_eq!(zone_in(w, h, x, y), None, "({x}, {y})");
    }
}

#[test]
fn the_middle_is_the_swap_and_is_what_the_bands_leave() {
    // The bands take 30 per cent of the width at each side and of the height at the top and the bottom: what is left is the middle 40 by 40.
    let (w, h) = (500.0_f32, 300.0_f32);
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for step_x in 0..=50 {
        for step_y in 0..=30 {
            let (x, y) = (step_x as f32 * 10.0, step_y as f32 * 10.0);
            // A point on a line between two zones is either, and is not asked.
            if [0.3 * w, 0.7 * w].iter().any(|line| near(*line, x)) || [0.3 * h, 0.7 * h].iter().any(|line| near(*line, y)) {
                continue;
            }
            let inside = x > 0.3 * w && x < 0.7 * w && y > 0.3 * h && y < 0.7 * h;
            assert_eq!(zone_in(w, h, x, y) == Some(Zone::Swap), inside, "({x}, {y})");
        }
    }
}

#[test]
fn every_zone_has_its_own_word_and_its_own_name_for_a_script() {
    let zones = [
        Zone::Beside(Side::Left),
        Zone::Beside(Side::Right),
        Zone::Beside(Side::Up),
        Zone::Beside(Side::Down),
        Zone::Swap,
        Zone::Float(Corner::TopLeft),
        Zone::Float(Corner::TopRight),
        Zone::Float(Corner::BottomLeft),
        Zone::Float(Corner::BottomRight),
    ];
    let words: Vec<&str> = zones.iter().map(|zone| zone.word()).collect();
    assert_eq!(words, ["Left", "Right", "Top", "Bottom", "Swap", "Pop out", "Pop out", "Pop out", "Pop out"]);
    let slugs: Vec<&str> = zones.iter().map(|zone| zone.slug()).collect();
    assert_eq!(slugs, ["left", "right", "top", "bottom", "swap", "float-top-left", "float-top-right", "float-bottom-left", "float-bottom-right"]);
    // The names that the bands that take the drop have (`move_pane::side_word`) are the same.
    for zone in &zones[..4] {
        let Zone::Beside(side) = zone else { unreachable!() };
        assert_eq!(zone.slug(), super::move_pane::side_word(*side));
    }
}

#[test]
fn the_four_corners_pop_a_pane_out_and_what_they_leave_is_the_bands_and_the_swap_as_before() {
    let (w, h) = (500.0_f32, 300.0_f32);
    // Each corner of the pane is its own zone, named by the corner it lies in.
    for (x, y, corner) in [
        (4.0, 4.0, Corner::TopLeft),
        (w - 4.0, 4.0, Corner::TopRight),
        (4.0, h - 4.0, Corner::BottomLeft),
        (w - 4.0, h - 4.0, Corner::BottomRight),
    ] {
        assert_eq!(zone_in(w, h, x, y), Some(Zone::Float(corner)), "({x}, {y})");
    }
    // Over the whole pane the answer with the corners differs from the one without only where a corner is: every other point is the same.
    for step_x in 0..=50 {
        for step_y in 0..=30 {
            let (x, y) = (step_x as f32 * 10.0, step_y as f32 * 10.0);
            let (with, without) = (zone_in(w, h, x, y), zone_in_with(false, w, h, x, y));
            if !matches!(with, Some(Zone::Float(_))) {
                assert_eq!(with, without, "({x}, {y})");
            }
            assert!(!matches!(without, Some(Zone::Float(_))), "({x}, {y}) without the corners");
        }
    }
}

#[test]
fn the_room_of_the_panes_is_what_the_tree_was_laid_out_in() {
    let layout = row(1, 2).layout(AREA, GAP);
    assert_eq!(area_of(&layout), Some(AREA));
    assert_eq!(area_of(&layout::Layout::default()), None);
}

#[test]
fn the_box_is_where_the_carried_pane_would_be_after_the_drop() {
    // Two panes side by side: the second is carried onto the left of the first. The drop is `rearrange`, and it puts the carried pane at the
    // left with half of the whole room, which is what the box says (less its inset), not a half of the first pane's own half.
    let root = row(1, 2);
    let lands = landing(&root, AREA, 2, 1, Side::Left).expect("the carried pane has a place");
    let after = layout::rearrange(&root, 2, 1, Side::Left).unwrap().layout(AREA, GAP);
    assert_eq!(Some(lands), after.rect_of(2));
    assert_eq!(lands.x, AREA.x);
    assert!((lands.w - (AREA.w - GAP) / 2.0).abs() <= 1.0, "half of the room: {lands:?}");
    let (shown, radius) = half_box(lands);
    assert_eq!((shown.x, shown.y, shown.w, shown.h, radius), (lands.x + 6.0, lands.y + 6.0, lands.w - 12.0, lands.h - 12.0, design::Form::Control.corner().points()));
}

#[test]
fn the_box_of_each_side_agrees_with_the_drop_in_a_tree_of_three() {
    let root = Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(1)), second: Box::new(row(2, 3)) };
    for side in [Side::Left, Side::Right, Side::Up, Side::Down] {
        let lands = landing(&root, AREA, 3, 1, side).expect("a place");
        let after = layout::rearrange(&root, 3, 1, side).unwrap().layout(AREA, GAP);
        assert_eq!(Some(lands), after.rect_of(3), "{side:?}");
    }
}

#[test]
fn a_pane_that_comes_from_another_tab_lands_by_the_same_rule() {
    let root = row(1, 2);
    // Pane 9 is in no pane of this tab: it is inserted beside the target with half of the target's room.
    let lands = landing(&root, AREA, 9, 2, Side::Down).expect("a place");
    let after = root.clone().insert_leaf(2, 9, Side::Down, 0.5).layout(AREA, GAP);
    assert_eq!(Some(lands), after.rect_of(9));
    // Nothing to land beside: no box.
    assert_eq!(landing(&root, AREA, 9, 7, Side::Down), None);
    // A pane is not dropped beside itself.
    assert_eq!(landing(&root, AREA, 2, 2, Side::Left), None);
}

#[test]
fn the_box_of_a_swap_is_the_other_pane_less_eighteen_per_cent_on_every_side() {
    let pane = Rect::new(100.0, 50.0, 400.0, 200.0);
    let (shown, radius) = swap_box(pane);
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(near(shown.x, 172.0) && near(shown.y, 86.0) && near(shown.w, 256.0) && near(shown.h, 128.0), "{shown:?}");
    assert_eq!(radius, design::Form::Panel.corner().points());
    assert!(near(shown.x - pane.x, pane.right() - shown.right()), "the same room at the left and at the right");
    assert!(near(shown.y - pane.y, pane.bottom() - shown.bottom()), "the same room above and below");
}

fn at(now: Instant, millis: u64) -> Instant {
    now + Duration::from_millis(millis)
}

fn zone(left: bool) -> Option<(PaneId, Zone)> {
    Some((1, Zone::Beside(if left { Side::Left } else { Side::Right })))
}

#[test]
fn the_box_comes_in_with_a_fade_then_glides_from_zone_to_zone() {
    let now = Instant::now();
    let mut look = Look::default();
    look.lift(2, now);
    let (left, right) = ((Rect::new(10.0, 10.0, 100.0, 100.0), 12.0), (Rect::new(210.0, 10.0, 100.0, 100.0), 12.0));
    // Over nothing there is no box.
    assert!(!look.over(None, None, now, true));
    assert_eq!(look.drawn(now, true), None);
    // The pointer comes onto the left zone: the box is there at once, as clear as nothing, and fades in over `DROP_IN`.
    assert!(look.over(zone(true), Some(left), now, true));
    assert_eq!(look.drawn(now, true), Some(left));
    assert_eq!(look.clear(now, true), 0.0);
    assert_eq!(look.clear(at(now, 220), true), 1.0);
    let half = look.clear(at(now, 110), true);
    assert!(half > 0.0 && half < 1.0, "{half}");
    // The pointer goes on to the right zone a moment after: the box sets out from where it is, whole, and glides.
    let later = at(now, 300);
    assert!(look.over(zone(false), Some(right), later, true));
    assert_eq!(look.drawn(later, true), Some(left), "it sets out from where it was");
    assert_eq!(look.clear(later, true), 1.0, "a box that moves is not faded in again");
    let middle = look.drawn(at(later, 70), true).unwrap().0;
    assert!(middle.x > left.0.x && middle.x < right.0.x, "{middle:?}");
    assert_eq!(look.drawn(at(later, 140), true), Some(right));
    assert_eq!(look.drawn(at(later, 1000), true), Some(right));
    assert_eq!(look.changes, 2);
}

#[test]
fn a_zone_left_half_way_glides_on_from_where_the_box_is() {
    let now = Instant::now();
    let mut look = Look::default();
    look.lift(2, now);
    let (a, b, c) = (Rect::new(0.0, 0.0, 100.0, 100.0), Rect::new(200.0, 0.0, 100.0, 100.0), Rect::new(0.0, 200.0, 100.0, 100.0));
    look.over(zone(true), Some((a, 12.0)), now, true);
    look.over(zone(false), Some((b, 12.0)), at(now, 1000), true);
    let seen = look.drawn(at(now, 1070), true).unwrap().0;
    assert!(seen.x > 0.0 && seen.x < 200.0);
    // Now it is sent to a third place: it sets out from the middle of the way, not from where the second zone began.
    look.over(Some((1, Zone::Swap)), Some((c, 16.0)), at(now, 1070), true);
    assert_eq!(look.drawn(at(now, 1070), true).unwrap().0, seen);
}

#[test]
fn where_motion_is_not_wanted_the_box_is_where_it_is_going_at_once() {
    let now = Instant::now();
    let mut look = Look::default();
    look.lift(2, now);
    let (a, b) = (Rect::new(0.0, 0.0, 100.0, 100.0), Rect::new(200.0, 0.0, 100.0, 100.0));
    look.over(zone(true), Some((a, 12.0)), now, false);
    assert_eq!(look.clear(now, false), 1.0);
    look.over(zone(false), Some((b, 12.0)), now, false);
    assert_eq!(look.drawn(now, false), Some((b, 12.0)));
    assert_eq!(look.body_of(2, now, false), LIFT_OPACITY);
}

#[test]
fn a_box_that_leaves_every_pane_is_gone_and_comes_in_again_when_it_returns() {
    let now = Instant::now();
    let mut look = Look::default();
    look.lift(2, now);
    let a = (Rect::new(0.0, 0.0, 100.0, 100.0), 12.0);
    look.over(zone(true), Some(a), now, true);
    assert!(look.over(None, None, at(now, 500), true));
    assert_eq!(look.drawn(at(now, 500), true), None);
    look.over(zone(true), Some(a), at(now, 900), true);
    assert_eq!(look.clear(at(now, 900), true), 0.0, "it fades in again from nothing");
}

#[test]
fn a_pane_under_the_pointer_that_is_resized_moves_the_box_without_a_glide() {
    let now = Instant::now();
    let mut look = Look::default();
    look.lift(2, now);
    let (a, b) = ((Rect::new(0.0, 0.0, 100.0, 100.0), 12.0), (Rect::new(0.0, 0.0, 120.0, 100.0), 12.0));
    look.over(zone(true), Some(a), now, true);
    assert!(look.over(zone(true), Some(b), at(now, 1000), true), "the same zone, a new box: a change");
    assert_eq!(look.drawn(at(now, 1000), true), Some(b));
    assert!(!look.over(zone(true), Some(b), at(now, 1001), true), "the same zone and box: nothing");
}

#[test]
fn the_pane_that_is_carried_dims_to_half_and_comes_back_to_full_when_it_is_put_down() {
    let now = Instant::now();
    let mut look = Look::default();
    assert_eq!(look.body_of(2, now, true), 1.0);
    look.lift(2, now);
    assert_eq!(look.body_of(2, now, true), 1.0, "it has not begun to dim");
    let midway = look.body_of(2, at(now, 100), true);
    assert!(midway < 1.0 && midway > LIFT_OPACITY, "{midway}");
    assert_eq!(look.body_of(2, at(now, 200), true), LIFT_OPACITY);
    assert_eq!(look.body_of(2, at(now, 5000), true), LIFT_OPACITY);
    // The others are not touched.
    assert_eq!(look.body_of(3, at(now, 5000), true), 1.0);
    // Put down (a drop or Escape), it comes back over the same time.
    let put = at(now, 5000);
    assert!(look.put_down(put));
    assert_eq!(look.body_of(2, put, true), LIFT_OPACITY);
    assert_eq!(look.body_of(2, at(put, 200), true), 1.0);
    // And a second `put_down` has nothing to do.
    assert!(!look.put_down(at(put, 10)));
}

#[test]
fn a_frame_is_asked_for_only_while_something_is_on_its_way() {
    let now = Instant::now();
    let mut look = Look::default();
    assert!(!look.moving(now));
    look.lift(2, now);
    assert!(look.moving(now), "the dimming");
    assert!(!look.moving(at(now, LIFT_DIM.time.as_millis() as u64 + 1)));
    look.over(zone(true), Some((Rect::new(0.0, 0.0, 10.0, 10.0), 12.0)), at(now, 1000), true);
    assert!(look.moving(at(now, 1100)), "the box fades in");
    assert!(!look.moving(at(now, 1000 + DROP_IN.time.as_millis() as u64 + DROP_BOX.time.as_millis() as u64)));
    assert!(look.put_down(at(now, 3000)));
    assert!(look.moving(at(now, 3000)), "the body comes back");
    assert!(!look.moving(at(now, 3300)));
}
