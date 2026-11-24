//! The window that a long plan is shown through (b2061, N05). The open card over the field listed every step of the plan in a box of 220 points that
//! scrolled inside itself; a plan of twenty steps was a list to scroll to find the one at work. Now a plan of more than `ALL_UP_TO` steps shows THREE: the
//! one before the step at work, the step itself and the one after, with `7 done` above them and `10 more` under, in a box that is five rows high at every
//! step, so that nothing else in the card changes its height as the plan goes on. When a step ends the window moves down the plan by one, and the rows slide
//! up by one row in 200 ms (`design::motion::SLOW`) where motion is wanted. While the walk of the Thread's find is on a step that the window does not show, the window stands round that step instead
//! (`shown_at`, b3571), so that the step that has the ring is a step that is drawn.

use super::*;
use crate::chat_ui::thread_card::{self, Row, Seat};

/// A plan of this many steps or fewer lists them all, as it did.
pub(super) const ALL_UP_TO: usize = 5;

/// How many steps the window shows.
pub(super) const SHOWN: usize = 3;

/// The rows of the box: the one that sums up what is done, the steps, and the one that sums up what is to come. The box has them all whether they are drawn or not.
const ROWS: usize = SHOWN + 2;

/// Which steps of a plan the window shows and how many stand outside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    /// The first step that is shown.
    pub start: usize,
    /// How many steps are before the window.
    pub done: usize,
    /// How many are after it.
    pub more: usize,
}

/// The window of a plan: the step at work in its middle (the first step that is being taken, else the first that is not done, else the last), the window kept
/// inside the plan, so that at the first step it is the first three and at the last the last three.
pub(super) fn shown(steps: &[Step]) -> Shown {
    let len = steps.len();
    let at = steps
        .iter()
        .position(|step| step.status == StepStatus::Doing)
        .or_else(|| steps.iter().position(|step| step.status != StepStatus::Done))
        .unwrap_or(len.saturating_sub(1));
    let start = at.saturating_sub(1).min(len.saturating_sub(SHOWN));
    Shown { start, done: start, more: len.saturating_sub(start + SHOWN) }
}

/// The window of a plan when the walk of the find is on the step `walk` (b3571): the window of the step at work where that step is in it, and else the window round the step that the walk is on, kept
/// inside the plan as the other is, so that the step that has the ring is a step that is shown.
pub(super) fn shown_at(steps: &[Step], walk: Option<usize>) -> Shown {
    let own = shown(steps);
    let len = steps.len();
    match walk {
        Some(at) if at < len && !(own.start..own.start + SHOWN).contains(&at) => {
            let start = at.saturating_sub(1).min(len.saturating_sub(SHOWN));
            Shown { start, done: start, more: len.saturating_sub(start + SHOWN) }
        }
        _ => own,
    }
}

/// How far a slide has come when `t` of its time has gone by: quick at first and settling, the way a thing that is put in its place does.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// The row that sums up the steps that are not shown: a mark that says where they are, and how many.
fn sum_up(id: &'static str, words: String, theme: Theme) -> AnyElement {
    Row::new((id, 0)).sign(glyph(assets::CHEVRON_DOWN, 12.0, theme.text_faint)).name(words).quiet().mark(id.to_string()).element(Seat::Field, theme, false)
}

