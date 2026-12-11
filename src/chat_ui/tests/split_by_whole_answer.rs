//! Whether an answer is cut into a row for each block is for the whole of it, and not for the part that is in view while its words are let in at a pace. The step of the pace that took
//! what was in view over the size of one row (`SPLIT_BYTES`) cut the answer in the frame it took all that the step added: the one row that was in a box on its way, and the rows of the new
//! blocks, laid out at once. An answer that is longer than a row holds is in rows from its second block on, so what comes after its first block comes as the next block of an answer in
//! rows does, and what the cut is told of the row it replaces (`first_cut_of`) says which of the new rows were in view before.

use super::*;
use crate::chat_ui::code_blocks::{SPLIT_BLOCKS, SPLIT_BYTES, SaidCache};

/// `n` bytes or a little more of words, in one paragraph.
fn paragraph(n: usize) -> String {
    let mut out = String::with_capacity(n + 16);
    let mut at = 0;
    while out.len() < n {
        out.push_str(&format!("word{at} "));
        at += 1;
    }
    out.pop();
    out
}

const FIRST: &str = "The loader reads the whole file at once.";

#[test]
fn an_answer_that_is_longer_than_a_row_holds_is_in_rows_from_its_second_block_whatever_is_in_view_of_it() {
    let text = format!("{FIRST}\n\n{}", paragraph(2 * SPLIT_BYTES));
    let cache = SaidCache::default();
    // The first block is in view and nothing more: one block is one row.
    cache.set_cut(Some((1, FIRST.len())));
    assert!(!ensure_said(&cache, 1, &text).split);
    assert!(ensure_split_said(&cache, 1, &text).is_none());
    // A few words of the second block are in view too, far less than a row holds: it is in rows now, and the one row that was there held one block.
    cache.set_cut(Some((1, FIRST.len() + 2 + 30)));
    let cut = ensure_split_said(&cache, 1, &text).expect("the answer is cut into rows");
    assert_eq!(cut.blocks.len(), 2);
    assert_eq!(cut.first_cut_of, Some(1), "its one row held one block");
    // The next step is no first cut.
    cache.set_cut(Some((1, FIRST.len() + 2 + 90)));
    let next = ensure_split_said(&cache, 1, &text).expect("it stays in rows");
    assert_eq!((next.blocks.len(), next.first_cut_of), (2, None));
    // The rows are the same where all of the answer is in view.
    cache.set_cut(None);
    assert_eq!(ensure_said(&cache, 1, &text).blocks.len(), 2);
}

#[test]
fn an_answer_that_is_not_longer_than_a_row_holds_is_one_row_however_much_of_it_is_in_view() {
    let text = format!("{FIRST}\n\n{}", paragraph(SPLIT_BYTES / 2));
    assert!(text.len() < SPLIT_BYTES);
    let cache = SaidCache::default();
    for bytes in [FIRST.len(), FIRST.len() + 2 + 30, text.len()] {
        cache.set_cut(Some((1, bytes)));
        assert!(!ensure_said(&cache, 1, &text).split, "{bytes} bytes in view");
        assert!(ensure_split_said(&cache, 1, &text).is_none(), "{bytes} bytes in view");
    }
    // Many blocks are rows whatever their size, as they were.
    let many: String = (0..=SPLIT_BLOCKS).map(|at| format!("Block {at}.\n\n")).collect();
    assert!(many.len() < SPLIT_BYTES);
    assert!(ensure_split_said(&RefCell::new(HashMap::new()), 1, &many).is_some());
}

#[test]
fn an_answer_that_is_cut_into_rows_by_what_came_of_it_while_its_blocks_in_view_did_not_change_knows_how_many_blocks_its_one_row_held() {
    // Three blocks are in view, and a text that is more than a row holds comes after them: the answer is in rows now, and the three that were one row are the first three of them.
    let short = format!("{FIRST}\n\nA second block.\n\nA third block.");
    let cache = SaidCache::default();
    assert!(!ensure_said(&cache, 1, &short).split);
    let whole = format!("{short}\n\n{}", paragraph(2 * SPLIT_BYTES));
    cache.set_cut(Some((1, short.len())));
    let cut = ensure_split_said(&cache, 1, &whole).expect("the answer is cut into rows");
    assert_eq!((cut.blocks.len(), cut.first_cut_of), (3, Some(3)));
    // An answer whose rows were never made has none to say it of.
    let fresh = SaidCache::default();
    fresh.set_cut(Some((1, short.len())));
    assert_eq!(ensure_split_said(&fresh, 1, &whole).expect("in rows").first_cut_of, None);
}
