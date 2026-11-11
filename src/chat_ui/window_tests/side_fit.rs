//! The card of a side is as tall as what it lists, up to the room it has (fix113 p6, the loose end of `build48_side_thread`): a card with an answer was
//! fixed tall because its list is a virtual one that cannot say how tall its rows are, so one line of answer left the half of the pane empty. The card
//! now measures the rows it drew and is as high as they and its head and field need, never less than a head and a field with a row between them, and
//! never more than the room that `layout::place` gives it (a card at the right of a pane of 480 points or more, a sheet over the lower half of a
//! narrower one). The places as data are in `tests/side.rs`; what the window does is here, at 1200, 700 and 410 points.

use super::side::{Boxes, drawn, hello, message, open, side_hears, thread};
use super::*;
use crate::chat::How;
use crate::chat_ui::side::layout::{self, Place};

/// The panes the card is asked in: a wide window (a card at the most it is wide), a middling one (a card at the share of it), and one of 410 points
/// (a sheet). Each is (width, height) of the window, which is the Thread's pane.
const PANES: [(f32, f32); 3] = [(1200.0, 800.0), (700.0, 700.0), (410.0, 700.0)];

/// A question and an answer of one line, told to the side as its agent would.
fn one_line() -> Vec<Event> {
    vec![
        message("which file starts it?"),
        Event::Started,
        Event::Said { text: "src/main.rs starts it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]
}

/// Many paragraphs of an answer: more than any card has the height for.
fn long() -> String {
    (0..60).map(|n| format!("Paragraph {n}: the entry point reads the arguments, opens the window and hands the rest to the workspace.")).collect::<Vec<_>>().join("\n\n")
}

/// The window drawn until what the card measured has settled (the card asks for one frame more each time its height moved).
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, (width, height): (f32, f32)) -> Boxes {
    let mut boxes = drawn(cx, handle, view, width, height);
    for _ in 0..4 {
        boxes = drawn(cx, handle, view, width, height);
    }
    boxes
}

/// How high the room that the card has is, as `layout::place` says it for a pane of this size with rows to list.
fn room_of(pane: (f32, f32)) -> f32 {
    match layout::place(pane, true) {
        Place::Card { height: Some(height), .. } => height,
        Place::Sheet { height } => height,
        other => panic!("a card with rows has a height: {other:?}"),
    }
}

#[gpui_kit::test]
fn a_short_answer_gives_a_card_as_tall_as_its_rows_and_a_long_one_the_room_it_has_in_panes_of_1200_700_and_410_points(cx: &mut TestAppContext) {
    for pane in PANES {
        let (_guard, handle, _terminal, view, standing) = thread(cx, true);
        assert!(open(cx, handle, &view));
        side_hears(cx, &standing, hello("s2"));
        side_hears(cx, &standing, one_line());
        let boxes = settled(cx, handle, &view, pane);
        let (card, answer, field) = (boxes["chat-side-card"], boxes["chat-side-answer"], boxes["chat-side-field"]);
        let room = room_of(pane);
        // One line of answer leaves much of the room unused: the head, a row for the question and one for the answer, the field. A card is under seven
        // tenths of its room; a sheet, whose room is only half of a short pane and whose field is as high as a card's, still gives 60 points back.
        assert!(
            room - card.3 >= 60.0 && (pane.0 < layout::SHEET_BELOW || card.3 < room * 0.7),
            "{pane:?}: one line of answer is a card {:.0} high of a room of {room:.0}: {card:?}",
            card.3
        );
        assert!(card.3 >= 160.0, "{pane:?}: the head, the rows and the field are in it: {card:?}");
        // The field is in reach, inside the card and inside the pane, and the card keeps its margin: from the top for a card, from the foot for a sheet.
        assert!(field.1 >= card.1 && field.1 + field.3 <= card.1 + card.3 + 0.5, "{pane:?}: the field is inside the card: {field:?} in {card:?}");
        assert!(card.1 + card.3 <= pane.1 - layout::MARGIN + 0.5, "{pane:?}: the card is inside the pane: {card:?}");
        if pane.0 < layout::SHEET_BELOW {
            // The new fact: a sheet stands above the 140 points that the Thread's own field keeps (it stood on the foot of the pane, less the margin).
            assert!((card.1 + card.3 - (pane.1 - 140.0)).abs() < 1.0, "{pane:?}: a sheet stands above the room of the Thread's field: {card:?}");
        } else {
            assert!((card.1 - layout::MARGIN).abs() < 1.0, "{pane:?}: a card hangs from the top margin: {card:?}");
        }
        // What the list was given is what its rows come to: there is no empty half under the answer.
        assert!(answer.3 < room * 0.5, "{pane:?}: the rows have only the room they need: {answer:?}");
        // It settled: another round of frames moves nothing.
        let again = settled(cx, handle, &view, pane);
        assert!((again["chat-side-card"].3 - card.3).abs() < 0.5, "{pane:?}: the height is stable: {:.1} then {:.1}", card.3, again["chat-side-card"].3);
        // A second paragraph makes the card taller, by about what it takes, and it is still less than the room.
        side_hears(cx, &standing, vec![Event::Said { text: "\n\nIt is the entry point: it opens the window and hands the rest on.".into(), fresh: true }]);
        let two = settled(cx, handle, &view, pane)["chat-side-card"];
        assert!(two.3 > card.3 + 8.0, "{pane:?}: more words, a taller card: {:.1} then {:.1}", card.3, two.3);
        assert!(two.3 <= room + 0.5 && (pane.0 < layout::SHEET_BELOW || two.3 < room), "{pane:?}: and never more than the room (a card still less): {:.1} of {room:.0}", two.3);
        // A long answer fills the room that the card has and no more: the list scrolls inside it, and the field stays where it was.
        side_hears(cx, &standing, vec![Event::Said { text: format!("\n\n{}", long()), fresh: true }]);
        let boxes = settled(cx, handle, &view, pane);
        let (full, field_full) = (boxes["chat-side-card"], boxes["chat-side-field"]);
        assert!((full.3 - room).abs() < 1.0, "{pane:?}: a long answer has the whole room: {:.1} of {room:.0}", full.3);
        assert!(field_full.1 + field_full.3 <= full.1 + full.3 + 0.5, "{pane:?}: the field is inside the card: {field_full:?} in {full:?}");
    }
}

#[gpui_kit::test]
fn a_card_with_nothing_to_list_is_as_it_was_and_a_card_that_failed_has_no_rows_to_fit(cx: &mut TestAppContext) {
    // No rows yet: the card is its head and its field and the line that says it is opening; a sheet has its half.
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    let wide = settled(cx, handle, &view, (860.0, 700.0));
    let card = wide["chat-side-card"];
    assert!(card.3 < 220.0, "a card with nothing to list is as high as its head and its field: {card:?}");
    side_hears(cx, &standing, hello("s2"));
    let narrow = settled(cx, handle, &view, (410.0, 700.0));
    assert!((narrow["chat-side-card"].3 - 350.0).abs() < 1.0, "a sheet with no rows has its half of the pane: {:?}", narrow["chat-side-card"]);
}
