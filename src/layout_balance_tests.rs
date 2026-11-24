//! `Node::balance`: the shares that make the panes of a tab even, which `autobalance_panes` gives a tab whenever a pane opens or closes
//! (`workspace/autobalance.rs`, item t1 of `build107_rex_p1a_panes_focus_and_fade`). No window: the real tree puts the panes.

use super::*;

const GAP: f32 = 4.0;

fn area() -> Rect {
    Rect::new(0.0, 0.0, 1204.0, 800.0)
}

fn leaf(id: PaneId) -> Node {
    Node::Leaf(id)
}

fn split(axis: Axis, first: Node, second: Node) -> Node {
    Node::Split { axis, ratio: 0.5, placed: false, first: Box::new(first), second: Box::new(second) }
}

/// A row of the panes `1..=count`, made the way the window makes it: each new pane splits the last one.
fn row_of(count: PaneId) -> Node {
    let mut root = leaf(1);
    for id in 2..=count {
        root.split(id - 1, id, Axis::Columns);
    }
    root
}

fn widths(root: &Node) -> Vec<f32> {
    root.layout(area(), GAP).panes.iter().map(|(_, rect)| rect.w).collect()
}

fn heights(root: &Node) -> Vec<f32> {
    root.layout(area(), GAP).panes.iter().map(|(_, rect)| rect.h).collect()
}

/// How far apart the first and the last of `n` panes in a line may be, in points: every split takes its gap from the room of the panes after it, so each pane
/// is a gap's share (`GAP` over the panes still to come) narrower than the one before it; the sum of those is what is allowed, and a point for the arithmetic.
fn allowed(n: usize) -> f32 {
    GAP * (2..n).map(|j| 1.0 / j as f32).sum::<f32>() + 1.0
}

fn spread(sizes: &[f32]) -> f32 {
    let most = sizes.iter().cloned().fold(f32::MIN, f32::max);
    let least = sizes.iter().cloned().fold(f32::MAX, f32::min);
    most - least
}

/// Every ratio of the tree, from the root down, first child before second.
fn ratios(node: &Node, into: &mut Vec<f32>) {
    if let Node::Split { ratio, first, second, .. } = node {
        into.push(*ratio);
        ratios(first, into);
        ratios(second, into);
    }
}

fn all_ratios(node: &Node) -> Vec<f32> {
    let mut out = Vec::new();
    ratios(node, &mut out);
    out
}

/// A tree of `count` panes whose shape and ways are made from `seed` (a small generator of its own: a test needs the same trees every run).
fn shaped(count: PaneId, mut seed: u64) -> Node {
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut root = leaf(1);
    for id in 2..=count {
        let leaves = root.leaves();
        let target = leaves[(next() % leaves.len() as u64) as usize];
        let axis = if next() % 2 == 0 { Axis::Columns } else { Axis::Rows };
        root.split(target, id, axis);
    }
    // The shares that a person's drags would have left, so that balancing has something to undo.
    fn skew(node: &mut Node, next: &mut dyn FnMut() -> u64) {
        if let Node::Split { ratio, first, second, .. } = node {
            *ratio = 0.1 + (next() % 80) as f32 / 100.0;
            skew(first, next);
            skew(second, next);
        }
    }
    skew(&mut root, &mut next);
    root
}

#[test]
fn a_tab_of_one_pane_has_nothing_to_balance() {
    let mut root = leaf(7);
    root.balance();
    assert!(matches!(root, Node::Leaf(7)), "a lone pane stays what it is: {root:?}");
}

// Mended to the new fact: Equalize panes (the key, the menu) is `balance` now, as Rex Beta's even split of a tab is, so it no longer gives every SPLIT a half. What it was is what a
// split gives, and that is what the second half of this test pins: a row of three that nobody balanced is a half and two quarters.
#[test]
fn a_row_of_three_panes_is_a_third_each_where_a_split_gives_the_first_one_half() {
    let mut balanced = row_of(3);
    balanced.balance();
    let sizes = widths(&balanced);
    assert!(spread(&sizes) <= allowed(3), "three panes in a row are as wide as each other: {sizes:?}");
    let unbalanced = row_of(3);
    let sizes = widths(&unbalanced);
    assert!(sizes[0] > 1.9 * sizes[1] && (sizes[1] - sizes[2]).abs() <= 2.0, "a split gives the first of three panes a half and the other two a quarter: {sizes:?}");
}

