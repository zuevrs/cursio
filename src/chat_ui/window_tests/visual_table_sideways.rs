//! The table of a CSV block (`visual::table_view`) that has more columns than the pane has room for: it was cut at the pane's edge and nothing could move it, because the box that holds it
//! gave its child the width of the pane. It goes sideways under the wheel and the fingers now, and says so (`sideways`), so that the swipe of the tab list is not begun over it, and with a
//! soft edge where it goes on, as a block of code does. A short table has nowhere to go and leaves the swipe alone and has no edge.

use super::*;
use crate::chat::How;
use std::collections::BTreeMap;

/// A Thread whose answer has a table of `columns` columns and one row.
fn thread(columns: usize) -> Vec<Event> {
    let head = (1..=columns).map(|n| format!("column_{n:02}")).collect::<Vec<_>>().join(",");
    let row = (1..=columns).map(|n| format!("r1c{n:02}")).collect::<Vec<_>>().join(",");
    vec![
        Event::User { text: "list them".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here they are:\n\n```csv\n{head}\n{row}\n```\n\nThat is all of it."), fresh: true },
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

/// The window, after a few frames that set the rows and measure them.
fn settled(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.bounds_changed(cx);
    let mut boxes = one_frame(window, cx, view);
    for _ in 0..3 {
        boxes = one_frame(window, cx, view);
    }
    boxes
}

/// What the Thread says of the middle of the table it draws: the box of the table, whether the swipe leaves the fingers there to the table, and the soft edges that the table draws.
fn middle_of_the_table(cx: &mut TestAppContext, columns: usize) -> ((f32, f32, f32, f32), bool, Vec<String>) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread(columns));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
        let boxes = settled(window, cx, &view);
        let id = boxes
            .keys()
            .find_map(|name| name.strip_prefix("chat-visual-")?.parse::<usize>().ok())
            .unwrap_or_else(|| panic!("the block is the card of a table: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
        let table = *boxes.get(&format!("chat-visual-table-{id}")).unwrap_or_else(|| panic!("the card has its table: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>()));
        let middle = gpui_kit::point(px(table.0 + table.2 / 2.0), px(table.1 + table.3 / 2.0));
        let edges = boxes.keys().filter(|name| name.starts_with("chat-table-fade-")).cloned().collect();
        (table, crate::sideways::under(window, middle), edges)
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_table_of_more_columns_than_the_pane_has_room_for_goes_sideways_and_says_so(cx: &mut TestAppContext) {
    let (table, over, edges) = middle_of_the_table(cx, 24);
    assert!(table.2 > 200.0, "the table has the width of the card and not the width of its columns: {table:?}");
    assert!(over, "twenty-four columns of eighty points are far wider than a pane of this window, so the fingers over the table are the table's: {table:?}");
    assert!(
        edges.len() == 1 && edges[0].ends_with("-after"),
        "at rest the table goes on to the right and says so with a soft edge there, as a block of code does, and nothing is before it: {edges:?}"
    );
}

#[gpui_kit::test]
fn a_short_table_has_nowhere_to_go_and_leaves_the_swipe_alone(cx: &mut TestAppContext) {
    let (table, over, edges) = middle_of_the_table(cx, 3);
    assert!(!over, "three columns fit the pane, so the swipe of the list may begin over them: {table:?}");
    assert!(edges.is_empty(), "a table that fits says nothing of going on: {edges:?}");
}
