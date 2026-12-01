//! The lines of a layer, as the geometry leaves them (`scene_strokes.rs`): the part of a line that shows at one moment, where a dot stands, and what a line that is not a line becomes. Held to the edges the manifest
//! check cannot be trusted to have held: a count of nothing and a count that is huge, a number that is not a number, a path of one point, a window that is turned round or lies past both ends of its line.

use super::*;
use crate::plugin_proto::{MotionEase, MotionKey, StrokeLine};

const ACROSS: &[[f32; 2]] = &[[0.0, 0.0], [10.0, 0.0]];
/// An L: ten across, then ten down.
const ELL: &[[f32; 2]] = &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];

fn near(left: [f32; 2], right: [f32; 2]) -> bool {
    (left[0] - right[0]).abs() < 1e-4 && (left[1] - right[1]).abs() < 1e-4
}

fn line_of(points: &[f32], phase: f32, opacity: f32) -> StrokeLine {
    StrokeLine { points: points.to_vec(), phase, opacity }
}

fn strokes_of(window: f32, lines: Vec<StrokeLine>) -> LayerStrokes {
    LayerStrokes { width: 0.01, color: [10, 20, 30], window, at_rest: 0.0, lines }
}

/// A loop of `period` seconds in which the visible part of the lines begins at the start of each line and ends beyond its end.
fn running(period: f32, from: f32, to: f32) -> LayerMotion {
    LayerMotion {
        period,
        ease: MotionEase::Linear,
        steps: 0,
        alternate: false,
        phase: 0.0,
        keys: vec![MotionKey { at: 0.0, along: from, ..MotionKey::default() }, MotionKey { at: 1.0, along: to, ..MotionKey::default() }],
        pivot: None,
    }
}

/// The map of a canvas that is 100 points high and begins at `(5, 7)`.
fn room() -> Affine {
    Affine { a: 100.0, b: 0.0, c: 0.0, d: 100.0, e: 5.0, f: 7.0 }
}

// ---- where along a line -------------------------------------------------------------------------------------

#[test]
fn a_place_along_a_line_is_found_by_its_length_and_not_by_its_points() {
    assert!(near(point_at(ACROSS, 0.0).unwrap(), [0.0, 0.0]));
    assert!(near(point_at(ACROSS, 0.25).unwrap(), [2.5, 0.0]));
    assert!(near(point_at(ACROSS, 1.0).unwrap(), [10.0, 0.0]));
    // The corner of the L is halfway by length, whatever the number of points on either side of it.
    assert!(near(point_at(ELL, 0.5).unwrap(), [10.0, 0.0]));
    assert!(near(point_at(ELL, 0.75).unwrap(), [10.0, 5.0]));
    let crowded = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
    assert!(near(point_at(&crowded, 0.5).unwrap(), [10.0, 0.0]), "{:?}", point_at(&crowded, 0.5));
}

#[test]
fn a_place_that_is_not_on_the_line_is_none_and_a_line_with_no_length_is_its_one_place() {
    for share in [-0.001, 1.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30] {
        assert_eq!(point_at(ACROSS, share), None, "{share}");
    }
    assert_eq!(point_at(&[], 0.5), None);
    assert_eq!(point_at(&[[f32::NAN, 0.0], [0.0, f32::INFINITY]], 0.5), None, "points that are not numbers are not there");
    assert_eq!(point_at(&[[3.0, 4.0]], 0.5), Some([3.0, 4.0]), "one point is its own place");
    assert_eq!(point_at(&[[3.0, 4.0], [3.0, 4.0]], 1.0), Some([3.0, 4.0]), "two points on one place have no length");
    assert!(near(point_at(&[[f32::NAN, 1.0], [0.0, 0.0], [4.0, 0.0]], 0.5).unwrap(), [2.0, 0.0]), "a point that is not a number is left out of the line");
}

// ---- the part that shows ------------------------------------------------------------------------------------

#[test]
fn the_whole_line_is_the_window_from_nothing_to_one() {
    assert_eq!(part_of(ELL, 0.0, 1.0), ELL.to_vec());
}

#[test]
fn a_part_of_a_line_keeps_the_corners_it_goes_through_and_starts_and_ends_between_points() {
    let part = part_of(ELL, 0.25, 0.75);
    assert_eq!(part.len(), 3, "{part:?}");
    assert!(near(part[0], [5.0, 0.0]) && near(part[1], [10.0, 0.0]) && near(part[2], [10.0, 5.0]), "{part:?}");
    let short = part_of(ELL, 0.1, 0.2);
    assert_eq!(short.len(), 2, "no corner is inside it: {short:?}");
    assert!(near(short[0], [2.0, 0.0]) && near(short[1], [4.0, 0.0]), "{short:?}");
}

