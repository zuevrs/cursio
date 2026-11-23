//! The launch reveal's logic: where each moment of the film puts the creature, that the opening holds the whole window at the film's end whatever its shape, that a film that stands still never moves, and that
//! the film plays once, in one window, and ends. It pins no size, colour or gap of the window: the numbers of the film are its own and these tests read them from its functions.

use super::scene::{reach, scene};
use super::timeline::{BLINK_AT, BLINK_FOR, END, OPEN_AT, SETTLE, STILL_END, length, pose};
use super::{Play, step, wanted};
use crate::pebble;
use std::time::{Duration, Instant};

/// Windows of every shape the film is made for: usual, small, huge, tall and a strip.
const WINDOWS: [(f32, f32); 5] = [(1400.0, 900.0), (400.0, 300.0), (2560.0, 1440.0), (700.0, 1600.0), (1200.0, 240.0)];

/// Whether `point` lies inside the closed `line` (a count of the crossings of a ray).
fn inside(line: &[(f32, f32)], point: (f32, f32)) -> bool {
    let mut within = false;
    for (a, b) in line.iter().zip(line.iter().cycle().skip(1)) {
        if (a.1 > point.1) != (b.1 > point.1) && point.0 < a.0 + (point.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            within = !within;
        }
    }
    within
}

/// The film's poses at `count` equal steps from `from` to `to` (both included), for a window that wants a reach of 8.
fn poses(from: f32, to: f32, count: usize, still: bool) -> Vec<super::timeline::Pose> {
    (0..=count).map(|at| pose(from + (to - from) * at as f32 / count as f32, still, 8.0)).collect()
}

#[test]
fn the_first_frame_covers_the_whole_window_and_the_last_has_it_open() {
    for (width, height) in WINDOWS {
        let reach = reach(width, height);
        let first = pose(0.0, false, reach);
        assert_eq!((first.curtain, first.open), (1.0, 0.0), "{width}x{height}: the first frame has a whole curtain and no opening in it");
        let last = pose(END, false, reach);
        assert_eq!(last.open, 1.0, "{width}x{height}: the film ends with the opening done");
        assert_eq!(last.ink, 0.0, "{width}x{height}: the creature's own ink is gone before the end, so nothing pops out when the film is taken away");
    }
}

#[test]
fn at_its_end_the_opening_holds_every_corner_of_a_window_of_any_shape() {
    for (width, height) in WINDOWS {
        let last = scene(width, height, &pose(END, false, reach(width, height)));
        assert_eq!(last.curtain.len(), 2, "{width}x{height}: the curtain is the window and the opening, and the eyes are not cut out of the opening");
        for corner in [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)] {
            assert!(inside(&last.curtain[1], corner), "{width}x{height}: the corner {corner:?} is not inside the opening, so a bit of the curtain would be left when the film is taken away");
        }
    }
}

#[test]
fn before_the_opening_the_curtain_is_whole() {
    for (width, height) in WINDOWS {
        for pose in poses(0.0, OPEN_AT, 40, false) {
            let frame = scene(width, height, &pose);
            assert_eq!(frame.curtain.len(), 1, "{width}x{height}: a hole in the curtain before the creature has begun to open");
        }
    }
}

#[test]
fn the_creature_settles_to_rest_and_waits_there_for_its_blink() {
    for pose in poses(SETTLE, BLINK_AT, 10, false) {
        assert!((pose.scale - 1.0).abs() < 1e-4 && pose.tilt.abs() < 1e-3 && pose.squeeze == 0.0, "not at rest between its settling and its blink: {pose:?}");
        assert_eq!(pose.eyes, 1.0, "eyes shut before the blink");
    }
}

#[test]
fn a_blink_shuts_the_eyes_and_opens_them_again() {
    let shut = poses(BLINK_AT, BLINK_AT + BLINK_FOR, 28, false).iter().map(|pose| pose.eyes).fold(1.0, f32::min);
    assert!(shut < 0.5, "the eyes never shut: {shut}");
    assert!((pose(BLINK_AT + BLINK_FOR, false, 8.0).eyes - 1.0).abs() < 1e-3, "the eyes are shut after the blink");
}

#[test]
fn the_draw_back_leans_and_squeezes_and_the_opening_undoes_it() {
    let drawn = pose(OPEN_AT, false, 8.0);
    assert!(drawn.scale < 1.0 && drawn.tilt > 0.0 && drawn.squeeze > 0.0, "no draw back before the opening: {drawn:?}");
    let opened = pose(END, false, 8.0);
    assert!(opened.tilt.abs() < 1e-3 && opened.squeeze.abs() < 1e-4, "still leaning or squeezed at the end: {opened:?}");
}

