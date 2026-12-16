//! The row that stands over the first row of the Thread's list, in the band that the list's padding leaves at the top of its box. The list lays out no row over its first, and an engine that keeps
//! what it painted shows one there, so what the list says of its rows (`ChatView::told`) is not the whole of what is in the box. The rows over the first are told where the list's own numbers put
//! them (`MessageScrollerState::over`): by the heights that frames drew them at, and nothing of any row that was not drawn at this width, or that is not there any more.

use super::strip_narrow::{settle, size_to, turns};
use super::*;

/// How far, in points, two places of a row may be apart: the rows are drawn on the pixel grid and the list keeps what it measured.
const SAME: f32 = 0.6;

/// How far into its first row the list stands where the padding is only part under it: the first row begins this far less than a padding under the top of the box.
const INTO: f32 = 5.0;


/// Where the rows stood in a frame, as the Thread has them: what the frame drew, what the list lays out from its first row, and what stands over it.
struct Frame {
    drawn: Vec<(usize, f32, f32)>,
    listed: Vec<(usize, f32, f32)>,
    over: Vec<(usize, f32, f32)>,
}

fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, row: usize, inset: f32) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                list.scroll_to_item_at(row, inset, cx);
            })
        })
    });
    settle(cx, handle);
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Frame {
    cx.update_window(handle, |_, _, cx| {
        let this = view.read(cx);
        let (listed, over) = this.told(cx);
        Frame { drawn: this.spans.borrow().rows().to_vec(), listed, over }
    })
    .expect("the window is open")
}

/// Three rows of the list that begin an item of the Thread, one after another item (a long answer is several rows of one item), with rows enough under them to fill the box of the list: the rows
/// that the list can stand on with a little of the row over them in view.
fn rows_to_stand_on(cx: &mut TestAppContext, view: &Entity<ChatView>) -> [usize; 3] {
    let starts: Vec<usize> = cx.update(|cx| {
        let this = view.read(cx);
        let lead = usize::from(this.from > 0);
        (lead + 1..lead + this.rows.len()).filter(|&row| this.rows[row - lead].ix != this.rows[row - lead - 1].ix).collect()
    });
    assert!(starts.len() >= 12, "the Thread has items enough to walk: {starts:?}");
    [starts[3], starts[starts.len() / 2], starts[starts.len() - 8]]
}

fn the_list_stands_on(cx: &mut TestAppContext, view: &Entity<ChatView>, row: usize) {
    let top = cx.update(|cx| view.read(cx).list.read(cx).logical_scroll_top());
    assert_eq!(top.item_ix, row, "the list stands on the row that it was put on, {:?} into it", top.offset_in_item);
}

/// The window with nine turns in a pane of 720 by 520 points, drawn until it has settled.
fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, turns(9, 3));
    size_to(cx, handle, 720.0, 520.0);
    (guard, handle, view)
}

/// The list put on `row`, `INTO` points into it, after a frame that drew the row before it at the top of the box: what the table of the first frame had of that row, and what the second says.
fn walked_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, row: usize) -> (Frame, Frame) {
    go_to(cx, handle, view, row - 1, 0.0);
    let before = frame(cx, handle, view);
    go_to(cx, handle, view, row, INTO);
    the_list_stands_on(cx, view, row);
    (before, frame(cx, handle, view))
}

#[gpui_kit::test]
fn the_row_over_the_first_is_where_the_frame_that_drew_it_had_it_moved_by_what_the_list_moved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    for row in rows_to_stand_on(cx, &view) {
        let (before, now) = walked_to(cx, handle, &view, row);
        let &(first, first_top, _) = now.listed.first().expect("the list says its rows");
        assert!(first_top > 0.0, "the first row begins under the box's top: {first_top}");
        let &(item, top, bottom) = now.over.last().unwrap_or_else(|| panic!("row {row}: the row over the first is told: {:?} over {:?}", now.over, now.listed));
        assert!((bottom - first_top).abs() <= SAME, "row {row}: the row over the first ends where the first begins: {bottom} and {first_top}");
        let (&(_, then_top, then_bottom), &(_, first_then, _)) = (
            before.drawn.iter().find(|entry| entry.0 == item).unwrap_or_else(|| panic!("the frame before drew the item {item}: {:?}", before.drawn)),
            before.drawn.iter().find(|entry| entry.0 == first).expect("and the first row of the frame after it"),
        );
        let moved = first_top - first_then;
        assert!(
            (top - (then_top + moved)).abs() <= SAME && (bottom - (then_bottom + moved)).abs() <= SAME,
            "row {row}: the item {item} was drawn from {then_top} to {then_bottom} and the list moved by {moved}: it is told from {top} to {bottom}"
        );
    }
}

