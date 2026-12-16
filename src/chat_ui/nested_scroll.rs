//! A box that scrolls its own lines inside the list of a Thread (the card of a command, opened, with more lines than `rich::SHELL_MOST`), and
//! where the wheel goes over it.
//!
//! The list of a Thread (`MessageScroller`) is a kit scroll area. Since gpui-kit 0.8 such an area owns the vertical wheel over it: it claims the
//! event in the capture phase, moves itself and stops the event, and it does so at its ends too (`gpui-base` `scroll_bounce.rs`), so GPUI's
//! own listener of a box inside it, which runs in the bubble phase, never hears a wheel while the Thread has anywhere to scroll. Kit 0.7.3
//! gave the same event to a mask that moved the list only where the list could move, and let it through at the end of the list that the wheel
//! is turned to, so a reader who was at the end of the Thread (where a Thread that follows its tail stands) could read the lines of the box.
//! `listen` gives that back and nothing more: the Thread still takes the wheel wherever it can move, the box takes it at the Thread's end, and a
//! box that is at its own end hands the event to the list.
//!
//! The box listens in the capture phase too. It is registered while its row paints, which is after the list has claimed the wheel and before the
//! list acts, so it is the one that is asked first; it moves its own `ScrollHandle` and stops the event, and then the list does nothing.
//!
//! Who has the wheel first is the box's `Wheel`: the Thread's, as above (the output of a command that is over, which is read where the Thread ends), or the box's own
//! (the words of a message of his that is open, `open_box`, and the output of a command that is at work, `listen_live`: boxes that a person scrolls where they stand and
//! not only at the end of the Thread): such a box takes the wheel wherever it can move, and at its own end hands the event on to the list, as a page does with a box inside it.
//! The box of a command at work is also read as its lines come (`follow`, `let_go_after`): it stays on its last line until the reader scrolls up from it.

use super::*;
// GPUI's own `px`, not the interface's scaled one (`crate::scale::px`, which `super::*` brings): the wheel and the box's offset are in real points.
use gpui_kit::{HitboxBehavior, ListOffset, Pixels, Point, ScrollDelta, ScrollEvent, ScrollHandle, canvas, px};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// Where the boxes of one Thread are scrolled to, by the item that each is a card of: a box keeps its place across frames, and while its card
/// is shut and opened again.
#[derive(Default)]
pub(super) struct Boxes {
    handles: RefCell<HashMap<usize, ScrollHandle>>,
    /// The boxes that are read as their lines come (the output of a command at work), by item: whether the reader has let go of the end of each (`let_go_after`). A box that
    /// is not here follows its end, as one that was never scrolled does.
    live: RefCell<HashMap<usize, Rc<Cell<bool>>>>,
    /// For the same boxes: how many lines of what the command printed were not in the box when it was last drawn (`chat::live_left_out`), to tell how many went off its top since.
    gone: RefCell<HashMap<usize, usize>>,
}

impl Boxes {
    /// The scroll handle of the box of the item `ix`, made the first time it is asked for.
    pub(super) fn handle(&self, ix: usize) -> ScrollHandle {
        self.handles.borrow_mut().entry(ix).or_default().clone()
    }

    /// Whether the reader of the box of the item `ix`, which is read as its lines come, has let go of its end: false until he scrolls up from it.
    pub(super) fn let_go(&self, ix: usize) -> Rc<Cell<bool>> {
        self.live.borrow_mut().entry(ix).or_default().clone()
    }

    /// The box of the item `ix` is no longer read as its lines come (its call is over, and what it holds is the card of what was printed): it begins at its first line, as the box of a call that
    /// was never at work does, and what the reader let go of is forgotten. A box that never was one that is followed is left as it is.
    pub(super) fn over(&self, ix: usize) {
        self.gone.borrow_mut().remove(&ix);
        if self.live.borrow_mut().remove(&ix).is_some() {
            self.rest(ix);
        }
    }

