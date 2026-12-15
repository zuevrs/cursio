//! The ring of a pane whose agent ended out of sight, as arithmetic (`pane_ring.rs`, item m2 of `build74_pane_motion`): which marks have a ring, the
//! line that is drawn (a rounded rectangle, and the part of it that is drawn at a moment), and what the memory of the rings does with a frame at
//! each moment of a draw and a fade, on `Instant` sums with no window.

use super::pane_ring::{DRAW, FADE, INSET, RingMemory, Shape, WIDTH, line, ring_status, trace, trace_round};
use super::*;
use crate::config::{Density, UiScale};
use crate::design::continuous::{REACH, Radii};
use crate::mark::Status;
use crate::rail::Look;
use crate::theme::{Theme, schemes};
use crate::testkit::small::after;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn length(points: &[(f32, f32)]) -> f32 {
    points.windows(2).map(|pair| ((pair[1].0 - pair[0].0).powi(2) + (pair[1].1 - pair[0].1).powi(2)).sqrt()).sum()
}

/// A pane that was looked at is one with no flag, and the mark of one that was not.
#[test]
fn a_pane_whose_agent_asked_failed_or_finished_without_being_looked_at_has_a_ring_in_the_mark_of_its_dot() {
    assert_eq!(ring_status(Look::Waiting, true, false), Some(Status::Needs));
    assert_eq!(ring_status(Look::Error, true, false), Some(Status::Failed));
    assert_eq!(ring_status(Look::Done, true, false), Some(Status::Unseen));
}

/// A limit is a failure that ends by itself (`build186` t1, his answer to the grill's Q2): its ring is the amber of waiting and not the red of what is
/// broken, and it is a ring only while it has not been looked at, as the others are.
#[test]
fn a_pane_that_stopped_at_a_limit_has_the_amber_ring_and_not_the_red_one() {
    assert_eq!(ring_status(Look::Error, true, true), Some(Status::Limit));
    assert_eq!(ring_status(Look::Error, false, true), None, "a limit that was looked at has no ring");
    // A limit is said only of a failure: an agent that works or is done is what it was.
    assert_eq!(ring_status(Look::Done, true, true), Some(Status::Unseen));
    assert_eq!(ring_status(Look::Waiting, true, true), Some(Status::Needs));
    for scheme in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::from_scheme(schemes::default_for(scheme));
        assert_eq!(Status::Limit.colour(theme), theme.waiting, "the dot and the ring of a limit are the amber of waiting");
        assert_ne!(Status::Limit.colour(theme), theme.danger);
        assert_eq!(Status::Limit.word_colour(theme), theme.warn, "its words are read as the words of waiting are");
    }
}

#[test]
fn what_is_at_work_or_has_said_nothing_or_was_looked_at_has_none() {
    assert_eq!(ring_status(Look::Working, true, false), None, "an agent at work has ended nothing");
    assert_eq!(ring_status(Look::Idle, true, false), None, "one that has said nothing has ended nothing");
    for look in [Look::Waiting, Look::Error, Look::Done, Look::Working, Look::Idle] {
        assert_eq!(ring_status(look, false, false), None, "{look:?} that was looked at has no ring");
    }
}

/// The colours are the ones of the dot, which the lint of the look keeps as colours of shapes (never of a word).
#[test]
fn the_colours_of_the_ring_are_the_dots_done_waiting_and_danger() {
    for scheme in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::from_scheme(schemes::default_for(scheme));
        assert_eq!(Status::Needs.colour(theme), theme.waiting);
        assert_eq!(Status::Failed.colour(theme), theme.failed_mark());
        assert_eq!(Status::Unseen.colour(theme), theme.done);
    }
}

