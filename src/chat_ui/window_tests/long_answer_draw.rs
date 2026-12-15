//! A long answer is drawn row by row from the entry that the Thread made for it. A draw that read all of the words of
//! the answer again for each row that it drew (a hash of the text, to know that the entry is still the answer's) read
//! as many copies of it as there were rows in sight, in every frame: for an answer of five megabytes the frames were
//! long. The count is of the bytes that were read to know an entry again and not of time, so that it is the same on
//! every machine.

use super::*;
use crate::chat::How;
use crate::chat_ui::code_blocks::READ_FOR_ENTRY;

/// An answer of `paragraphs` paragraphs: a block each, so a row each.
fn long_answer(paragraphs: usize) -> String {
    (0..paragraphs)
        .map(|at| format!("Paragraph number {at} of the answer, with some words in it that a person reads.\n\n"))
        .collect()
}

fn frame_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(820.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_rows_of_a_long_answer_are_drawn_without_reading_all_of_it_again(cx: &mut TestAppContext) {
    let text = long_answer(1_500);
    let events = vec![
        Event::User { text: "say all of it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: text.clone(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    // The first frame is the one that finds the rows made; what is read after it is what the frames cost.
    frame_at(cx, handle, 760.0);
    let before = READ_FOR_ENTRY.with(std::cell::Cell::get);
    for width in [760.0, 700.0, 640.0, 760.0, 820.0, 760.0] {
        frame_at(cx, handle, width);
    }
    let read = READ_FOR_ENTRY.with(std::cell::Cell::get) - before;
    assert!(
        read < text.len(),
        "six frames read {read} bytes of an answer of {}: none of it is to be read again for each row that they draw",
        text.len()
    );
}
