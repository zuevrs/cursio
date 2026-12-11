//! A table in the words of an answer (Markdown) that goes on past the pane, which the library draws and scrolls, says so with the soft edge that a block of code and the table of a CSV block have
//! (`code_fade::over_library_table`): the edge is painted over the library's frame from the very scroll that moves the table, which a host can have only by the key that the library keeps it under.
//! If a newer library keeps it elsewhere, the edge is gone and this says so. A table that fits says nothing.

use super::*;
use crate::chat::How;
use std::collections::BTreeMap;

/// A Thread whose answer has a Markdown table of `columns` columns and one row.
fn thread(columns: usize) -> Vec<Event> {
    let cells = |make: &dyn Fn(usize) -> String| (1..=columns).map(make).collect::<Vec<_>>().join(" | ");
    let (head, rule, row) = (cells(&|n| format!("col{n}")), cells(&|_| "---".to_string()), cells(&|n| format!("r1c{n}")));
    vec![
        Event::User { text: "list them".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here they are:\n\n| {head} |\n| {rule} |\n| {row} |\n\nThat is all of it."), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// One frame of the window with only what that frame draws named (the probes forget first), and the boxes after it.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> BTreeMap<String, (f32, f32, f32, f32)> {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    boxes_drawn()
}

/// The soft edges that the window draws over the tables of the library, after a few frames that set the rows and measure them.
fn edges_of_the_table(cx: &mut TestAppContext, columns: usize) -> Vec<String> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread(columns));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let mut boxes = one_frame(window, cx, &view);
        for _ in 0..3 {
            boxes = one_frame(window, cx, &view);
        }
        boxes.keys().filter(|name| name.starts_with("chat-prose-table-fade-")).cloned().collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_markdown_table_that_goes_on_past_the_pane_has_a_soft_edge_where_it_goes_on(cx: &mut TestAppContext) {
    let edges = edges_of_the_table(cx, 24);
    assert!(
        edges.len() == 1 && edges[0].ends_with("-after"),
        "at rest the table goes on to the right and says so with a soft edge there, as a block of code does, and nothing is before it: {edges:?}"
    );
}

#[gpui_kit::test]
fn a_markdown_table_that_fits_the_pane_has_no_soft_edge(cx: &mut TestAppContext) {
    let edges = edges_of_the_table(cx, 3);
    assert!(edges.is_empty(), "a table that fits says nothing of going on: {edges:?}");
}