    /// How many lines went off the top of the box of the item `ix` since it was last drawn, where `left_out` is how many lines of what its command printed are not in it now: the box holds the
    /// last lines of what was printed, so with each line that comes the first goes, and what a reader scrolled to moves up by it (`keep_place`). Nothing the first time a box is drawn.
    pub(super) fn went_since(&self, ix: usize, left_out: usize) -> usize {
        let before = self.gone.borrow_mut().insert(ix, left_out);
        before.map_or(0, |before| left_out.saturating_sub(before))
    }

    /// The box of the item `ix` taken back to its first line, if it has been made: a box that was shut and is opened again begins at its top, as a box that was
    /// never opened does. No box is made for it.
    pub(super) fn rest(&self, ix: usize) {
        if let Some(handle) = self.handles.borrow().get(&ix) {
            let offset = handle.offset();
            if offset.y != px(0.0) {
                handle.set_offset(gpui_kit::point(offset.x, px(0.0)));
            }
        }
    }
}

/// Who has the wheel over a box that scrolls its own lines inside the list of a Thread, where both could move for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wheel {
    /// The Thread's list first: the box has the wheel only where the list cannot move that way (a Thread at its end, where it follows its tail), so that the lines of a
    /// command can be read there and the Thread is never held by a box on its way up.
    Thread,
    /// The box first: it has the wheel wherever it can move that way, and the list has it where the box is at its end.
    Own,
}

impl Wheel {
    /// Whether the list counts as moving, for the box's rule (`taken`): as it is for the Thread's wheel, and never for the box's own, which asks nothing of the list.
    pub(super) fn defers(self, list_moves: bool) -> bool {
        matches!(self, Wheel::Thread) && list_moves
    }
}

impl ChatView {
    /// Whether the list of the Thread could move for a wheel that goes `towards_end` (down the Thread) or back towards its start: it cannot at
    /// the end that the wheel is turned to, and a Thread that is shorter than its pane has no way to move at all.
    pub(super) fn list_moves(&self, towards_end: bool, cx: &App) -> bool {
        let list = self.list.read(cx);
        if towards_end {
            list.is_scrolled_up()
        } else {
            let top = list.logical_scroll_top();
            top != ListOffset::default() && (top.item_ix > 0 || top.offset_in_item > px(0.5))
        }
    }
}

/// Where the box is scrolled to when it takes a wheel event of `dy` (and `dx`) points, and none when it does not: a sideways event is the
/// one of a code block or a table, the list takes the event while it can still move (`list_moves`), and a box with nothing more to show that
/// way gives it to the list as well. `offset` is the box's offset (0 at its top, down to `-most`).
pub(super) fn taken(dy: f32, dx: f32, list_moves: bool, offset: f32, most: f32) -> Option<f32> {
    if dy == 0.0 || dx.abs() > dy.abs() || list_moves || most <= 0.0 {
        return None;
    }
    let now = offset.clamp(-most, 0.0);
    let next = (now + dy).clamp(-most, 0.0);
    (next != now).then_some(next)
}

/// How near the end of a box, in points, a reader who scrolls down counts as being at it again: a wheel does not stop on the last point, and a box that is read as its lines
/// come takes up its end once he is this close (T3 Code's panel does the same at 8).
const AT_END: f32 = 8.0;

/// Whether the reader of a box that is read as its lines come has let go of its end, after a wheel of `dy` points moved the box to `offset` (0 at its top, `-most` at its end;
/// `dy` above zero goes up the box). A wheel that goes up lets go, however little it moves: a box that took it up again within a few points would hold a slow swipe at the end. A wheel
/// that goes down takes the end up again once it has brought the reader within `AT_END` of it. Anything else leaves it as it was, and so does a box that did not move.
pub(super) fn let_go_after(let_go: bool, dy: f32, offset: f32, most: f32) -> bool {
    let most = most.max(0.0);
    if dy > 0.0 {
        true
    } else if dy < 0.0 && most + offset.clamp(-most, 0.0) <= AT_END {
        false
    } else {
        let_go
    }
}

