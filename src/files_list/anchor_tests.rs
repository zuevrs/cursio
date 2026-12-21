//! The place that a scrolled list of the files keeps when its rows are made again (`Anchor`): the picked row stays where it is on the screen while the window shows it, and else the row at the top
//! stays at its top, whatever came in above it or went.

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

/// The window on the rows as a frame leaves it: `height` points tall. A list that was never drawn has none (`reading`).
fn drawn_as(list: &TreeState, height: f32) {
    list.scroll_handle().0.borrow_mut().last_item_size =
        Some(gpui_kit::ItemSize { item: gpui_kit::size(gpui_kit::px(300.0), gpui_kit::px(height)), contents: gpui_kit::size(gpui_kit::px(300.0), gpui_kit::px(100_000.0)) });
}

/// How far below the top of the window the top of a row is, in points.
fn y_of(list: &TreeState, id: &str) -> f32 {
    list.index_of(&id.into()).expect("the list has the row") as f32 * pitch() - top_of(list)
}

fn picks(list: &mut TreeState, id: &str, cx: &mut gpui_kit::Context<TreeState>) {
    list.set_selected_item(Some(&TreeItem::new(id, "")), cx);
}

/// A list of `rows` rows at its top with a window of ten rows, and the row at `at` picked.
fn list_at_its_top(cx: &mut TestAppContext, rows: usize, at: usize) -> gpui_kit::Entity<TreeState> {
    let list = cx.new(|cx| TreeState::new(cx));
    list.update(cx, |list, cx| {
        list.set_items(flat(names(0, rows, "f")), cx);
        drawn_as(list, 10.0 * pitch());
        picks(list, &format!("/p/f{at:03}.rs"), cx);
    });
    list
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

#[gpui_kit::test]
fn the_picked_row_stays_where_it_is_on_the_screen_when_rows_come_in_between_it_and_the_top(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        drawn_as(list, 10.0 * pitch());
        let picked = "/p/f147.rs";
        picks(list, picked, cx);
        let before = y_of(list, picked);
        assert!(before > 0.0 && before + pitch() <= 10.0 * pitch(), "the picked row is in the window: {before}");
        let anchor = Anchor::of(list).expect("a list that is scrolled has a place");
        assert_eq!(anchor.row().to_string(), picked, "what is looked at is the picked row, and not the row at the top");

        // A burst of thirty files sorts between the row at the top (f140) and the picked row: by the row at the top, the picked row would be pushed far out of the window.
        let mut more = rows.clone();
        let after = more.split_off(43);
        more.extend(names(0, 30, "f14x-"));
        more.extend(after);
        list.set_items(flat(more), cx);
        picks(list, picked, cx);
        anchor.keep(list);
        assert_eq!(list.index_of(&picked.into()), Some(77), "the thirty came in above it");
        assert!(close(y_of(list, picked), before), "it is at the same place on the screen: {before} then, {} now", y_of(list, picked));
    });
}

#[gpui_kit::test]
fn a_picked_row_that_the_window_does_not_show_leaves_the_row_at_the_top_to_be_kept(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        drawn_as(list, 10.0 * pitch());
        picks(list, "/p/f250.rs", cx);
        let anchor = Anchor::of(list).expect("a list that is scrolled has a place");
        assert_eq!(anchor.row().to_string(), "/p/f140.rs", "the picked row is far below the window");
        let mut more = names(0, 30, "a");
        more.extend(rows.clone());
        list.set_items(flat(more), cx);
        picks(list, "/p/f250.rs", cx);
        anchor.keep(list);
        assert!(close(top_of(list), 70.0 * pitch() + pitch() / 3.0), "the row at the top is the same row, as it was");

        // The picked row above the window is no row to keep either: the list is scrolled down to the row at index 80, which is f150 (thirty came in above f100), and f130 is above it.
        scrolled_to(list, 80.0 * pitch() + 1.0);
        picks(list, "/p/f130.rs", cx);
        assert_eq!(Anchor::of(list).expect("a place").row().to_string(), "/p/f150.rs");
    });
}

#[gpui_kit::test]
fn a_list_that_was_never_drawn_has_no_window_and_keeps_the_row_at_the_top(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows, 40);
    list.update(cx, |list, cx| {
        picks(list, "/p/f147.rs", cx);
        assert_eq!(Anchor::of(list).expect("a place").row().to_string(), "/p/f140.rs", "with no window it is not known that the picked row is in it");
    });
}