#[test]
fn nothing_drawn_is_no_line_and_all_of_it_is_the_whole_closed_ring_that_starts_after_the_top_left_corner() {
    for none in [0.0, -1.0, f32::NAN, f32::NEG_INFINITY] {
        assert!(trace(100.0, 60.0, 9.0, none).is_empty(), "{none} of the way is no line");
    }
    let whole = trace(100.0, 60.0, 9.0, 1.0);
    assert_eq!(whole.first(), whole.last(), "the ring ends where it began");
    let (x, y) = whole[0];
    assert!(near(x, REACH * 9.0) && near(y, 0.0), "it begins where the top edge begins, after the corner, which is a reach of its radius from the pane's edge: {:?}", whole[0]);
    assert_eq!(trace(100.0, 60.0, 9.0, 7.0), whole, "more than all of it is all of it");
    assert_eq!(trace(100.0, 60.0, 9.0, f32::INFINITY), whole);
    for (x, y) in &whole {
        assert!((-1e-3..=100.001).contains(x) && (-1e-3..=60.001).contains(y), "every point is inside the pane: {x} {y}");
    }
    // A rectangle 100 by 60 with continuous corners of 9 (they take a reach of 13.8 of each side at both ends, and a corner of radius one is 2.556 long: the quarter turn and
    // the extra turn of its two spirals): four straight sides and four bends, a little short of them for the chords. It was a circle's 304 with the circular corners.
    let reach = REACH * 9.0;
    let perimeter = 2.0 * (100.0 - 2.0 * reach) + 2.0 * (60.0 - 2.0 * reach) + 4.0 * 2.556 * 9.0;
    let line = length(&whole);
    assert!(line < perimeter && line > perimeter * 0.995, "the line is the rectangle's own length: {line} of {perimeter}");
}

#[test]
fn a_part_of_the_ring_is_that_part_of_its_length_and_goes_clockwise_from_the_start() {
    let whole = length(&trace(100.0, 60.0, 9.0, 1.0));
    for part in [0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99] {
        let drawn = trace(100.0, 60.0, 9.0, part);
        assert!((length(&drawn) - whole * part).abs() < 0.01, "{part} of the way is {part} of the length: {} of {whole}", length(&drawn));
        assert_eq!(drawn[0], trace(100.0, 60.0, 9.0, 1.0)[0], "and begins in the same place");
    }
    // Of the 302 points of its length: 72 along the top (to 0.24 of it), a corner, 32 down the right side (0.32 to 0.42), a corner, 72 along the foot
    // (0.5 to 0.74), a corner, 32 up the left side (0.82 to 0.92) and the last corner.
    let on_the_top = trace(100.0, 60.0, 9.0, 0.1).last().copied().expect("a line");
    assert!(near(on_the_top.1, 0.0) && on_the_top.0 > 30.0 && on_the_top.0 < 50.0, "the first of the way goes right along the top edge: {on_the_top:?}");
    let on_the_right = trace(100.0, 60.0, 9.0, 0.38).last().copied().expect("a line");
    assert!(on_the_right.0 > 99.99 && on_the_right.1 > 20.0 && on_the_right.1 < 40.0, "then it is down the right side: {on_the_right:?}");
    let underneath = trace(100.0, 60.0, 9.0, 0.62).last().copied().expect("a line");
    assert!(near(underneath.1, 60.0) && underneath.0 > 40.0 && underneath.0 < 70.0, "then along the foot, going left: {underneath:?}");
    let up_the_left = trace(100.0, 60.0, 9.0, 0.88).last().copied().expect("a line");
    assert!(up_the_left.0 < 0.01 && up_the_left.1 > 20.0 && up_the_left.1 < 40.0, "and up the left side: {up_the_left:?}");
}

#[test]
fn a_size_that_is_not_room_for_a_line_or_a_radius_that_does_not_fit_gives_no_panic_and_no_wild_point() {
    for (w, h) in [(0.0, 0.0), (0.5, 40.0), (40.0, 0.5), (-5.0, 10.0), (f32::NAN, 10.0), (10.0, f32::INFINITY), (f32::NEG_INFINITY, f32::NAN)] {
        assert!(trace(w, h, 9.0, 0.5).is_empty(), "{w} by {h} has no ring");
        assert!(trace(w, h, 9.0, 1.0).is_empty(), "{w} by {h} has no ring");
    }
    for r in [0.0, -4.0, 1000.0, f32::NAN, f32::INFINITY] {
        let drawn = trace(40.0, 30.0, r, 0.6);
        if r.is_finite() {
            assert!(drawn.len() >= 2, "a radius of {r} still has a line");
        }
        for (x, y) in &drawn {
            assert!(x.is_finite() && y.is_finite() && *x >= -1e-3 && *x <= 40.001 && *y >= -1e-3 && *y <= 30.001, "{r}: {x} {y}");
        }
    }
    let tiny = trace(1.0, 1.0, 9.0, 1.0);
    assert!(tiny.iter().all(|(x, y)| x.is_finite() && y.is_finite()), "the smallest pane that can have one: {tiny:?}");
    let huge = trace(1.0e7, 1.0e7, 9.0, 0.5);
    assert!(huge.len() >= 2 && huge.iter().all(|(x, y)| x.is_finite() && y.is_finite()), "a pane of a size no screen has");
}

