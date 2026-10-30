//! A Mermaid block is never its source while its row is built again (b455; MonoCode's 60d7b4bf, aa829bee and 6907e685, three commits in a day, where a
//! diagram showed its text when its row was rebuilt after a scroll or a resize). Ours is Cursio's own SVG (`mermaid.rs`) kept by what it was made of
//! (`visual::MADE`), so it has no state of loading in which the source could stand in: these tests walk the rows through a scroll out of view and
//! back and through resizes, and read, in every frame, that a card that is drawn has its picture drawn and not the source (a card in source shows no
//! `chat-visual-picture-N`: `visual::card` forgets that name then).

use super::*;
use crate::chat::How;

const DIAGRAM: &str = "graph TD\n  A[Start] --> B{Done?}\n  B -->|yes| C[Ship]\n  B -->|no| A";

/// A Thread whose first answer has a diagram in it after `before` paragraphs (more than twelve blocks make a row of each, `SPLIT_BLOCKS`), and then turns
/// enough to take it far out of the view.
fn thread_with_a_diagram(before: usize) -> Vec<Event> {
    let paragraphs: String = (0..before).map(|n| format!("Paragraph {n} of the answer, a line or two long when it is set in a pane.\n\n")).collect();
    let mut said = vec![
        Event::User { text: "draw the flow".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here is the flow:\n\n{paragraphs}```mermaid\n{DIAGRAM}\n```\n\nThat is all of it."), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..14 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// One frame of the window with only what that frame draws named (the probes forget first), and the boxes after it.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    boxes_drawn()
}

/// The number of the card of the diagram in a frame that draws it as a picture.
fn card_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Option<usize> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-visual-picture-")?.parse().ok())
}

/// What every frame must say of a card that it draws: its picture is drawn with it.
fn picture_with_the_card(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, id: usize, what: &str) {
    if boxes.contains_key(&format!("chat-visual-{id}")) {
        assert!(boxes.contains_key(&format!("chat-visual-picture-{id}")), "{what}: the card is drawn and its picture is not, so it is the source that is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
    }
}

/// The reader goes to the diagram, away from it and back, and the window is resized: in no frame is a card that is drawn without its picture.
fn the_walk(cx: &mut TestAppContext, before: usize) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread_with_a_diagram(before));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        // The reader is at the row of the answer that has the diagram: the first row of the answer, and the rows after it where it has a row for each block.
        let first_row = view.read(cx).list_row_of(1).expect("a row for the answer");
        let mut found = None;
        for at in first_row..first_row + 40 {
            view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(at, cx)));
            let _ = frames_of(window, cx);
            let boxes = one_frame(window, cx, &view);
            if let Some(id) = card_of(&boxes) {
                found = Some((at, id, boxes));
                break;
            }
        }
        let (row, id, first) = found.expect("the diagram is drawn as a picture where the reader is");
        eprintln!("fix149 b455 {before} paragraphs before it: the diagram is in the row {row} (the answer begins at {first_row}), card {id}");
        picture_with_the_card(&first, id, "at rest");
        assert!(!view.read(cx).is_open(&format!("visual-{id}-source"), false), "nobody chose the source");

        // Out of view and back: three frames at each place, so that the row is built, measured and drawn.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        for n in 0..3 {
            let boxes = one_frame(window, cx, &view);
            picture_with_the_card(&boxes, id, &format!("scrolling away, frame {n}"));
        }
        let away = one_frame(window, cx, &view);
        assert!(!away.contains_key(&format!("chat-visual-{id}")), "far above the view the row is not drawn: {:?}", away.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        for n in 0..4 {
            let boxes = one_frame(window, cx, &view);
            picture_with_the_card(&boxes, id, &format!("coming back, frame {n}"));
        }
        let back = one_frame(window, cx, &view);
        assert!(back.contains_key(&format!("chat-visual-picture-{id}")), "back at the answer the diagram is drawn as a picture");

        // Resizes: narrower, wider, shorter, as a window is dragged, a frame after each step.
        for (width, height) in [(700.0f32, 700.0f32), (520.0, 700.0), (420.0, 600.0), (420.0, 420.0), (860.0, 420.0), (860.0, 700.0)] {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
            for n in 0..3 {
                let boxes = one_frame(window, cx, &view);
                picture_with_the_card(&boxes, id, &format!("at {width} x {height}, frame {n}"));
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_diagram_is_never_its_source_while_its_row_is_built_again_after_a_scroll_or_a_resize(cx: &mut TestAppContext) {
    the_walk(cx, 0);
}

#[gpui_kit::test]
fn a_diagram_in_a_long_answer_that_has_a_row_for_each_block_is_never_its_source_after_a_scroll_or_a_resize(cx: &mut TestAppContext) {
    the_walk(cx, 14);
}

#[gpui_kit::test]
fn a_diagram_that_is_finished_in_an_answer_that_is_still_written_is_a_picture_through_the_same_walk(cx: &mut TestAppContext) {
    // The turn is at work: the answer has its diagram whole and goes on after it, and the Thread is long.
    let mut said = thread_with_a_diagram(0);
    said.push(Event::User { text: "and now draw it again".into(), queued: false, files: Vec::new() });
    said.push(Event::Started);
    said.push(Event::Said { text: format!("Here it is again:\n\n```mermaid\n{DIAGRAM}\n```\n\nand then a line that is still being written, "), fresh: true });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let first = one_frame(window, cx, &view);
        let id = card_of(&first).expect("the diagram of the answer that is written is drawn as a picture once its fence is closed");
        picture_with_the_card(&first, id, "at rest");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        for n in 0..3 {
            picture_with_the_card(&one_frame(window, cx, &view), id, &format!("away, frame {n}"));
        }
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        for n in 0..4 {
            picture_with_the_card(&one_frame(window, cx, &view), id, &format!("back, frame {n}"));
        }
        for (width, height) in [(520.0f32, 700.0f32), (860.0, 500.0), (860.0, 700.0)] {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
            for n in 0..3 {
                picture_with_the_card(&one_frame(window, cx, &view), id, &format!("at {width} x {height}, frame {n}"));
            }
        }
    })
    .unwrap();
}
