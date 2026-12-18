//! The place that a scrolled list of the files keeps when its rows are made again (`Anchor`): the row at its top stays at its top, whatever came in above it or went.

use super::*;
use gpui_kit::{AppContext as _, TestAppContext};

fn flat(names: impl IntoIterator<Item = String>) -> Vec<TreeItem> {
    names.into_iter().map(|name| TreeItem::new(format!("/p/{name}"), name)).collect()
}

fn scrolled_to(list: &TreeState, top: f32) {
    list.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-top)));
}

fn top_of(list: &TreeState) -> f32 {
    reading(list.scroll_handle()).0
}

fn names(from: usize, to: usize, prefix: &str) -> Vec<String> {
    (from..to).map(|ix| format!("{prefix}{ix:03}.rs")).collect()
}

/// A list of `rows` rows, scrolled to a row and a third of the way into it.
fn scrolled_list(cx: &mut TestAppContext, rows: Vec<String>, row: usize) -> gpui_kit::Entity<TreeState> {
    let list = cx.new(|cx| TreeState::new(cx));
    list.update(cx, |list, cx| list.set_items(flat(rows), cx));
    list.update(cx, |list, _| scrolled_to(list, row as f32 * pitch() + pitch() / 3.0));
    list
}

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.01
}

#[gpui_kit::test]
fn rows_that_come_in_above_the_row_at_the_top_do_not_move_it(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        let anchor = Anchor::of(list).expect("a list that is scrolled has a place");
        // A burst made thirty files that sort above everything that was listed.
        let mut more = names(0, 30, "a");
        more.extend(rows.clone());
        list.set_items(flat(more), cx);
        assert!(close(top_of(list), 40.0 * pitch() + pitch() / 3.0), "the library leaves the points where they were, and that is another row now");
        anchor.keep(list);
        assert!(close(top_of(list), 70.0 * pitch() + pitch() / 3.0), "the row at the top is the same row, a third of the way into it, as it was");
        assert_eq!(list.index_of(&"/p/f140.rs".into()), Some(70), "and it is the one that was at the top");
    });
}

#[gpui_kit::test]
fn rows_that_go_from_above_it_do_not_move_it_either(cx: &mut TestAppContext) {
    let rows = names(0, 200, "f");
    let list = scrolled_list(cx, rows.clone(), 60);
    list.update(cx, |list, cx| {
        let anchor = Anchor::of(list).expect("a place");
        list.set_items(flat(rows[25..].to_vec()), cx);
        anchor.keep(list);
        assert!(close(top_of(list), 35.0 * pitch() + pitch() / 3.0));
    });
}

#[gpui_kit::test]
fn rows_that_come_in_below_it_leave_the_scroll_as_it_is(cx: &mut TestAppContext) {
    let rows = names(0, 200, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        let anchor = Anchor::of(list).expect("a place");
        let mut more = rows.clone();
        more.extend(names(0, 50, "z"));
        list.set_items(flat(more), cx);
        anchor.keep(list);
        assert!(close(top_of(list), 40.0 * pitch() + pitch() / 3.0));
    });
}

#[gpui_kit::test]
fn a_row_that_is_gone_leaves_the_scroll_to_the_library_and_a_list_at_its_top_has_no_place(cx: &mut TestAppContext) {
    let rows = names(0, 200, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        let anchor = Anchor::of(list).expect("a place");
        let mut without = rows.clone();
        without.remove(40);
        list.set_items(flat(without), cx);
        anchor.keep(list);
        assert!(close(top_of(list), 40.0 * pitch() + pitch() / 3.0), "the row is not there to be found: the points are as they were");

        scrolled_to(list, 0.0);
        assert!(Anchor::of(list).is_none(), "at the top of the list there is nothing to keep");
        scrolled_to(list, 5000.0 * pitch());
        assert!(Anchor::of(list).is_none(), "past the last row there is no row to keep either");
    });
}
