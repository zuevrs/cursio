//! A finger of a pad over the Thread (`scroller.rs`, `wheel_glide`): over a list at rest it updates no entity, and over a glide it still lets go of it. The renderer that the program ships
//! with (GPUI Fast) takes a frame for a scroll only when no listener of the wheel event updated an entity, an update that changes nothing included, so the finger's listener
//! reads the state first and updates it only when there is a move to let go of. An update that changes nothing is not seen by the state (it notifies nobody), so the tests count what the
//! listener did (`pad_lets_go`) as well as what the state was told.

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::pad_lets_go;
use std::cell::Cell;
use std::rc::Rc;

/// The Thread of the tests: turns that are over, far more than the pane shows.
fn thread() -> Scene {
    Scene { name: "pad_at_rest", history: finished(30), later: Vec::new(), front: true, find: false }
}

/// How many times the state of the list is told that it changed, from now on: the count, and the subscription that keeps it (dropping it ends the count).
fn watch(opened: &Opened, cx: &mut TestAppContext) -> (Rc<Cell<usize>>, gpui_kit::Subscription) {
    let state = cx.update(|cx| opened.view.read(cx).list.clone());
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    let watching = cx.update(|cx| cx.observe(&state, move |_, _| counted.set(counted.get() + 1)));
    (count, watching)
}

/// Whether the list has a glide on its way.
fn going(opened: &Opened, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| opened.view.read(cx).list.read(cx).wheel_goes())
}

/// A swipe of a pad over a Thread that is at rest moves the rows by what the finger moved, and the listener of the wheel updates no entity for it: it reads the state, finds no move to let
/// go of, and leaves it. The state is not told that it changed either.
#[gpui_kit::test]
fn a_finger_over_a_thread_at_rest_moves_the_rows_and_updates_no_entity(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::Above(400.0));
    assert!(!going(&opened, cx), "the Thread is at rest");
    let (told, _watching) = watch(&opened, cx);
    let mut seen = opened.draw(cx);
    pad_lets_go::take();
    let mut moved = 0.0;
    for _ in 0..5 {
        opened.wheel(cx, Wheel::Pixels(12.0));
        let now = opened.frame(cx);
        moved += seen.step_to(&now).scroll;
        seen = now;
    }
    assert!((moved - 60.0).abs() < 1.5, "five swipes of 12 points moved the rows by what the fingers moved: {moved}");
    assert_eq!(pad_lets_go::take(), 0, "no update of the state was made for a finger over a list at rest");
    assert_eq!(told.get(), 0, "and the state was not told that it changed");
}

/// A finger that comes while a glide is on its way lets go of it: the state is updated once, the move is gone, and the rows are where the finger took them and stay there. The finger
/// that follows finds nothing to let go of, and leaves the state alone again.
#[gpui_kit::test]
fn a_finger_over_a_glide_lets_go_of_it_and_the_next_finger_leaves_the_state_alone(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::Above(500.0));
    opened.wheel(cx, Wheel::Notch);
    opened.frame(cx);
    let on_the_way = opened.frame(cx);
    assert!(going(&opened, cx), "a notch of a wheel has begun a glide, and it is on its way");

    pad_lets_go::take();
    opened.wheel(cx, Wheel::Pixels(5.0));
    assert_eq!(pad_lets_go::take(), 1, "the finger updated the state once, to let go of the glide");
    assert!(!going(&opened, cx), "and the glide is gone");
    let touched = opened.draw(cx);
    assert!((on_the_way.step_to(&touched).scroll - 5.0).abs() < 1.0, "the finger moved the rows by what it moved, and the glide gave them nothing more");
    let mut seen = touched;
    for frame in 0..6 {
        let now = opened.frame(cx);
        assert!(seen.step_to(&now).scroll.abs() < 0.5, "frame {frame} after the finger: what was left of the glide is let go of, the rows stay");
        seen = now;
    }

    opened.wheel(cx, Wheel::Pixels(5.0));
    assert_eq!(pad_lets_go::take(), 0, "the next finger finds no glide and updates nothing");
}
