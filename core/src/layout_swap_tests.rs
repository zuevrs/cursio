//! Two panes that change places (`t2`, Tern's "In its place; it takes the moved pane's"): `Node::swapped`, `Place::Swap` in `move_pane` and the
//! middle of a pane that takes the drop (`swap_zone`).

use super::*;

/// `1 | (2 over 3)`, the first column a third of the room and the rows 60 : 40.
fn tree() -> Node {
    Node::Split {
        axis: Axis::Columns,
        ratio: 0.33,
        placed: false,
        first: Box::new(Node::Leaf(1)),
        second: Box::new(Node::Split { axis: Axis::Rows, ratio: 0.6, placed: false, first: Box::new(Node::Leaf(2)), second: Box::new(Node::Leaf(3)) }),
    }
}

const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };

#[test]
fn two_panes_trade_places_and_every_room_stays_what_it_was() {
    let before = tree().layout(AREA, 8.0);
    let after = tree().swapped(1, 3).layout(AREA, 8.0);
    // Each pane has the room that the other had, and no divider moved.
    assert_eq!(after.rect_of(3), before.rect_of(1));
    assert_eq!(after.rect_of(1), before.rect_of(3));
    assert_eq!(after.rect_of(2), before.rect_of(2));
    assert_eq!(after.dividers.len(), before.dividers.len());
    for (was, now) in before.dividers.iter().zip(&after.dividers) {
        assert_eq!(was.rect, now.rect);
    }
    assert_eq!(tree().swapped(1, 3).leaves(), vec![3, 2, 1]);
}

#[test]
fn swapping_is_its_own_undoing() {
    let there_and_back = tree().swapped(2, 3).swapped(2, 3);
    assert_eq!(there_and_back.leaves(), tree().leaves());
    assert_eq!(there_and_back.layout(AREA, 8.0).panes, tree().layout(AREA, 8.0).panes);
}

#[test]
fn a_pane_swapped_with_itself_or_with_one_that_is_not_there_changes_nothing() {
    assert_eq!(tree().swapped(2, 2).leaves(), vec![1, 2, 3]);
    assert_eq!(tree().swapped(2, 9).leaves(), vec![1, 2, 3]);
    assert_eq!(tree().swapped(9, 2).leaves(), vec![1, 2, 3]);
}

#[test]
fn a_swap_inside_one_tab_gives_that_tab_back_with_the_two_changed() {
    let moved = move_pane(&tree(), None, 1, Place::Swap(3), false).unwrap();
    assert_eq!(moved.from.as_ref().unwrap().leaves(), vec![3, 2, 1]);
    assert_eq!(moved.to.leaves(), vec![3, 2, 1]);
}

#[test]
fn a_swap_with_the_only_pane_of_a_tab_needs_no_asking_for_nothing_ends() {
    let other = Node::Leaf(7);
    let moved = move_pane(&Node::Leaf(5), Some(&other), 5, Place::Swap(7), false).unwrap();
    assert_eq!(moved.from.unwrap().leaves(), vec![7]);
    assert_eq!(moved.to.leaves(), vec![5]);
}

#[test]
fn a_swap_across_two_tabs_leaves_each_tab_its_shape_with_the_other_pane_in_it() {
    let other = Node::Split { axis: Axis::Rows, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(7)), second: Box::new(Node::Leaf(8)) };
    let moved = move_pane(&tree(), Some(&other), 2, Place::Swap(8), false).unwrap();
    assert_eq!(moved.from.unwrap().leaves(), vec![1, 8, 3]);
    assert_eq!(moved.to.leaves(), vec![7, 2]);
    // The shape of the tab that it came from is the shape it had.
    let was = tree().layout(AREA, 8.0);
    let now = move_pane(&tree(), Some(&other), 2, Place::Swap(8), false).unwrap().from.unwrap().layout(AREA, 8.0);
    assert_eq!(now.rect_of(8), was.rect_of(2));
}

#[test]
fn a_swap_with_itself_or_with_a_pane_that_is_not_in_any_tab_given_is_refused() {
    assert_eq!(move_pane(&tree(), None, 2, Place::Swap(2), false).unwrap_err(), Refused::Nothing);
    assert_eq!(move_pane(&tree(), None, 2, Place::Swap(9), false).unwrap_err(), Refused::Missing);
    assert_eq!(move_pane(&tree(), None, 9, Place::Swap(2), false).unwrap_err(), Refused::Missing);
    // The other tab is said to have the pane and does not.
    assert_eq!(move_pane(&tree(), Some(&Node::Leaf(7)), 2, Place::Swap(8), false).unwrap_err(), Refused::Missing);
    // Nor may it already have the carried one: a pane is in one tab.
    assert_eq!(move_pane(&tree(), Some(&tree()), 2, Place::Swap(8), false).unwrap_err(), Refused::Missing);
}

#[test]
fn the_middle_of_a_pane_is_the_swap_and_is_what_the_four_bands_leave() {
    let middle = swap_zone(1000.0, 500.0);
    assert_eq!(middle, Rect::new(300.0, 150.0, 400.0, 200.0));
    // The bands and the middle cover the pane with nothing over and nothing between: their areas add up to the pane's.
    let bands: f32 = edge_zones(1000.0, 500.0).iter().map(|(_, zone)| zone.w * zone.h).sum();
    assert!((bands + middle.w * middle.h - 1000.0 * 500.0).abs() < 0.5);
}
