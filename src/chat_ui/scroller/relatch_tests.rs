//! A list that a hand left a few points short of its end follows the end again once the hand is still (`MessageScrollerState::relatch`, Cursor's idle at the bottom): the first step of a
//! hand upward lets go of the end however small it is, and the library takes the end back only within one point. The rows are bare boxes in a bare list, so what the tests read is whether
//! the list follows and how far its end is below the box, and nothing of how a Thread looks.

use super::*;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, IntoElement, Render, TestAppContext, WindowOptions};

const ROWS: usize = 40;
const ROW: f32 = 100.0;

/// A list of `ROWS` rows of `ROW` points. `allowed` is what the owner of the list says of the end in a frame (`MessageScroller::with_idle_relatch`).
struct Bare {
    list: Entity<MessageScrollerState>,
    allowed: Rc<Cell<bool>>,
}

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |_: usize, _: &mut Window, _: &mut App| div().w_full().h(px(ROW));
        MessageScroller::new("relatch", self.list.clone(), row)
            .jump_button(false)
            .with_idle_relatch(self.allowed.get())
            .with_row_style(StyleRefinement::default().pb(px(0.0)))
            .into_any_element()
    }
}

/// `count` frames of the window.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Bare>, count: usize) {
    for _ in 0..count {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
}

/// A step of the hand upward of `by` points, as the wheel handler gives it (`Padded::set_offset`): it is a hand's, and it lets go of the end however small it is.
fn step_up(cx: &mut TestAppContext, list: &Entity<MessageScrollerState>, by: f32) {
    cx.update(|cx| {
        let handle = list.read(cx).wheel_handle();
        let at = handle.offset();
        handle.set_offset(point(at.x, at.y + px(by)));
    });
}

fn follows(cx: &mut TestAppContext, list: &Entity<MessageScrollerState>) -> bool {
    cx.update(|cx| list.read(cx).is_following_tail())
}

fn below(cx: &mut TestAppContext, list: &Entity<MessageScrollerState>) -> f32 {
    cx.update(|cx| list.read(cx).below())
}

#[gpui_kit::test]
fn a_list_that_a_small_step_left_short_of_its_end_follows_it_again_once_the_hand_is_still(cx: &mut TestAppContext) {
    let _guard = probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let allowed = Rc::new(Cell::new(true));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            let list = cx.new(|cx| MessageScrollerState::new(ROWS, cx));
            cx.new(|_| Bare { list, allowed: allowed.clone() })
        })
        .expect("a window")
    });
    let list = cx.update(|cx| view.read(cx).list.clone());
    frames(cx, handle, &view, 4);
    assert!(follows(cx, &list) && below(cx, &list) <= 0.5, "the list stands on its end and follows it before the hand moves");

    // Two points up, as a pad that rests and drifts gives: the follow is let go of and the end is two points away.
    step_up(cx, &list, 2.0);
    frames(cx, handle, &view, 2);
    assert!(!follows(cx, &list), "a step of the hand upward lets go of the end, however small");
    assert!((below(cx, &list) - 2.0).abs() <= 0.6, "the end is {} points below the box, and the step was two", below(cx, &list));

    // The hand was on the list a moment ago: the list is still his, and takes nothing.
    crate::widgets::advance_clock(Duration::from_millis(100));
    frames(cx, handle, &view, 2);
    assert!(!follows(cx, &list), "within the time of the hand the list does not take the end");

    // The hand has been still for longer than that: the list takes the end back before it is laid out, and follows what is added at it.
    crate::widgets::advance_clock(Duration::from_millis(200));
    frames(cx, handle, &view, 1);
    assert!(follows(cx, &list) && below(cx, &list) <= 0.5, "the hand has been still: the list follows its end again (follows {}, {} points below)", follows(cx, &list), below(cx, &list));
    cx.update(|cx| list.update(cx, |list, cx| list.append(1, cx)));
    frames(cx, handle, &view, 3);
    assert!(follows(cx, &list) && below(cx, &list) <= 0.5, "a row that was added is followed: follows {}, {} points below", follows(cx, &list), below(cx, &list));

    // Twelve points up is a reader who has gone up: a long time later the list is where he left it, and a row that is added is not followed.
    step_up(cx, &list, 12.0);
    frames(cx, handle, &view, 2);
    crate::widgets::advance_clock(Duration::from_secs(2));
    frames(cx, handle, &view, 2);
    assert!(!follows(cx, &list), "a reader 12 points up is up in the Thread, whatever the time since his hand");
    cx.update(|cx| list.update(cx, |list, cx| list.append(1, cx)));
    frames(cx, handle, &view, 3);
    assert!(!follows(cx, &list) && below(cx, &list) > RETAKE, "what is added is not followed for him");

    // Back at the end by his own way, and two points up again where the owner says that the end is not the list's to take (a page that a sent message keeps): nothing is
    // taken, however long the hand is still.
    cx.update(|cx| list.update(cx, |list, cx| list.scroll_to_end(cx)));
    frames(cx, handle, &view, 3);
    assert!(follows(cx, &list), "the way to the end gives the end back");
    allowed.set(false);
    step_up(cx, &list, 2.0);
    frames(cx, handle, &view, 2);
    crate::widgets::advance_clock(Duration::from_secs(2));
    frames(cx, handle, &view, 2);
    assert!(!follows(cx, &list), "the owner keeps the end: the list does not take it");
}

#[test]
fn the_end_is_taken_back_only_within_the_retake_and_with_the_hand_idle() {
    let idle = Some(IDLE);
    assert!(takes_the_end_back(2.0, idle), "two points short, the hand still");
    assert!(takes_the_end_back(RETAKE, idle), "as far as the way back to the latest counts as at the end");
    assert!(!takes_the_end_back(RETAKE + 0.5, idle), "further is up in the Thread, and the way back to the latest is up for it");
    assert!(!takes_the_end_back(0.0, idle), "on the end the library takes it itself");
    assert!(!takes_the_end_back(2.0, Some(IDLE - Duration::from_millis(1))), "a hand that was on the list a moment ago has it");
    assert!(takes_the_end_back(2.0, None), "a list that no hand has moved is left short of its end by the window, which takes it back");
}
