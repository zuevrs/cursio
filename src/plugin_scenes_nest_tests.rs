//! The maps that a part's pose and the parts it follows make: the turn about the pivot, the order of the four, and a pose that a hand built wrong.

use super::*;

fn near(got: [f32; 2], want: [f32; 2]) {
    assert!((got[0] - want[0]).abs() < 1e-4 && (got[1] - want[1]).abs() < 1e-4, "{got:?} is not {want:?}");
}

fn pose(rotate: f32, scale: f32, skew: f32) -> Pose {
    Pose { rotate, scale, skew, ..Pose::at_rest(1.0) }
}

#[test]
fn a_pose_at_rest_is_no_map_at_all_whatever_the_pivot() {
    for pivot in [[0.0, 0.0], [0.3, 0.9], [1.5, -2.0]] {
        let map = local_of(&Pose::at_rest(1.0), pivot, [0.0, 0.0]);
        near(map.apply([0.7, 0.2]), [0.7, 0.2]);
        near(map.apply(pivot), pivot);
    }
}

#[test]
fn a_turn_leaves_its_pivot_where_it_is_and_takes_a_far_point_round_it_clockwise_on_a_screen_that_counts_down() {
    let map = local_of(&pose(90.0, 1.0, 0.0), [0.5, 0.5], [0.0, 0.0]);
    near(map.apply([0.5, 0.5]), [0.5, 0.5]);
    near(map.apply([1.5, 0.5]), [0.5, 1.5]);
    near(map.apply([0.5, 0.0]), [1.0, 0.5]);
    let half = local_of(&pose(180.0, 1.0, 0.0), [1.0, 1.0], [0.0, 0.0]);
    near(half.apply([0.0, 0.0]), [2.0, 2.0]);
    let full = local_of(&pose(360.0, 1.0, 0.0), [0.4, 0.4], [0.0, 0.0]);
    near(full.apply([0.9, 0.1]), [0.9, 0.1]);
}

#[test]
fn a_growth_keeps_its_pivot_and_a_shear_keeps_the_line_through_the_pivot_that_is_level() {
    let grown = local_of(&pose(0.0, 2.0, 0.0), [1.0, 1.0], [0.0, 0.0]);
    near(grown.apply([1.0, 1.0]), [1.0, 1.0]);
    near(grown.apply([2.0, 1.0]), [3.0, 1.0]);
    near(grown.apply([1.0, 0.5]), [1.0, 0.0]);
    let sheared = local_of(&pose(0.0, 1.0, 45.0), [0.0, 0.0], [0.0, 0.0]);
    near(sheared.apply([0.0, 1.0]), [1.0, 1.0]);
    near(sheared.apply([1.0, 0.0]), [1.0, 0.0]);
}

#[test]
fn the_four_are_applied_as_growth_then_shear_then_turn_then_shift() {
    let map = local_of(&pose(90.0, 2.0, 0.0), [0.0, 0.0], [0.1, 0.2]);
    near(map.apply([1.0, 0.0]), [0.1, 2.2]);
    let both = local_of(&pose(90.0, 1.0, 45.0), [0.0, 0.0], [0.0, 0.0]);
    // The point (0, 1) is sheared to (1, 1) and then turned a quarter round to (-1, 1).
    near(both.apply([0.0, 1.0]), [-1.0, 1.0]);
}

#[test]
fn a_pose_with_a_number_that_is_not_one_is_a_pose_at_rest_in_that_part_and_a_huge_one_is_held() {
    let map = local_of(&Pose { rotate: f32::NAN, scale: f32::INFINITY, skew: f32::NAN, x: 0.0, y: 0.0, opacity: 1.0, scale_y: f32::NAN, along: f32::NAN }, [f32::NAN, 0.5], [f32::INFINITY, 0.0]);
    assert!(map.is_finite());
    near(map.apply([0.3, 0.3]), [0.3, 0.3]);
    let huge = local_of(&pose(1.0e30, 1.0e30, 1.0e30), [0.0, 0.0], [1.0e30, -1.0e30]);
    assert!(huge.is_finite(), "{huge:?}");
    assert!(huge.apply([1.0, 1.0]).iter().all(|n| n.abs() < 1000.0), "a growth is held to sixteen times");
    let flat = local_of(&pose(0.0, -3.0, 0.0), [0.0, 0.0], [0.0, 0.0]);
    assert_eq!(flat.inverse(), None, "a layer shrunk to nothing has no inverse, and the painter does not draw it");
    assert_eq!(Affine { a: f32::NAN, ..Affine::IDENTITY }.inverse(), None);
}