#[gpui_kit::test]
fn a_picked_row_that_is_gone_leaves_the_row_at_the_top_to_be_kept(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        drawn_as(list, 10.0 * pitch());
        picks(list, "/p/f147.rs", cx);
        let anchor = Anchor::of(list).expect("a place");
        // The picked file is renamed, and thirty files come in above the row at the top.
        let mut more = names(0, 30, "a");
        more.extend(rows.iter().filter(|name| *name != "f147.rs").cloned());
        list.set_items(flat(more), cx);
        picks(list, "/p/f147.rs", cx);
        assert_eq!(list.selected_index(), None, "the row that was picked is not in the list");
        anchor.keep(list);
        assert!(close(top_of(list), 70.0 * pitch() + pitch() / 3.0), "the next row that was looked at is kept: the row at the top, a third of the way into it");
    });
}

#[gpui_kit::test]
fn a_list_at_its_top_stays_there_while_the_picked_row_is_in_the_window(cx: &mut TestAppContext) {
    let list = list_at_its_top(cx, 100, 4);
    list.update(cx, |list, cx| {
        let anchor = Anchor::of(list).expect("a list at its top that shows a picked row has it to keep");
        assert_eq!(anchor.row().to_string(), "/p/f004.rs");
        // Three files come in above it: the list stays at its top, where they show, and the picked row is lower down and in the window still.
        list.set_items(flat([names(0, 3, "a"), names(0, 100, "f")].concat()), cx);
        picks(list, "/p/f004.rs", cx);
        anchor.keep(list);
        assert!(close(top_of(list), 0.0), "the list is where it was");
        assert!(y_of(list, "/p/f004.rs") + pitch() <= 10.0 * pitch(), "and the picked row is in the window");
    });
}

#[gpui_kit::test]
fn a_burst_that_pushes_the_pick_out_of_the_first_page_restores_its_place(cx: &mut TestAppContext) {
    let list = list_at_its_top(cx, 100, 4);
    list.update(cx, |list, cx| {
        let before = y_of(list, "/p/f004.rs");
        let anchor = Anchor::of(list).expect("a place");
        // Thirty files come in above it: it is thirty-four rows down now, and the window is ten rows tall.
        list.set_items(flat([names(0, 30, "a"), names(0, 100, "f")].concat()), cx);
        picks(list, "/p/f004.rs", cx);
        assert_eq!(list.index_of(&"/p/f004.rs".into()), Some(34));
        anchor.keep(list);
        let y = y_of(list, "/p/f004.rs");
        assert!(y >= 0.0 && y + pitch() <= 10.0 * pitch() + 0.01, "the picked row is in the window: {y}");
        // Keep the file under the pointer instead of moving it to the last visible row.
        assert!(close(y, before), "the picked row stayed at {before}, got {y}");
        // A picked row that is gone leaves the scroll where it is, as the library has it.
        list.set_items(flat(names(0, 50, "z")), cx);
        scrolled_to(list, 2.0 * pitch());
        anchor.keep(list);
        assert!(close(top_of(list), 2.0 * pitch()));
    });
}

#[gpui_kit::test]
fn a_burst_that_takes_away_the_row_at_the_top_leaves_the_next_row_of_the_window_to_hold_the_place(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        drawn_as(list, 10.0 * pitch());
        let next = "/p/f141.rs";
        let before = y_of(list, next);
        assert!(before > 0.0 && before + pitch() <= 10.0 * pitch(), "the next row is in the window: {before}");
        let anchor = Anchor::of(list).expect("a list that is scrolled has a place");
        assert_eq!(anchor.row().to_string(), "/p/f140.rs", "the row at the top is looked at first");
        // The row at the top is renamed, and thirty files that sort above everything come in.
        let mut more = names(0, 30, "a");
        more.extend(rows.iter().filter(|name| *name != "f140.rs").cloned());
        list.set_items(flat(more), cx);
        anchor.keep(list);
        assert_eq!(list.index_of(&next.into()), Some(70), "the thirty came in above it, and the row that went was above it");
        assert!(close(y_of(list, next), before), "the next row is where it was on the screen: {before} then, {} now", y_of(list, next));
    });
}

#[gpui_kit::test]
fn a_next_row_that_is_the_first_of_the_list_leaves_the_list_at_its_top_and_not_before_it(cx: &mut TestAppContext) {
    let rows = names(100, 300, "f");
    let list = scrolled_list(cx, rows.clone(), 40);
    list.update(cx, |list, cx| {
        drawn_as(list, 10.0 * pitch());
        let anchor = Anchor::of(list).expect("a list that is scrolled has a place");
        // Everything from the top of the list to the row at the top goes: the next row is the first, and was lower in the window than that.
        list.set_items(flat(rows[41..].to_vec()), cx);
        anchor.keep(list);
        assert_eq!(list.index_of(&"/p/f141.rs".into()), Some(0));
        assert!(close(top_of(list), 0.0), "there are no points above the first row to stand at: {}", top_of(list));
    });
}
