//! The card that asks, in the one anatomy of the cards (`design::card`, the way A of `design11_cards`): its edge is the ring that takes no room
//! and not a border that took a point at every side, so it is as wide as the field under it to the point; its padding is the token's and its
//! parts are a gap apart; its head is the head of the anatomy; and its foot ends at the bottom right with the main button last. Every one of
//! these was another measure before (a border, a gap of 12, a head of 13 over 18), and each is read in a Dark look and in a Light one.

use super::*;
use crate::design::card as anatomy;

type Box4 = (f32, f32, f32, f32);

fn right(at: Box4) -> f32 {
    at.0 + at.2
}

fn bottom(at: Box4) -> f32 {
    at.1 + at.3
}

/// `got` is `want` to the half point; `what` and `when` say which measure and in which look.
fn is(got: f32, want: f32, what: &str, when: &str) {
    assert!((got - want).abs() < 0.5, "{what} is {got} and is to be {want} {when}");
}

/// A window that is at work, with the card of a permission to run a command over its field: a command in a block, and the three buttons.
fn asked_leave(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let mut said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    (guard, handle, view)
}

/// A window that is at work, with a question of two choices that has two notes under it.
fn asked_with_notes(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let said = vec![
        Event::User { text: "choose".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask {
            id: 7,
            what: AskKind::Question,
            title: "Which parser?\n\nThe first note is a quiet line.\n\nThe second note is one more.".into(),
            details: vec![],
            offers: vec!["Hand-written".into(), "nom".into()],
            shape: chat::Shape::default(),
        },
    ];
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_card_that_asks_is_as_wide_as_the_field_under_it_because_its_edge_is_a_ring_that_takes_no_room(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked_leave(cx);
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
                let boxes = drawn_at(window, cx, width);
                let (card, field) = (boxes["chat-ask-1"], boxes["chat-field"]);
                // A border took a point at each side, and the box that a script reads was the room inside it: two points less than the field.
                is(card.0, field.0, "the left edge of the card", &when);
                is(card.2, field.2, "the width of the card", &when);
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn the_parts_of_the_card_that_asks_leave_are_a_gap_apart_and_a_padding_from_its_edge(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked_leave(cx);
    for appearance in [Appearance::Dark, Appearance::Light] {
        let when = format!("in {appearance:?}");
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            let boxes = drawn_at(window, cx, 860.0);
            let (card, shut, code, reject, allow) = (boxes["chat-ask-1"], boxes["chat-ask-1-shut"], boxes["chat-ask-1-code"], boxes["chat-ask-1-2"], boxes["chat-ask-1-0"]);
            // The padding of the anatomy at the top and at the right, where the head ends in its one button.
            is(shut.1 - card.1, anatomy::PAD, "the head's room at the top", &when);
            is(right(card) - right(shut), anatomy::PAD, "the head's room at the right", &when);
            // The parts, a gap apart: the head (its one button is taller than its line, so the button is the head's height), the block, and the
            // foot, which is `PILL` high (it was `CONTROL`, 28, until the foot of the card was the pill of every other foot). A script's box for a
            // button is the line of its label, in the middle of the button, so the foot is read from the sum.
            is(code.1 - bottom(shut), anatomy::GAP, "the room under the head", &when);
            let sum = 2.0 * anatomy::PAD + shut.3 + code.3 + 2.0 * anatomy::GAP + crate::chat_ui::PILL;
            assert!((card.3 - sum).abs() < 1.0, "the card is {} high and is to be {sum}: padding, head, gap, block, gap, foot, padding {when}", card.3);
            // The foot is at the bottom right, and what is main is the last of it.
            is(right(card) - (right(allow) + ask_card::BUTTON_PAD), anatomy::PAD, "the foot's room at the right", &when);
            assert!(right(reject) < allow.0, "Reject is before Allow, which is last {when}");
            let always = boxes["chat-ask-session-1"];
            assert!(right(always) < reject.0, "Always allow is before Reject {when}");
            is(code.0 - card.0, anatomy::PAD, "the block's room at the left", &when);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_head_of_the_card_is_the_head_of_the_anatomy_with_the_notes_for_its_dim_lines(cx: &mut TestAppContext) {
    let (_guard, handle, view) = asked_with_notes(cx);
    for appearance in [Appearance::Dark, Appearance::Light] {
        let when = format!("in {appearance:?}");
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            let boxes = drawn_at(window, cx, 860.0);
            let (card, first) = (boxes["chat-ask-7"], boxes["chat-ask-7-0"]);
            // The question is a line of the head, and each note a dim line under it, with the room that the column between them has; the
            // rows come a gap after the head, and the first of them is the card's padding in from its left edge less the row's own.
            let head = anatomy::HEAD_LINE + 2.0 * (crate::design::XS + anatomy::SUB_LINE);
            is(first.1 - card.1, anatomy::PAD + head + anatomy::GAP, "the first row's place under the head", &when);
        })
        .unwrap();
    }
}
