//! Where the things of a Thread begin and end, held to the few places that the type allows (`tests/thread_set.rs`, `LEFTS` and `RIGHTS`): each of the
//! states of `thread_scenes` is drawn at 410, 700 and 1100 points and the left edge of every box, card, row and block of it is read from the dump
//! (`thread_dump`) as its distance from the column's left edge, and the right edge of each that fills the column as its distance from the right one.
//! The column's edges are what the rules say (the margin, the room that the strip of the history takes, what is left over in a wide pane), and not what
//! the field drew, so that the field is held to them as the rest are.
//!
//! What each kind of thing is expected to be is `EXPECT`: his box, the card of a question and the field stand at the edge (`box`), the words of a row begin
//! `TEXT_IN` in (`words`), and every box or plate of the column (a row of work, the block of code, a card at the end of a turn) stands at the same edge as
//! his box (`box`, `RUN_INSET` deeper inside an opened run). Every edge that is not where its kind
//! says is printed with the state, the width and the thing; the lint is red while there is one that `KNOWN` does not name.

use super::strip_narrow::Boxes;
use super::thread_dump::{BLOCKS, BULLETS, Dump, Family, Piece, ROWS, WIDTHS, dump, open};
use super::thread_lint::{Known, Offender, hold};
use super::thread_scenes::scenes;
use super::*;
use crate::chat_ui::history_rail;
use crate::chat_ui::tests::thread_set::{Allowed, LEFTS, RIGHTS, TOLERANCE, find, said};

/// Where a kind of thing begins (the names of the places in `LEFTS` that it may begin at) and whether it fills the column to its right edge.
struct Expect {
    family: &'static str,
    lefts: &'static [&'static str],
    fills: bool,
}