/// The interface size that a test draws at, put back to the whole one when the test is over: the size is kept for the thread, and a test's thread is its own.
struct Interface;

impl Interface {
    fn at(percent: u32) -> Self {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        Interface
    }
}

impl Drop for Interface {
    fn drop(&mut self) {
        crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    }
}

/// The corners of a ring as `Workspace::ring_radii` has them for a card: the card's, each less the line's inset. They are in design points, as every length of the chrome is.
fn ring_corners() -> Radii {
    Radii::all(crate::design::Form::Card.corner().points()).less(INSET)
}

/// Panes of a window, each as `(x, y, width, height)` in design points: one that is half a window, a tall column, and one that is all of a wide window.
const PANES: [(f32, f32, f32, f32); 3] = [(0.0, 0.0, 640.0, 400.0), (211.5, 38.0, 412.0, 622.5), (0.0, 38.0, 1180.0, 700.0)];

/// The box that the canvas of a pane's ring is given at the interface size now, in real points: the div that holds the canvas is made real by `scale::px` (`render_rings`).
fn canvas_of((x, y, width, height): (f32, f32, f32, f32)) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let real = |design: f32| gpui_kit::px(crate::scale::lens(design));
    gpui_kit::Bounds::new(gpui_kit::point(real(x), real(y)), gpui_kit::size(real(width), real(height)))
}

/// The left, top, right and bottom of a box, in real points.
fn sides(canvas: gpui_kit::Bounds<gpui_kit::Pixels>) -> (f32, f32, f32, f32) {
    let (left, top) = (f32::from(canvas.origin.x), f32::from(canvas.origin.y));
    (left, top, left + f32::from(canvas.size.width), top + f32::from(canvas.size.height))
}

/// How far a line reaches each way: its least x and y, and its most.
fn reach(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
    points.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(l, t, r, b), &(x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)))
}

/// The fault seen while filming: at 130 per cent the ring ran past the right side and the foot of its pane by a third of the pane. The canvas is given the pane's box in real points, and the outline that was
/// traced in them was made real a second time.
#[test]
fn a_ring_lies_inside_its_pane_at_every_interface_size_and_its_far_corner_is_by_the_far_edges() {
    for percent in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
        let _size = Interface::at(percent);
        for pane in PANES {
            let canvas = canvas_of(pane);
            let (left, top, right, bottom) = sides(canvas);
            for drawn in [0.05, 0.25, 0.5, 0.75, 0.99, 1.0] {
                let points = line(canvas, drawn, ring_corners());
                assert!(points.len() >= 2, "{percent}%: {pane:?} has a line when it is {drawn} round");
                for &(x, y) in &points {
                    assert!(
                        (left - 1e-3..=right + 1e-3).contains(&x) && (top - 1e-3..=bottom + 1e-3).contains(&y),
                        "{percent}%: ({x}, {y}) is outside the pane {left}..{right} by {top}..{bottom}, {drawn} round"
                    );
                }
            }
            let (_, _, far_x, far_y) = reach(&line(canvas, 1.0, ring_corners()));
            assert!(
                right - far_x <= INSET + WIDTH && bottom - far_y <= INSET + WIDTH,
                "{percent}%: the far corner ({far_x}, {far_y}) is far in from the pane's right {right} and foot {bottom}"
            );
        }
    }
}

/// The middle of the line lies `INSET` in from the pane's edge, and that is the same on all four sides: the left and the top were right at any size, and the right side and the foot are put as far in.
#[test]
fn a_ring_is_the_same_way_in_from_all_four_sides_of_its_pane_at_every_interface_size() {
    for percent in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
        let _size = Interface::at(percent);
        for pane in PANES {
            let canvas = canvas_of(pane);
            let (left, top, right, bottom) = sides(canvas);
            let (near_x, near_y, far_x, far_y) = reach(&line(canvas, 1.0, ring_corners()));
            for (side, way_in) in [("left", near_x - left), ("top", near_y - top), ("right", right - far_x), ("foot", bottom - far_y)] {
                assert!((way_in - INSET).abs() < 0.01, "{percent}%, {pane:?}: the {side} of the line is {way_in} in from the pane's edge, not {INSET}");
            }
        }
    }
}

