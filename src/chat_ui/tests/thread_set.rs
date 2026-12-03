//! The numbers that a gap or an edge of the Thread may be: the one place where they are written down, each with its reason. The two lints that read
//! the drawing (`window_tests/thread_gaps_lint.rs` for the room between rows, blocks and items, `window_tests/thread_edges_lint.rs` for where they
//! begin and end) hold every measured number to a set from here and print each one that is outside it, so a number that the type table moves (the
//! top of `chat_ui.rs`, `list_slots.rs`) moves the set with it, and a row or a block that is drawn at a number that is in no set is a gap that
//! nobody chose. A new number is a new row here, with the reason it is wanted; the count of each set is pinned below so that it cannot grow by
//! the way. A lint never widens a set to pass: a gap that is outside it is mended in the drawing, or is listed in the lint's own table of what is
//! known (and shown to a person) until it is.

use super::*;

/// How far two numbers may be apart and be the same one: the Thread is laid out in halves of a point.
pub(in crate::chat_ui) const TOLERANCE: f32 = 0.5;

/// How far a box that is drawn for a row of work stands out of the row's line, above and under it: it is `TOOL_BOX`, a point more than the line
/// of the prose on each side, so that it is easy to hit, and the list takes `PROSE_LINE_DRAWN` of it (`my(-1)`). The lints measure the room
/// between the lines, which is what the list lays out, and not between the boxes that overlap it.
pub(in crate::chat_ui) const OVERHANG: f32 = (rich::TOOL_BOX - PROSE_LINE_DRAWN) / 2.0;

/// One number that is allowed, what it is called in the tables of the type, and why it is wanted.
#[derive(Clone, Copy, Debug)]
pub(in crate::chat_ui) struct Allowed {
    pub pt: f32,
    pub name: &'static str,
    pub why: &'static str,
    /// The thing that the box under the gap has to be (the start of its name) for the number to be allowed there, or none for any.
    pub before: Option<&'static str>,
    /// The thing that the box over the gap has to be (the start of its name) for the number to be allowed there, or none for any.
    pub after: Option<&'static str>,
}

const fn allowed(pt: f32, name: &'static str, why: &'static str) -> Allowed {
    Allowed { pt, name, why, before: None, after: None }
}

/// The room between one thing of the list and the next that stands under it, row to row, from the line of the one to the line of the other
/// (a row of work is read without the point that its box has over and under it, `OVERHANG`).
pub(in crate::chat_ui) const ROW_GAPS: &[Allowed] = &[
    allowed(0.0, "flush", "a row that ends a turn takes no room (`Kind::End`), and a note and the line of what failed stand against each other"),
    allowed(S1, "S1", "inside a run of work: the line and its calls, and the calls among themselves (`Work` after `Work`, and the group's `--step-gap`)"),
    allowed(list_slots::NOTE, "NOTE", "a note stands this far from the row it is made of (`list_slots::NOTE`)"),
    // The line of the agent at work hangs `live_line::AIR` under the end of the row above it, and that is `STEP` itself since the work lines went to Cursor's pitch (his A1188: a row of
    // 24 and a gap of 14, 38 from top to top), so it has no number of its own here any more: it was 12 (b2492), a row of this set that only the live line spoke for.
    allowed(list_slots::STEP, "STEP", "the room between rows, and the room the live line hangs under the row above it (`live_line::AIR` is this number): Cursor's `AGENT_TRANSCRIPT_ROW_GAP_PX`, 14 (`list_slots::STEP`)"),
    allowed(list_slots::STRIP_HANG, "STRIP_HANG", "the copy line hangs under an answer, and what takes no room of its own stands under the line (`list_slots::STRIP_HANG`)"),
    allowed(
        list_slots::STRIP_GAP,
        "STRIP_GAP",
        "the room above a row that follows an older answer: the line's `STRIP_HANG` and `STRIP_AIR` of air (`list_slots::STRIP_GAP`), the air that a line inside a turn has (`BLOCK_GAP`), \
         chosen so that nothing moves when a row comes after the last answer",
    ),
];

