//! A list that was held off its end for words that were selected (`MessageScroller::with_hold`) follows the end again when the words are let go, if it followed it when they were selected: the
//! reader who selected words of an answer that was being written has not left the end, and the Thread goes on with it. A hand that moved the list in between has the list, a list that did not
//! follow stays, and nothing moves under a press (the words are let go by one: it may be the click of the button over them). The rows are bare boxes in a bare list, so what the tests read is whether
//! the list follows and how far its end is below the box, and nothing of how a Thread looks.

use super::*;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, InputEvent as _, IntoElement, Render, TestAppContext, WindowOptions};

const ROWS: usize = 40;
const ROW: f32 = 100.0;

/// A list of `ROWS` rows of `ROW` points that is held for as long as `hold` says (`MessageScroller::with_hold`).
struct Bare {
    list: Entity<MessageScrollerState>,
    hold: Rc<Cell<bool>>,
}

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |_: usize, _: &mut Window, _: &mut App| div().w_full().h(px(ROW));
        MessageScroller::new("selection-hold", self.list.clone(), row)
            .jump_button(false)
            .with_hold(self.hold.get())
            .with_row_style(StyleRefinement::default().pb(px(0.0)))
            .into_any_element()
    }
}

/// The window of the list with what a test moves it by.
struct Open {
    _guard: probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
    handle: AnyWindowHandle,
    view: Entity<Bare>,
    list: Entity<MessageScrollerState>,
    hold: Rc<Cell<bool>>,
}

fn open(cx: &mut TestAppContext) -> Open {
    let guard = probe::lock_window();
    let clock = crate::widgets::step_clock_in_test();
    let hold = Rc::new(Cell::new(false));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        let hold = hold.clone();
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            let list = cx.new(|cx| MessageScrollerState::new(ROWS, cx));
            cx.new(|_| Bare { list, hold })
        })
        .expect("a window")
    });
    let list = cx.update(|cx| view.read(cx).list.clone());
    Open { _guard: guard, _clock: clock, handle, view, list, hold }
}

impl Open {
    /// `count` frames of the window.
    fn frames(&self, cx: &mut TestAppContext, count: usize) {
        for _ in 0..count {
            cx.update_window(self.handle, |_, window, cx| {
                self.view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
            })
            .expect("the window is open");
        }
    }

    fn follows(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.list.read(cx).is_following_tail())
    }

    fn below(&self, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.list.read(cx).below())
    }

    /// A step of the hand upward of `by` points, as the wheel handler gives it (`Padded::set_offset`).
    fn step_up(&self, cx: &mut TestAppContext, by: f32) {
        cx.update(|cx| {
            let handle = self.list.read(cx).wheel_handle();
            let at = handle.offset();
            handle.set_offset(point(at.x, at.y + px(by)));
        });
    }

    fn append(&self, cx: &mut TestAppContext, rows: usize) {
        cx.update(|cx| self.list.update(cx, |list, cx| list.append(rows, cx)));
    }

    /// The left button goes down (`down`) or up in the window, over the list.
    fn button(&self, cx: &mut TestAppContext, down: bool) {
        let position = point(px(40.0), px(40.0));
        cx.update_window(self.handle, |_, window, cx| {
            let event = if down {
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input()
            } else {
                gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input()
            };
            let _ = window.dispatch_event(event, cx);
        })
        .expect("the window is open");
    }

    /// The list stands on its end and follows it, as a Thread does before anything is selected.
    fn at_the_end(&self, cx: &mut TestAppContext) {
        self.frames(cx, 4);
        assert!(self.follows(cx) && self.below(cx) <= 0.5, "the list stands on its end and follows it before words are selected");
    }
}

#[gpui_kit::test]
fn a_list_that_followed_its_end_when_words_were_selected_follows_it_again_when_they_are_let_go(cx: &mut TestAppContext) {
    let o = open(cx);
    o.at_the_end(cx);

    // A list that stands on its end takes it up again by itself in each frame until rows come under it, so the hold shows only once they do.
    o.hold.set(true);
    o.frames(cx, 2);
    o.append(cx, 3);
    o.frames(cx, 3);
    assert!(!o.follows(cx) && o.below(cx) > 0.5, "rows that are added while the words are held are not followed: follows {}, {} points below", o.follows(cx), o.below(cx));

    o.hold.set(false);
    o.frames(cx, 2);
    assert!(o.follows(cx) && o.below(cx) <= 0.5, "the words are let go: the list is at its end again (follows {}, {} points below)", o.follows(cx), o.below(cx));
    o.append(cx, 2);
    o.frames(cx, 3);
    assert!(o.follows(cx) && o.below(cx) <= 0.5, "and it follows what is added after: follows {}, {} points below", o.follows(cx), o.below(cx));
}