/// A whole interface was never wrong, and a ring is drawn through the very points it was: the outline of the pane less the inset on each side, each point put that far in from the pane's corner.
#[test]
fn at_a_whole_interface_a_ring_is_drawn_through_the_points_it_always_was() {
    let _size = Interface::at(UiScale::WHOLE);
    for (x, y, width, height) in [PANES[0], PANES[1], (13.25, 40.5, 412.3, 622.7)] {
        let canvas = gpui_kit::Bounds::new(gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        for drawn in [0.1, 0.5, 0.9, 1.0] {
            let before: Vec<(f32, f32)> = trace_round(width - 2.0 * INSET, height - 2.0 * INSET, ring_corners(), drawn)
                .into_iter()
                .map(|(a, b)| (x + (INSET + a), y + (INSET + b)))
                .collect();
            assert!(before.len() >= 2);
            assert_eq!(line(canvas, drawn, ring_corners()), before, "the pane {width} by {height}, {drawn} round");
        }
    }
}

fn shape(shapes: &[Shape], pane: PaneId) -> Option<Shape> {
    shapes.iter().copied().find(|shape| shape.pane == pane)
}

const A: PaneId = 7;
const B: PaneId = 9;

/// One ring that is in view from the first frame: the moment it is wanted is `0`.
fn drawing(status: Status) -> (RingMemory, Instant) {
    let start = Instant::now();
    let mut memory = RingMemory::default();
    memory.look(&[(A, status)], &[A], start, true);
    (memory, start)
}

#[test]
fn a_ring_is_there_from_the_first_frame_and_draws_in_by_the_curve_and_then_stands_still() {
    let (mut memory, start) = drawing(Status::Unseen);
    let at = |memory: &RingMemory, millis: u64| shape(&memory.shapes(after(start, millis), true, &[A]), A);
    let first = at(&memory, 0).expect("the ring is there on the frame that wants it, with nothing drawn yet");
    assert_eq!((first.drawn, first.clear, first.status), (0.0, 1.0, Status::Unseen));
    for millis in [100, 200, 400, 600, 700] {
        memory.look(&[(A, Status::Unseen)], &[A], after(start, millis), true);
        let now = at(&memory, millis).expect("still drawing");
        let want = glide::along(DRAW, Duration::from_millis(millis));
        assert!(near(now.drawn, want), "{millis} ms: {} is where the curve is, {want}", now.drawn);
        assert!(now.drawn > 0.0 && now.drawn < 1.0 && now.clear == 1.0);
    }
    for millis in [800, 801, 2_000, 600_000] {
        memory.look(&[(A, Status::Unseen)], &[A], after(start, millis), true);
        let now = at(&memory, millis).expect("it stands");
        assert_eq!((now.drawn, now.clear), (1.0, 1.0), "{millis} ms: whole, and standing");
    }
}

#[test]
fn the_draw_goes_further_at_each_moment_and_is_most_of_the_way_round_long_before_it_ends() {
    let (mut memory, start) = drawing(Status::Needs);
    let mut last = 0.0;
    for millis in (0..=800).step_by(50) {
        memory.look(&[(A, Status::Needs)], &[A], after(start, millis), true);
        let drawn = shape(&memory.shapes(after(start, millis), true, &[A]), A).expect("a ring").drawn;
        assert!(drawn >= last, "{millis} ms: {drawn} is not behind {last}");
        last = drawn;
        if millis == 400 {
            assert!(drawn > 0.8, "the out curve is most of the way at the half: {drawn}");
        }
    }
    assert_eq!(last, 1.0);
}

#[test]
fn a_ring_that_came_while_its_pane_was_not_drawn_is_drawn_in_when_the_pane_is_first_seen() {
    let start = Instant::now();
    let mut memory = RingMemory::default();
    memory.look(&[(A, Status::Unseen)], &[], start, true);
    assert!(memory.shapes(start, true, &[]).is_empty(), "no pane is in view, no ring is drawn");
    assert_eq!(memory.kept(), 1, "and it is kept");
    let seen = after(start, 60_000);
    memory.look(&[(A, Status::Unseen)], &[A], seen, true);
    let ring = shape(&memory.shapes(seen, true, &[A]), A).expect("the ring is there");
    assert_eq!(ring.drawn, 0.0, "a minute later it begins to draw itself, as the pane comes to the front");
    memory.look(&[(A, Status::Unseen)], &[A], after(seen, 200), true);
    let ring = shape(&memory.shapes(after(seen, 200), true, &[A]), A).expect("the ring is there");
    assert!(near(ring.drawn, glide::along(DRAW, Duration::from_millis(200))));
}

#[test]
fn a_pane_that_goes_out_of_view_and_comes_back_has_its_ring_where_it_was() {
    let (mut memory, start) = drawing(Status::Unseen);
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 1_000), true);
    memory.look(&[(A, Status::Unseen)], &[], after(start, 5_000), true);
    assert!(memory.shapes(after(start, 5_000), true, &[]).is_empty());
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 9_000), true);
    let ring = shape(&memory.shapes(after(start, 9_000), true, &[A]), A).expect("a ring");
    assert_eq!((ring.drawn, ring.clear), (1.0, 1.0), "it is whole as it was: it does not draw itself again");
}

