//! A table of short cells keeps each cell on one line (`build155_thread_holds_from_tern`, C1; Tern 0.9.11 stopped wrapping dates, hashes and
//! short cells). The library lays a table out from the width of its columns, and where the pane is narrower than the table it shrinks the widest
//! columns and wraps their words: a date went over two lines (`2026-11-` over `05`) and a hash of forty letters over three. A table whose cells
//! are all short is a grid that is read cell by cell, so it is set with each cell on one line and scrolls sideways where the pane is narrower than
//! it (`table_rows::all_cells_short`, `code_blocks::prose_style_for`); a table with a sentence in a cell still wraps, as it must.
//!
//! The kit names no cell of a table, so the proof is the box of the answer, as `bare_table_rows` has it: the same table is as tall at 410 as it
//! is where nothing could wrap, if no cell wrapped. (The stand-in text system of a test gives every letter the same width, which is what makes
//! a hash of forty letters wider than the pane here as it is in the window.)

use super::*;
use crate::chat::How;

/// A log of three commits: a date and a hash of forty letters, the one thing that is wider than the pane at 410.
const LOG: &str = "| Date | Commit |\n| --- | --- |\n\
    | 2026-11-05 | 9fceb02d3a1b4c5d6e7f8a9b0c1d2e3f4a5b6c7d |\n\
    | 2026-11-04 | 0a1b2c3d4e5f60718293a4b5c6d7e8f9a0b1c2d3 |\n\
    | 2026-10-30 | f1e2d3c4b5a69788796a5b4c3d2e1f0a9b8c7d6e |\n";

/// The same rows with a sentence in the last cell of each.
const NOTES: &str = "| Date | What happened |\n| --- | --- |\n\
    | 2026-11-05 | The build was red for two hours because the lock file had been changed by hand and not by the tool |\n\
    | 2026-11-04 | Nothing worth telling happened on this day at all, which is the reason that this row is as long as it is |\n";

fn answer(table: &str) -> Vec<Event> {
    vec![
        Event::User { text: "what went in".into(), queued: false, files: Vec::new() },
        Event::Said { text: table.to_string(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The last drawn box of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h)).unwrap_or_else(|| panic!("{name} is drawn"))
}

/// How tall the answer (item 1) is when the pane is `width` points wide.
fn tall_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> f32 {
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, width);
        assert!(boxes.contains_key("chat-said-1"), "the answer is drawn at {width}px: {:?}", boxes.keys().collect::<Vec<_>>());
        exact("chat-said-1").3
    })
    .unwrap()
}

#[gpui_kit::test]
fn table_cells_with_dates_and_hashes_stay_on_one_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(LOG));
    // At 1400 the whole table fits: this is what a table of these rows is when none of its cells wraps.
    let one_line = tall_at(cx, handle, 1400.0);
    for width in [900.0f32, 600.0, 410.0] {
        let got = tall_at(cx, handle, width);
        assert!((got - one_line).abs() < 0.01, "at {width}px the table is {got} high and where it fits {one_line}: a date or a hash went over more than one line");
    }
}

#[gpui_kit::test]
fn a_table_with_a_sentence_in_a_cell_still_wraps_where_the_pane_is_narrow(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(NOTES));
    let one_line = tall_at(cx, handle, 1800.0);
    let narrow = tall_at(cx, handle, 410.0);
    assert!(narrow > one_line + 20.0, "the sentences wrap at 410, as they did: {narrow} high against {one_line} where they fit");
}

#[gpui_kit::test]
fn a_table_with_sentences_scrolls_in_a_small_pane_and_is_not_squeezed(cx: &mut TestAppContext) {
    // build160 item 9: in a Small pane (a Thread of 174 to 253 points) the columns of a table with a sentence in a cell shared the 170 points that are left and wrapped to
    // a thin strip, the longest word of a cell broken in the middle and the last column cut off. The library's way for a table wider than its pane is to keep a floor
    // for each column and scroll sideways: the same table is then no taller than at a Wide width, where the columns have room to wrap in.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(NOTES));
    let wide = tall_at(cx, handle, 410.0);
    for width in [200.0f32, 226.0, 253.0] {
        let small = tall_at(cx, handle, width);
        assert!(small <= wide + 0.5, "at {width} (a Small pane) the table is {small} high, and {wide} at 410: the sentences were squeezed to a thin strip");
    }
}
