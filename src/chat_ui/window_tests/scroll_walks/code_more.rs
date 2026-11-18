//! A block of code that gains rows over the view (b2478). A block of more than `CODE_FIRST` lines shows that many with a way under them to the next step (`code_blocks::code_inside`:
//! `Show 400 more lines`), and the step is a change of the height of the row that the block is in, as a card that opens is, but of thousands of points: a run, a thought and a card of a
//! command that open over the view are walked (`d_run_near` and the others of `scroll_walks`), and the step of a long block is walked here the same way. The Thread is the walks' own, and the
//! answer of one of its turns ends in a block of `LONG_LINES` lines, of which `CODE_FIRST` are shown at first.

use super::*;
use crate::chat_ui::code_blocks;

/// The turn whose answer ends in the long block.
const LONG_TURN: usize = 15;

/// How many lines the long block has.
const LONG_LINES: usize = 600;

/// The Thread of the walks, with the long block at the end of the answer of `LONG_TURN`.
fn thread_with_a_long_block() -> Vec<Event> {
    let picture = picture_file("shot.png", 300, 180);
    (0..TURNS)
        .flat_map(|n| {
            let mut turn = one_turn(n, &picture);
            if n == LONG_TURN {
                let end = turn.iter().position(|event| matches!(event, Event::Done { .. })).expect("a turn ends");
                // More words for the answer that was just said: they go on from it, and the block is its last.
                turn.insert(end, said(format!("\n\n{}", code(LONG_LINES)), false));
            }
            turn
        })
        .collect()
}

/// The item that is the answer with the long block, and the id of the block (`code_blocks::part_id`: the block is the last of the answer's parts).
fn the_block(opened: &Opened, cx: &mut TestAppContext) -> (usize, usize) {
    cx.update(|cx| {
        let view = opened.view.read(cx);
        let log = view.terminal.read(cx).chat().expect("the Thread is a chat");
        let item = log
            .items
            .iter()
            .position(|item| matches!(item, Item::Said(text) if text.lines().count() > LONG_LINES))
            .expect("the answer with the long block is in the Thread");
        let parts = view.rows.iter().filter(|entry| entry.ix == item).count();
        assert!(parts > 1, "an answer of this length is a row for each block: {parts}");
        (item, code_blocks::part_id(item, parts - 1))
    })
}

/// The way to the next step of the block is pressed (and, the second time, the way back from it).
fn more_of_it(opened: &Opened, cx: &mut TestAppContext, (item, id): (usize, usize)) {
    cx.update(|cx| opened.view.update(cx, |view, cx| view.toggle(&format!("code-{id}-1"), item, cx)));
}

/// A reader who stands with the long block just over his view (`near`: it is the answer right over the item at the top) or well above it (fourteen items), the next step of the block
/// opened, and 40 frames after it, then shut again and 40 frames more: nothing in sight moves, since the hand gave nothing.
fn above_the_code(cx: &mut TestAppContext, name: &str, near: bool) -> Walk {
    let opened = open_history(cx, BIG, thread_with_a_long_block(), Vec::new(), 400);
    header();
    let block = the_block(&opened, cx);
    let under = block.0 + 1;
    let top = if near { under } else { under + 14 };
    stand_at(&opened, cx, top);
    let at_top = look(&opened, cx).rows.first().map_or(0, |row| row.key.0);
    eprintln!("{name}: the long block is in item {}, the reader's top item is {at_top}", block.0);
    assert!(at_top >= under, "{name}: the answer with the long block is wholly over the view: {at_top} after {under}");
    let both = walk(cx, &opened, name, BIG, 80, PAD_RULES, |k, opened, cx| {
        if k % 40 == 0 {
            more_of_it(opened, cx, block);
        }
        (0.0, false)
    });
    report(&both, &opened, cx);
    both
}

#[gpui_kit::test]
fn the_next_step_of_a_long_block_of_code_opened_just_over_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let done = above_the_code(cx, "d_code_near", true);
    assert!(done.drift >= 4.0, "{}: the step really changed a height over the view, and the list took it up: {}", done.name, done.drift);
    held(&done);
}

#[gpui_kit::test]
fn the_next_step_of_a_long_block_of_code_opened_far_over_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    held(&above_the_code(cx, "d_code_far", false));
}