/// The box `inner`, which scrolls by `handle`, with the ear that gives it the wheel at the end of its Thread. The ear is a layer of the box's own
/// size beside it, and not a child, which would slide away with the lines; it is inert where something in front of the box (a menu, a sheet)
/// hides it, as the kit's own areas are.
pub(super) fn listen(inner: AnyElement, handle: ScrollHandle, view: WeakEntity<ChatView>, name: String) -> AnyElement {
    listen_with(inner, handle, view, name, Wheel::Thread)
}

/// `listen` for a box whose `wheel` says who has the wheel first.
pub(super) fn listen_with(inner: AnyElement, handle: ScrollHandle, view: WeakEntity<ChatView>, name: String, wheel: Wheel) -> AnyElement {
    ear(inner, handle, view, name, wheel, None)
}

/// `listen` for the box of a command at work, which is read as its lines come: it follows its end while the reader is at it (`follow`), and `let_go` is told when he scrolls up from it
/// and when he comes back (`let_go_after`). It is the reader's box and not the Thread's (`Wheel::Own`): a wheel that goes up has to reach it, where the Thread would take that wheel wherever it can
/// move, so that a box could be read only downwards.
pub(super) fn listen_live(inner: AnyElement, handle: ScrollHandle, view: WeakEntity<ChatView>, name: String, let_go: Rc<Cell<bool>>) -> AnyElement {
    ear(inner, handle, view, name, Wheel::Own, Some(let_go))
}

/// A box that is read as its lines come is put on its end for the frame that is being made, if the reader has not let go of it: the scroll handle takes the end at the layout of the box,
/// where the lines that came since the last frame are already in it, so the box is never a frame behind its last line.
pub(super) fn follow(handle: &ScrollHandle, let_go: &Cell<bool>) {
    if !let_go.get() {
        handle.scroll_to_bottom();
    }
}

/// Where a box that is scrolled to `offset` (0 at its top, down to its end) is put when `went` lines of `line` points have gone off its top: the lines that the reader is at are as many lines nearer the top,
/// and the box moves up by as much so that they stay where he is looking, and not past its top (where the lines that he was at are gone themselves).
pub(super) fn kept_place(offset: f32, went: usize, line: f32) -> f32 {
    (offset + went as f32 * line).min(0.0)
}

/// A reader who has let go of the end of a box that is read as its lines come keeps his place while its first lines go: the box moves up by the lines that went (`kept_place`). A box that follows its end has
/// no place to keep.
pub(super) fn keep_place(handle: &ScrollHandle, let_go: &Cell<bool>, went: usize, line: f32) {
    if went == 0 || !let_go.get() {
        return;
    }
    let offset = handle.offset();
    handle.set_offset(gpui_kit::point(offset.x, px(kept_place(f32::from(offset.y), went, line))));
}

/// What a turn of the wheel moves a box by, in points (`y` is more than nothing when it goes up the box): a trackpad's points as they are and the lines of a mouse wheel at `line` points each. A wheel that
/// the system is set to turn one screen at a time says four billion lines for a notch (`wheel::screens`), which would take the box to its end: its notch is the height of the box, and the box is
/// read a screenful at a time.
fn turn_of(delta: ScrollDelta, line: Pixels, height: Pixels) -> Point<Pixels> {
    match crate::wheel::screens(delta) {
        Some(screens) => gpui_kit::point(px(0.0), height * screens),
        None => delta.pixel_delta(line),
    }
}

