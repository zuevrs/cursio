//! The working pill and the chips over the field stand in ONE place (fix206; the owner's question of 2026-11-05, "why is the pill on the chat at one time and
//! above it at another", and his way A of the same day): on the card's top edge, half over it, in ONE line, the pill first and the chips after it. The line is
//! no row of the foot and takes no height, so nothing moves when a chip comes or goes. Before this the pill was a lip on the edge while no chip was there and
//! jumped into a row of its own above the card, with air under it, as soon as one came, and a pane that had no room for the row lifted the Thread by its height.
//! Mended to the new fact (build326, his A948e of 2026-11-17): the line is ONE strip that stands ON the field's top edge (its bottom edge is the field's top edge, which
//! `files_strip_docked` pins), and the pill and the chips are centred in it, half way between its own line and the field's top edge, not on the edge itself.
//!
//! No agent runs: the Thread is told by hand.

use super::edit_and_revert::Boxes;
use super::follow_and_line::{hear, thread_at_work};
use super::follow_idle::{moment, moved};
use super::files_strip_docked::{strip_middle, STRIP_SIDE};
use super::foot_height::drawn_in;
use super::*;
use crate::chat::{Quiet, QuietKey};

/// The widths at which the line is looked at, and the heights of a pane that is not tall and of one that is (`rest::TALL`: from there a Thread at work rests
/// its end half way up the pane). 200 is the narrowest pane there is a picture of: the line is 144 wide there, and the working line (116 kept) and `+N` need
/// 162, so the working line gives way and nothing hangs over the card's right side.
const WIDTHS: [f32; 5] = [200.0, 300.0, 410.0, 700.0, 1100.0];
const HEIGHTS: [f32; 2] = [560.0, 836.0];

/// What the engine says when the folder is too big for undo to keep: the word `Undo off`, for which no chip comes (fix227, the owner's A612; it was the first chip of these
/// tests).
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the Thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// A plan of seven steps of which three are done (the chip `Plan 3/7`), and a long answer after it, so that the plan's own row is out of sight and the plan
/// is over the field as a chip.
fn a_plan_and_a_long_answer() -> Vec<Event> {
    let step = |what: &str, status: StepStatus| Step { what: what.into(), status };
    vec![
        Event::Plan {
            steps: vec![
                step("Look at the code", StepStatus::Done),
                step("Read the tests", StepStatus::Done),
                step("Write the plan", StepStatus::Done),
                step("Change the parser", StepStatus::Doing),
                step("Change the printer", StepStatus::Pending),
                step("Run the tests", StepStatus::Pending),
                step("Write the notes", StepStatus::Pending),
            ],
        },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
    ]
}

/// The window a Thread at work is drawn in, `width` by `height` points, three times: with the pill alone over the card, after `Undo off` has been said (no chip comes for it since
/// fix227, so the line is the pill alone again), and after a plan has come too. Each is read once what eases in has come and the live line has had its moment, as a person who looks
/// a moment later reads it.
fn the_chips_come(cx: &mut TestAppContext, width: f32, height: f32) -> [Boxes; 3] {
    let _clock = crate::widgets::step_clock_in_test();
    // The pill is drawn where the line under the last row does not say the work (A933a): while the agent waits for its provider, which is told again after the long answer
    // (a word ends the wait).
    let (_guard, handle, terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(thread_at_work(10)));
    effort_card_frames::bring_to_front(cx, handle);
    let settle = |cx: &mut TestAppContext| {
        moment(cx, 300);
        cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width, height)).expect("the window is open");
        moment(cx, 800);
        cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width, height)).expect("the window is open")
    };
    let alone = settle(cx);
    hear(cx, handle, &terminal, &view, vec![Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) }]);
    let with_undo = settle(cx);
    hear(cx, handle, &terminal, &view, super::pill_goes::with_the_pill(a_plan_and_a_long_answer()));
    let with_plan = settle(cx);
    [alone, with_undo, with_plan]
}

/// Whether two boxes are one box, to half a point.
fn same(one: (f32, f32, f32, f32), other: (f32, f32, f32, f32)) -> bool {
    (one.0 - other.0).abs() < 0.5 && (one.1 - other.1).abs() < 0.5 && (one.2 - other.2).abs() < 0.5 && (one.3 - other.3).abs() < 0.5
}

/// Where the middle of a box is, from the top of the window.
fn middle(at: (f32, f32, f32, f32)) -> f32 {
    at.1 + at.3 / 2.0
}

/// The pill stands where it stood and the card where it was, and the Thread has the room it had, when a chip comes: the line has no height of its own, so
/// nothing is lifted for it, in a pane that has room under the end of the Thread and in one that has none. (Mended to the new fact, fix227: `Undo off` is said first and is
/// no chip, so it is in the list to pin that the word moves nothing at all; the plan is the chip that comes.)
#[gpui_kit::test]
fn the_pill_and_the_card_do_not_move_by_a_point_when_a_chip_comes_and_the_line_takes_no_room_from_the_thread(cx: &mut TestAppContext) {
    for height in HEIGHTS {
        for width in WIDTHS {
            let [alone, with_undo, with_plan] = the_chips_come(cx, width, height);
            let when = format!("{width} wide, {height} high");
            for (chip, boxes) in [("Undo off", &with_undo), ("Plan 3/7", &with_plan)] {
                let (was, now) = (alone["chat-edge"], boxes["chat-edge"]);
                assert!(
                    (now.0 - was.0).abs() < 0.5 && (now.1 - was.1).abs() < 0.5 && (now.3 - was.3).abs() < 0.5,
                    "{when}: the pill moved when {chip} came, from x {} y {} high {} to x {} y {} high {}",
                    was.0,
                    was.1,
                    was.3,
                    now.0,
                    now.1,
                    now.3
                );
                assert!(same(alone["chat-field"], boxes["chat-field"]), "{when}: the card moved when {chip} came: {:?} -> {:?}", alone["chat-field"], boxes["chat-field"]);
                assert!(
                    same(alone["chat-transcript"], boxes["chat-transcript"]),
                    "{when}: the Thread's box changed when {chip} came, so the line took room from it: {:?} -> {:?}",
                    alone["chat-transcript"],
                    boxes["chat-transcript"]
                );
            }
            // `Undo off` tells the Thread nothing, so no row of it may be anywhere else: the room is where the end of the Thread rests, and it is not given up.
            assert_eq!(moved(&alone, &with_undo), Vec::<String>::new(), "{when}: a row of the Thread moved when `Undo off` came");
        }
    }
}