#[test]
fn a_window_past_one_end_shows_what_is_left_and_past_both_nothing() {
    let early = part_of(ACROSS, -0.5, 0.25);
    assert!(early.len() == 2 && near(early[0], [0.0, 0.0]) && near(early[1], [2.5, 0.0]), "{early:?}");
    let late = part_of(ACROSS, 0.75, 1.5);
    assert!(late.len() == 2 && near(late[0], [7.5, 0.0]) && near(late[1], [10.0, 0.0]), "{late:?}");
    assert!(part_of(ACROSS, 1.2, 1.5).is_empty(), "begun after the end");
    assert!(part_of(ACROSS, -2.0, -0.1).is_empty(), "ended before the start");
}

#[test]
fn a_window_that_is_turned_round_or_is_not_a_number_shows_nothing() {
    assert!(part_of(ELL, 0.8, 0.2).is_empty());
    assert!(part_of(ELL, f32::NAN, 0.5).is_empty());
    assert!(part_of(ELL, 0.5, f32::NAN).is_empty());
    assert!(part_of(ELL, f32::INFINITY, f32::INFINITY).is_empty());
    assert_eq!(part_of(ELL, f32::NEG_INFINITY, f32::INFINITY), ELL.to_vec(), "from before the start to past the end is the whole line");
    assert!(part_of(&[], 0.0, 1.0).is_empty());
}

#[test]
fn a_window_of_nothing_is_a_place_given_twice_and_a_line_of_one_place_is_that_place_twice() {
    let dot = part_of(ACROSS, 0.4, 0.4);
    assert!(dot.len() == 2 && near(dot[0], [4.0, 0.0]) && near(dot[1], [4.0, 0.0]), "{dot:?}");
    assert_eq!(part_of(&[[3.0, 4.0]], 0.0, 1.0), vec![[3.0, 4.0], [3.0, 4.0]]);
    assert_eq!(part_of(&[[3.0, 4.0], [3.0, 4.0]], 0.2, 0.3), vec![[3.0, 4.0], [3.0, 4.0]]);
}

#[test]
fn a_line_a_thousand_times_longer_is_cut_where_its_length_says_and_numbers_that_cannot_be_added_do_not_break_it() {
    let far = [[0.0, 0.0], [1.0e30, 0.0], [1.0e30, 1.0e30]];
    let part = part_of(&far, 0.0, 0.5);
    assert!(!part.is_empty() && part.iter().all(|at| at[0].is_finite() && at[1].is_finite()), "{part:?}");
    // The length of a line whose steps overflow is a length of nothing, and nothing is a place and not a panic.
    let huge = [[0.0, 0.0], [f32::MAX, 0.0], [-f32::MAX, 0.0]];
    let _ = part_of(&huge, 0.0, 1.0);
    let _ = point_at(&huge, 0.5);
}

// ---- a layer's lines at one moment --------------------------------------------------------------------------

#[test]
fn a_dot_runs_along_its_line_as_the_table_says_and_is_mapped_to_the_room() {
    let strokes = strokes_of(0.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0)]);
    let motion = running(8.0, 0.0, 1.0);
    // The canvas is 2 heights across here, so the line is 2 heights long: halfway along is x = 1 height = 100 points, plus where the canvas begins.
    for (seconds, wanted) in [(0.0, [5.0, 7.0]), (4.0, [105.0, 7.0]), (8.0 - 0.001, [205.0 - 0.025, 7.0])] {
        let lines = lines_of(&strokes, Some(&motion), 1.0, seconds, 1.0, room(), 2.0);
        assert_eq!(lines.len(), 1, "{seconds}");
        assert!(lines[0].dot && lines[0].points.len() == 1, "{seconds}: {:?}", lines[0]);
        assert!((lines[0].points[0][0] - wanted[0]).abs() < 0.05 && (lines[0].points[0][1] - wanted[1]).abs() < 1e-3, "{seconds}: {:?}", lines[0].points);
    }
}

