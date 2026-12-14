//! A list that is given many rows in one turn of the window, and a jump to its end asked in the same turn: the end is reached within two frames and is followed, and the list is not left short of
//! it by the rows that came with the request (a jump that takes the count of rows from the frame before lands on the row that was last then). The rows are bare boxes of different heights in a
//! bare list, so what the tests read is whether the list follows and how far its end is below the box, and nothing of how a Thread looks.

use super::*;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, IntoElement, Render, TestAppContext, WindowOptions};

const ROWS: usize = 20;
const ROW: f32 = 100.0;

/// A list of rows that are not all as tall as each other, as the rows of a Thread are not.
struct Bare {
    list: Entity<MessageScrollerState>,
}

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |ix: usize, _: &mut Window, _: &mut App| div().w_full().h(px(ROW + (ix % 3) as f32 * 37.0));
        MessageScroller::new("growth", self.list.clone(), row)
            .jump_button(false)
            .with_row_style(StyleRefinement::default().pb(px(0.0)))
            .into_any_element()
    }
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Bare>, count: usize) {
    for _ in 0..count {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
}

fn follows(cx: &mut TestAppContext, list: &Entity<MessageScrollerState>) -> bool {
    cx.update(|cx| list.read(cx).is_following_tail())
}

fn below(cx: &mut TestAppContext, list: &Entity<MessageScrollerState>) -> f32 {
    cx.update(|cx| list.read(cx).below())
}

/// A window of the list standing on its end.
fn standing_on_its_end(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Bare>, Entity<MessageScrollerState>) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            let list = cx.new(|cx| MessageScrollerState::new(ROWS, cx));
            cx.new(|_| Bare { list })
        })
        .expect("a window")
    });
    let list = cx.update(|cx| view.read(cx).list.clone());
    frames(cx, handle, &view, 4);
    assert!(follows(cx, &list) && below(cx, &list) <= 0.5, "the list stands on its end before anything is added");
    (handle, view, list)
}

#[gpui_kit::test]
fn many_rows_that_come_in_one_turn_are_followed_to_the_end_within_two_frames(cx: &mut TestAppContext) {
    let _guard = probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let (handle, view, list) = standing_on_its_end(cx);
    cx.update(|cx| list.update(cx, |list, cx| list.append(60, cx)));
    frames(cx, handle, &view, 2);
    assert!(follows(cx, &list), "the list still follows its end after sixty rows were added at once");
    assert!(below(cx, &list) <= 0.5, "the end is {} points below the box two frames after the rows came", below(cx, &list));
}

#[gpui_kit::test]
fn a_jump_to_the_end_asked_in_the_turn_that_brings_the_rows_lands_on_the_last_of_them(cx: &mut TestAppContext) {
    let _guard = probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let (handle, view, list) = standing_on_its_end(cx);
    // A reader who went up the Thread by hand, so that it follows nothing.
    cx.update(|cx| {
        let handle = list.read(cx).wheel_handle();
        let at = handle.offset();
        handle.set_offset(point(at.x, at.y + px(900.0)));
    });
    frames(cx, handle, &view, 2);
    assert!(!follows(cx, &list) && below(cx, &list) > 100.0, "the reader is up in the Thread");
    // Rows come and the jump is asked for in the same turn: the count that the jump needs is the one after the rows.
    cx.update(|cx| {
        list.update(cx, |list, cx| {
            list.append(60, cx);
            list.scroll_to_end(cx);
        })
    });
    frames(cx, handle, &view, 2);
    assert!(below(cx, &list) <= 0.5, "the jump left the list {} points short of its end", below(cx, &list));
    assert!(follows(cx, &list), "and the list follows its end again");
}
