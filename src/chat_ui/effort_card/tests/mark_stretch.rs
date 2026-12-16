//! The agent's mark is asked of the window at one size and stretched on the way to the screen (`build86_effort_like_the_video`, e8): the window makes a
//! picture of an svg for each size in whole device pixels, and Codex's mark is made of enough curves for each new size to cost a millisecond or more.

use super::super::paint::{stretch_about, MARK};
use super::super::drag;

/// Where a sprite's point `(x, y)` goes under `m`, as the shader does it: the matrix times the point, then the translation.
fn go(m: &gpui::TransformationMatrix, x: f32, y: f32) -> (f32, f32) {
    (x * m.rotation_scale[0][0] + y * m.rotation_scale[0][1] + m.translation[0], x * m.rotation_scale[1][0] + y * m.rotation_scale[1][1] + m.translation[1])
}

#[test]
fn a_stretch_keeps_the_middle_where_it_is_and_scales_every_other_point_about_it() {
    for (mx, my) in [(0.0f32, 0.0f32), (240.0, 120.0), (801.5, 33.25), (1312.0, 904.0)] {
        for by in [0.88f32, 0.97, 1.03, 1.2, 1.6] {
            let m = stretch_about(mx, my, by);
            let (cx, cy) = go(&m, mx, my);
            assert!((cx - mx).abs() < 1e-3 && (cy - my).abs() < 1e-3, "the middle moved to ({cx}, {cy}) for ({mx}, {my}) by {by}");
            for (dx, dy) in [(14.0f32, 0.0f32), (0.0, -14.0), (28.0, 28.0), (-7.0, 3.5)] {
                let (x, y) = go(&m, mx + dx, my + dy);
                assert!((x - (mx + dx * by)).abs() < 1e-3 && (y - (my + dy * by)).abs() < 1e-3, "({dx}, {dy}) went to ({}, {}) and not by {by} about the middle", x - mx, y - my);
            }
        }
    }
}

#[test]
fn no_stretch_is_the_unit_matrix_which_the_window_has_nothing_to_apply_for() {
    assert_eq!(stretch_about(512.0, 64.0, 1.0), gpui::TransformationMatrix::unit());
    assert_eq!(stretch_about(512.0, 64.0, 1.0 + 5e-5), gpui::TransformationMatrix::unit(), "a hair of breath is no stretch");
    assert_ne!(stretch_about(512.0, 64.0, 1.01), gpui::TransformationMatrix::unit());
}

#[test]
fn what_the_handle_grows_by_is_a_stretch_of_a_few_in_a_hundred_so_the_picture_made_once_stays_sharp() {
    // MENDED to the new fact, over its lines: the handle breathed at the top stop, 3 in 100 either way, and that was the widest stretch of the mark; it does not breathe now, and
    // what is left is the press (down to 0.94 under a hand, and past 1 by 3 in 100 as it comes back): the stretch of a picture of 13 points is about half a point, which a 2x
    // picture of the mark has pixels for.
    let sizes = (0..200).map(|k| drag::press_scale(None, Some(k as f32 * drag::SETTLES / 200.0))).chain((0..20).map(|k| drag::press_scale(Some(k as f32 * drag::HELD_FOR / 20.0), None)));
    let widest = sizes.fold((f32::MAX, f32::MIN), |(lo, hi), by| (lo.min(by), hi.max(by)));
    assert!(widest.0 > 0.93 && widest.1 < 1.04, "the press stays within 7 in 100 of the size at rest: {widest:?}");
    assert!(MARK * (widest.1 - 1.0) < 1.0, "the stretch of the mark is under a point: {}", MARK * (widest.1 - 1.0));
}
