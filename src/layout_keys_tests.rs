//! The divider that a key moves (`divider_beside`, `resize_divider`; `t1`, the keys `⌃⌘` and an arrow) and the swap of two panes
//! (`Node::swapped`, `Place::Swap`; `t2`), as pure facts of the arrangement: no window, no key map.

use super::*;

fn split(axis: Axis, first: Node, second: Node) -> Node {
    Node::Split { axis, ratio: 0.5, first: Box::new(first), second: Box::new(second) }
}

fn leaf(id: PaneId) -> Node {
    Node::Leaf(id)
}

const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
const GAP: f32 = 8.0;

/// `1` at the left and, at the right, `2` over `3`.
fn left_and_a_pair() -> Node {
    split(Axis::Columns, leaf(1), split(Axis::Rows, leaf(2), leaf(3)))
}

#[test]
fn a_divider_is_found_along_the_edge_that_faces_a_neighbour() {
    let layout = split(Axis::Columns, leaf(1), leaf(2)).layout(AREA, GAP);
    let middle = divider_beside(&layout, 1, Direction::Right).expect("the divider at the right of the first pane");
    assert_eq!((middle.axis, middle.path.as_slice()), (Axis::Columns, &[][..]));
    // The same divider from the other side, and none where the pane has the window's edge.
    assert!(std::ptr::eq(divider_beside(&layout, 2, Direction::Left).expect("the same divider"), middle));
    assert!(divider_beside(&layout, 1, Direction::Left).is_none());
    assert!(divider_beside(&layout, 2, Direction::Right).is_none());
    // A row of two has nothing above or below either.
    for pane in [1, 2] {
        assert!(divider_beside(&layout, pane, Direction::Up).is_none());
        assert!(divider_beside(&layout, pane, Direction::Down).is_none());
    }
    assert!(divider_beside(&layout, 9, Direction::Right).is_none(), "a pane that is not there has no divider");
}

#[test]
fn in_a_tree_each_pane_finds_the_divider_of_the_split_it_touches() {
    let layout = left_and_a_pair().layout(AREA, GAP);
    let tall = divider_beside(&layout, 2, Direction::Left).expect("the tall divider");
    assert_eq!(tall.axis, Axis::Columns);
    // The tall divider is the one at the right of pane 1 and at the left of the two panes beside it.
    for pane in [2, 3] {
        assert!(std::ptr::eq(divider_beside(&layout, pane, Direction::Left).unwrap(), tall), "pane {pane}");
    }
    assert!(std::ptr::eq(divider_beside(&layout, 1, Direction::Right).unwrap(), tall));
    let flat = divider_beside(&layout, 2, Direction::Down).expect("the flat divider under pane 2");
    assert_eq!((flat.axis, flat.path.as_slice()), (Axis::Rows, &[true][..]));
    assert!(std::ptr::eq(divider_beside(&layout, 3, Direction::Up).unwrap(), flat));
    // Pane 1 is as tall as the window and has no flat divider; pane 2 has no divider above it, and 3 none under it.
    assert!(divider_beside(&layout, 1, Direction::Down).is_none());
    assert!(divider_beside(&layout, 2, Direction::Up).is_none());
    assert!(divider_beside(&layout, 3, Direction::Down).is_none());
}

#[test]
fn a_key_moves_the_divider_the_way_of_the_arrow_from_either_side_of_it() {
    let layout = left_and_a_pair().layout(AREA, GAP);
    // The first pane's right edge faces the tall divider: the arrow to the right moves it right (toward the second child).
    let (divider, toward_second) = resize_divider(&layout, 1, Direction::Right).unwrap();
    assert_eq!((divider.axis, toward_second), (Axis::Columns, true));
    // A pane with no neighbour that way moves the divider on its other edge the way of the arrow: the pane at the far right has none at
    // its right, so the arrow to the right pulls its left divider right, and the pane gets smaller.
    let (divider, toward_second) = resize_divider(&layout, 2, Direction::Right).unwrap();
    assert_eq!((divider.axis, divider.path.as_slice(), toward_second), (Axis::Columns, &[][..], true));
    // The arrow to the left on the same pane moves that divider left.
    let (_, toward_second) = resize_divider(&layout, 2, Direction::Left).unwrap();
    assert!(!toward_second);
    // Down on the upper of the pair moves the flat divider down; up on the lower pane moves it up.
    let (divider, toward_second) = resize_divider(&layout, 2, Direction::Down).unwrap();
    assert_eq!((divider.axis, toward_second), (Axis::Rows, true));
    let (divider, toward_second) = resize_divider(&layout, 3, Direction::Up).unwrap();
    assert_eq!((divider.axis, toward_second), (Axis::Rows, false));
    // Up on the upper pane has no divider above and takes the one under it, moving it up; so does Down on the lower one.
    let (divider, toward_second) = resize_divider(&layout, 2, Direction::Up).unwrap();
    assert_eq!((divider.axis, toward_second), (Axis::Rows, false));
    let (divider, toward_second) = resize_divider(&layout, 3, Direction::Down).unwrap();
    assert_eq!((divider.axis, toward_second), (Axis::Rows, true));
}

#[test]
fn a_pane_that_has_no_divider_on_that_axis_is_not_resized() {
    // Pane 1 of a row of two has no divider across the other way, and a lone pane has none at all.
    let row = split(Axis::Columns, leaf(1), leaf(2)).layout(AREA, GAP);
    assert!(resize_divider(&row, 1, Direction::Up).is_none());
    assert!(resize_divider(&row, 2, Direction::Down).is_none());
    let alone = leaf(1).layout(AREA, GAP);
    for toward in [Direction::Left, Direction::Right, Direction::Up, Direction::Down] {
        assert!(resize_divider(&alone, 1, toward).is_none());
    }
}

#[test]
fn the_step_of_a_key_is_a_fixed_number_of_points() {
    assert_eq!(RESIZE_STEP, 24.0);
}
