//! A table of an answer is a framed block of the column as a block of code is, so it takes the two edges of the box that the person wrote in (b4543). The library draws it inside the
//! words, and it began where the words begin: 12 points inside the box, the block of code and the diff at the left and flush with them at the right. The words of the column are now
//! cut at their tables (`table_rows::cut_at_tables`), each table a view that stands out of the edge of the words, so that the strip that scrolls it and the corners it keeps clean
//! stand out with it. The kit names no cell and no frame of a table, so the proof is what the window painted: the band of the table's head row is the quads of one colour
//! (`table_head_ground`) that lie inside the answer, and they begin and end one hairline inside the frame, at the box's own edges.

use super::*;
use crate::chat::How;

/// Two rows of two short cells.
const GRID: &str = "Here is what changed:\n\n| File | Change |\n| --- | --- |\n| a.rs | the parser |\n| b.rs | the strip |\n\nThat is all.";

/// The same table with a sentence in a cell, which wraps in the room it has.
const NOTES: &str = "Here is what changed:\n\n| File | Change |\n| --- | --- |\n\
    | a.rs | The parser keeps going after an error and says where it found the first one, so that the person can mend it |\n\
    | b.rs | The strip no longer fades the one tab that it shows |\n\nThat is all.";

/// Two tables with words between them and round them.
const TWO: &str = "First:\n\n| File | Change |\n| --- | --- |\n| a.rs | the parser |\n\nSecond:\n\n| Name | Size |\n| --- | --- |\n| b.rs | 12 KB |\n\nDone.";

/// A table in a quotation: the words that hold it are the quotation's.
const QUOTED: &str = "Here is what changed:\n\n> | File | Change |\n> | --- | --- |\n> | a.rs | the parser |\n\nThat is all.";

/// The room that the frame's own hairline takes at each side of what is painted in it.
const HAIRLINE: f32 = 1.5;

fn answer(words: &str) -> Vec<Event> {
    vec![
        Event::User { text: "what changed".into(), queued: false, files: Vec::new() },
        Event::Said { text: words.to_string(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// What the window painted of one answer.
struct Edges {
    /// Where the box of the person's message begins and ends.
    user: (f32, f32),
    /// Where the band of the table's head begins and ends.
    band: (f32, f32),
    /// Where the words of the answer begin: the left of the first block of words.
    words: f32,
}

/// The edges of the answer `words` in a pane `width` points wide.
fn edges_of(cx: &mut TestAppContext, words: &str, width: f32) -> Edges {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(words));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, width);
        let user = boxes.get("msg-box-0").copied().unwrap_or_else(|| panic!("the person's message is drawn: {:?}", names_with(&boxes, "msg-")));
        let said = boxes.get("chat-said-1").copied().unwrap_or_else(|| panic!("the answer is drawn: {:?}", names_with(&boxes, "chat-")));
        let first = names_with(&boxes, "chat-prose-").into_iter().next().unwrap_or_else(|| panic!("the answer has words: {:?}", names_with(&boxes, "chat-")));
        let head = code_blocks::table_head_ground(Theme::new(Appearance::Dark));
        let scale = window.scale_factor();
        let spans: Vec<(f32, f32)> = window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                (quad.background.as_solid() == Some(head) && y >= said.1 - 1.0 && y + h <= said.1 + said.3 + 1.0).then_some((x, x + w))
            })
            .collect();
        assert!(!spans.is_empty(), "the band of the table's head was painted inside the answer {said:?}");
        let (left, right) = (spans.iter().map(|span| span.0).fold(f32::MAX, f32::min), spans.iter().map(|span| span.1).fold(f32::MIN, f32::max));
        Edges { user: (user.0, user.0 + user.2), band: (left, right), words: boxes[&first].0 }
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_table_with_a_sentence_in_a_cell_takes_the_two_edges_of_the_box(cx: &mut TestAppContext) {
    let edges = edges_of(cx, NOTES, 860.0);
    assert!((edges.band.0 - edges.user.0).abs() <= HAIRLINE, "the table begins at {} and the box at {}", edges.band.0, edges.user.0);
    assert!((edges.band.1 - edges.user.1).abs() <= HAIRLINE, "the table ends at {} and the box at {}", edges.band.1, edges.user.1);
}

#[gpui_kit::test]
fn a_table_of_short_cells_takes_the_two_edges_of_the_box(cx: &mut TestAppContext) {
    let edges = edges_of(cx, GRID, 860.0);
    assert!((edges.band.0 - edges.user.0).abs() <= HAIRLINE, "the table begins at {} and the box at {}", edges.band.0, edges.user.0);
    assert!((edges.band.1 - edges.user.1).abs() <= HAIRLINE, "the table ends at {} and the box at {}", edges.band.1, edges.user.1);
}

#[gpui_kit::test]
fn a_table_in_a_pane_that_makes_it_scroll_still_begins_at_the_edge_of_the_box(cx: &mut TestAppContext) {
    let edges = edges_of(cx, NOTES, 330.0);
    assert!((edges.band.0 - edges.user.0).abs() <= HAIRLINE, "the table begins at {} and the box at {}", edges.band.0, edges.user.0);
}

#[gpui_kit::test]
fn the_words_round_a_table_keep_the_edge_of_the_words_while_the_table_stands_out_of_it(cx: &mut TestAppContext) {
    let edges = edges_of(cx, GRID, 860.0);
    assert!(
        (edges.words - (edges.user.0 + crate::chat_ui::user_box::OUTDENT)).abs() <= 0.5,
        "the words begin at {}, the box at {} and the room that the words leave is {}",
        edges.words,
        edges.user.0,
        crate::chat_ui::user_box::OUTDENT
    );
    assert!(edges.band.0 < edges.words - 1.0, "the table (from {}) stands out of the words (from {})", edges.band.0, edges.words);
}

#[gpui_kit::test]
fn a_table_in_a_quotation_keeps_the_edge_of_the_words_that_hold_it(cx: &mut TestAppContext) {
    let edges = edges_of(cx, QUOTED, 860.0);
    assert!(edges.band.0 > edges.words + 1.0, "the table of a quotation begins at {}, inside the words (from {}) and the bar of the quotation", edges.band.0, edges.words);
}

#[gpui_kit::test]
fn each_of_two_tables_of_an_answer_keeps_its_own_signs_at_its_place_in_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(TWO));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        let signs = names_with(&boxes, "chat-copy-table-");
        let places: Vec<usize> = signs.iter().map(|name| name.rsplit('-').next().and_then(|at| at.parse().ok()).unwrap_or_else(|| panic!("a place at the end of {name}"))).collect();
        assert_eq!(places, vec![TWO.find("| File").unwrap(), TWO.find("| Name").unwrap()], "one sign for each table, named by where the table stands in the answer: {signs:?}");
    })
    .unwrap();
}
