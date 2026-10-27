//! A rounded block cursor on a narrow cell must not read as a capsule (b331). The corner of the soft block is measured here, in the cells that
//! terminals really have (6 to 16 points wide, 1.4 to 2.6 times as tall), as the share of the top edge that the two corners leave straight:
//! at three fifths or more it is a block with soft corners, and under that the sides are two arcs and it is a pill.
use super::*;

/// The least share of the top edge that stays straight between the two corners.
const STRAIGHT_LEAST: f32 = 0.6;

#[test]
fn the_corners_of_a_soft_block_leave_three_fifths_of_its_top_edge_straight_in_every_usual_cell() {
    let mut worst = (1.0f32, 0.0f32, 0.0f32);
    for width in (12..=32).map(|half| half as f32 / 2.0) {
        for tall in [1.4f32, 1.7, 2.0, 2.3, 2.6] {
            let height = width * tall;
            let radius = soft_radius(width, height);
            let straight = 1.0 - 2.0 * radius / width;
            assert!(radius > 0.0, "{width} by {height} has a corner");
            assert!(straight >= STRAIGHT_LEAST - 1e-4, "{width} by {height}: the corner is {radius}, the straight part {straight:.2} of the edge");
            if straight < worst.0 {
                worst = (straight, width, height);
            }
        }
    }
    eprintln!("the least straight share is {:.2}, at {} by {}", worst.0, worst.1, worst.2);
}

#[test]
fn the_capsule_it_was_is_measured_on_the_cell_of_8_by_17_and_is_not_one_now() {
    // What the mean of Tern's two radii gave, before the corner was held (3.688): the two corners met the middle of the top edge.
    let was = (0.4f32 * 8.0 * 0.25 * 17.0).sqrt();
    let straight_was = 1.0 - 2.0 * was / 8.0;
    assert!(straight_was < 0.1, "the corners left {straight_was:.2} of the edge: a capsule");
    let now = soft_radius(8.0, 17.0);
    assert!(1.0 - 2.0 * now / 8.0 >= STRAIGHT_LEAST, "{now}");
    // The quad that is drawn takes this radius as it is: a corner is never wider than the cell's half, so it can not be asked for more.
    assert!(now <= 8.0 / 2.0);
}
