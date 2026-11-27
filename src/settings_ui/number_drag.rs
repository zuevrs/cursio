//! A number of Settings that is dragged sideways: a press on the number of a row, held and moved, changes it one step for each 6 points that the pointer goes from where it was pressed (Shift: ten
//! steps for each; Option: a tenth of a step, on a row that takes decimals), never past the ends of the row's range, and Escape while the pointer is held puts the number back as it was.
//!
//! What the number does is `value_after_drag`, a function of the number as it was pressed, how far the pointer went, the row's step and range and the keys held, and nothing else, so the same pull
//! gives the same number whichever way the pointer got there. A row says what it is by a `Walk`: its number, its step and range, and the pick that a number makes. The steppers that have no
//! `Walk` (a row of words, a number that is on and off) are not pulled. A click that does not move is not a pull: GPUI starts a drag only after the pointer has gone a few points, and the press
//! still gives the stepper the keyboard, so its arrow keys step it.

use super::*;
use gpui_kit::{DragMoveEvent, Modifiers, MouseDownEvent, MouseUpEvent};
use std::rc::Rc;

/// How far the pointer goes for one step of the number, in points.
pub(super) const POINTS_PER_STEP: f32 = 6.0;

/// How many steps one step is while Shift is held.
pub(super) const SHIFT_STEPS: f64 = 10.0;

/// Which of the keys that change the size of a step are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) shift: bool,
    pub(super) option: bool,
}

impl Held {
    pub(super) fn of(modifiers: &Modifiers) -> Held {
        Held { shift: modifiers.shift, option: modifiers.alt }
    }
}

/// How big a step of a row is: the whole step of its arrows, and the least step that its number can have when that is smaller (the row takes decimals).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Step {
    pub(super) whole: f64,
    pub(super) fine: Option<f64>,
}

impl Step {
    /// A row whose number moves by whole steps only: Option changes nothing there.
    pub(super) const fn whole(size: f64) -> Step {
        Step { whole: size, fine: None }
    }

    /// A row that takes decimals: Option makes a step of a tenth of it.
    pub(super) fn tenth(size: f64) -> Step {
        Step { whole: size, fine: Some(size / 10.0) }
    }

    /// A row that takes decimals down to `fine`, which is not a tenth of its step (a line height of 1.20 goes by 0.05 and is written to the hundredth).
    pub(super) const fn down_to(size: f64, fine: f64) -> Step {
        Step { whole: size, fine: Some(fine) }
    }
}

/// A number, as the pointer was `dx` points from where it was pressed with the keys `held`: `start` moved by a step for each 6 points (the point that is short of a step is not one), the step
/// being the row's own, a tenth of it under Option on a row that has one, and ten of them under Shift; and then held to `range`. A pointer that has not gone a step leaves the number as it was, even
/// when the file said one outside the range.
pub(super) fn value_after_drag(start: f64, dx: f32, step: Step, range: (f64, f64), held: Held) -> f64 {
    let steps = (dx / POINTS_PER_STEP).trunc() as f64;
    if steps == 0.0 {
        return start;
    }
    let unit = match (held.option, step.fine) {
        (true, Some(fine)) => fine,
        _ => step.whole,
    };
    let times = if held.shift { SHIFT_STEPS } else { 1.0 };
    let (least, most) = range;
    // Not `clamp`, which panics on a range that is the wrong way round.
    let moved = (start + steps * times * unit).max(least).min(most);
    // Whole millionths: the sum of tenths is not a number a person would write.
    (moved * 1_000_000.0).round() / 1_000_000.0
}

/// What a row says to be pulled by: where its number stands, how it steps, how far it goes, and the pick that a number makes.
#[derive(Clone)]
pub(super) struct Walk {
    pub(super) start: f64,
    pub(super) step: Step,
    pub(super) range: (f64, f64),
    make: Rc<dyn Fn(f64) -> Pick>,
}

impl Walk {
    pub(super) fn new(start: f64, step: Step, range: (f64, f64), make: impl Fn(f64) -> Pick + 'static) -> Walk {
        Walk { start, step, range, make: Rc::new(make) }
    }

    /// A row whose numbers are a list, as the scrollback's are: the pull moves along the places of the list one step for each 6 points, from the place that is nearest to `now`, and `make`
    /// is the pick of a place's number.
    pub(super) fn along(places: Vec<f64>, now: f64, make: impl Fn(f64) -> Pick + 'static) -> Option<Walk> {
        let nearest = (0..places.len()).min_by(|a, b| (places[*a] - now).abs().total_cmp(&(places[*b] - now).abs()))?;
        let last = (places.len() - 1) as f64;
        Some(Walk::new(nearest as f64, Step::whole(1.0), (0.0, last), move |at| make(places[at as usize])))
    }

