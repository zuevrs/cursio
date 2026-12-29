//! The Board after its cards took their numbers from the anatomy of the cards (`build12_cards_flow`, the owner's way A of `design11_cards`): the card is one height (one line of
//! words, a foot as high as a button), nothing of it grows under the pointer, and the quiet acts of a foot, Stop with them, KEEP the faint box that the Board had (the owner's picture
//! of way A shows `Open` boxed). The table of the boxes that this file held (a card at rest, a card that asks, a card open under the pointer, in a window of 1440 by 900) was a pin of
//! LOOK, of sizes and places, and it is gone: the mark of a card became a square of 24 and the line of a card's title 24 high, which
//! moved every box under it by 2. What stays is the logic the table also held, as relations that need no number: what the pointer does to a card, and where its foot stands in it.

use super::height_tests::window_with_threads;
use super::names_tests::{Opened, open};
use super::*;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// The first pane of the window of this file: each test of the Board keeps its own, since what a Thread has written stays with its pane.
const FIRST: PaneId = 910;

/// The height of a foot of a card: the row of its buttons.
const FOOT_ROW: f32 = BUTTONS_H;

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

#[gpui_kit::test]
fn a_card_under_the_pointer_grows_nothing_and_its_foot_is_a_row_of_buttons_over_its_padding(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let opened = window_with_threads(cx, (1440.0, 900.0), FIRST, 1, 1);
    open(cx, &opened);
    all(cx, &opened);
    let at_rest = all(cx, &opened);
    for name in ["overview-card-0", "overview-card-1", "overview-col-working"] {
        assert!(at_rest.contains_key(name), "{name} is not drawn: {:?}", at_rest.keys().collect::<Vec<_>>());
    }

    point_at(cx, &opened, 1);
    let grown = all(cx, &opened);
    // The card at work, and the lane that holds it, are the same box with the pointer on the card: its foot has the buttons of its state in the row the foot has at rest.
    for name in ["overview-card-1", "overview-col-working"] {
        let (before, now) = (at_rest[name], grown[name]);
        assert!(now.iter().zip(before).all(|(now, before)| (now - before).abs() <= 0.5), "{name} was {before:?} at rest and is {now:?} under the pointer");
    }
    for name in ["board-open-1", "board-stop-1"] {
        let word = grown.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", grown.keys().collect::<Vec<_>>()));
        assert!((word[3] - FOOT_ROW).abs() <= 0.5, "the foot is a row of {FOOT_ROW}: {name} is {word:?}");
        // The foot ends the card's padding over its bottom, which is what the card's height said it would.
        let card = grown["overview-card-1"];
        assert!((word[1] + word[3] - (card[1] + card[3] - CARD_PAD)).abs() <= 0.5, "{name} ends `CARD_PAD` over the card's bottom: {word:?} in {card:?}");
    }
    // Open comes first and Stop, the card's main act, after it, as they did.
    assert!(grown["board-open-1"][0] < grown["board-stop-1"][0], "Open then Stop: {:?} {:?}", grown["board-open-1"], grown["board-stop-1"]);
    assert_eq!(grown["board-open-1"][1], grown["board-stop-1"][1], "the two stand on one row");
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
    let source = crate::testkit::tree::read("src/workspace/overview/trays.rs");
    let drawn = source.split("#[cfg(test)]\nmod tests {").next().expect("the file has a part before its tests");
    assert!(!drawn.contains("design::divider("), "the cards of the Board have no line across them: the parts are told apart by the air between");
    // The card is its padding, its title, ONE line of words and a foot as high as a button, with the air between, and nothing grows under
    // the pointer (MENDED, `design23` o2: it grew by 83 with its foot, and the open part had 25 points over the model).
    assert_eq!(REST_H, 2.0 * CARD_PAD + TITLE_H + design::XS + SUMMARY_H + design::SM + FOOT_H);
    assert_eq!(FOOT_H, BUTTONS_H, "a button that comes into the foot moves nothing");
}

#[test]
fn the_numbers_of_the_cards_of_the_board_are_those_of_the_anatomy_where_they_are_equal() {
    assert_eq!((CARD_PAD, TRAY_PAD, CARD_GAP_Y, BUTTONS_H), (anatomy::PAD, anatomy::PAD, anatomy::GAP, anatomy::ROW));
    // What is not equal is left as it was, and said: the card of a helper has 10 and not the 12 of a card, and a step in.
    assert_eq!((KID_PAD, KID_INDENT), (10.0, 12.0));
}