/// The pill and the chips are centred in the strip that stands on the card's top edge (mended to the new fact, build326: they were centred on the edge), the pill is first
/// and the chips follow in the order of the row, a gap apart, all inside the card's width: one line, whatever it holds.
#[gpui_kit::test]
fn the_pill_and_every_chip_stand_on_the_cards_top_edge_in_one_line_the_pill_first(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let [alone, with_undo, with_plan] = the_chips_come(cx, width, 836.0);
        // Mended to the new fact (fix227): `Undo off` is said and no chip comes, so only the plan brings chips (`has_chips`).
        for (what, boxes, has_chips) in [("the pill alone", &alone, false), ("Undo off said, no chip", &with_undo, false), ("a plan, after Undo off", &with_plan, true)] {
            let when = format!("{width} wide, with {what}");
            let (card, pill) = (boxes["chat-field"], boxes["chat-edge"]);
            // To three quarters of a point and not to a half (build326), kept as it was: layout puts a box on a whole point. The row under the strip's own line is 26 since A1013c (it was 27,
            // so a pill of 26 or a chip of 24 stood half a point from its middle): the pill fills it and a chip of 24 has a point over and under it, so nothing is half a point out now.
            assert!((middle(pill) - strip_middle(card)).abs() <= 0.75, "{when}: the pill's middle is {} from the middle of the strip: {pill:?} on {card:?}", middle(pill) - strip_middle(card));
            // Mended to the new fact (A1013c): the strip keeps 8 points at each end (`STRIP_SIDE`), it kept S3 (12).
            assert!((pill.0 - (card.0 + STRIP_SIDE)).abs() < 0.5, "{when}: the line is STRIP_SIDE in from the card's left side, and the pill is its first thing: {pill:?} on {card:?}");
            let chips: Vec<(String, (f32, f32, f32, f32))> =
                boxes.iter().filter(|(name, _)| name.starts_with("chat-foot-chip-")).map(|(name, at)| (name.clone(), *at)).collect();
            assert_eq!(chips.is_empty(), !has_chips, "{when}: the chips are there where they were told and not before: {chips:?}");
            for (name, at) in &chips {
                assert!((middle(*at) - strip_middle(card)).abs() <= 0.75, "{when}: {name} is centred {} from the middle of the strip: {at:?} on {card:?}", middle(*at) - strip_middle(card));
                // The gap of 8 that was held here is a gap of the window, so it is deleted with the row's gap (8 to 4, Cursor's own, pack_composer_chips_like_cursor_1128; rule 8): what is held is the order.
                assert!(pill.0 + pill.2 <= at.0 + 0.5, "{when}: {name} comes after the pill, clear of it: {pill:?} {at:?}");
                assert!(at.0 + at.2 <= card.0 + card.2 - STRIP_SIDE + 0.5, "{when}: {name} ends STRIP_SIDE before the card's right side: {at:?} on {card:?}");
            }
            if let Some(row) = boxes.get("chat-foot-row") {
                // Mended to the new fact (pack_composer_popups_like_cursor_1127): the row stands over the card, not on it; its height was a number of the old band and is not held.
                assert!(row.1 + row.3 <= card.1 + 0.5, "{when}: the row stands over the card: {row:?} on {card:?}");
                assert!(same((row.0, 0.0, row.2, 0.0), (card.0, 0.0, card.2, 0.0)), "{when}: the line is as wide as the card: {row:?} on {card:?}");
            }
        }
        assert!(!with_plan.contains_key("chat-foot-chip-undo") && !with_undo.contains_key("chat-foot-chip-undo"), "{width}: `Undo off` has no chip, with a plan or without one");
        // The line is as wide as the card less 8 points at each end (12 before A1013c), and the pill keeps 116 of it. Mended to the new fact (fix227): with `Undo off` no longer a chip after it the plan
        // alone fits beside the pill from 300 points and nothing is folded (it was behind `+2` there while the word stood after it: the two chips and the count did not fit); at 200
        // the line is too short for the plan beside the pill, so it is behind `+1`, in the one line.
        if width >= 300.0 {
            assert!(with_plan.contains_key("chat-foot-chip-plan") && !with_plan.contains_key("chat-foot-chip-more"), "{width}: the plan is a chip of the line and nothing is folded: {:?}", names_with(&with_plan, "chat-foot"));
        } else {
            assert!(with_plan.contains_key("chat-foot-chip-more") && !with_plan.contains_key("chat-foot-chip-plan"), "{width}: what does not fit is behind `+N`, in the one line: {:?}", names_with(&with_plan, "chat-foot"));
        }
    }
}