#[test]
fn twelve_panes_in_a_row_are_as_wide_as_each_other_to_within_their_gaps() {
    let mut root = row_of(12);
    root.balance();
    let sizes = widths(&root);
    assert_eq!(sizes.len(), 12);
    assert!(spread(&sizes) <= allowed(12), "twelve panes in a row: {sizes:?}");
    assert!(spread(&sizes) < 12.0, "that is under a hundredth of the row: {sizes:?}");
}

#[test]
fn twelve_panes_in_a_column_are_as_high_as_each_other() {
    let mut root = leaf(1);
    for id in 2..=12 {
        root.split(id - 1, id, Axis::Rows);
    }
    root.balance();
    let sizes = heights(&root);
    assert!(spread(&sizes) <= allowed(12), "twelve panes in a column: {sizes:?}");
}

#[test]
fn a_pane_beside_a_stack_is_half_and_the_stack_is_the_other_half() {
    let mut root = split(Axis::Columns, leaf(1), split(Axis::Rows, leaf(2), leaf(3)));
    root.balance();
    let layout = root.layout(area(), GAP);
    let (a, b, c) = (layout.rect_of(1).unwrap(), layout.rect_of(2).unwrap(), layout.rect_of(3).unwrap());
    assert!((a.w - b.w).abs() <= 2.0, "the pane and the stack are each half: {a:?} {b:?}");
    assert!((b.h - c.h).abs() <= 2.0 && (b.w - c.w).abs() <= 0.5, "the stack is two panes of the same height: {b:?} {c:?}");
}

#[test]
fn a_stack_beside_a_row_of_two_takes_a_third_of_the_width() {
    let mut root = split(Axis::Columns, split(Axis::Rows, leaf(1), leaf(2)), split(Axis::Columns, leaf(3), leaf(4)));
    root.balance();
    let layout = root.layout(area(), GAP);
    let widths: Vec<f32> = [1, 3, 4].iter().map(|id| layout.rect_of(*id).unwrap().w).collect();
    assert!(spread(&widths) <= allowed(3), "the stack and the two panes beside it are three columns of one width: {widths:?}");
}

#[test]
fn balancing_twice_is_balancing_once_and_no_pane_is_lost_or_moved() {
    for count in [2, 3, 5, 8, 12] {
        for seed in 1..=40u64 {
            let mut root = shaped(count, seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let before = root.leaves();
            root.balance();
            let once = all_ratios(&root);
            root.balance();
            assert_eq!(root.leaves(), before, "the panes are the same, in the same order ({count} panes, seed {seed})");
            assert_eq!(all_ratios(&root), once, "a tree that is balanced is balanced ({count} panes, seed {seed})");
            for ratio in once {
                assert!(ratio > 0.05 && ratio < 0.95, "no pane is shut by it: {ratio} ({count} panes, seed {seed})");
            }
        }
    }
}

#[test]
fn every_pane_of_a_balanced_tree_is_drawn_and_none_is_squeezed_out() {
    for seed in 1..=40u64 {
        let mut root = shaped(12, seed.wrapping_mul(0x2545_f491_4f6c_dd1d));
        root.balance();
        let layout = root.layout(Rect::new(0.0, 0.0, 2400.0, 1600.0), GAP);
        assert_eq!(layout.panes.len(), 12);
        for (id, rect) in &layout.panes {
            assert!(rect.w >= 100.0 && rect.h >= 100.0, "the pane {id} keeps room (seed {seed}): {rect:?}");
        }
    }
}

#[test]
fn a_share_that_was_not_a_number_is_put_right_by_balancing() {
    let mut root = split(Axis::Columns, leaf(1), split(Axis::Rows, leaf(2), leaf(3)));
    if let Node::Split { ratio, second, .. } = &mut root {
        *ratio = f32::NAN;
        if let Node::Split { ratio, .. } = &mut **second {
            *ratio = f32::INFINITY;
        }
    }
    root.balance();
    assert!(all_ratios(&root).iter().all(|ratio| ratio.is_finite() && (0.0..=1.0).contains(ratio)), "{root:?}");
}

#[test]
fn a_row_of_two_hundred_panes_is_balanced_without_running_out_of_stack() {
    let mut root = row_of(200);
    root.balance();
    let ratios = all_ratios(&root);
    assert_eq!(ratios.len(), 199);
    assert!((ratios[0] - 1.0 / 200.0).abs() < 1e-6, "the first of two hundred gets 1/200: {}", ratios[0]);
}
