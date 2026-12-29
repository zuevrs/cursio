//! Whether a pane has the room to be split in two (`room_to_split`, b4533): each half keeps `MIN_PANE` along the split, the least that a divider that is dragged leaves a pane (`ratio_for`), with
//! the gap between the two. Pure facts of the arrangement: no window, no pane.

use super::*;

const GAP: f32 = 8.0;

fn wide(width: f32) -> Rect {
    Rect::new(0.0, 0.0, width, 900.0)
}

fn tall(height: f32) -> Rect {
    Rect::new(0.0, 0.0, 900.0, height)
}

#[test]
fn a_pane_has_the_room_to_be_split_when_each_half_keeps_the_least_that_a_pane_may_have() {
    let least = 2.0 * MIN_PANE + GAP;
    assert!(room_to_split(wide(least), Axis::Columns, GAP), "two panes' least and the gap, side by side");
    assert!(!room_to_split(wide(least - 1.0), Axis::Columns, GAP), "one point short");
    assert!(room_to_split(tall(least), Axis::Rows, GAP), "one over the other");
    assert!(!room_to_split(tall(least - 1.0), Axis::Rows, GAP), "one point short");
    // The other side of the pane has no say: a pane as low as a line is split into columns, and one as narrow as a line into rows.
    assert!(room_to_split(Rect::new(0.0, 0.0, least, 10.0), Axis::Columns, GAP));
    assert!(room_to_split(Rect::new(0.0, 0.0, 10.0, least), Axis::Rows, GAP));
    assert!(!room_to_split(Rect::new(0.0, 0.0, 10_000.0, 100.0), Axis::Rows, GAP), "a pane as wide as a window and a hundred points high has no room for two rows");
    assert!(!room_to_split(Rect::new(0.0, 0.0, 100.0, 10_000.0), Axis::Columns, GAP), "nor one as high as a window and a hundred points wide for two columns");
    // A sheet has no gap between its panes: two of the least are all that it needs.
    assert!(room_to_split(wide(2.0 * MIN_PANE), Axis::Columns, 0.0));
    assert!(!room_to_split(wide(2.0 * MIN_PANE - 1.0), Axis::Columns, 0.0));
}

#[test]
fn the_room_that_is_asked_for_is_the_room_that_a_split_leaves() {
    // The answer is the one that the arithmetic of a real split comes to (the halves are rounded to whole points), at every size round the line.
    for axis in [Axis::Columns, Axis::Rows] {
        for step in 0..=400 {
            let along = 250.0 + step as f32 * 0.25;
            let area = match axis {
                Axis::Columns => Rect::new(10.0, 20.0, along, 500.0),
                Axis::Rows => Rect::new(10.0, 20.0, 500.0, along),
            };
            let mut root = Node::Leaf(1);
            assert!(root.split(1, 2, axis));
            let halves = root.layout(area, GAP).panes;
            let keeps = halves.iter().all(|(_, rect)| match axis {
                Axis::Columns => rect.w >= MIN_PANE,
                Axis::Rows => rect.h >= MIN_PANE,
            });
            assert_eq!(room_to_split(area, axis, GAP), keeps, "{axis:?} of {along} points: {halves:?}");
        }
    }
}