    /// The pick of the number `value`.
    pub(super) fn pick(&self, value: f64) -> Pick {
        (self.make)(value)
    }
}

/// A number that is being pulled: which row, where the pointer was when it was pressed, what the row said then, and what has been written since.
pub(super) struct Pulled {
    /// Which row, for the test that asks which one is pulled (`pulled_row`).
    #[cfg(test)]
    id: &'static str,
    origin: f32,
    walk: Walk,
    /// The pick that puts the row back as it was: Escape writes it, if anything was written.
    before: Pick,
    /// The number last written, so that a move that makes no new step writes nothing.
    written: f64,
    wrote: bool,
}

/// What GPUI carries while a number is pulled: which row, so that the other rows do not answer its moves.
#[derive(Clone, Copy)]
pub(super) struct NumberPull(&'static str);

/// What follows the pointer while a number is pulled: nothing, the number that changes under it is what is watched.
struct Nothing;

impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl SettingsView {
    /// The number of a stepper as a place to press and pull sideways, with the pointer that says so. `before` is the pick of the number as it stands.
    pub(super) fn pullable(&self, id: &'static str, number: Div, walk: Walk, before: Pick, cx: &mut Context<Self>) -> Stateful<Div> {
        let pressed = (walk, before);
        // The press gives the stepper the keyboard, and keeps it there: the card takes the keyboard back for the window on every press inside it, which a press on the number that is also the start of a
        // pull does not want, so this press is not passed on to it.
        let stop = self.stop(id, cx);
        // As tall as the buttons beside it, which is the least that a place to press is (`controls::HIT`): the number's own line is 21 points.
        let number = number
            .id((id, 2usize))
            .h(px(controls::HIT))
            .items_center()
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    window.focus(&stop, cx);
                    let (walk, before) = pressed.clone();
                    let (origin, written) = (crate::scale::design(f32::from(event.position.x)), walk.start);
                    this.pulled = Some(Pulled { #[cfg(test)] id, origin, walk, before, written, wrote: false });
                    cx.stop_propagation();
                }),
            )
            .on_drag(NumberPull(id), |_, _, _, cx| cx.new(|_| Nothing))
            .on_drag_move::<NumberPull>(cx.listener(move |this, event: &DragMoveEvent<NumberPull>, window, cx| {
                if event.drag(cx).0 == id {
                    // The pointer keeps the shape it had over the number, wherever it goes while the button is held.
                    if cx.active_drag_cursor_style() != Some(gpui_kit::CursorStyle::ResizeColumn) {
                        cx.set_active_drag_cursor_style(gpui_kit::CursorStyle::ResizeColumn, window);
                    }
                    this.number_pulled(crate::scale::design(f32::from(event.event.position.x)), &event.event.modifiers, cx);
                }
            }))
            // The button is let go on the number or away from it: the pull is over, and a later drag of something else is not this one's.
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.pulled = None))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.pulled = None));
        named(number, move || format!("{id}-value"))
    }

    /// The pointer of a pulled number is at `x` points of the window: the row says the number that it makes, when that is a step from the one that was last written.
    fn number_pulled(&mut self, x: f32, modifiers: &Modifiers, cx: &mut Context<Self>) {
        let Some(pulled) = self.pulled.as_mut() else { return };
        let value = value_after_drag(pulled.walk.start, x - pulled.origin, pulled.walk.step, pulled.walk.range, Held::of(modifiers));
        if value == pulled.written {
            return;
        }
        pulled.written = value;
        pulled.wrote = true;
        let pick = pulled.walk.pick(value);
        self.pick(pick, cx);
    }

    /// Escape while a number is pulled: the pull is over, and the row says what it said before it (written, if the pull changed it). Whether there was a pull to end; a press of Escape
    /// with none is the window's own.
    pub(super) fn cancel_number_pull(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !cx.has_active_drag() {
            return false;
        }
        let Some(pulled) = self.pulled.take() else { return false };
        cx.stop_active_drag(window);
        if pulled.wrote {
            self.pick(pulled.before, cx);
        }
        true
    }

    /// Which row is pulled now, for a test.
    #[cfg(test)]
    pub(super) fn pulled_row(&self) -> Option<&'static str> {
        self.pulled.as_ref().map(|pulled| pulled.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { shift: false, option: false };
    const SHIFT: Held = Held { shift: true, option: false };
    const OPTION: Held = Held { shift: false, option: true };

    fn of(start: f64, dx: f32, held: Held) -> f64 {
        value_after_drag(start, dx, Step::tenth(1.0), (9.0, 32.0), held)
    }

    #[test]
    fn a_step_for_each_six_points_to_the_right_and_to_the_left_and_none_for_a_part_of_one() {
        assert_eq!(of(13.0, 0.0, NONE), 13.0);
        assert_eq!(of(13.0, 5.9, NONE), 13.0, "short of the first step");
        assert_eq!(of(13.0, 6.0, NONE), 14.0);
        assert_eq!(of(13.0, 11.9, NONE), 14.0, "short of the second step");
        assert_eq!(of(13.0, 12.0, NONE), 15.0, "two steps are 12 points");
        assert_eq!(of(13.0, 17.9, NONE), 15.0, "and 17.9 is short of the third");
        assert_eq!(of(13.0, 18.0, NONE), 16.0);
        assert_eq!(of(13.0, -5.9, NONE), 13.0);
        assert_eq!(of(13.0, -6.0, NONE), 12.0, "to the left it goes down");
        assert_eq!(of(13.0, -30.0, NONE), 9.0, "five steps down would be 8: held to the range's least");
    }

    #[test]
    fn shift_makes_ten_steps_of_each_and_option_a_tenth_of_one_where_the_row_has_decimals() {
        assert_eq!(of(13.0, 6.0, SHIFT), 23.0);
        assert_eq!(of(13.0, -6.0, SHIFT), 9.0, "ten steps down are held to the least");
        assert_eq!(of(13.0, 6.0, OPTION), 13.1);
        assert_eq!(of(13.0, 18.0, OPTION), 13.3);
        assert_eq!(of(13.0, -12.0, OPTION), 12.8);
        assert_eq!(value_after_drag(13.0, 6.0, Step::whole(1.0), (9.0, 32.0), OPTION), 14.0, "a row that takes no decimals ignores Option");
        assert_eq!(value_after_drag(1.2, 6.0, Step::down_to(0.05, 0.01), (1.0, 2.0), OPTION), 1.21, "a row says its own fine step");
        assert_eq!(value_after_drag(13.0, 6.0, Step::tenth(1.0), (9.0, 32.0), Held { shift: true, option: true }), 14.0, "both: ten of the fine steps");
    }

    #[test]
    fn the_number_never_leaves_the_rows_range_and_a_number_outside_it_stays_until_a_step_is_made() {
        assert_eq!(of(30.0, 600.0, NONE), 32.0);
        assert_eq!(of(10.0, -600.0, NONE), 9.0);
        assert_eq!(of(40.0, 5.0, NONE), 40.0, "a file that says 40 keeps it until the pointer has gone a step");
        assert_eq!(of(40.0, 6.0, NONE), 32.0, "and then it is held to the range");
        assert_eq!(value_after_drag(3.0, 12.0, Step::whole(1.0), (3.0, 3.0), NONE), 3.0, "a range of one number");
    }

    #[test]
    fn sums_of_tenths_are_written_as_a_person_would_write_them() {
        let mut value = 13.0;
        for dx in [6.0, 12.0, 18.0, 24.0, 30.0, 36.0, 42.0] {
            value = value_after_drag(value, 6.0, Step::tenth(1.0), (9.0, 32.0), OPTION);
            assert_eq!(value, (value * 10.0).round() / 10.0, "{value} at {dx}");
        }
        assert_eq!(value, 13.7);
    }

    #[test]
    fn a_list_is_walked_from_the_place_nearest_the_number_one_place_for_each_step() {
        let places = vec![0.0, 5.0, 10.0, 30.0, 60.0];
        let walk = Walk::along(places, 12.0, |minutes| Pick::Scrollback(minutes as usize)).expect("a list");
        assert_eq!((walk.start, walk.range), (2.0, (0.0, 4.0)), "12 is nearest 10, the third place");
        let at = |dx: f32| walk.pick(value_after_drag(walk.start, dx, walk.step, walk.range, NONE));
        assert_eq!(at(0.0), Pick::Scrollback(10));
        assert_eq!(at(6.0), Pick::Scrollback(30));
        assert_eq!(at(60.0), Pick::Scrollback(60), "past the end it stops");
        assert_eq!(at(-12.0), Pick::Scrollback(0));
        assert_eq!(at(-600.0), Pick::Scrollback(0), "and past the start");
        assert!(Walk::along(Vec::new(), 3.0, |minutes| Pick::Scrollback(minutes as usize)).is_none(), "no places, no walk");
    }
}