#[test]
fn each_line_stands_at_its_own_place_of_the_loop() {
    let strokes = strokes_of(0.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0), line_of(&[0.0, 0.5, 1.0, 0.5], 0.5, 1.0)]);
    let motion = running(10.0, 0.0, 1.0);
    let lines = lines_of(&strokes, Some(&motion), 1.0, 2.0, 1.0, room(), 1.0);
    assert_eq!(lines.len(), 2);
    // At 2 s the first is a fifth of its way; the second is half a loop ahead, at 7 s of the loop, seven tenths.
    assert!((lines[0].points[0][0] - (5.0 + 20.0)).abs() < 0.05, "{:?}", lines[0].points);
    assert!((lines[1].points[0][0] - (5.0 + 70.0)).abs() < 0.05 && (lines[1].points[0][1] - (7.0 + 50.0)).abs() < 1e-3, "{:?}", lines[1].points);
}

#[test]
fn a_window_that_is_a_part_of_the_line_shows_a_stroke_that_slides_along_it() {
    let strokes = strokes_of(0.25, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0)]);
    let motion = running(4.0, -0.25, 1.0);
    let at = |seconds: f64| lines_of(&strokes, Some(&motion), 1.0, seconds, 1.0, room(), 1.0);
    assert!(at(0.0).is_empty(), "begun before the start and ended at the start: nothing of the line");
    let early = at(0.5);
    assert!(!early[0].dot && early[0].points.len() == 2, "{early:?}");
    // At an eighth of the loop the window begins at -0.25 + 1.25 / 8 = -0.09375 and ends a quarter on, at 0.15625.
    assert!((early[0].points[0][0] - 5.0).abs() < 0.05 && (early[0].points[1][0] - (5.0 + 15.625)).abs() < 0.05, "clipped at the start: {:?}", early[0].points);
    // At half the loop it begins at 0.375 and ends at 0.625.
    let middle = at(2.0);
    assert!((middle[0].points[0][0] - (5.0 + 37.5)).abs() < 0.05 && (middle[0].points[1][0] - (5.0 + 62.5)).abs() < 0.05, "{:?}", middle[0].points);
    assert!(at(4.0 - 0.0001).iter().all(|stroke| stroke.points[0][0] > 5.0 + 99.0), "past the end only a sliver is left");
}

#[test]
fn what_the_layer_is_given_by_the_layers_above_it_and_by_each_line_multiplies() {
    let strokes = strokes_of(1.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 0.5), line_of(&[0.0, 0.1, 1.0, 0.1], 0.0, 1.0)]);
    let lines = lines_of(&strokes, None, 0.8, 0.0, 0.5, room(), 1.0);
    assert_eq!(lines.len(), 2);
    assert!((lines[0].alpha - 0.2).abs() < 1e-5 && (lines[1].alpha - 0.4).abs() < 1e-5, "{:?}", lines.iter().map(|line| line.alpha).collect::<Vec<_>>());
    assert!(lines[0].points.len() == 2 && !lines[0].dot, "with no table the lines are whole");
    assert!(lines_of(&strokes, None, 0.8, 0.0, 0.0, room(), 1.0).is_empty(), "carried by nothing is nothing");
    assert!(lines_of(&strokes, None, 0.0, 0.0, 1.0, room(), 1.0).is_empty(), "a layer that is clear at rest shows nothing");
}

#[test]
fn a_dot_of_a_line_and_a_window_that_has_not_begun_are_not_drawn_when_the_table_says_so() {
    let strokes = strokes_of(0.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0)]);
    // Before the line's start (along below nothing) and past its end (above one) the pen is not there.
    let motion = running(4.0, -1.0, 2.0);
    assert!(lines_of(&strokes, Some(&motion), 1.0, 0.0, 1.0, room(), 1.0).is_empty());
    assert!(lines_of(&strokes, Some(&motion), 1.0, 3.99, 1.0, room(), 1.0).is_empty());
    assert_eq!(lines_of(&strokes, Some(&motion), 1.0, 2.0, 1.0, room(), 1.0).len(), 1);
}

#[test]
fn a_layer_with_no_lines_and_a_layer_with_the_most_lines_are_worked_out_without_trouble() {
    let none = strokes_of(0.0, Vec::new());
    assert!(lines_of(&none, Some(&running(4.0, 0.0, 1.0)), 1.0, 1.0, 1.0, room(), 1.0).is_empty());
    let many = strokes_of(0.5, (0..crate::plugin_proto::MAX_STROKE_LINES).map(|n| line_of(&[0.0, n as f32 * 0.001, 1.0, 0.0], n as f32 / 192.0, 1.0)).collect());
    let lines = lines_of(&many, Some(&running(4.0, 0.0, 1.0)), 1.0, 1.0, 1.0, room(), 1.0);
    assert!(lines.len() <= crate::plugin_proto::MAX_STROKE_LINES && !lines.is_empty());
    assert!(lines.iter().all(|line| line.points.iter().all(|at| at[0].is_finite() && at[1].is_finite())));
}

