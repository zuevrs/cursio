//! The card of a Thread that went on with another agent, in a narrow pane (`build87_thread_first_next`, t4, S5 of the seams that build80 left): its
//! one line ended in half a word (`Everythi...`) where the words did not fit. The line is cut at a word now and the level that does not fit is
//! left out whole (the note over the card says it too), and the card keeps its one line, so that the pane is as calm at 410 points as it is wide.

use super::strip_narrow::{Square, boxes, size_to};
use super::*;
use crate::chat::{How, Item};
use crate::handoff::{self, Where};
use std::path::Path;

/// The card, the words in it and the room the words have to the right of where they begin (the card's right edge less its padding), drawn at
/// `width`.
struct Drawn {
    card: Square,
    words: Square,
    room: f32,
}

fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Drawn {
    size_to(cx, handle, width, 700.0);
    let all = boxes(cx, handle);
    let words_key = all.keys().find(|name| name.starts_with("chat-carried-words-")).unwrap_or_else(|| panic!("the card is drawn at {width}: {:?}", all.keys().collect::<Vec<_>>())).clone();
    let card_key = words_key.replace("chat-carried-words-", "chat-carried-");
    let (card, words) = (all[&card_key], all[&words_key]);
    Drawn { card, words, room: card.0 + card.2 - S3 - words.0 }
}

#[gpui_kit::test]
fn the_card_keeps_one_line_and_ends_in_whole_words_where_the_room_is_short(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "Refactor the parser so it keeps going after an error".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    let pointer = handoff::first_prompt("Alpha", "/w", Where::File(Path::new("/data/handoffs/brief.md")));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.chat_put(Item::Note { text: "Continued with Beta \u{b7} Everything".into(), bad: false }, cx);
            terminal.hears(&[Event::User { text: pointer, queued: false, files: Vec::new() }], cx);
        })
    });
    let wide = drawn_at(cx, handle, 1000.0);
    let narrow = drawn_at(cx, handle, 410.0);
    // Wide, the words end where their last word ends and the room is left over: the box is the words' own width. (The line used to be a box that
    // filled its room, `truncate`d at the room's edge, so that it ended wherever the edge fell, in a half of a word with three dots.)
    assert!(wide.words.2 + 3.0 <= wide.room, "wide: the words end before the room does: {:?} in a room of {}", wide.words, wide.room);
    // At 410 the level `Everything` does not fit beside `Carried over from Alpha: 1 turn`. The line is clamped to one, so that it is left to the line
    // that the card does not show, whole (`shown`, tested in `tests/carried_card.rs`), and the card is as tall as it is wide. (GPUI measures a line that
    // wraps as wide as the room it was given, so the box of the words cannot say where they end here: the picture `golden_thread_first_switched_410` does.)
    assert!((narrow.card.3 - wide.card.3).abs() <= 0.5, "410: the card is as tall as it is wide: {:?} against {:?}", narrow.card, wide.card);
    assert!(narrow.words.2 <= narrow.room + 0.5, "410: the words stay in their room: {:?} in a room of {}", narrow.words, narrow.room);
    assert!(narrow.card.2 < wide.card.2, "410: the card is narrower: {:?} against {:?}", narrow.card, wide.card);
}