#[gpui_kit::test]
fn a_frame_that_kept_every_row_has_the_row_over_the_first_in_its_table_and_the_first_row_in_sight_is_the_first_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let row = rows_to_stand_on(cx, &view)[1];
    let (_, now) = walked_to(cx, handle, &view, row);
    let (&(first, ..), &(over, top, bottom)) = (now.listed.first().expect("the list says its rows"), now.over.last().expect("a row is over the first"));
    cx.update_window(handle, |_, _, cx| {
        let this = view.read(cx);
        let last = this.rows.last().map(|entry| entry.ix);
        let mut spans = this.spans.borrow_mut();
        // The next frame forgets the rows: an engine that kept them as they were painted draws none, and the list is the only one to say where they are.
        let (head, height) = (spans.top(), spans.height());
        spans.begin(head, head + height);
        assert!(spans.rows().is_empty());
        spans.complete(now.listed.clone(), &[], last);
        assert!(!spans.shows(over), "the list lays out no row over its first: the item {over} is not in the table of a frame that kept it");
        spans.begin(head, head + height);
        spans.complete(now.listed.clone(), &now.over, last);
        assert_eq!(spans.span_of(over), Some((top, bottom)), "told, it is where the list puts it");
        assert!(spans.shows(over) && spans.shows(first));
        assert_eq!(spans.first_in_sight(), Some(first), "the row in the band is a row in sight, and never the first of them");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_list_that_was_made_again_tells_no_row_over_its_first_until_a_frame_has_drawn_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let row = rows_to_stand_on(cx, &view)[0];
    let (_, now) = walked_to(cx, handle, &view, row);
    assert!(!now.over.is_empty(), "the rows are known before it is made again");
    // Another conversation takes the pane: the list has other rows, with the same numbers.
    let count = cx.update(|cx| view.read(cx).list.read(cx).item_count());
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.reset(count, cx))));
    settle(cx, handle);
    go_to(cx, handle, &view, row, INTO);
    let now = frame(cx, handle, &view);
    assert!(!now.listed.is_empty(), "the list lays out its rows");
    assert!(now.over.is_empty(), "no height of the rows that were is told of the rows that are: {:?}", now.over);
    // Once a frame has drawn the row, it is known again.
    let (_, again) = walked_to(cx, handle, &view, row);
    assert!(!again.over.is_empty(), "the rows that the new list drew are told");
}

#[gpui_kit::test]
fn a_row_that_was_replaced_is_not_told_over_the_first_and_the_rows_after_it_keep_their_places(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let row = rows_to_stand_on(cx, &view)[1];
    let (_, now) = walked_to(cx, handle, &view, row);
    let &(item, ..) = now.over.last().expect("a row is over the first");
    // The row over the first is replaced by another of the same size (what a handover does with a part of the Thread): nothing is known of the row that is there now.
    let spliced = cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.splice(row - 1..row, 1, cx))));
    assert!(spliced);
    settle(cx, handle);
    let after = frame(cx, handle, &view);
    assert!(after.over.iter().all(|entry| entry.0 != item), "the row that is there now is not the one that was: {:?} after {item}", after.over);
    assert!(after.listed.first().is_some_and(|entry| entry.0 == now.listed[0].0), "the first row is the one that it was");
}

#[gpui_kit::test]
fn a_pane_of_another_width_has_no_row_over_the_first_told_by_the_width_before(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let row = rows_to_stand_on(cx, &view)[2];
    let (_, now) = walked_to(cx, handle, &view, row);
    assert!(!now.over.is_empty(), "the row is told at the width that it was drawn at");
    size_to(cx, handle, 560.0, 520.0);
    go_to(cx, handle, &view, row, INTO);
    let narrow = frame(cx, handle, &view);
    assert!(!narrow.listed.is_empty());
    assert!(narrow.over.is_empty(), "a row is as tall at the width that was as it was drawn then, and nothing is told of it here: {:?}", narrow.over);
    // Drawn at this width, it is told here.
    let (_, narrow) = walked_to(cx, handle, &view, row);
    assert!(!narrow.over.is_empty(), "the frame that drew the row at this width told its height");
}

#[gpui_kit::test]
fn the_place_that_is_read_is_the_first_row_the_list_stands_on_and_never_the_row_over_it_in_the_band(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let row = rows_to_stand_on(cx, &view)[1];
    let (_, now) = walked_to(cx, handle, &view, row);
    assert!(!now.over.is_empty(), "a row stands over the first");
    let place = cx.update(|cx| view.read(cx).reading_place(cx));
    assert_eq!(place, Some(now.listed[0].0), "the place that the window keeps for the Thread is where the list stands, not what the band over its first row shows");
}

/// What the list says of where its rows are is where the rows were drawn: the Thread asks it for the rows that a frame did not lay out (an engine that puts a frame together from what it kept lays
/// out only the rows that changed), so the two must be one number, with the list at its end and scrolled up by a little and by a good deal.
#[gpui_kit::test]
fn the_list_puts_each_row_where_the_row_was_drawn_at_the_end_and_scrolled_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    for by in [0.0f32, -150.0, -900.0, 400.0] {
        if by != 0.0 {
            cx.update(|cx| view.read(cx).list.read(cx).scroll_by(by));
            settle(cx, handle);
        }
        cx.update_window(handle, |_, _, cx| {
            let this = view.read(cx);
            let (listed, _) = this.told(cx);
            assert!(listed.len() >= 4, "after a move by {by}: the list says its rows: {listed:?}");
            let last = this.rows.last().map(|entry| entry.ix);
            let mut spans = this.spans.borrow_mut();
            let drawn = spans.rows().to_vec();
            // The next frame forgets the rows and has the list say them.
            let (top, height) = (spans.top(), spans.height());
            spans.begin(top, top + height);
            assert!(spans.rows().is_empty());
            spans.complete(listed.clone(), &[], last);
            let told = spans.rows().to_vec();
            for &(item, from, to) in &drawn {
                if to <= top || from >= top + height {
                    continue;
                }
                let Some(&(_, says_from, says_to)) = told.iter().find(|row| row.0 == item) else {
                    panic!("after a move by {by}: the list does not say the row of the item {item}, which is in the box: {told:?} for {drawn:?}")
                };
                if Some(item) == last {
                    continue;
                }
                assert!((says_from - from).abs() <= SAME && (says_to - to).abs() <= SAME, "after a move by {by}: the item {item} is drawn from {from} to {to} and the list says {says_from} to {says_to}");
            }
        })
        .unwrap();
    }
}

