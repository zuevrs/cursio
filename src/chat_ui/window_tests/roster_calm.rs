//! The roster of the agents that a Thread started, over its field, is one card: its head and its list stand a gap of the anatomy apart
//! and no line of one point is between them (there was one, the `dock_divider` that is still where the queued lines meet the card). A
//! card has no line inside it, and the queued strip's line is the piece's own, not a card's: it separates the strip from the card
//! beneath it (`edit_and_revert.rs` reads it).

use super::*;
use crate::design::card as anatomy;

#[gpui_kit::test]
fn the_head_of_the_roster_and_its_first_row_are_a_gap_apart_with_no_line_between_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_with_everything_over_the_card());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
                let boxes = drawn_at(window, cx, width);
                let (card, head, list, first) = (boxes["chat-subagents-card"], boxes["chat-subagents-pill"], boxes["chat-subagents-roster"], boxes["chat-subagent-row-a-1"]);
                assert!((gap(head, list) - anatomy::GAP).abs() < 0.5, "the list is {} under the head, and a gap is {} {when}", gap(head, list), anatomy::GAP);
                assert!((first.1 - list.1).abs() < 0.5, "the first row is the first thing in the list: no room of the list's own above it {when}: {first:?} in {list:?}");
                // The card is its head, the gap and its list, and nothing else: no line of one point between the two.
                assert!(
                    (card.3 - (head.3 + anatomy::GAP + list.3)).abs() < 0.5,
                    "the card is {} high and its parts are {} {} {when}",
                    card.3,
                    head.3,
                    list.3
                );
                assert!(!boxes.keys().any(|name| name.starts_with("chat-subagents-divider")), "no divider is drawn inside the roster {when}");
            })
            .unwrap();
        }
    }
}