const fn expect(family: &'static str, lefts: &'static [&'static str], fills: bool) -> Expect {
    Expect { family, lefts, fills }
}

const EXPECT: &[Expect] = &[
    expect("msg-box-", &["box"], true),
    expect("chat-carried-", &["box"], true),
    expect("chat-field", &["box"], true),
    expect("chat-ask-", &["box"], true),
    expect("chat-said-", &["words"], true),
    expect("chat-prose-", &["words"], true),
    expect("chat-heading-", &["words"], true),
    expect("chat-quote-", &["words"], true),
    expect("chat-list-", &["words"], true),
    expect("chat-bullet-", &["words"], true),
    expect("chat-rule-", &["words"], true),
    expect("chat-code-", &["box"], true),
    expect("chat-call-", &["box"], true),
    expect("chat-details-", &["box"], true),
    expect("chat-visual-preview-", &["box"], true),
    expect("chat-visual-source-", &["box"], true),
    // The card of a plan is a plate as the others are and hangs out to the box's edge (mended to the new fact; it began the words' `TEXT_IN` in, a plate that stood out from the rest).
    expect("chat-plan-", &["box"], true),
    expect("chat-footer-", &["words"], true),
    // The words of a note that is cut stop short of the button that opens the rest.
    expect("chat-note-", &["words"], false),
    // A row of work is as long as its words, or fills the column when it has a body or a path to show.
    expect("chat-thought-", &["box"], false),
    expect("chat-fold-", &["box"], false),
    expect("chat-tool-", &["box", "in a run"], true),
    // What a row of work opens to stands where the row does: `RUN_INSET` deeper inside an opened run (a search of the web and a page that was fetched, one after the other).
    expect("chat-tool-body-", &["box", "in a run"], true),
    expect("chat-input", &["words"], false),
    // The line that says New and the line of a new day run across the column, the rule at its edge; the card of a review is a plate under the words of the answer.
    expect("chat-new-line", &["box"], true),
    expect("chat-day-line-", &["box"], true),
    expect("chat-review-card-", &["box"], true),
    expect("chat-new-folder", &["box"], false),
];

/// What `EXPECT` looks at, besides what the rows, the blocks and the items of a list are.
const EXTRA: &[Family] = &[
    Family::once("chat-field"),
    Family::plain("chat-ask-"),
    Family::plain("chat-tool-body-"),
    // The box of the field's text, whose words begin where the kit's own padding at its side ends (`field::KIT_SIDE`): the first thing of the field is read,
    // and it begins `TEXT_IN` in like every row's, in the empty field, the field of one line, of three, with a file and with the strip of the history. It is the
    // words, and the `+` in the one row, which has the words after it (`edges`).
    Family::once_inset("chat-input", field::KIT_SIDE),
    Family::once("chat-new-folder"),
    Family::once("chat-new-line"),
    Family::plain("chat-day-line-"),
    Family::plain("chat-review-card-"),
];

/// Offenders that are known and not mended. None: the one row of the field begins with the `+` at the text edge, and the words follow it; a new offender is red.
const KNOWN: &[Known] = &[];

fn families() -> Vec<Family> {
    ROWS.iter().chain(BLOCKS).chain(BULLETS).chain(EXTRA).copied().collect()
}

/// The column's left and right edge in a pane `width` points wide where the strip of the history marks `messages` messages, from the rules and not from
/// what was drawn: the margin of each side, the room that the strip takes at the left (`history_rail::gutter_for`: from the first message up and where the
/// pane has no room for it beside the column), and what is left over when the pane is wider than the column, in halves.
fn column(width: f32, messages: usize) -> (f32, f32) {
    let margin = 16.0;
    let gutter = history_rail::gutter_for(messages, Some(width));
    let spare = ((width - 2.0 * margin - gutter - COLUMN) / 2.0).max(0.0);
    (margin + gutter + spare, width - margin - spare)
}

/// Every edge of a Thread that was drawn at one width that `EXPECT` has a place for, and the ones among them that are not at it.
fn edges(scene: &'static str, dump: &Dump) -> (usize, Vec<Offender>) {
    let (left, right) = column(dump.width, dump.marks);
    let (mut measured, mut found) = (0, Vec::new());
    for mut piece in dump.pieces(&families()) {
        let Some(expected) = EXPECT.iter().find(|row| row.family == piece.family) else { continue };
        let places: Vec<Allowed> = LEFTS.iter().copied().filter(|one| expected.lefts.contains(&one.name)).collect();
        measured += 1;
        // The one row of the field begins with the `+` and the words follow it (the owner's A793): what stands at the column's edge is the first thing of the
        // card, so where the `+` stands before the text it is the `+` that is read. The stacked card has the `+` in its bar under the words, and the words begin it.
        if piece.family == "chat-input"
            && let Some((plus, _, width, _)) = dump.square("chat-attach")
            && plus + width <= piece.left
        {
            piece.left = plus;
        }
        let at = piece.left - left;
        if !places.iter().any(|one| (one.pt - at).abs() <= TOLERANCE) {
            found.push(offender(scene, dump.width, "left", &piece, at, said(&places)));
        }
        if expected.fills {
            measured += 1;
            let short = right - piece.right;
            if find(RIGHTS, short, "", "").is_none() {
                found.push(offender(scene, dump.width, "right", &piece, short, said(RIGHTS)));
            }
        }
    }
    (measured, found)
}

fn offender(scene: &'static str, width: f32, level: &'static str, piece: &Piece, pt: f32, allowed: String) -> Offender {
    Offender { scene, width, level, above: piece.name.clone(), below: String::new(), pt, allowed }
}

#[test]
fn every_kind_that_is_measured_is_expected_somewhere_and_expects_places_that_the_set_has() {
    for family in families() {
        assert!(EXPECT.iter().any(|row| row.family == family.prefix), "{} is read from the drawing and has no place in `EXPECT`", family.prefix);
    }
    for row in EXPECT {
        for name in row.lefts {
            assert!(LEFTS.iter().any(|one| one.name == *name), "{} begins at `{name}`, which `LEFTS` has no place called", row.family);
        }
        assert!(families().iter().any(|family| family.prefix == row.family), "{} is expected and nothing reads it", row.family);
    }
    // From a pane's edge to the column: the margin, the strip's room where it has to be at the left, and the half of what the column leaves over.
    // Mended to the new fact (his A1083a, b4001; rule 8): the strip's room is kept from the FIRST message, so one message in a pane that is narrower than the column has all of it, less the
    // margins and that room; a pane with no message has all of it, less the margins.
    assert_eq!(column(700.0, 1), (40.0, 684.0), "one message keeps the strip's room at the left and the margin at the right");
    assert_eq!(column(700.0, 0), (16.0, 684.0), "a pane that is narrower than the column and holds no message has all of it, less the margins");
    let (left, right) = column(1100.0, 1);
    assert_eq!((left, right), (160.0, 940.0), "a wide pane keeps the column of 780 in its middle");
}

/// A drawing that is made by hand, in a pane of 700 (the column is 16 to 684): an edge that stands where the type puts it is not told, and one that is a
/// point in from it is, at its left and at its right; a row of work stands at the column's edge, out of its words, a row inside an opened run of work `rows::RUN_INSET` in, and what a row of a run opens to as far in as the row.
#[test]
fn an_edge_that_is_a_point_off_is_told_and_one_that_stands_where_the_type_puts_it_is_not() {
    let drawn: &[(&str, f32, f32, f32, f32)] = &[
        ("msg-box-0", 16.0, 16.0, 668.0, 40.0),
        ("chat-said-1", 28.0, 70.0, 656.0, 24.0),
        ("chat-said-2", 29.0, 118.0, 655.0, 24.0),
        ("chat-prose-17592186044416", 28.0, 70.0, 655.0, 24.0),
        ("chat-tool-3", 16.0, 150.0, 668.0, 26.0),
        ("chat-tool-4", 16.0 + rows::RUN_INSET, 178.0, 668.0 - rows::RUN_INSET, 26.0),
        ("chat-tool-body-4", 16.0 + rows::RUN_INSET, 206.0, 668.0 - rows::RUN_INSET, 40.0),
        ("chat-fold-5", 16.0, 250.0, 120.0, 26.0),
    ];
    let all: Boxes = drawn.iter().map(|&(name, x, y, w, h)| (name.to_string(), (x, y, w, h))).collect();
    // Mended to the new fact (his A1083a, b4001; rule 8): `marks: 0`, a pane with no message in it, is the one whose column is 16 to 684 as the hand drew it; with a message the strip's room is kept at the left (24 more).
    let (measured, found) = edges("by hand", &Dump { width: 700.0, marks: 0, all, rows: Vec::new() });
    let told: Vec<(&str, &str, f32)> = found.iter().map(|one| (one.level, one.above.as_str(), one.pt)).collect();
    assert_eq!(told, [("right", "chat-prose-17592186044416", 1.0), ("left", "chat-said-2", 13.0)], "only the two that are off are told, from the top: {told:?}");
    assert_eq!(measured, 15, "a left edge for each of the eight, and a right one for each that fills the column but the fold, which is as long as its words");
}

/// The first thing of the field is read at the column's edge: the words, where nothing stands before them, `KIT_SIDE` inside the box that is named for the text (a
/// box that begins 4 points before the text edge is at it); and the `+` where the one row has one, with the words after it (the owner's A793). A `+` that stands in
/// 8 from the column's edge, where the bar's own room puts a control and not where the words of every row begin, is told.
#[test]
fn the_first_thing_of_the_field_is_read_at_the_column_edge_the_words_where_the_kit_puts_them_and_the_plus_before_them() {
    let field_at = |x: f32, plus: Option<f32>| {
        let mut all: Boxes = [("chat-input".to_string(), (x, 700.0, 400.0, 24.0))].into_iter().collect();
        if let Some(plus) = plus {
            all.insert("chat-attach".to_string(), (plus, 700.0, 28.0, 28.0));
        }
        // Mended to the new fact (his A1083a, b4001; rule 8): no message, so no room is kept at the left and the column is 16 to 684, as the hand drew it (see the test above).
        edges("by hand", &Dump { width: 700.0, marks: 0, all, rows: Vec::new() })
    };
    let (measured, found) = field_at(16.0 + 12.0 - field::KIT_SIDE, None);
    assert_eq!((measured, found.len()), (1, 0), "a box that begins 4 before the text edge (the column's 16 and `TEXT_IN` 12) has its words at it: {found:?}");
    let (measured, found) = field_at(16.0 + 12.0 + 28.0 + 4.0, Some(16.0 + 12.0));
    assert_eq!((measured, found.len()), (1, 0), "the `+` at the text edge with the words after it is the field at the column's edge: {found:?}");
    let (_, found) = field_at(16.0 + 8.0 + 28.0 + 4.0, Some(16.0 + 8.0));
    let told: Vec<(&str, f32)> = found.iter().map(|one| (one.level, one.pt)).collect();
    assert_eq!(told, [("left", 8.0)], "a `+` that stands 8 in is told: {told:?}");
    // A `+` that is under the words (the stacked card's bar) is not what the field begins with: the words are, at the same place as before.
    let (_, found) = field_at(16.0 + 8.0 + 28.0 + 4.0, Some(16.0 + 8.0 + 200.0));
    let told: Vec<(&str, f32)> = found.iter().map(|one| (one.level, one.pt)).collect();
    assert_eq!(told, [("left", 44.0)], "a `+` that is not before the text changes nothing: the words that stand 44 in are told: {told:?}");
}

/// Every edge that the drawing of the states of `thread_scenes` has, at 410, 700 and 1100 points, is at a place that the type allows for what it is.
#[gpui_kit::test]
fn every_left_and_right_edge_of_the_thread_is_at_a_place_that_the_type_allows_for_what_it_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut found: Vec<Offender> = Vec::new();
    let (mut states, mut measured) = (0, 0);
    for scene in scenes() {
        states += 1;
        let (_guard, handle, _terminal, view) = open(cx, &scene);
        for width in WIDTHS {
            let drawn = dump(cx, handle, &view, width);
            let (count, offenders) = edges(scene.name, &drawn);
            measured += count;
            found.extend(offenders);
        }
    }
    eprintln!("edges: {states} states at {} widths, {measured} edges read", WIDTHS.len());
    hold("edges", &found, KNOWN);
}
