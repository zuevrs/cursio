//! Tabs carried as one block (`others_before`, `block_at`, `block_order`, `b3347`): where the marked tabs land when one of them is dragged, and the order that makes. The numbers
//! are of the places of the tabs, so they are read here without a window; `workspace/block_drag_window_tests.rs` has the strip and the list that draw and drop it.

use super::*;

/// The flags of a row of `len` tabs of which the first `pinned` are pinned.
fn flags(pinned: usize, len: usize) -> Vec<bool> {
    (0..len).map(|ix| ix < pinned).collect()
}

#[test]
fn the_tabs_before_a_boundary_are_counted_without_the_block() {
    // Tabs 0..6, the block is 1 and 3: at the start nothing stands before, and at the end the four that stay do.
    assert_eq!(others_before(&[1, 3], 0), 0);
    assert_eq!(others_before(&[1, 3], 1), 1, "tab 0 stands before the boundary at 1");
    assert_eq!(others_before(&[1, 3], 2), 1, "tab 1 is in the block");
    assert_eq!(others_before(&[1, 3], 4), 2);
    assert_eq!(others_before(&[1, 3], 6), 4);
    assert_eq!(others_before(&[], 5), 5, "no block takes nothing away");
}

#[test]
fn one_tab_lands_where_clamp_move_puts_it_for_every_place_and_every_row_of_pins() {
    // The block of one is the old rule: a tab carried from `from` onto the chip at `target` stands at `clamp_move`'s place, which is also how many of the others are before it.
    for len in 1..=7 {
        for pins in 0..=len {
            let pinned = flags(pins, len);
            for from in 0..len {
                for target in 0..len {
                    let boundary = target + usize::from(target > from);
                    assert_eq!(
                        block_at(&pinned, &[from], boundary),
                        clamp_move(&pinned, from, target),
                        "len {len}, {pins} pinned, from {from} onto {target}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_block_lands_after_the_chip_it_is_carried_forward_onto_and_before_the_one_it_is_carried_back_onto() {
    // Tabs a b c d e (0..5), the block is b c (1, 2) and c (2) is the one carried.
    let pinned = flags(0, 5);
    // Onto e: forward, so the block stands after e: all three others are before it.
    assert_eq!(block_at(&pinned, &[1, 2], 4 + 1), 3);
    // Onto d: after d, so a and d are before it.
    assert_eq!(block_at(&pinned, &[1, 2], 3 + 1), 2);
    // Onto a: back, so before a.
    assert_eq!(block_at(&pinned, &[1, 2], 0), 0);
}

#[test]
fn a_block_of_pinned_tabs_stays_among_the_pinned_and_one_of_the_rest_among_the_rest() {
    // Five tabs, the first two pinned.
    let pinned = flags(2, 5);
    // The pinned tab 0 with the pinned tab 1: nothing else is pinned, so the block can only be first.
    assert_eq!(block_at(&pinned, &[0, 1], 5), 0);
    // Tabs 3 and 4 (not pinned) let go at the very start are after the two pinned.
    assert_eq!(block_at(&pinned, &[3, 4], 0), 2);
    // A block of one pinned tab among two pinned tabs and three others goes no further than after the other pinned one.
    assert_eq!(block_at(&pinned, &[0], 5), 1);
    assert_eq!(block_at(&pinned, &[1], 0), 0);
}

#[test]
fn the_block_stands_together_in_its_own_order_and_the_others_keep_theirs() {
    assert_eq!(block_order(6, &[1, 3], 0), [1, 3, 0, 2, 4, 5]);
    assert_eq!(block_order(6, &[1, 3], 2), [0, 2, 1, 3, 4, 5]);
    assert_eq!(block_order(6, &[1, 3], 4), [0, 2, 4, 5, 1, 3]);
    // The order of the places given is not the order made: the block keeps the order its tabs had.
    assert_eq!(block_order(6, &[3, 1], 2), [0, 2, 1, 3, 4, 5]);
    // A place past the others is the end; a place that is not a tab is let go of.
    assert_eq!(block_order(4, &[0, 1], 99), [2, 3, 0, 1]);
    assert_eq!(block_order(4, &[1, 9], 0), [1, 0, 2, 3]);
}

#[test]
fn a_block_let_go_where_it_stands_makes_the_order_it_had() {
    // Tabs 0..6, the block is 2 and 3: with two tabs before it, it is where it was; so is a block of tabs that stand apart, when the others between them are counted.
    let identity: Vec<usize> = (0..6).collect();
    assert_eq!(block_order(6, &[2, 3], 2), identity);
    assert_eq!(block_order(6, &[0, 1], 0), identity);
    assert_eq!(block_order(6, &[4, 5], 4), identity);
    // Tabs that stand apart come together: 1 and 3 with one other before them stand at 1 and 2.
    assert_eq!(block_order(6, &[1, 3], 1), [0, 1, 3, 2, 4, 5]);
}

#[test]
fn the_places_and_the_order_agree_for_every_block_of_a_short_row() {
    // For every block and every boundary, the tab that stands first of the block in the new order has exactly `block_at` of the others before it.
    let len = 5;
    for mask in 1_u32..(1 << len) {
        let block: Vec<usize> = (0..len).filter(|ix| mask & (1 << ix) != 0).collect();
        let pinned = flags(0, len);
        for boundary in 0..=len {
            let at = block_at(&pinned, &block, boundary);
            let order = block_order(len, &block, at);
            let first = order.iter().position(|ix| block.contains(ix)).expect("the block is in the order");
            assert_eq!(first, at, "block {block:?} at boundary {boundary}");
            assert!(order[first..first + block.len()].iter().all(|ix| block.contains(ix)), "the block is together in {order:?}");
            let mut sorted = order.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..len).collect::<Vec<_>>(), "every tab once");
        }
    }
}