/// The room between two blocks of one answer: a paragraph, a list, a heading, a rule, a block of code, a quotation, a call or a fold.
///
/// A row that names what is over it or under it speaks for the pairs that it names (`find`): the block under a heading is `HEADING_AFTER` from it and no
/// other number, a list under a paragraph is `LIST_BEFORE` from it, what follows a list is `LIST_AFTER` from it, and the general row, the block gap, is for the pairs that no row names.
pub(in crate::chat_ui) const BLOCK_GAPS: &[Allowed] = &[
    Allowed {
        pt: HEADING_AFTER,
        name: "HEADING_AFTER",
        why: "the block under a heading belongs to it, so it stands `S1` under it and not a block gap: Cursor's `heading-after`, 4 (a heading under a heading too: a subtitle)",
        before: None,
        after: Some("chat-heading-"),
    },
    Allowed {
        pt: LIST_BEFORE,
        name: "LIST_BEFORE",
        why: "a list stands a step under the paragraph that brings it in (`The steps:`), so that the two read as one: Cursor's `list-before`, 8, the room between the items of the list",
        before: Some("chat-list-"),
        after: Some("chat-prose-"),
    },
    allowed(BLOCK_GAP, "BLOCK_GAP", "Cursor's `--conversation-block-gap`, the same between the rows of a long answer as between the blocks of a short one"),
    Allowed {
        pt: LIST_AFTER,
        name: "LIST_AFTER",
        why: "what follows a list stands a little further off than a block follows a block, so that the list is closed off before the words go on: Cursor's `--conversation-list-after-gap`, 18 (a heading after a list keeps its own room, `HEADING_BEFORE`, which this row does not let through at 18)",
        before: None,
        after: Some("chat-list-"),
    },
    Allowed {
        pt: HEADING_BEFORE,
        name: "HEADING_BEFORE",
        why: "a heading has `S2` of its own above it, so that it stands nearer the words that it heads than the words that it follows (Cursor has none: 16 over it)",
        before: Some("chat-heading-"),
        after: None,
    },
];

/// The room between two items of one list that Cursio draws.
pub(in crate::chat_ui) const BULLET_GAPS: &[Allowed] = &[allowed(LIST_GAP, "LIST_GAP", "Cursor's list item gap, a step of the S scale (`LIST_GAP`)")];

/// The room between what stands over the field and the field: a card of a question, the row that says where the Thread is held. (The starters that
/// hung under the field, a step of the turn's rhythm from it and a step from one another, are gone for every agent: fix394.)
pub(in crate::chat_ui) const DOCK_GAPS: &[Allowed] = &[
    Allowed {
        pt: foot_card::GAP,
        name: "GAP",
        why: "a card docked over the field stands `foot_card::GAP` from it, one number for every card of the place (Cursor's `--agent-conversation-composer-top-overlay-gap`)",
        before: Some("chat-field"),
        after: Some("chat-ask-"),
    },
    allowed(S2, "S2", "the row of the empty Thread stands a step over the field"),
];

/// Where a box or the words of a row begin, as the distance from the column's left edge (the field's, which is where his box stands).
pub(in crate::chat_ui) const LEFTS: &[Allowed] = &[
    allowed(0.0, "box", "his box, every card and plate of the column (a row of work, the block of code, the changes) and the field stand at the column's own left edge"),
    // Mended to the new fact (b4872; rule 8): the rows inside an opened run stood a step in (`S4`, 16) and have stood at the edge itself since f84e9b08b; they stand `rows::RUN_INSET` in now, which is what
    // Cursor's panel has (its `Collapsible` sets the panel's `margin-inline-start` to 3), and so the place moved from 16 to 3 and is in order before the words'.
    allowed(rows::RUN_INSET, "in a run", "the rows inside an opened run of work stand `rows::RUN_INSET` in from the edge of the run's own plates, so that they read as under the line and not as a part of it"),
    allowed(user_box::TEXT_IN, "words", "the words of every row begin `user_box::TEXT_IN` in: where the words of his box and of the field begin"),
];

/// Where a box that fills the column ends, as the distance from the column's right edge.
pub(in crate::chat_ui) const RIGHTS: &[Allowed] = &[allowed(0.0, "column", "a box that fills the column ends at the column's own right edge, which is the field's")];

