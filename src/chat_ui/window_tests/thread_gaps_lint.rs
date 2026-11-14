//! The room between the things of a Thread, held to the numbers that the type allows (`tests/thread_set.rs`): each state of `thread_scenes`
//! is drawn at 410, 700 and 1100 points and every gap that the drawing has is read from the boxes of the dump (`thread_dump`) and told by its level.
//!
//! - `row`: from one thing of the list to the next, line to line (a row of work is read without the point that its box has over and under it).
//! - `block`: from one block of an answer to the next; a heading has room of its own over it.
//! - `item`: from one item of a list that Cursio draws to the next.
//! - `dock`: from what stands over the field to the field (the starters that hung under it are gone: fix394).
//! - `width`: a gap that is not the same at every width, which a number of the type cannot be: the type has no number that depends on the width.
//!
//! Every gap outside its set is printed with the state, the width and the two things; the lint is red while there is one that `KNOWN` does not name.

use super::thread_dump::{BLOCKS, Dump, Family, Piece, ROWS, WIDTHS, block_of, dump, number_after, open};
use super::thread_lint::{Known, Offender, hold};
use super::thread_scenes::scenes;
use super::*;
use crate::chat_ui::tests::thread_set::{Allowed, BLOCK_GAPS, BULLET_GAPS, DOCK_GAPS, ROW_GAPS, TOLERANCE, find, said};
use std::collections::{BTreeMap, BTreeSet};

/// What stands over the field: the card that asks and the row of the empty Thread (where it is held).
const DOCK: &[Family] = &[
    Family::plain("chat-ask-"),
    Family::once("chat-field"),
    Family::once("chat-new-folder"),
    Family::once("chat-new-where"),
    Family::once("chat-new-agent"),
];

/// Offenders that are known and not mended: the two rooms round the card of a review, which is a card of the window's anatomy and stands in the column of the answer
/// it is of.
const KNOWN: &[Known] = &[
    Known {
        scene: "review_card",
        width: 0.0,
        level: "row",
        above: "chat-said-2",
        below: "chat-review-card-1",
        pt: 32.0,
        why: "the card stands `S2` under the copy line of the answer it is of (the column's gap, `reviewer::card`), which is 24 tall: 32 from the answer's last line, where the \
              row after an answer stands 28 (`STRIP_GAP`); to make it 28 is to move a card that was drawn by its own anatomy, which is for him to say",
    },
    Known {
        scene: "review_card",
        width: 0.0,
        level: "row",
        above: "chat-review-card-1",
        below: "chat-footer-3",
        pt: 8.0,
        why: "the last card carries `S2` under it so that the card of the changes that follows it is 8 from it and never touches it (`reviewer::card::under`); the set has no 8 \
              between rows, and the card is no row of the list but a child of the answer's",
    },
];

/// One gap that was read from the drawing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Gap {
    pub level: &'static str,
    pub above: String,
    pub below: String,
    pub pt: f32,
}

/// The things that stand in the flow of the list, from the top: a row of the list (its answer as far as its last block, its tool as far as the end of
/// what it opened) and the line that stands under the last of them while the agent works. A thing that is not tall (the end of a turn that has nothing to
/// show is a mark that takes no room) is none of them.
fn flow(dump: &Dump) -> Vec<Piece> {
    let mut pieces = dump.pieces(ROWS);
    // The line that says New and the line of a new day stand over the row that they are of, and the card of a review stands under the answer that it is of.
    pieces.extend(dump.pieces(&[Family::once("chat-live-line"), Family::once("chat-new-line"), Family::plain("chat-day-line-"), Family::plain("chat-review-card-")]));
    for piece in &mut pieces {
        if let Some(item) = number_after(&piece.name, "chat-said-") {
            for block in dump.blocks_of(item) {
                piece.bottom = piece.bottom.max(block.bottom);
            }
        }
        if let Some(at) = number_after(&piece.name, "chat-tool-")
            && let Some((_, y, _, h)) = dump.square(&format!("chat-tool-body-{at}"))
        {
            piece.bottom = piece.bottom.max(y + h);
        }
        // The steps of a plan stand inside the card's border.
        if let Some(at) = number_after(&piece.name, "chat-plan-")
            && let Some((_, y, _, h)) = dump.square(&format!("chat-plan-steps-{at}"))
        {
            piece.bottom = piece.bottom.max(y + h + 1.0);
        }
        // The two buttons under a plan that was decided (`plan_door`) are a line of the plan's row, 4 under its border (the row's own gap): the row ends under
        // them, and the answer after it stands 14 under that, as it does under a card that has no buttons (design47: its height is part of the row's).
        if let Some(at) = number_after(&piece.name, "chat-plan-")
            && let Some((_, y, _, h)) = dump.square(&format!("chat-plan-door-{at}"))
        {
            piece.bottom = piece.bottom.max(y + h);
        }
    }
    pieces.retain(|piece| piece.height() > 0.01);
    pieces.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.bottom.total_cmp(&b.bottom)).then(a.name.cmp(&b.name)));
    pieces
}

