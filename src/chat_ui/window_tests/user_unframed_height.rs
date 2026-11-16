//! The list of a Thread of ten turns (his A909a: the box of a message went, and its row kept the room that the box's padding gave): every message of one line is as
//! high as its box was, a row is the room above it and that box and nothing else, and the turns follow one another at one pitch, so the Thread is as high as it was.
//! No agent runs: the Thread is told by hand.

use super::message_time::{at, boxes, size_to};
use super::*;
use crate::chat::{Event, How};

fn turn(words: &str) -> Vec<Event> {
    vec![Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

#[gpui_kit::test]
fn a_thread_of_ten_turns_is_as_high_as_it_was_every_message_of_one_line_is_the_height_of_its_box_and_the_rows_follow_one_another(cx: &mut TestAppContext) {
    let mut said = Vec::new();
    for n in 0..10 {
        said.extend(turn(&format!("message number {n}")));
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    size_to(cx, handle, 860.0, 9_000.0);
    let found = boxes(cx, handle);
    let one_line = 2.0 * S2 + PROSE * PROSE_LINE;
    cx.read(|cx| {
        let this = view.read(cx);
        let spans = this.spans.borrow();
        // His messages are the items 0, 3, 6 ... 27; each of the ten turns is the same three rows, so the same height.
        let mut tops = Vec::new();
        for ix in (0..30).step_by(3) {
            let (top, bottom) = spans.span_of(ix).unwrap_or_else(|| panic!("the row of item {ix} was drawn"));
            let card = at(&found, &format!("msg-box-{ix}"));
            assert!((card.3 - one_line).abs() <= 1.0, "his message {ix} is the height of its box: {card:?}");
            assert!(((bottom - top) - (this.slots[ix].gap + card.3)).abs() <= 0.5, "and its row is the room above it and that box and nothing else: {} for {}", bottom - top, this.slots[ix].gap + card.3);
            tops.push(top);
        }
        // The first turn has no room above it, the others have the room that a turn has over it: so the first is that room shorter than each of the rest, which are one height.
        let (first_turn, pitch) = (tops[1] - tops[0], tops[2] - tops[1]);
        assert!((pitch - first_turn - this.slots[3].gap).abs() <= 0.5, "the first turn is the room over the others shorter: {first_turn} and {pitch}, the room {}", this.slots[3].gap);
        for (turn, pair) in tops.windows(2).enumerate().skip(1) {
            assert!((pair[1] - pair[0] - pitch).abs() <= 0.5, "turn {turn} is as high as the one before it: {} and {pitch}", pair[1] - pair[0]);
        }
        let (first, last) = (spans.span_of(0).unwrap(), spans.span_of(27).unwrap());
        // The last message stands under the first by the first turn and eight more: the Thread is the turns put one after the other.
        assert!((last.0 - first.0 - (first_turn + 8.0 * pitch)).abs() <= 1.0, "the last message stands nine turns under the first: {} for {}", last.0 - first.0, first_turn + 8.0 * pitch);
    });
}