#[test]
fn the_creature_only_grows_while_it_opens() {
    let sizes: Vec<f32> = poses(OPEN_AT, END, 60, false).iter().map(|pose| pose.scale).collect();
    assert!(sizes.windows(2).all(|pair| pair[1] >= pair[0] - 1e-4), "it shrank while it opened: {sizes:?}");
}

#[test]
fn a_film_that_stands_still_never_moves_and_fades_whole() {
    let all = poses(0.0, STILL_END, 40, true);
    for pose in &all {
        assert_eq!((pose.scale, pose.tilt, pose.squeeze, pose.eyes, pose.open), (1.0, 0.0, 0.0, 1.0, 0.0), "the creature moved: {pose:?}");
        assert_eq!(pose.ink, pose.curtain, "the creature and the curtain do not fade together");
    }
    assert_eq!(all[0].curtain, 1.0);
    assert!(all.last().is_some_and(|pose| pose.curtain < 1e-4), "the film does not fade out");
    assert!(all.windows(2).all(|pair| pair[1].curtain <= pair[0].curtain), "the fade went up again");
}

#[test]
fn a_film_never_keeps_a_window_covered_for_two_seconds() {
    assert!(length(false) < Duration::from_secs(2), "{:?}", length(false));
    assert!(length(true) < length(false), "a film that stands still is not the shorter one");
}

#[test]
fn the_film_plays_once_in_the_window_that_asked_first_and_ends() {
    let (start, mut play) = (Instant::now(), Play::Waiting);
    let first = step(&mut play, 7, start, false).expect("the first window to ask gets the film");
    assert_eq!((first.t, first.still), (0.0, false));
    assert!(step(&mut play, 8, start + Duration::from_millis(100), false).is_none(), "a second window is covered by the film of the first");
    let middle = step(&mut play, 7, start + length(false) / 2, false).expect("the film plays in its own window");
    assert!(middle.t > 0.0 && middle.t < END, "{middle:?}");
    assert!(step(&mut play, 7, start - Duration::from_millis(5), false).is_some_and(|moment| moment.t == 0.0), "a clock that went back broke the film");
    assert!(step(&mut play, 7, start + length(false), false).is_none(), "the film does not end");
    assert_eq!(play, Play::Over);
    assert!(step(&mut play, 7, start + length(false) * 2, false).is_none(), "the film played again");
    assert!(step(&mut play, 8, start + length(false) * 3, false).is_none(), "another window got the film after the first had it");
}

#[test]
fn a_film_keeps_the_motion_it_began_with() {
    let (start, mut play) = (Instant::now(), Play::Waiting);
    assert!(step(&mut play, 1, start, true).is_some_and(|moment| moment.still));
    let later = step(&mut play, 1, start + Duration::from_millis(200), false).expect("playing");
    assert!(later.still, "the system's setting changed the film half way");
    assert!(step(&mut play, 1, start + length(true), false).is_none(), "a film that stands still ends at its own time");
}

#[test]
fn a_test_run_never_plays_the_film() {
    assert!(!wanted(), "a window test would have the film over what it looks at");
}

#[test]
fn the_pebble_is_one_closed_line_with_its_middle_in_it_and_a_circle_that_it_holds() {
    let line = pebble::outline();
    assert!(line.len() > pebble::MARK_BODY.len(), "the outline is not smoothed");
    assert!(inside(&line, pebble::MIDDLE), "the middle is outside the pebble");
    let held = pebble::inner_radius();
    assert!(held > 1.0, "{held}");
    // The circle of the inner radius is inside the pebble as it is drawn, within what the smoothing moves its edge (a tenth of a point).
    let nearest = line.iter().map(|p| ((p.0 - pebble::MIDDLE.0).powi(2) + (p.1 - pebble::MIDDLE.1).powi(2)).sqrt()).fold(f32::MAX, f32::min);
    assert!(nearest > held - 0.15, "the outline passes {nearest} from the middle, inside the circle of {held}");
}

#[test]
fn an_eye_that_shuts_is_shorter_along_its_length_and_open_it_is_the_pill_of_the_mark() {
    let eye = pebble::MARK_EYES[0];
    let far = |line: &[(f32, f32)]| line.iter().map(|p| ((p.0 - eye.0 as f32).powi(2) + (p.1 - eye.1 as f32).powi(2)).sqrt()).fold(0.0, f32::max);
    assert!((far(&pebble::pill(eye, 1.0)) - eye.2 as f32 / 2.0).abs() < 0.05, "an open eye is not as long as the mark's");
    assert!(far(&pebble::pill(eye, 0.1)) < far(&pebble::pill(eye, 1.0)) * 0.6, "a blink does not flatten it");
}