/// The pieces that stand on one line of the page are one piece, from the first to the end of the last.
fn bands(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut bands: Vec<Piece> = Vec::new();
    for piece in pieces {
        match bands.last_mut() {
            Some(last) if (last.top - piece.top).abs() < 0.01 && (last.bottom - piece.bottom).abs() < 0.01 => last.right = last.right.max(piece.right),
            _ => bands.push(piece),
        }
    }
    bands
}

fn between(level: &'static str, pieces: &[Piece]) -> Vec<Gap> {
    pieces.windows(2).map(|pair| Gap { level, above: pair[0].name.clone(), below: pair[1].name.clone(), pt: pair[1].top - pair[0].bottom }).collect()
}

/// Every gap of a Thread that was drawn at one width.
pub(super) fn gaps(dump: &Dump) -> Vec<Gap> {
    let mut found = between("row", &flow(dump));
    let answers: BTreeSet<usize> = dump.pieces(BLOCKS).iter().filter_map(|piece| block_of(&piece.name)).map(|(answer, _)| answer).collect();
    for answer in answers {
        found.extend(between("block", &dump.blocks_of(answer)));
    }
    for list in dump.lists() {
        found.extend(between("item", &list));
    }
    found.extend(between("dock", &bands(dump.pieces(DOCK))));
    found
}

fn set_of(level: &str) -> &'static [Allowed] {
    match level {
        "row" => ROW_GAPS,
        "block" => BLOCK_GAPS,
        "item" => BULLET_GAPS,
        _ => DOCK_GAPS,
    }
}

/// The gaps of a Thread that was drawn by hand, from the boxes of what it names.
fn drawn_by_hand(boxes: &[(&str, f32, f32, f32, f32)]) -> Dump {
    Dump { width: 700.0, marks: 1, all: boxes.iter().map(|&(name, x, y, w, h)| (name.to_string(), (x, y, w, h))).collect(), rows: Vec::new() }
}