#[test]
fn a_layer_that_stands_still_shows_its_lines_where_it_says_they_rest() {
    let mut strokes = strokes_of(0.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0)]);
    strokes.at_rest = 0.5;
    let lines = lines_of(&strokes, None, 1.0, 0.0, 1.0, room(), 2.0);
    assert!(lines.len() == 1 && lines[0].dot && (lines[0].points[0][0] - (5.0 + 100.0)).abs() < 0.05, "{lines:?}");
    strokes.at_rest = 1.5;
    assert!(lines_of(&strokes, None, 1.0, 0.0, 1.0, room(), 2.0).is_empty(), "parked past the end of its line");
    strokes.window = 1.0;
    strokes.at_rest = 0.0;
    assert_eq!(lines_of(&strokes, None, 1.0, 0.0, 1.0, room(), 2.0)[0].points.len(), 2, "a window of the whole line at rest is the whole line");
}

#[test]
fn numbers_that_are_not_numbers_draw_nothing_and_never_panic() {
    let motion = running(4.0, 0.0, 1.0);
    let strokes = strokes_of(0.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0)]);
    let nan = f32::NAN;
    assert!(lines_of(&strokes, Some(&motion), 1.0, f64::NAN, 1.0, room(), 1.0).is_empty(), "a clock that is not a time");
    assert!(lines_of(&strokes, Some(&motion), 1.0, f64::INFINITY, 1.0, room(), 1.0).is_empty());
    assert!(lines_of(&strokes, Some(&motion), 1.0, 0.0, 1.0, Affine { a: nan, ..room() }, 1.0).is_empty(), "a map that is not a map");
    assert!(lines_of(&strokes, Some(&motion), 1.0, 0.0, 1.0, room(), nan).is_empty(), "a canvas of no shape");
    assert!(lines_of(&strokes, Some(&motion), 1.0, 0.0, 1.0, room(), 0.0).is_empty());
    assert!(lines_of(&strokes, Some(&motion), 1.0, 0.0, nan, room(), 1.0).is_empty(), "carried by what is not a number is carried by nothing");
    let wild = strokes_of(nan, vec![line_of(&[nan, 0.0, 1.0, f32::INFINITY], nan, nan), line_of(&[0.0, 0.0, 1.0, 0.0], 1e30, 1.0), line_of(&[0.0], 0.0, 1.0), line_of(&[], 0.0, 1.0)]);
    let shown = lines_of(&wild, Some(&motion), 1.0, 1.0, 1.0, room(), 1.0);
    assert!(shown.iter().all(|line| line.alpha.is_finite() && line.points.iter().all(|at| at[0].is_finite() && at[1].is_finite())), "{shown:?}");
    // A time that overflows the loop's own arithmetic is a time that has no place in it.
    let _ = lines_of(&strokes, Some(&motion), 1.0, 1.0e300, 1.0, room(), 1.0);
}

#[test]
fn a_path_of_one_point_is_a_dot_where_the_window_is_nothing_and_no_stroke_where_it_is_not() {
    let one = strokes_of(0.0, vec![line_of(&[0.3, 0.4], 0.0, 1.0)]);
    let lines = lines_of(&one, None, 1.0, 0.0, 1.0, room(), 1.0);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].dot && near(lines[0].points[0], [5.0 + 30.0, 7.0 + 40.0]), "{lines:?}");
}

#[test]
fn the_places_that_lines_stand_at_are_each_one_in_order_and_no_more_than_the_most() {
    let strokes = strokes_of(0.0, vec![line_of(&[0.0, 0.0, 1.0, 0.0], 0.5, 1.0), line_of(&[0.0, 0.0, 1.0, 0.0], 0.0, 1.0), line_of(&[0.0, 0.0, 1.0, 0.0], 0.5004, 1.0), line_of(&[0.0, 0.0, 1.0, 0.0], f32::NAN, 1.0)]);
    assert_eq!(phases_of(&strokes), vec![0.0, 0.5]);
    let many = strokes_of(0.0, (0..192).map(|n| line_of(&[0.0, 0.0, 1.0, 0.0], n as f32 / 192.0, 1.0)).collect());
    assert_eq!(phases_of(&many).len(), MOST_PHASES);
}