/// The allowed number that `pt` is, within `TOLERANCE`, for a gap that stands under a thing whose name begins `above` and over one whose name begins
/// `below`. The rows that speak for the pair are the ones whose `after` and `before` it meets, and where some of them name more of it than the others
/// (a row that names the thing above and the thing below, or one of them, against the general row that names neither) only the ones that name most
/// are read: a number that is for a pair is the pair's, and the general row does not let another through.
pub(in crate::chat_ui) fn find(set: &[Allowed], pt: f32, above: &str, below: &str) -> Option<Allowed> {
    let speaks = |one: &&Allowed| one.after.is_none_or(|start| above.starts_with(start)) && one.before.is_none_or(|start| below.starts_with(start));
    let names = |one: &Allowed| usize::from(one.after.is_some()) + usize::from(one.before.is_some());
    let most = set.iter().filter(speaks).map(names).max()?;
    set.iter().filter(speaks).filter(|one| names(one) == most).copied().find(|one| (one.pt - pt).abs() <= TOLERANCE)
}

/// A set as a line of words, for what a lint prints.
pub(in crate::chat_ui) fn said(set: &[Allowed]) -> String {
    set.iter().map(|one| format!("{} ({})", one.pt, one.name)).collect::<Vec<_>>().join(", ")
}

#[test]
fn the_sets_hold_the_numbers_of_the_type_table_and_each_has_its_reason() {
    for set in [ROW_GAPS, BLOCK_GAPS, BULLET_GAPS, DOCK_GAPS, LEFTS, RIGHTS] {
        assert!(set.windows(2).all(|pair| pair[0].pt < pair[1].pt), "a set is in order, each number once: {}", said(set));
        for one in set {
            assert!(!one.name.is_empty() && one.why.len() > 20, "a number is written down with the reason that it is wanted: {one:?}");
        }
    }
    for (what, number, set) in [
        ("S1", S1, ROW_GAPS),
        ("the note's room", list_slots::NOTE, ROW_GAPS),
        ("the row gap", list_slots::STEP, ROW_GAPS),
        ("the line of the copy strip", list_slots::STRIP_HANG, ROW_GAPS),
        ("the room a strip leaves", list_slots::STRIP_GAP, ROW_GAPS),
        ("the block gap", BLOCK_GAP, BLOCK_GAPS),
        ("the list gap", LIST_GAP, BULLET_GAPS),
        ("the box of a row of work", user_box::TEXT_IN - user_box::OUTDENT, LEFTS),
    ] {
        assert!(find(set, number, "", "").is_some(), "{what} ({number}) is in its set: {}", said(set));
    }
    // The two rooms that a heading gives are for the pair that each is for, so they are looked for there (`find` reads a row that names a pair for that pair only).
    for (what, number, above, below) in [
        ("the room under a heading", HEADING_AFTER, "chat-heading-", "chat-prose-"),
        ("the room over a heading", HEADING_BEFORE, "chat-prose-", "chat-heading-"),
        ("the room under a paragraph that brings a list in", LIST_BEFORE, "chat-prose-", "chat-list-"),
        ("the room under a list", LIST_AFTER, "chat-list-", "chat-prose-"),
    ] {
        assert!(find(BLOCK_GAPS, number, above, below).is_some(), "{what} ({number}) is in its set, for {above} and {below}: {}", said(BLOCK_GAPS));
    }
    assert_eq!(OVERHANG, 1.0, "the box of a row of work is a point out of its line on each side");
    // A new number is a new row, and a person who adds one changes the count here on purpose.
    assert_eq!(
        (ROW_GAPS.len(), BLOCK_GAPS.len(), BULLET_GAPS.len(), DOCK_GAPS.len(), LEFTS.len(), RIGHTS.len()),
        (6, 5, 1, 2, 3, 1),
        "the sets are small: a number that is new has its reason written in its set"
    );
}

/// What the list gives a row to stand under what comes before it can be none of the numbers that the set has not: the one place that makes the room between
/// rows (`list_slots::gap_above`, and the room that a hanging copy line asks for) is read for every kind of thing that can follow every other.
#[test]
fn every_room_that_the_list_gives_a_row_is_a_number_of_the_set() {
    use list_slots::Kind;
    let kinds = [Kind::User, Kind::Voice, Kind::Work, Kind::Card, Kind::End, Kind::Note];
    for before in std::iter::once(None).chain(kinds.iter().copied().map(Some)) {
        for kind in kinds {
            for starts in [false, true] {
                let gap = list_slots::gap_above(before, kind, starts);
                assert!(find(ROW_GAPS, gap, "", "").is_some(), "{kind:?} after {before:?} (first of a turn: {starts}) has {gap} over it, which is no number of the set: {}", said(ROW_GAPS));
            }
        }
    }
}

