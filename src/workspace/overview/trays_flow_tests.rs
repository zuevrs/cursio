//! The measure of the Board after its cards took their numbers from the anatomy of the cards (`build12_cards_flow`, the owner's way A of
//! `design11_cards`): NOTHING of it moved. Since `design23` (o2) the card is one height (104: one line of words, a foot as high as a button)
//! and its boxes below are MENDED to that, over each line that moved; the List's are as they were. The Board already was the calm way; what changed is where its numbers live (the corners, the padding,
//! the room between the parts), that the open part of a card has no line of a point across it (the room of the line is kept, so that every
//! height that was counted is the height that is drawn), and that the quiet acts of a foot, Stop with them, KEEP the faint box that the Board had (the owner's picture of way A shows `Open` boxed). The boxes
//! below are the ones that the code measured BEFORE the change, on the commit this slice began from (`549965e9`), in a window of 1440 by 900:
//! the lanes and their heads, a card at rest, a card that asks (open at rest, with its decision in it), a card open under the pointer and the
//! rows of the List. They are literals on purpose: a number that is read from the constants again would follow a constant that moved.

use super::height_tests::window_with_threads;
use super::names_tests::{Opened, open};
use super::*;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// The first pane of the window of this file: each test of the Board keeps its own, since what a Thread has written stays with its pane.
const FIRST: PaneId = 910;

/// The Board, a card that asks (tab 0) and a card at work (tab 1): name, then x, y, width and height. MENDED to the new fact (`design23`,
/// o2): a card is 104 high (one line of words, a foot as high as a button), the decision of the card that asks is under its foot (190 with
/// it, the model line and the steps are gone from it), and the lane with no card is folded into its head, with no well of its own.
const BOARD: &[(&str, [f32; 4])] = &[
    // The three decisions of the card that asks stand along the bottom of the card, as the library's buttons did: only the card's height moved.
    ("board-choose-0-0", [62.0, 294.0, 85.0, 28.0]),
    ("board-choose-0-1", [183.0, 294.0, 101.0, 28.0]),
    ("board-choose-0-2", [320.0, 294.0, 51.0, 28.0]),
    // The card that asks has its decision under its foot; the one at work is a card, 104 high.
    ("overview-card-0", [36.0, 144.0, 432.0, 190.0]),
    ("overview-card-1", [504.0, 144.0, 432.0, 104.0]),
    // The lanes are wells that end where their last card does, under heads of 36; a lane with no card is the head alone.
    ("overview-col-needs-input", [24.0, 136.0, 456.0, 210.0]),
    ("overview-col-working", [492.0, 136.0, 456.0, 124.0]),
    ("overview-col-idle-done", [960.0, 136.0, 456.0, 0.0]),
    ("overview-head-needs-input", [24.0, 100.0, 456.0, 36.0]),
    ("overview-head-working", [492.0, 100.0, 456.0, 36.0]),
    ("overview-head-idle-done", [960.0, 100.0, 456.0, 36.0]),
];

/// The card at work with the pointer on it: the same box, and the lane that holds it the same. It grew by 83 before (`design23`, o2).
const POINTED: &[(&str, [f32; 4])] = &[("overview-card-1", [504.0, 144.0, 432.0, 104.0]), ("overview-col-working", [492.0, 136.0, 456.0, 124.0])];

/// The foot of that card: Open and Stop stand on one row of 28 at the card's padding over its bottom, in the row the foot has at rest.
const FOOT: &[(&str, f32, f32)] = &[("board-open-1", 208.0, 28.0), ("board-stop-1", 208.0, 28.0)];

/// The List, the same two cards as rows of 64 under their heads.
const LIST: &[(&str, [f32; 4])] = &[
    ("board-choose-0-0", [801.0, 154.0, 85.0, 28.0]),
    ("board-choose-0-1", [922.0, 154.0, 101.0, 28.0]),
    ("board-choose-0-2", [1059.0, 154.0, 51.0, 28.0]),
    ("overview-card-0", [304.0, 136.0, 832.0, 64.0]),
    ("overview-card-1", [304.0, 252.0, 832.0, 64.0]),
];

/// The pointer comes onto the card of the tab at `ix`: its foot has the buttons of its state, and the card is as high as it was.
fn point_at(cx: &mut TestAppContext, opened: &Opened, ix: usize) {
    opened.2.update(cx, |ws, cx| {
        let id = ws.tabs[ix].id;
        ws.overview.as_ref().expect("the overview is open").inbox.point(id, true);
        cx.notify();
    });
    all(cx, opened);
    all(cx, opened);
}

/// Every box of the overview and of the buttons of its cards, by name.
fn all(cx: &mut TestAppContext, opened: &Opened) -> BTreeMap<String, [f32; 4]> {
    let mut all = popover_kit::spots(cx, opened.1, "overview-");
    all.extend(popover_kit::spots(cx, opened.1, "board-"));
    all
}

