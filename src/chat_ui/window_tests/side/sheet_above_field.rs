//! The sheet of the card of a side, which a pane under 480 points has in place of a card, stands above the Thread's own field and its send button as
//! the card of a pane with room does (`layout::sheet_foot`, `over_the_field`): a person who asked on the side can still write to the Thread and send it,
//! and the Thread's field is not hidden under a second one. No agent runs: the side is told by hand.

use super::asking_states::{QUESTION, ask, names, up, works};
use super::*;

/// Whether two boxes (x, y, width, height) share a point.
fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

#[gpui_kit::test]
fn the_sheet_of_a_narrow_pane_ends_above_the_threads_field_and_its_send_button(cx: &mut TestAppContext) {
    for height in [700.0, 560.0] {
        let (_guard, handle, view, standing, _) = up(cx, 400.0, height);
        // The sheet at rest (its head and its field, no rows), with a question on its way and with an answer so long that the sheet has all the room it has.
        let mut states = vec![("at rest", drawn(cx, handle, &view, 400.0, height))];
        ask(cx, handle, &view, QUESTION);
        side_hears(cx, &standing, works(QUESTION));
        states.push(("asked", drawn(cx, handle, &view, 400.0, height)));
        side_hears(cx, &standing, vec![Event::Said { text: "src/main.rs starts it, and `run` calls it. ".repeat(40), fresh: true }]);
        for _ in 0..4 {
            drawn(cx, handle, &view, 400.0, height);
        }
        states.push(("with a long answer", drawn(cx, handle, &view, 400.0, height)));
        for (state, boxes) in states {
            assert!(boxes.contains_key("chat-side-sheet"), "{height} {state}: a pane of 400 points has a sheet: {:?}", names(&boxes));
            let sheet = boxes["chat-side-card"];
            let field = boxes.get("chat-field").copied().unwrap_or_else(|| panic!("{height} {state}: the Thread's field: {:?}", boxes.keys().collect::<Vec<_>>()));
            // (The round button in Send's place is the microphone while nothing is written, the owner's A959, P2.)
            let send = boxes.get("chat-send").or_else(|| boxes.get("chat-voice")).or_else(|| boxes.get("chat-stop")).copied().unwrap_or_else(|| panic!("{height} {state}: the Thread's send: {:?}", boxes.keys().collect::<Vec<_>>()));
            assert!(sheet.1 + sheet.3 <= field.1 + 0.5, "{height} {state}: the sheet {sheet:?} ends above the top of the Thread's field {field:?}");
            assert!(!overlap(sheet, send), "{height} {state}: the Thread's send button {send:?} is not under the sheet {sheet:?}");
            // Never off the top of the pane. (The half of this line that pinned the sheet's width, the pane's less 24, is deleted: a width is a pin of look, rule 8, and
            // b4647 put the sheet on the edges of the Thread's field, which the test of `one_statement` holds as a relation.)
            assert!(sheet.1 >= 0.0, "{height} {state}: {sheet:?}");
        }
    }
}