#[test]
fn the_gaps_are_read_between_the_lines_and_not_between_the_boxes_that_hang_over_them() {
    // A line of a run and two calls: boxes of 26 on a pitch of 28, which are lines of 24 on a pitch of 28, 4 apart. The end of a turn that shows nothing
    // is a mark and takes no room; the card of a plan is named by what is inside its border, and the answer after it stands 14 under the border.
    let run = drawn_by_hand(&[
        ("chat-fold-1", 20.0, 69.0, 100.0, 26.0),
        ("chat-tool-1", 36.0, 97.0, 648.0, 26.0),
        ("chat-tool-3", 36.0, 125.0, 648.0, 26.0),
        ("chat-footer-4", 28.0, 164.0, 656.0, 0.0),
        ("chat-plan-5", 29.0, 165.0, 654.0, 38.0),
        ("chat-said-6", 28.0, 218.0, 656.0, 24.0),
    ]);
    let read: Vec<(&str, String, f32)> = gaps(&run).into_iter().map(|gap| (gap.level, gap.below, gap.pt)).collect();
    assert_eq!(
        read,
        vec![("row", "chat-tool-1".to_string(), 4.0), ("row", "chat-tool-3".to_string(), 4.0), ("row", "chat-plan-5".to_string(), 14.0), ("row", "chat-said-6".to_string(), 14.0)],
        "the lines are 4 apart, the mark is none of them, and the border of the card is part of the card"
    );
    // The two buttons under a plan that was decided: the border of the card ends at 204, the buttons are 4 under it and 24 tall, and the answer after
    // the row stands 14 under the buttons, not 42 under the card.
    let door = drawn_by_hand(&[("chat-plan-5", 29.0, 165.0, 654.0, 38.0), ("chat-plan-door-5", 29.0, 208.0, 654.0, 24.0), ("chat-said-6", 28.0, 246.0, 656.0, 24.0)]);
    let read: Vec<(&str, String, f32)> = gaps(&door).into_iter().map(|gap| (gap.level, gap.below, gap.pt)).collect();
    assert_eq!(read, vec![("row", "chat-said-6".to_string(), 14.0)], "the buttons are a line of the plan's row, and the row's gap is read under them");
    // The blocks of an answer: a heading stands 24 under what is over it, and the block under a heading stands 4 under it; a paragraph has neither.
    let id = |at: usize| code_blocks::part_id(1, at);
    let (prose, heading, next) = (format!("chat-prose-{}", id(0)), format!("chat-heading-{}", id(1)), format!("chat-prose-{}", id(2)));
    let blocks = drawn_by_hand(&[(&prose, 28.0, 70.0, 656.0, 24.0), (&heading, 28.0, 118.0, 656.0, 25.0), (&next, 28.0, 147.0, 656.0, 24.0)]);
    let read = gaps(&blocks);
    assert_eq!(read.iter().map(|gap| (gap.level, gap.pt)).collect::<Vec<_>>(), vec![("block", 24.0), ("block", 4.0)]);
    assert!(find(set_of("block"), read[0].pt, &read[0].above, &read[0].below).is_some(), "room over a heading is the heading's own");
    assert!(find(set_of("block"), read[0].pt, &read[1].above, &read[1].below).is_none(), "and the same room over a paragraph is not");
    assert!(find(set_of("block"), read[1].pt, &read[1].above, &read[1].below).is_some(), "the paragraph under a heading stands 4 under it");
    assert!(find(set_of("block"), 16.0, &read[1].above, &read[1].below).is_none(), "and not a block gap: the room under a heading is the heading's");
    // Two items of a list, and the card that asks over the field.
    let list = drawn_by_hand(&[
        (&format!("chat-bullet-{}", code_blocks::item_id(id(1), 0)), 28.0, 110.0, 656.0, 24.0),
        (&format!("chat-bullet-{}", code_blocks::item_id(id(1), 1)), 28.0, 142.0, 656.0, 24.0),
        ("chat-ask-9", 16.0, 5748.0, 668.0, 192.0),
        ("chat-ask-9-0", 28.0, 5792.0, 644.0, 32.0),
        ("chat-field", 16.0, 5948.0, 668.0, 44.0),
    ]);
    assert_eq!(gaps(&list).iter().map(|gap| (gap.level, gap.pt)).collect::<Vec<_>>(), vec![("item", 8.0), ("dock", 8.0)], "the parts of the card are none of the dock");
}

/// Every gap that the drawing of the states of `thread_scenes` has, at 410, 700 and 1100 points, is one of the numbers of the set of its level, and the same at every width.
#[gpui_kit::test]
fn every_gap_between_rows_blocks_and_items_is_a_number_that_the_type_allows_and_the_same_at_every_width(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut found: Vec<Offender> = Vec::new();
    let (mut states, mut measured) = (0, 0);
    for scene in scenes() {
        states += 1;
        let (_guard, handle, _terminal, view) = open(cx, &scene);
        let mut across: BTreeMap<(&'static str, String, String), Vec<f32>> = BTreeMap::new();
        for width in WIDTHS {
            let drawn = dump(cx, handle, &view, width);
            for gap in gaps(&drawn) {
                measured += 1;
                let set = set_of(gap.level);
                if find(set, gap.pt, &gap.above, &gap.below).is_none() {
                    found.push(Offender { scene: scene.name, width, level: gap.level, above: gap.above.clone(), below: gap.below.clone(), pt: gap.pt, allowed: said(set) });
                }
                across.entry((gap.level, gap.above, gap.below)).or_default().push(gap.pt);
            }
        }
        for ((level, above, below), pts) in across {
            let (least, most) = pts.iter().fold((f32::MAX, f32::MIN), |(least, most), &pt| (least.min(pt), most.max(pt)));
            if pts.len() > 1 && most - least > TOLERANCE {
                found.push(Offender { scene: scene.name, width: 0.0, level: "width", above, below, pt: most - least, allowed: format!("the same at every width, within {TOLERANCE} ({level})") });
            }
        }
    }
    eprintln!("gaps: {states} states at {} widths, {measured} gaps read", WIDTHS.len());
    hold("gaps", &found, KNOWN);
}