fn ear(inner: AnyElement, handle: ScrollHandle, view: WeakEntity<ChatView>, name: String, wheel: Wheel, let_go: Option<Rc<Cell<bool>>>) -> AnyElement {
    let ear = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let at = window.current_view();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = turn_of(event.delta, window.line_height(), handle.bounds().size.height);
                let list_moves = wheel.defers(view.read_with(cx, |this, cx| this.list_moves(delta.y < px(0.0), cx)).unwrap_or(true));
                let offset = handle.offset();
                let most = f32::from(handle.max_offset().y);
                let Some(next) = taken(f32::from(delta.y), f32::from(delta.x), list_moves, f32::from(offset.y), most) else {
                    return;
                };
                handle.set_offset(gpui_kit::point(offset.x, px(next)));
                if let Some(let_go) = &let_go {
                    let_go.set(let_go_after(let_go.get(), f32::from(delta.y), next, most));
                }
                cx.notify(at);
                cx.stop_propagation();
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    named(div().relative().w_full().child(inner).child(ear), move || name).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Boxes, Wheel, taken, turn_of};
    use gpui_kit::{ScrollDelta, point, px};

    #[test]
    fn a_box_takes_the_wheel_only_where_the_list_of_the_thread_cannot_move_and_it_can() {
        // At the end of the Thread (the list cannot move), a wheel that goes down moves a box that has lines below.
        assert_eq!(taken(-30.0, 0.0, false, 0.0, 100.0), Some(-30.0));
        // It does not go past the box's own end, and what is left is not taken at all.
        assert_eq!(taken(-300.0, 0.0, false, -80.0, 100.0), Some(-100.0));
        assert_eq!(taken(-30.0, 0.0, false, -100.0, 100.0), None);
        // Back up the box, and not past its top.
        assert_eq!(taken(30.0, 0.0, false, -50.0, 100.0), Some(-20.0));
        assert_eq!(taken(30.0, 0.0, false, 0.0, 100.0), None);
        // While the list can move it takes the wheel, as it did.
        assert_eq!(taken(-30.0, 0.0, true, 0.0, 100.0), None);
        // A sideways swipe is for the code block under the pointer, and a box with nothing to scroll has nothing to take.
        assert_eq!(taken(-3.0, 40.0, false, 0.0, 100.0), None);
        assert_eq!(taken(-30.0, 0.0, false, 0.0, 0.0), None);
        assert_eq!(taken(0.0, 0.0, false, -10.0, 100.0), None);
    }

    #[test]
    fn the_box_that_has_the_wheel_first_takes_it_where_the_list_could_move_and_hands_it_on_at_its_end() {
        for list_moves in [false, true] {
            // The Thread's wheel defers to the list as long as the list can move; the box's own never does.
            assert_eq!(Wheel::Thread.defers(list_moves), list_moves);
            assert!(!Wheel::Own.defers(list_moves));
            let deferred = Wheel::Own.defers(list_moves);
            // So a box in the middle of a Thread moves for a wheel that goes either way, where it has lines that way...
            assert_eq!(taken(-30.0, 0.0, deferred, -50.0, 100.0), Some(-80.0));
            assert_eq!(taken(30.0, 0.0, deferred, -50.0, 100.0), Some(-20.0));
            // ... and at its last line a wheel that goes down is not taken, which is the list's, as one at its first line that goes up.
            assert_eq!(taken(-30.0, 0.0, deferred, -100.0, 100.0), None);
            assert_eq!(taken(30.0, 0.0, deferred, 0.0, 100.0), None);
        }
        // The Thread's wheel does not move it while the list can.
        assert_eq!(taken(-30.0, 0.0, Wheel::Thread.defers(true), -50.0, 100.0), None);
    }

    #[test]
    fn a_box_is_taken_back_to_its_first_line_only_if_it_was_made_and_keeps_its_place_across() {
        let boxes = Boxes::default();
        boxes.rest(3);
        assert!(boxes.handles.borrow().is_empty(), "no box is made to be taken back");
        let handle = boxes.handle(3);
        handle.set_offset(point(px(-4.0), px(-120.0)));
        assert_eq!(boxes.handle(3).offset().y, px(-120.0), "the place is kept from one frame to the next");
        boxes.rest(3);
        assert_eq!(handle.offset().y, px(0.0));
        assert_eq!(handle.offset().x, px(-4.0), "and only the line is taken back");
        boxes.rest(7);
        assert_eq!(boxes.handles.borrow().len(), 1);
    }

    #[test]
    fn an_offset_that_the_div_has_not_clamped_yet_is_read_clamped() {
        // The div clamps its offset at its next paint; an event that arrives before it must not read room that is not there.
        assert_eq!(taken(-10.0, 0.0, false, -140.0, 100.0), None);
        assert_eq!(taken(10.0, 0.0, false, 30.0, 100.0), None);
    }

    /// A notch of a wheel that the system is set to turn one screen at a time (`wheel::screens`) is the height of the box, whichever way it goes, and the box that it moves is read a screenful at a time:
    /// one that has more lines than a screen is not taken to its end by the first notch.
    #[test]
    fn a_notch_of_a_wheel_set_to_a_screen_at_a_time_moves_a_box_by_its_height_and_not_to_its_end() {
        const PAGE: f32 = u32::MAX as f32;
        let (line, height) = (px(25.0), px(300.0));
        // Down the box (a delta that is less than nothing): a height, and the box moves by it.
        let down = turn_of(ScrollDelta::Lines(point(0.0, -PAGE)), line, height);
        assert_eq!(down, point(px(0.0), px(-300.0)));
        assert_eq!(taken(f32::from(down.y), f32::from(down.x), false, 0.0, 1000.0), Some(-300.0));
        assert_eq!(taken(f32::from(down.y), f32::from(down.x), false, -300.0, 1000.0), Some(-600.0), "the second notch is the second screen");
        assert_eq!(taken(f32::from(down.y), f32::from(down.x), false, -800.0, 1000.0), Some(-1000.0), "and the last of them goes no farther than the end");
        // Up the box, and a part of a notch of a wheel with a finer step is a part of the height.
        let up = turn_of(ScrollDelta::Lines(point(0.0, PAGE)), line, height);
        assert_eq!(taken(f32::from(up.y), f32::from(up.x), false, -500.0, 1000.0), Some(-200.0));
        let tenth = turn_of(ScrollDelta::Lines(point(0.0, -PAGE / 10.0)), line, height);
        assert!((f32::from(tenth.y) + 30.0).abs() < 1.0e-3, "{tenth:?}");
        assert_eq!(f32::from(tenth.x), 0.0);
    }

    /// What the notch was before the height of a box was its page (`wheel::Before` holds that back): four billion lines of the window, which take a box of any length to its end in one notch, whatever its height.
    #[test]
    fn counted_in_lines_a_notch_of_such_a_wheel_took_a_box_to_its_end_whatever_its_height() {
        const PAGE: f32 = u32::MAX as f32;
        let _before = crate::wheel::Before::held();
        let (line, height) = (px(25.0), px(300.0));
        let down = turn_of(ScrollDelta::Lines(point(0.0, -PAGE)), line, height);
        assert!(f32::from(down.y) < -1.0e9, "{down:?}");
        assert_eq!(taken(f32::from(down.y), f32::from(down.x), false, 0.0, 1000.0), Some(-1000.0));
        let up = turn_of(ScrollDelta::Lines(point(0.0, PAGE)), line, height);
        assert_eq!(taken(f32::from(up.y), f32::from(up.x), false, -500.0, 1000.0), Some(0.0));
    }

    /// What is not a screen is moved by what it said: the lines of a mouse at a line of the window each (the most that the system's setting takes is a hundred), and a trackpad's points as they are, sideways too.
    #[test]
    fn a_notch_of_lines_and_a_swipe_of_points_move_a_box_by_what_they_say_whatever_its_height() {
        let line = px(25.0);
        for height in [px(0.0), px(300.0), px(5000.0)] {
            assert_eq!(turn_of(ScrollDelta::Lines(point(0.0, -3.0)), line, height), point(px(0.0), px(-75.0)));
            assert_eq!(turn_of(ScrollDelta::Lines(point(0.0, 100.0)), line, height), point(px(0.0), px(2500.0)));
            assert_eq!(turn_of(ScrollDelta::Lines(point(-3.0, 0.0)), line, height), point(px(-75.0), px(0.0)));
            assert_eq!(turn_of(ScrollDelta::Pixels(point(px(4.0), px(-30.0))), line, height), point(px(4.0), px(-30.0)));
        }
    }
}