/// The box of the window, known as `plan-steps` (the name that the list of the steps has had): the rows, and the slide of them when the window has moved.
pub(super) fn element(steps: &[Step], theme: Theme, lit: &[usize], walk: Option<usize>) -> AnyElement {
    let Shown { start, done, more } = shown_at(steps, walk);
    let mut column = div().w_full().flex().flex_col();
    if done > 0 {
        column = column.child(sum_up("plan-window-done", tr_f!("{n} done", n = done), theme));
    }
    column = column.children(steps.iter().enumerate().skip(start).take(SHOWN).map(|(at, step)| step_row(at, step, theme, light_of(lit, walk, at))));
    if more > 0 {
        column = column.child(sum_up("plan-window-more", tr_f!("{n} more", n = more), theme));
    }
    // The rows come from one row lower and settle: where the window stood a step ago its rows stood one row lower than they do now. Keyed by where the window
    // is, so a plan that goes on starts the slide again and one that stands does not.
    let column = widgets::eased(widgets::moves(), column, ("plan-slide", start), crate::design::motion::SLOW, |column, t| {
        column.relative().top(px(thread_card::ROW * (1.0 - ease(t))))
    });
    named(div().id("plan-steps").w_full().h(px(ROWS as f32 * thread_card::ROW)).overflow_hidden().child(column), || "plan-steps".to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan of `n` steps with `current` at work: those before it are done and those after it are still to take.
    fn plan(n: usize, current: Option<usize>) -> Vec<Step> {
        (0..n)
            .map(|at| Step {
                what: format!("Step {at}"),
                status: match current {
                    Some(current) if at < current => StepStatus::Done,
                    Some(current) if at == current => StepStatus::Doing,
                    _ => StepStatus::Pending,
                },
            })
            .collect()
    }

    #[test]
    fn the_window_stands_round_the_step_at_work_and_keeps_inside_the_plan() {
        let at = |current: usize| shown(&plan(20, Some(current)));
        assert_eq!(at(8), Shown { start: 7, done: 7, more: 10 }, "the step before, the step, the step after");
        assert_eq!(at(0), Shown { start: 0, done: 0, more: 17 }, "at the first step it is the first three");
        assert_eq!(at(1), Shown { start: 0, done: 0, more: 17 });
        assert_eq!(at(18), Shown { start: 17, done: 17, more: 0 }, "at the last but one it is the last three");
        assert_eq!(at(19), Shown { start: 17, done: 17, more: 0 }, "and at the last");
    }

    #[test]
    fn the_window_goes_to_the_step_that_the_walk_of_the_find_is_on_only_where_it_is_outside_it() {
        let steps = plan(20, Some(8));
        assert_eq!(shown(&steps), Shown { start: 7, done: 7, more: 10 });
        assert_eq!(shown_at(&steps, None), shown(&steps), "no walk, the window of the step at work");
        for inside in [7, 8, 9] {
            assert_eq!(shown_at(&steps, Some(inside)), shown(&steps), "step {inside} is in the window and leaves it where it is");
        }
        assert_eq!(shown_at(&steps, Some(2)), Shown { start: 1, done: 1, more: 16 }, "a step before it is in the middle of the new window");
        assert_eq!(shown_at(&steps, Some(0)), Shown { start: 0, done: 0, more: 17 }, "the first step is the first of three");
        assert_eq!(shown_at(&steps, Some(15)), Shown { start: 14, done: 14, more: 3 });
        assert_eq!(shown_at(&steps, Some(19)), Shown { start: 17, done: 17, more: 0 }, "the last is the last of three");
        assert_eq!(shown_at(&steps, Some(40)), shown(&steps), "a step that is not there is no walk");
    }

    #[test]
    fn a_plan_between_steps_stands_at_the_first_that_is_not_done_and_a_plan_that_is_over_at_its_end() {
        let mut steps = plan(20, None);
        for step in steps.iter_mut().take(6) {
            step.status = StepStatus::Done;
        }
        assert_eq!(shown(&steps), Shown { start: 5, done: 5, more: 12 }, "none is at work: the first that is to take is the middle");
        for step in &mut steps {
            step.status = StepStatus::Done;
        }
        assert_eq!(shown(&steps), Shown { start: 17, done: 17, more: 0 }, "all done: the end of the plan");
        assert_eq!(shown(&plan(20, None)), Shown { start: 0, done: 0, more: 17 }, "nothing begun: the beginning");
    }

    #[test]
    fn what_stands_outside_the_window_and_what_is_in_it_make_the_whole_plan() {
        for len in ALL_UP_TO + 1..40 {
            for current in 0..len {
                let Shown { start, done, more } = shown(&plan(len, Some(current)));
                assert_eq!(done + SHOWN + more, len, "{len} steps, {current} at work");
                assert!(start <= current && current < start + SHOWN, "the step at work is one of the three: {len} steps, {current} at work");
            }
        }
    }

    #[test]
    fn the_slide_goes_from_nothing_to_all_of_it_and_never_back() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!(ease(0.5) > 0.5, "it is quick at first");
        let mut last = 0.0;
        for step in 0..=20 {
            let now = ease(step as f32 / 20.0);
            assert!(now >= last, "it only goes on: {now} after {last}");
            last = now;
        }
        assert_eq!(ease(-1.0), 0.0);
        assert_eq!(ease(2.0), 1.0);
    }
}