/// Each box of `expected` is where it was, to half a point.
fn is_where_it_was(measured: &BTreeMap<String, [f32; 4]>, expected: &[(&str, [f32; 4])], what: &str) {
    for (name, was) in expected {
        let now = measured.get(*name).unwrap_or_else(|| panic!("{what}: {name} is not drawn: {:?}", measured.keys().collect::<Vec<_>>()));
        assert!(now.iter().zip(was).all(|(now, was)| (now - was).abs() <= 0.5), "{what}: {name} was {was:?} and is {now:?}");
    }
}

#[gpui_kit::test]
fn the_board_is_as_big_and_stands_where_it_did_before_its_cards_took_their_numbers_from_the_anatomy(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let opened = window_with_threads(cx, (1440.0, 900.0), FIRST, 1, 1);
    open(cx, &opened, ViewMode::Board);
    all(cx, &opened);
    is_where_it_was(&all(cx, &opened), BOARD, "the Board at rest");

    point_at(cx, &opened, 1);
    let grown = all(cx, &opened);
    is_where_it_was(&grown, POINTED, "the card at work under the pointer");
    for (name, top, height) in FOOT {
        let word = grown.get(*name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", grown.keys().collect::<Vec<_>>()));
        assert!((word[1] - top).abs() <= 0.5 && (word[3] - height).abs() <= 0.5, "the foot is a row of {height} at {top}: {name} is {word:?}");
        // The foot ends the card's padding over its bottom, which is what the card's height said it would.
        let card = grown["overview-card-1"];
        assert!((word[1] + word[3] - (card[1] + card[3] - CARD_PAD)).abs() <= 0.5, "{name} ends `CARD_PAD` over the card's bottom: {word:?} in {card:?}");
    }
    // Open comes first and Stop, the card's main act, after it, as they did.
    assert!(grown["board-open-1"][0] < grown["board-stop-1"][0], "Open then Stop: {:?} {:?}", grown["board-open-1"], grown["board-stop-1"]);

    open(cx, &opened, ViewMode::List);
    all(cx, &opened);
    is_where_it_was(&all(cx, &opened), LIST, "the List");
}

#[test]
fn the_quiet_acts_of_a_foot_and_stop_keep_their_faint_box_and_the_act_to_do_is_the_primary_button() {
    use widgets::Kind::{Primary, Secondary};
    // The act that is the thing to do is the one filled button of the card.
    for act in [Act::Answer, Act::Ship, Act::FixCi, Act::FixReview, Act::Archive, Act::Merge] {
        assert_eq!(foot_kind(act, true), Primary, "{act:?} is what the card is for");
    }
    // Every quiet act keeps the box the Board's card showed in the owner's picture of way A (`Open` in its faint box), and so does Stop
    // although it is the main act of a card at work: it ends the work and is not the next step of it, and its red is the caller's.
    for act in [Act::Resume, Act::Diff] {
        assert_eq!(foot_kind(act, false), Secondary, "{act:?} is a quiet button in its faint box");
    }
    assert_eq!(foot_kind(Act::Stop, true), Secondary, "Stop is a quiet button, in the red of what cannot be undone");
    assert_eq!(foot_kind(Act::Stop, false), Secondary);
}

#[test]
fn a_card_has_no_line_across_it_and_is_its_parts_with_a_foot_as_high_as_a_button() {
    // The part of the file that draws the Board is what comes before its tests.
    let source = include_str!("trays.rs");
    let drawn = source.split("#[cfg(test)]\nmod tests {").next().expect("the file has a part before its tests");
    assert!(!drawn.contains("design::divider("), "the cards of the Board have no line across them: the parts are told apart by the air between");
    // The card is its padding, its title, ONE line of words and a foot as high as a button, with the air between, and nothing grows under
    // the pointer (MENDED, `design23` o2: it grew by 83 with its foot, and the open part had 25 points over the model).
    assert_eq!(REST_H, 2.0 * CARD_PAD + TITLE_H + design::XS + SUMMARY_H + design::SM + FOOT_H);
    assert_eq!(FOOT_H, BUTTONS_H, "a button that comes into the foot moves nothing");
    assert_eq!(REST_H, 104.0, "the card of the window of this file, with the pointer on it or not");
}

#[test]
fn the_numbers_of_the_cards_of_the_board_are_those_of_the_anatomy_where_they_are_equal() {
    assert_eq!((TRAY_CORNER, CARD_CORNER), (anatomy::CORNER, anatomy::CORNER_IN), "a lane has the corner of a card that stands alone, and a card in it one step inside");
    assert_eq!((CARD_PAD, TRAY_PAD, CARD_GAP_Y, BUTTONS_H), (anatomy::PAD, anatomy::PAD, anatomy::GAP, anatomy::ROW));
    // What is not equal is left as it was, and said: the card of a helper has 10 and not the 12 of a card, and a step in.
    assert_eq!((KID_PAD, KID_INDENT), (10.0, 12.0));
}
