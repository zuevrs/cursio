//! `Node::balance_unplaced` and the mark of a divider that a hand placed (`set_ratio`, `reset_ratio`, `balance`): what `autobalance_panes` leaves alone
//! when a pane opens or closes (`workspace/autobalance.rs`, b3441: Rex Beta keeps the dividers that a person dragged). No window: the real tree puts the panes.

use super::*;

const GAP: f32 = 4.0;

fn area() -> Rect {
    Rect::new(0.0, 0.0, 1204.0, 800.0)
}

/// A row of the panes `1..=count`, made the way the window makes it: each new pane splits the last one.
fn row_of(count: PaneId) -> Node {
    let mut root = Node::Leaf(1);
    for id in 2..=count {
        root.split(id - 1, id, Axis::Columns);
    }
    root
}

fn widths(root: &Node) -> Vec<f32> {
    root.layout(area(), GAP).panes.iter().map(|(_, rect)| rect.w).collect()
}

/// How far apart the first and the last of `n` panes in a line may be, in points: every split takes its gap from the room of the panes after it, so each pane
/// is a gap's share (`GAP` over the panes still to come) narrower than the one before it; the sum of those is what is allowed, and a point for the arithmetic.
fn allowed(n: usize) -> f32 {
    GAP * (2..n).map(|j| 1.0 / j as f32).sum::<f32>() + 1.0
}

fn spread(sizes: &[f32]) -> f32 {
    sizes.iter().cloned().fold(f32::MIN, f32::max) - sizes.iter().cloned().fold(f32::MAX, f32::min)
}

#[test]
fn a_divider_that_no_hand_moved_is_evened_as_ever() {
    let mut root = row_of(4);
    root.balance_unplaced();
    let sizes = widths(&root);
    assert!(spread(&sizes) <= allowed(4), "four panes are a quarter each: {sizes:?}");
}

#[test]
fn a_divider_that_a_hand_placed_keeps_its_share_through_an_even_out() {
    let mut root = row_of(3);
    root.balance();
    root.set_ratio(&[], 0.7);
    let before = widths(&root);
    root.balance_unplaced();
    assert_eq!(root.ratio_at(&[]), Some(0.7), "the share that the hand gave");
    assert_eq!(widths(&root), before, "and so the room of every pane");
}

#[test]
fn the_panes_beside_a_placed_divider_are_still_even_among_themselves() {
    // The first divider is placed; the panes on its right open one by one, and are given even shares of what is left of the row.
    let mut root = row_of(2);
    root.set_ratio(&[], 0.7);
    root.split(2, 3, Axis::Columns);
    root.split(3, 4, Axis::Columns);
    root.balance_unplaced();
    let sizes = widths(&root);
    assert_eq!(sizes.len(), 4);
    assert_eq!(root.ratio_at(&[]), Some(0.7), "the placed divider did not move");
    // The room that is left is a small number of points, shared by three splits that each round their share to a whole point: a point more for that.
    assert!(spread(&sizes[1..]) <= allowed(3) + 1.0, "the three panes after it are a third each of the rest: {sizes:?}");
}

#[test]
fn a_placed_divider_that_stands_inside_is_kept_and_the_ones_round_it_are_evened() {
    // (1 | 4) | (2 | 3): the divider between 2 and 3 is placed, and the fourth pane opened by splitting the first.
    let mut root = row_of(3);
    root.balance();
    root.set_ratio(&[true], 0.8);
    root.split(1, 4, Axis::Columns);
    root.balance_unplaced();
    assert_eq!(root.ratio_at(&[true]), Some(0.8), "the inner divider keeps the share that was dragged");
    assert_eq!(root.ratio_at(&[]), Some(0.5), "the two halves of the row are even, whatever is placed inside one of them");
    assert_eq!(root.ratio_at(&[false]), Some(0.5), "and so are the two panes that stand where the first was split");
}

#[test]
fn a_divider_that_is_reset_or_equalized_is_free_again() {
    let mut root = row_of(3);
    root.balance();
    root.set_ratio(&[], 0.7);
    assert!(root.reset_ratio(&[]), "the double click on the divider");
    root.split(3, 4, Axis::Columns);
    root.balance_unplaced();
    let sizes = widths(&root);
    assert!(spread(&sizes) <= allowed(4), "a divider that was reset is evened with the rest: {sizes:?}");

    let mut root = row_of(3);
    root.balance();
    root.set_ratio(&[], 0.7);
    root.balance();
    root.split(3, 4, Axis::Columns);
    root.balance_unplaced();
    let sizes = widths(&root);
    assert!(spread(&sizes) <= allowed(4), "Equalize panes takes every mark away: {sizes:?}");
}

#[test]
fn the_mark_goes_with_its_split_through_a_close_and_a_swap_and_a_new_split_has_none() {
    let mut root = row_of(3);
    root.balance();
    root.set_ratio(&[], 0.6);
    // The pane in the middle closes: the first divider is the same split, with the same share, and it is still placed.
    let mut closed = root.clone().remove(2).expect("two panes are left");
    closed.balance_unplaced();
    assert_eq!(closed.ratio_at(&[]), Some(0.6));
    // Two panes trade places: no share moves and neither does the mark.
    let mut swapped = root.swapped(1, 3);
    swapped.balance_unplaced();
    assert_eq!(swapped.ratio_at(&[]), Some(0.6));
    // The pane that stood by the placed divider closes: its split goes with it, and what is left of the row is the inner split, which no hand placed.
    let mut rest = root.clone().remove(1).expect("two panes are left");
    rest.split(3, 4, Axis::Columns);
    rest.balance_unplaced();
    let sizes = widths(&rest);
    assert!(spread(&sizes) <= allowed(3), "three panes, even: {sizes:?}");
    // A pane that opens makes a split of its own, and that one is evened.
    let mut grown = root.clone();
    grown.split(3, 4, Axis::Rows);
    grown.balance_unplaced();
    assert_eq!(grown.ratio_at(&[]), Some(0.6), "the divider that was placed is where it was");
    assert_eq!(grown.ratio_at(&[true, true]), Some(0.5), "a split that opened with the pane is even");
}