#[test]
fn a_ring_that_is_not_wanted_any_more_fades_over_the_fade_time_as_far_round_as_it_was_and_is_then_gone() {
    let (mut memory, start) = drawing(Status::Unseen);
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 2_000), true);
    let gone_at = after(start, 3_000);
    memory.look(&[], &[A], gone_at, true);
    let now = shape(&memory.shapes(gone_at, true, &[A]), A).expect("it is still there on the frame that took it away");
    assert_eq!((now.drawn, now.clear), (1.0, 1.0), "the fade begins from what was drawn");
    let half = Duration::from_secs_f32(FADE.as_secs_f32() / 2.0);
    memory.look(&[], &[A], gone_at + half, true);
    let mid = shape(&memory.shapes(gone_at + half, true, &[A]), A).expect("half way");
    assert!(near(mid.clear, 0.5) && mid.drawn == 1.0, "half clear, still whole: {mid:?}");
    memory.look(&[], &[A], gone_at + FADE, true);
    assert!(memory.shapes(gone_at + FADE, true, &[A]).is_empty(), "after the fade nothing is drawn");
    assert_eq!(memory.kept(), 0, "and nothing is kept");
}

#[test]
fn a_ring_that_is_taken_away_part_of_the_way_round_fades_where_it_had_got_to_and_does_not_go_on_drawing() {
    let (mut memory, start) = drawing(Status::Unseen);
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 300), true);
    let reached = shape(&memory.shapes(after(start, 300), true, &[A]), A).expect("a ring").drawn;
    assert!(reached > 0.0 && reached < 1.0);
    memory.look(&[], &[A], after(start, 300), true);
    for millis in [310, 330, 350] {
        memory.look(&[], &[A], after(start, millis), true);
        let now = shape(&memory.shapes(after(start, millis), true, &[A]), A).expect("fading");
        assert!(near(now.drawn, reached), "{millis} ms: it is {} round, as it was ({reached})", now.drawn);
        assert!(now.clear < 1.0 && now.clear > 0.0);
    }
}

#[test]
fn a_pane_that_is_looked_at_before_a_ring_was_drawn_at_all_has_no_ring_to_fade() {
    let (mut memory, start) = drawing(Status::Unseen);
    memory.look(&[], &[A], start, true);
    assert!(memory.shapes(start, true, &[A]).is_empty(), "the person came on the very frame that it came: nothing is drawn, not even a fade");
    memory.look(&[], &[A], after(start, 400), true);
    assert_eq!(memory.kept(), 0);
}

#[test]
fn a_pane_that_is_wanted_again_while_its_ring_fades_has_a_new_ring_that_draws_in_from_the_start() {
    let (mut memory, start) = drawing(Status::Unseen);
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 2_000), true);
    memory.look(&[], &[A], after(start, 3_000), true);
    memory.look(&[(A, Status::Needs)], &[A], after(start, 3_030), true);
    let now = shape(&memory.shapes(after(start, 3_030), true, &[A]), A).expect("a ring");
    assert_eq!((now.status, now.drawn, now.clear), (Status::Needs, 0.0, 1.0), "the new end draws itself in from the beginning");
    assert_eq!(memory.kept(), 1, "and the old one is not kept beside it");
}

