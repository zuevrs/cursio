//! The `Always allow` of a permission in the panes that a person has: in a pane of 700 points it says what it covers (``Always allow `cargo test` this
//! session``) beside `Reject` and `Allow`, in one line; in a pane of 410 points it says how long it lasts (`Always allow this session`); in a pane of 360 points it is the plain button it was,
//! where it was, and no button is cut by the edge of the card. The card's width that the words are fitted to (`ChatView::ask_across`) is the width the card is drawn at.
//! MENDED to the new fact: a card that holds what it covers in no line says how long it lasts before it gives up for the plain words (`always_words`), so the pane of 410 is no longer plain.

use super::permit_card::{BUTTONS, asked, drawn_with_card_of, inner, inside_to_a_point, pill};
use super::*;

/// Cards as wide as those of the panes of 360, 410 and 700 points (a card is the pane less 84: the pane's border and margins, the Thread's). A pane of 300
/// is a card of 216, which no window can be drawn at (the narrowest the existing tests draw is 276): the pure tests of `always_words` have it.
const PANES: [(f32, f32); 3] = [(360.0, 276.0), (410.0, 326.0), (700.0, 616.0)];

#[gpui_kit::test]
fn the_button_says_what_it_covers_in_the_panes_of_410_and_700_and_is_the_plain_button_at_360_with_no_button_cut(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let mut plain_width = None;
        for (pane, card) in PANES {
            let boxes = drawn_with_card_of(window, cx, card);
            let when = format!("a pane of {pane} points, a card of {card}");
            let inside_of = inner(boxes["chat-ask-1"]);
            for name in BUTTONS {
                let label = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn in {when}: {:?}", names_with(&boxes, "chat-ask-")));
                // To the whole point, as the check of the same card in `permit_card` is: the buttons of a card of 276 points end a point under the room that holds them (the lines over them are not whole points high).
                assert!(inside_to_a_point(pill(label), inside_of), "{name} is cut by the card's edge in {when}: {:?} in {inside_of:?}", pill(label));
            }
            let (always, reject, allow) = (boxes[BUTTONS[0]], boxes[BUTTONS[1]], boxes[BUTTONS[2]]);
            // Reject and Allow stay together, side by side, a gap apart, in every pane.
            assert!((reject.1 - allow.1).abs() < 0.5, "Reject and Allow are in one line in {when}: {reject:?} {allow:?}");
            assert!(reject.0 < allow.0 && ((allow.0 - ask_card::BUTTON_PAD) - (reject.0 + reject.2 + ask_card::BUTTON_PAD) - crate::design::card::GAP).abs() < 0.5, "and a gap apart in {when}");
            // The room that the words are fitted to is the room that the card has.
            let across = view.read(cx).ask_across().expect("the Thread was measured");
            assert!((across - inside_of.2).abs() < 1.0, "the card is told {across} points of inside and is {} in {when}", inside_of.2);
            if pane < 400.0 {
                // The plain button: the same words at the same size in the narrowest pane.
                let width = *plain_width.get_or_insert(always.2);
                assert!((always.2 - width).abs() < 0.5, "the plain button is {width} wide and is {} in {when}", always.2);
            } else {
                let plain = plain_width.expect("a narrow pane came first");
                assert!(always.2 > 2.0 * plain, "the button says more than the plain one in {when}: {} wide where the plain one is {plain}", always.2);
                // MENDED to the new fact: only the wide pane holds the three buttons in one line. In the middle pane the words that say how long it lasts do not fit in the line with the other two, and
                // stand under them (no button is cut by the card's edge there: the check above holds in every pane).
                if pane >= 600.0 {
                    assert!((always.1 - reject.1).abs() < 0.5 && always.0 + always.2 < reject.0, "in the one line, at the left of Reject, in {when}: {always:?} {reject:?}");
                }
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_is_told_the_width_it_is_drawn_at_in_a_wide_window_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 1400.0);
        let inside_of = inner(boxes["chat-ask-1"]);
        assert!((inside_of.2 - (COLUMN - 24.0)).abs() < 1.0, "the card is as wide as the column holds: {inside_of:?}");
        let across = view.read(cx).ask_across().expect("the Thread was measured");
        assert!((across - inside_of.2).abs() < 1.0, "told {across}, drawn {}", inside_of.2);
    })
    .unwrap();
}