#[test]
fn a_part_that_follows_is_carried_by_the_one_it_follows_and_opacities_are_one_on_the_other() {
    let parent = local_of(&pose(90.0, 1.0, 0.0), [0.0, 0.0], [0.0, 0.0]);
    let child = local_of(&Pose::at_rest(1.0), [0.0, 0.0], [1.0, 0.0]);
    let maps = carried(&[None, Some(0)], &[parent, child], &[0.5, 0.5]);
    near(maps[0].0.apply([0.0, 0.0]), [0.0, 0.0]);
    near(maps[1].0.apply([0.0, 0.0]), [0.0, 1.0]);
    assert!((maps[1].1 - 0.25).abs() < 1e-6, "a part half shown on a part half shown is a quarter");
    // Three deep: a shift of one on a shift of one on a shift of one.
    let step = local_of(&Pose::at_rest(1.0), [0.0, 0.0], [1.0, 0.0]);
    let chain = carried(&[None, Some(0), Some(1)], &[step, step, step], &[1.0, 1.0, 1.0]);
    near(chain[2].0.apply([0.0, 0.0]), [3.0, 0.0]);
}

#[test]
fn a_part_that_follows_a_layer_that_is_not_before_it_follows_nothing_and_no_chain_comes_round() {
    let step = local_of(&Pose::at_rest(1.0), [0.0, 0.0], [1.0, 0.0]);
    let maps = carried(&[None, Some(0), Some(7), Some(3)], &[step, step, step, step], &[1.0; 4]);
    near(maps[0].0.apply([0.0, 0.0]), [1.0, 0.0]);
    near(maps[1].0.apply([0.0, 0.0]), [2.0, 0.0]);
    near(maps[2].0.apply([0.0, 0.0]), [1.0, 0.0]);
    near(maps[3].0.apply([0.0, 0.0]), [1.0, 0.0]);
    assert_eq!(carried(&[], &[step, step], &[]).len(), 2, "no list of what follows what is no parent for any, and no list of opacities is whole");
    assert!((carried(&[], &[step], &[])[0].1 - 1.0).abs() < 1e-6);
    assert!((carried(&[], &[step], &[f32::NAN])[0].1 - 1.0).abs() < 1e-6);
    assert!(carried(&[], &[], &[]).is_empty());
}

#[test]
fn a_part_lies_in_its_frame_of_the_canvas_and_the_canvas_where_the_window_puts_it() {
    let canvas = Canvas { x: 10.0, y: 20.0, height: 100.0, aspect: 1.6 };
    let lay = laid(canvas, [0.25, 0.5, 0.5, 0.25], (160.0, 40.0), Affine::IDENTITY).expect("a picture with a size");
    near(lay.apply([0.0, 0.0]), [50.0, 70.0]);
    near(lay.apply([160.0, 40.0]), [130.0, 95.0]);
    let moved = laid(canvas, [0.25, 0.5, 0.5, 0.25], (160.0, 40.0), local_of(&Pose::at_rest(1.0), [0.0, 0.0], [0.1, 0.0])).expect("a picture with a size");
    near(moved.apply([0.0, 0.0]), [60.0, 70.0]);
    assert_eq!(laid(canvas, [0.0, 0.0, 1.0, 1.0], (0.0, 40.0), Affine::IDENTITY), None);
    assert_eq!(laid(canvas, [0.0, 0.0, 1.0, 1.0], (f32::NAN, 40.0), Affine::IDENTITY), None);
    assert_eq!(laid(canvas, [0.0, 0.0, 1.0, 1.0], (40.0, f32::INFINITY), Affine::IDENTITY), None);
}

