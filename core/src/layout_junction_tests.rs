//! The points where dividers of the two ways meet (`Layout::junctions`): which dividers are at a point, and where it is. Pure arithmetic: the pointer that takes
//! such a point and moves all of them is `workspace/junction_drag_tests.rs`.

use super::*;

const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
const GAP: f32 = 8.0;

fn leaf(id: PaneId) -> Node {
    Node::Leaf(id)
}

/// `first | second`, the first taking `ratio` of the room.
fn columns(ratio: f32, first: Node, second: Node) -> Node {
    Node::Split { axis: Axis::Columns, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

/// `first` over `second`.
fn rows(ratio: f32, first: Node, second: Node) -> Node {
    Node::Split { axis: Axis::Rows, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

/// The ways of the dividers that a junction holds, each as a word, in the order the junction lists them.
fn ways(layout: &Layout, junction: &Junction) -> Vec<&'static str> {
    junction.dividers.iter().map(|at| if layout.dividers[*at].axis == Axis::Columns { "columns" } else { "rows" }).collect()
}

#[test]
fn a_divider_that_ends_against_another_of_the_other_way_is_one_point_with_both_of_them() {
    // 1 | (2 over 3): the divider between 2 and 3 begins where the first one's gap ends.
    let layout = columns(0.5, leaf(1), rows(0.5, leaf(2), leaf(3))).layout(AREA, GAP);
    assert_eq!(layout.junctions.len(), 1, "one T");
    let junction = &layout.junctions[0];
    assert_eq!(ways(&layout, junction), ["columns", "rows"]);
    // The middle of the first's gap across it, and of the second's along it.
    assert_eq!(junction.at, (layout.dividers[0].rect.center().0, layout.dividers[1].rect.center().1));
}

#[test]
fn dividers_of_one_way_alone_meet_nowhere() {
    assert!(columns(0.5, leaf(1), leaf(2)).layout(AREA, GAP).junctions.is_empty());
    assert!(columns(0.5, leaf(1), columns(0.5, leaf(2), leaf(3))).layout(AREA, GAP).junctions.is_empty(), "three in a row");
    assert!(rows(0.5, leaf(1), rows(0.5, leaf(2), leaf(3))).layout(AREA, GAP).junctions.is_empty(), "three in a column");
    assert!(leaf(1).layout(AREA, GAP).junctions.is_empty(), "one pane has no divider");
}

#[test]
fn the_other_half_of_a_split_has_its_t_as_well() {
    // (1 over 2) | 3: the divider inside the first half ends against the divider between the halves.
    let layout = columns(0.5, rows(0.5, leaf(1), leaf(2)), leaf(3)).layout(AREA, GAP);
    assert_eq!(layout.junctions.len(), 1);
    assert_eq!(ways(&layout, &layout.junctions[0]), ["columns", "rows"]);
    // And the T of a divider between rows that has columns above it.
    let layout = rows(0.5, columns(0.5, leaf(1), leaf(2)), leaf(3)).layout(AREA, GAP);
    assert_eq!(layout.junctions.len(), 1);
    assert_eq!(ways(&layout, &layout.junctions[0]), ["columns", "rows"]);
}

#[test]
fn the_middle_of_four_panes_that_are_in_line_is_one_point_with_the_three_dividers() {
    // (1 over 2) | (3 over 4), the rows at the same height on both sides: the divider between the halves and the two inside them meet at one place.
    let layout = columns(0.5, rows(0.5, leaf(1), leaf(2)), rows(0.5, leaf(3), leaf(4))).layout(AREA, GAP);
    assert_eq!(layout.dividers.len(), 3);
    assert_eq!(layout.junctions.len(), 1, "one point, not two");
    let junction = &layout.junctions[0];
    let mut held = junction.dividers.clone();
    held.sort_unstable();
    assert_eq!(held, [0, 1, 2], "all three are held there");
    assert_eq!(junction.at, (layout.dividers[0].rect.center().0, layout.dividers[1].rect.center().1));
}

#[test]
fn rows_that_are_not_in_line_make_a_point_each() {
    // The same four panes, the first half cut at four tenths and the second at six: two T's on the one divider between the halves.
    let layout = columns(0.5, rows(0.4, leaf(1), leaf(2)), rows(0.6, leaf(3), leaf(4))).layout(AREA, GAP);
    assert_eq!(layout.junctions.len(), 2);
    for junction in &layout.junctions {
        assert_eq!(junction.dividers.len(), 2);
        assert!(junction.dividers.contains(&0), "each has the divider between the halves");
    }
    assert!(layout.junctions[0].at.1 < layout.junctions[1].at.1, "one above the other");
    assert_eq!(layout.junctions[0].at.0, layout.junctions[1].at.0, "on the same divider");
}

#[test]
fn a_divider_between_rows_with_a_divider_between_columns_on_each_side_of_it_is_one_point_where_they_are_in_line() {
    let layout = rows(0.5, columns(0.5, leaf(1), leaf(2)), columns(0.5, leaf(3), leaf(4))).layout(AREA, GAP);
    assert_eq!(layout.junctions.len(), 1);
    assert_eq!(layout.junctions[0].dividers.len(), 3);
    let out_of_line = rows(0.5, columns(0.3, leaf(1), leaf(2)), columns(0.7, leaf(3), leaf(4))).layout(AREA, GAP);
    assert_eq!(out_of_line.junctions.len(), 2, "and two where they are not");
}

#[test]
fn the_point_goes_with_the_dividers_when_they_move() {
    let mut tree = columns(0.5, leaf(1), rows(0.5, leaf(2), leaf(3)));
    let before = tree.layout(AREA, GAP).junctions[0].at;
    tree.set_ratio(&[], 0.3);
    tree.set_ratio(&[true], 0.7);
    let layout = tree.layout(AREA, GAP);
    assert_eq!(layout.junctions.len(), 1);
    let at = layout.junctions[0].at;
    assert!(at.0 < before.0 && at.1 > before.1, "{before:?} to {at:?}: left and down");
    assert_eq!(at, (layout.dividers[0].rect.center().0, layout.dividers[1].rect.center().1));
}

#[test]
fn a_zoomed_tab_has_no_divider_and_so_no_point() {
    let tree = columns(0.5, leaf(1), rows(0.5, leaf(2), leaf(3)));
    assert!(tree.layout_zoomed(AREA, GAP, Some(2)).junctions.is_empty());
    assert_eq!(tree.layout_zoomed(AREA, GAP, None).junctions.len(), 1, "and unzoomed it has its point again");
}