#[test]
fn a_gap_is_found_in_its_set_within_half_a_point_and_a_heading_alone_has_room_over_it() {
    assert!(find(BLOCK_GAPS, 16.4, "chat-prose-", "chat-prose-").is_some() && find(BLOCK_GAPS, 15.4, "chat-prose-", "chat-prose-").is_none(), "half a point is the same number, a point is not");
    assert!(find(BLOCK_GAPS, 24.0, "chat-prose-", "chat-heading-").is_some(), "a heading has room of its own over it");
    assert!(find(BLOCK_GAPS, 24.0, "chat-prose-", "chat-prose-").is_none(), "a paragraph does not");
    assert!(find(ROW_GAPS, 30.5, "chat-note-", "chat-note-").is_none(), "2.5 points over the room that a strip leaves is none of the numbers");
}

/// A row that names the pair is the pair's: the block under a heading is 4 from it and the general block gap does not let 16 through there, nor the room
/// that a heading has over it let 24 through under a paragraph.
#[test]
fn the_block_under_a_heading_is_held_to_the_rooms_that_a_heading_gives_and_not_to_the_general_block_gap() {
    for below in ["chat-prose-", "chat-list-", "chat-code-", "chat-quote-", "chat-rule-"] {
        assert!(find(BLOCK_GAPS, HEADING_AFTER, "chat-heading-", below).is_some(), "{below} stands {HEADING_AFTER} under a heading");
        assert!(find(BLOCK_GAPS, BLOCK_GAP, "chat-heading-", below).is_none(), "and not a block gap under it: {below}");
    }
    // MENDED to the new fact (the zone of the rows, S12-09): a list is not in the loop for the block gap any more, what stands under it is `LIST_AFTER` from it (the next test).
    for above in ["chat-prose-", "chat-list-", "chat-code-", "chat-rule-", "chat-quote-", "chat-call-", "chat-details-"] {
        if above != "chat-list-" {
            assert!(find(BLOCK_GAPS, BLOCK_GAP, above, "chat-prose-").is_some(), "a block gap stands under {above}");
        }
        assert!(find(BLOCK_GAPS, HEADING_BEFORE, above, "chat-heading-").is_some(), "a heading has its own room over it, under {above}");
        assert!(find(BLOCK_GAPS, BLOCK_GAP, above, "chat-heading-").is_none(), "and not the plain block gap: {above}");
        assert!(find(BLOCK_GAPS, HEADING_AFTER, above, "chat-prose-").is_none(), "the room under a heading is for the block under a heading only: {above}");
    }
}

/// The list under a paragraph is 8 from it and not a block gap; under a heading it is the heading's 4, and under every other block, a quotation, code or a rule, it is a block gap.
#[test]
fn a_list_is_held_to_the_room_that_a_paragraph_gives_it_and_to_the_block_gap_under_the_other_blocks() {
    assert!(find(BLOCK_GAPS, LIST_BEFORE, "chat-prose-", "chat-list-").is_some(), "a list stands {LIST_BEFORE} under the paragraph that brings it in");
    assert!(find(BLOCK_GAPS, BLOCK_GAP, "chat-prose-", "chat-list-").is_none(), "and not a block gap under it");
    assert!(find(BLOCK_GAPS, LIST_BEFORE, "chat-prose-", "chat-prose-").is_none(), "the step is for a list: a paragraph under a paragraph is a block gap");
    // MENDED to the new fact (the zone of the rows, S12-09): a list under a list is under a list, and stands `LIST_AFTER` from it and not a block gap.
    for above in ["chat-quote-", "chat-code-", "chat-rule-", "chat-call-", "chat-details-"] {
        assert!(find(BLOCK_GAPS, BLOCK_GAP, above, "chat-list-").is_some(), "a list stands a block gap under {above}");
        assert!(find(BLOCK_GAPS, LIST_BEFORE, above, "chat-list-").is_none(), "and not the step of a paragraph: {above}");
    }
    assert!(find(BLOCK_GAPS, LIST_AFTER, "chat-list-", "chat-list-").is_some() && find(BLOCK_GAPS, BLOCK_GAP, "chat-list-", "chat-list-").is_none(), "a list under a list stands what a list leaves under it");
    assert!(find(BLOCK_GAPS, HEADING_AFTER, "chat-heading-", "chat-list-").is_some() && find(BLOCK_GAPS, LIST_BEFORE, "chat-heading-", "chat-list-").is_none(), "under a heading it is the heading's room");
}