#[test]
fn a_map_and_its_inverse_undo_each_other_and_the_gap_between_two_ignores_the_shift() {
    let map = local_of(&pose(33.0, 1.7, 12.0), [0.3, 0.2], [0.05, -0.02]);
    let back = map.inverse().expect("a map that turns has an inverse");
    near(back.apply(map.apply([0.9, 0.4])), [0.9, 0.4]);
    near(map.after(back).apply([0.2, 0.6]), [0.2, 0.6]);
    let shifted = Affine { e: 9.0, f: -4.0, ..map };
    assert!(map.gap(shifted, [100.0, 100.0]) < 1e-6);
    assert!(map.gap(local_of(&pose(34.0, 1.7, 12.0), [0.3, 0.2], [0.0, 0.0]), [100.0, 100.0]) > 1.0, "a degree is a pixel and more at a hundred pixels");
    assert!(map.determinant() > 0.0 && map.is_finite() && !map.is_straight() && Affine::IDENTITY.is_straight());
}

#[test]
fn a_half_turn_is_not_a_straight_map_since_it_would_be_a_picture_of_no_width_and_a_growth_is() {
    let half = local_of(&pose(180.0, 1.0, 0.0), [0.5, 0.5], [0.0, 0.0]);
    assert!(!half.is_straight());
    near(half.apply([0.0, 0.0]), [1.0, 1.0]);
    assert!(local_of(&pose(0.0, 2.0, 0.0), [0.5, 0.5], [0.1, 0.0]).is_straight());
    assert!(!local_of(&pose(0.0, 1.0, 20.0), [0.5, 0.5], [0.0, 0.0]).is_straight(), "a shear is not");
}

#[test]
fn a_growth_down_stretches_the_picture_along_its_height_alone_and_comes_before_the_shear_as_scale_y_does_in_a_stylesheet() {
    let down = |scale_y: f32| Pose { scale_y, ..Pose::at_rest(1.0) };
    // About the top (a ribbon that hangs from its pivot): the foot goes further, the width stays.
    let stretched = local_of(&down(2.0), [0.5, 0.0], [0.0, 0.0]);
    near(stretched.apply([0.5, 0.0]), [0.5, 0.0]);
    near(stretched.apply([0.5, 1.0]), [0.5, 2.0]);
    near(stretched.apply([1.5, 0.0]), [1.5, 0.0]);
    // On top of a growth in both ways: scale 2 and scale_y 0.5 grow it across and leave its height alone.
    let across = local_of(&Pose { scale: 2.0, scale_y: 0.5, ..Pose::at_rest(1.0) }, [0.0, 0.0], [0.0, 0.0]);
    near(across.apply([1.0, 1.0]), [2.0, 1.0]);
    // The order of a stylesheet's `skewX() scaleY()`: the picture is grown first, then sheared, so the point that grew to (0, 2) is sheared by 45 degrees to (2, 2).
    let both = local_of(&Pose { skew: 45.0, scale_y: 2.0, ..Pose::at_rest(1.0) }, [0.0, 0.0], [0.0, 0.0]);
    near(both.apply([0.0, 1.0]), [2.0, 2.0]);
    // Numbers that are not numbers are no stretch, and a huge one is held with the growth.
    for hostile in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let map = local_of(&down(hostile), [0.0, 0.0], [0.0, 0.0]);
        assert!(map.is_finite());
        near(map.apply([0.4, 0.6]), [0.4, 0.6]);
    }
    assert!(local_of(&down(1.0e30), [0.0, 0.0], [0.0, 0.0]).apply([1.0, 1.0]).iter().all(|n| n.abs() < 1000.0));
    // A pose that only grows down is a rectangle for the graphics card, and one that also turns is not.
    assert!(Pose { scale_y: 1.1, ..Pose::at_rest(1.0) }.is_affine());
    assert!(local_of(&down(1.1), [0.5, 0.0], [0.0, 0.0]).is_straight());
}