#[test]
fn a_change_of_the_mark_changes_the_colour_and_does_not_draw_the_ring_again() {
    let (mut memory, start) = drawing(Status::Unseen);
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 2_000), true);
    memory.look(&[(A, Status::Failed)], &[A], after(start, 2_016), true);
    let now = shape(&memory.shapes(after(start, 2_016), true, &[A]), A).expect("a ring");
    assert_eq!((now.status, now.drawn, now.clear), (Status::Failed, 1.0, 1.0));
}

#[test]
fn each_pane_has_its_own_ring_and_its_own_moment() {
    let start = Instant::now();
    let mut memory = RingMemory::default();
    memory.look(&[(A, Status::Unseen)], &[A, B], start, true);
    memory.look(&[(A, Status::Unseen), (B, Status::Needs)], &[A, B], after(start, 400), true);
    let shapes = memory.shapes(after(start, 400), true, &[A, B]);
    let (a, b) = (shape(&shapes, A).expect("a"), shape(&shapes, B).expect("b"));
    assert!(a.drawn > b.drawn && b.drawn == 0.0, "the second began 400 ms after the first: {a:?} {b:?}");
    assert_eq!((a.status, b.status), (Status::Unseen, Status::Needs));
    memory.look(&[(B, Status::Needs)], &[A, B], after(start, 410), true);
    memory.look(&[(B, Status::Needs)], &[A, B], after(start, 440), true);
    let shapes = memory.shapes(after(start, 440), true, &[A, B]);
    assert!(shape(&shapes, A).is_some_and(|ring| ring.clear < 1.0) && shape(&shapes, B).is_some_and(|ring| ring.clear == 1.0), "one fades and the other stays");
}

#[test]
fn a_ring_of_a_pane_that_is_gone_is_not_kept_for_ever_in_view_or_not() {
    let start = Instant::now();
    let mut memory = RingMemory::default();
    memory.look(&[(A, Status::Unseen)], &[], start, true);
    memory.look(&[], &[], after(start, 10), true);
    memory.look(&[], &[], after(start, 10) + FADE, true);
    assert_eq!(memory.kept(), 0, "a ring that was never in view goes in the fade time too");
    memory.look(&[(B, Status::Needs)], &[B], after(start, 1_000), true);
    memory.look(&[], &[], after(start, 2_000), true);
    memory.look(&[], &[], after(start, 2_000) + FADE, true);
    assert_eq!(memory.kept(), 0, "and so does one whose pane was closed");
}

#[test]
fn where_motion_is_not_wanted_the_ring_is_whole_when_it_comes_and_gone_when_it_goes() {
    let start = Instant::now();
    let mut memory = RingMemory::default();
    memory.look(&[(A, Status::Unseen)], &[A], start, false);
    let now = shape(&memory.shapes(start, false, &[A]), A).expect("a ring on the first frame");
    assert_eq!((now.drawn, now.clear), (1.0, 1.0), "whole at once");
    memory.look(&[], &[A], after(start, 1), false);
    assert!(memory.shapes(after(start, 1), false, &[A]).is_empty(), "gone at once, with no fade");
    assert_eq!(memory.kept(), 0);
}

#[test]
fn the_ring_asks_for_a_frame_only_while_it_draws_in_or_fades_in_view_and_never_where_it_is_stepped_or_motion_is_off() {
    let (mut memory, start) = drawing(Status::Unseen);
    assert!(memory.animating(start, true, false, &[A]), "it draws on the first frame");
    memory.look(&[(A, Status::Unseen)], &[A], after(start, 799), true);
    assert!(memory.animating(after(start, 799), true, false, &[A]), "up to the last of the draw");
    assert!(!memory.animating(after(start, 800), true, false, &[A]), "and not after it: a ring that stands asks for nothing");
    assert!(!memory.animating(after(start, 60_000), true, false, &[A]));
    assert!(!memory.animating(start, true, true, &[A]), "a clock that the script moves draws the frames the script wants");
    assert!(!memory.animating(start, false, false, &[A]), "no motion, no frames");
    assert!(!memory.animating(start, true, false, &[]), "a ring that is not in view asks for nothing");
    memory.look(&[], &[A], after(start, 5_000), true);
    assert!(memory.animating(after(start, 5_000), true, false, &[A]), "it asks while it fades");
    memory.look(&[], &[A], after(start, 5_000) + FADE, true);
    assert!(!memory.animating(after(start, 5_000) + FADE, true, false, &[A]), "and not when it is gone");
}