#[gpui_kit::test]
fn a_hand_that_moved_the_list_while_words_were_held_keeps_it_where_it_put_it(cx: &mut TestAppContext) {
    let o = open(cx);
    o.at_the_end(cx);

    o.hold.set(true);
    o.frames(cx, 2);
    o.step_up(cx, 250.0);
    o.frames(cx, 2);
    let there = o.below(cx);
    assert!(!o.follows(cx) && there > 200.0, "the reader went up: follows {}, {there} points below", o.follows(cx));
    o.append(cx, 2);
    o.frames(cx, 2);

    o.hold.set(false);
    o.frames(cx, 3);
    assert!(!o.follows(cx), "the list is the reader's: it does not go back to its end when the words are let go");
    assert!(o.below(cx) >= there - 0.6, "and it stands where he left it: it was {there} points above its end, and is {} now", o.below(cx));
}

#[gpui_kit::test]
fn a_list_that_did_not_follow_its_end_when_words_were_selected_stays_where_it_is_when_they_are_let_go(cx: &mut TestAppContext) {
    let o = open(cx);
    o.at_the_end(cx);
    o.step_up(cx, 250.0);
    o.frames(cx, 2);
    assert!(!o.follows(cx), "the reader is up in the Thread");
    let there = o.below(cx);

    o.hold.set(true);
    o.frames(cx, 3);
    o.hold.set(false);
    o.frames(cx, 3);
    assert!(!o.follows(cx), "the list did not follow before the words: it does not after");
    assert!((o.below(cx) - there).abs() <= 0.6, "and it has not moved: it was {there} points above its end, and is {} now", o.below(cx));
}

#[gpui_kit::test]
fn the_list_does_not_go_back_to_its_end_under_a_press_and_does_when_the_button_is_up(cx: &mut TestAppContext) {
    let o = open(cx);
    o.at_the_end(cx);
    o.hold.set(true);
    o.frames(cx, 2);
    o.append(cx, 2);
    o.frames(cx, 2);
    let there = o.below(cx);
    assert!(!o.follows(cx) && there > 0.5, "the words are held and rows were added under them");

    // The press lets the words go (the kit clears them as it begins), and the list stands while the button is down: the press may be the click of a button over the words.
    o.button(cx, true);
    o.hold.set(false);
    o.frames(cx, 3);
    assert!(!o.follows(cx) && (o.below(cx) - there).abs() <= 0.6, "under the press the list stands: follows {}, {} points below (was {there})", o.follows(cx), o.below(cx));

    o.button(cx, false);
    o.frames(cx, 2);
    assert!(o.follows(cx) && o.below(cx) <= 0.5, "the button is up: the list is at its end (follows {}, {} points below)", o.follows(cx), o.below(cx));
}

#[gpui_kit::test]
fn words_that_are_selected_again_under_a_press_hold_the_list_as_the_first_did(cx: &mut TestAppContext) {
    let o = open(cx);
    o.at_the_end(cx);
    o.hold.set(true);
    o.frames(cx, 2);

    // The press clears the words and the drag makes new ones: the list was never let go in between, and the hold begun by the first is the hold of the second.
    o.button(cx, true);
    o.hold.set(false);
    o.frames(cx, 1);
    o.button(cx, false);
    o.hold.set(true);
    o.append(cx, 2);
    o.frames(cx, 3);
    assert!(!o.follows(cx) && o.below(cx) > 0.5, "the new words hold the list: follows {}, {} points below", o.follows(cx), o.below(cx));

    o.hold.set(false);
    o.frames(cx, 2);
    assert!(o.follows(cx) && o.below(cx) <= 0.5, "they are let go: the list is at its end (follows {}, {} points below)", o.follows(cx), o.below(cx));
}

#[test]
fn the_end_is_taken_back_only_when_the_list_followed_it_no_hand_moved_it_and_nothing_else_holds_it() {
    let then = Selected { followed: true, hand: 3 };
    assert!(retakes_the_end(then, 3, false), "it followed, and nothing has moved it");
    assert!(!retakes_the_end(then, 4, false), "a hand moved the list: it is the reader's");
    assert!(!retakes_the_end(then, 3, true), "a press on a row that opens, or a page, holds the list");
    assert!(!retakes_the_end(Selected { followed: false, hand: 3 }, 3, false), "a list that did not follow has no end to go back to");
}
