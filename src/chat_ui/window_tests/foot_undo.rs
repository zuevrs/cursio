//! `Undo off` is said once, as the last chip of the row over the field, and nothing stands under the field (`fix186` t4, b770; research29 Q6, his picture P6: a bare
//! grey word that stood 20 points under the field of every Thread at `~`). The row is where the Thread says its facts (build125); the strip under the field keeps what
//! the person set (the computer, the tools, what was allowed), not a fact that is the same for the whole Thread.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::{How, Quiet, QuietKey};

/// What the engine says when the folder is too big for undo to keep: one of the reasons of the table (`engine::keep::undo_state`).
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the Thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// One turn, with `Undo off` said before it.
fn a_turn_with_undo_off() -> Vec<Event> {
    vec![
        Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) },
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn undo_off_is_a_chip_of_the_row_over_the_field_and_nothing_stands_under_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_with_undo_off());
    handle
        .update(cx, |_, window, cx| {
            for width in [410.0, 700.0, 1100.0] {
                let boxes: Boxes = drawn_at(window, cx, width);
                let (row, chip, field) = (boxes["chat-foot-row"], boxes["chat-foot-chip-undo"], boxes["chat-field"]);
                assert!(inside(chip, row), "at {width}: the chip is in the row: {chip:?} {row:?}");
                // Pinned to the new fact (fix206): the row is ONE line on the field's top edge, half over it (with the working line first), not a row of its own over the field.
                assert!((row.1 + row.3 / 2.0 - field.1).abs() <= 0.5, "at {width}: the row is centred on the field's top edge: {row:?} {field:?}");
                assert!((chip.3 - 24.0).abs() <= 0.5, "at {width}: as high as the other chips of the row: {chip:?}");
                assert!(chip.0 + chip.2 <= width + 0.5, "at {width}: inside the pane: {chip:?}");
                let said_under: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-footer-undo")).collect();
                assert!(said_under.is_empty(), "at {width}: the word is not under the field too: {said_under:?}");
                assert!(!boxes.contains_key("chat-footer-bar"), "at {width}: the strip under the field has nothing in it: {:?}", names_with(&boxes, "chat-footer"));
                assert_eq!(names_with(&boxes, "chat-foot-chip-undo").len(), 1, "at {width}: it is said once");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_thread_whose_undo_works_has_no_such_chip_and_when_the_word_is_taken_away_the_row_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_turn_with_undo_off());
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-foot-chip-undo") && boxes.contains_key("chat-foot-row"), "{:?}", names_with(&boxes, "chat-foot"));
            // A checkpoint was made, so undo works: the engine takes the word away, and the row, which has nothing else to say, is gone.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Quiet { key: QuietKey::Undo, quiet: None }], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert!(!boxes.contains_key("chat-foot-chip-undo"), "{:?}", names_with(&boxes, "chat-foot"));
            assert!(!boxes.contains_key("chat-foot-row"), "a row with no chip is not drawn: {:?}", names_with(&boxes, "chat-foot"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_chip_opens_a_card_over_the_row_that_says_why_and_what_to_do_and_keeps_the_programs_words_under_details(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_undo_off());
    handle
        .update(cx, |_, window, cx| {
            let shut = drawn_at(window, cx, 700.0);
            assert!(!names_with(&shut, "chat-foot-card").iter().any(|name| name.starts_with("chat-foot-card-undo")), "the card is shut: {:?}", names_with(&shut, "chat-foot"));
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-undo", 700.0);
            assert_eq!(view.read(cx).foot_open(), Some("chat-foot-chip-undo"));
            let (card, row) = (open["chat-foot-card"], open["chat-foot-row"]);
            assert!(card.1 + card.3 <= row.1 + 0.5, "the card stands over the row: {card:?} {row:?}");
            let (reason, todo, details) = (open["chat-foot-card-undo-reason"], open["chat-foot-card-undo-todo"], open["chat-foot-card-undo-details"]);
            assert!(reason.1 < todo.1 && todo.1 < details.1, "why, then what to do, then the details: {reason:?} {todo:?} {details:?}");
            assert!(reason.2 <= 421.0 && todo.2 <= 421.0, "a column that reads: {reason:?} {todo:?}");
            for part in [reason, todo, details] {
                assert!(inside(part, card), "{part:?} is in the card {card:?}");
            }
            // A second press on the chip shuts it.
            click_named(window, cx, "chat-foot-chip-undo");
            let again = drawn_at(window, cx, 700.0);
            assert!(!again.contains_key("chat-foot-card") && !again.contains_key("chat-foot-card-undo-reason"), "{:?}", names_with(&again, "chat-foot"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_card_that_is_open_stays_open_with_its_words_when_the_look_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_undo_off());
    let light = Theme::new(Appearance::Light);
    handle
        .update(cx, |_, window, cx| {
            let open = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-undo", 700.0);
            assert!(open.contains_key("chat-foot-card-undo-reason"), "the card is open: {:?}", names_with(&open, "chat-foot"));
            view.update(cx, |view, cx| view.set_theme(light, cx));
            let after = drawn_at(window, cx, 700.0);
            for part in ["chat-foot-card-undo-reason", "chat-foot-card-undo-todo", "chat-foot-card-undo-details"] {
                assert!(after.contains_key(part), "{part} is still drawn after the look changed: {:?}", names_with(&after, "chat-foot"));
            }
        })
        .unwrap();
}

/// A Thread at work with a plan, helpers and two lines that wait, and `Undo off` said before them.
fn busiest_with_undo_off() -> Vec<Event> {
    let mut said = vec![Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) }];
    said.extend(super::foot_height::busiest_at_work());
    said
}

#[gpui_kit::test]
fn the_chip_stands_last_in_the_row_after_the_chips_of_what_the_thread_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, busiest_with_undo_off());
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 1100.0);
            let undo = boxes["chat-foot-chip-undo"];
            let others: Vec<(String, (f32, f32, f32, f32))> =
                boxes.iter().filter(|(name, _)| name.starts_with("chat-foot-chip-") && *name != "chat-foot-chip-undo").map(|(name, at)| (name.clone(), *at)).collect();
            assert!(!others.is_empty(), "the plan, the helpers and the queue have their chips: {:?}", names_with(&boxes, "chat-foot"));
            for (name, at) in &others {
                assert!(undo.0 >= at.0 + at.2 - 0.5, "the word of what is off comes after {name}: {at:?} {undo:?}");
                assert!((undo.1 - at.1).abs() <= 0.5, "in the same row as {name}: {at:?} {undo:?}");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn where_the_row_is_narrow_the_word_is_the_first_to_go_behind_the_count_and_the_card_of_the_count_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_with_undo_off());
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 340.0);
            assert!(boxes.contains_key("chat-foot-chip-more"), "{:?}", names_with(&boxes, "chat-foot"));
            assert!(!boxes.contains_key("chat-foot-chip-undo"), "what is folded is not drawn in the row: {:?}", names_with(&boxes, "chat-foot"));
            let listed = super::foot_height::drawn_with_card(window, cx, &view, "chat-foot-chip-more", 340.0);
            assert!(listed.contains_key("chat-foot-chip-undo"), "the card of the count lists it, as it would stand in the row: {:?}", names_with(&listed, "chat-foot"));
        })
        .unwrap();
}
