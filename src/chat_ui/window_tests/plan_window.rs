//! A long plan in the card over the field (`b2061`, N05): where it has more steps than five, the card shows a window of three steps round the one at work, with
//! `7 done` above it and `10 more` under it, in a box of a height that does not change as the plan goes on; a short plan lists all its steps as it did. The
//! card's own height is the same at the first step, in the middle and at the last.

use super::permit_card::inside;
use super::*;

/// A plan of `n` steps with `current` at work: those before it are done and those after it are still to take.
fn plan_of(n: usize, current: usize) -> Event {
    Event::Plan {
        steps: (0..n)
            .map(|at| Step {
                what: format!("Step number {}", at + 1),
                status: match at.cmp(&current) {
                    std::cmp::Ordering::Less => StepStatus::Done,
                    std::cmp::Ordering::Equal => StepStatus::Doing,
                    std::cmp::Ordering::Greater => StepStatus::Pending,
                },
            })
            .collect(),
    }
}

/// An agent at work on a plan whose card in the Thread is out of sight, so that the plan is a chip over the field (the card of the chip is opened by a press).
fn at_work(n: usize, current: usize) -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        plan_of(n, current),
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ]
}

/// The names of the steps that are drawn, by their number from 0.
fn drawn_steps(boxes: &Boxes, of: usize) -> Vec<usize> {
    (0..of).filter(|at| boxes.contains_key(format!("plan-step-{at}").as_str())).collect()
}

#[gpui_kit::test]
fn a_plan_of_twenty_steps_shows_three_round_the_one_at_work_with_what_is_done_above_and_what_is_to_come_under(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work(20, 8));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        click_named(window, cx, "chat-foot-chip-plan");
        drawn_at(window, cx, 860.0);
        // The rows come in from one row lower as the card is first drawn (about 200 ms of the clock): they are read once they have settled.
        crate::widgets::advance_clock(std::time::Duration::from_millis(300));
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(drawn_steps(&boxes, 20), [7, 8, 9], "the step before, the one at work and the one after: {:?}", names_with(&boxes, "plan-"));
        let (done, more, window_box) = (boxes.get("plan-window-done"), boxes.get("plan-window-more"), boxes.get("plan-steps"));
        let (done, more, window_box) = (
            *done.unwrap_or_else(|| panic!("`7 done` is a row above: {:?}", names_with(&boxes, "plan-"))),
            *more.unwrap_or_else(|| panic!("`10 more` is a row under: {:?}", names_with(&boxes, "plan-"))),
            *window_box.expect("the window has its box"),
        );
        // The rows stand in one column, in the order of the plan, inside the box of the window, and the box is five rows high: three steps and the two that sum up the rest.
        let order = [done, boxes["plan-step-7"], boxes["plan-step-8"], boxes["plan-step-9"], more];
        for pair in order.windows(2) {
            assert!(pair[0].1 + pair[0].3 <= pair[1].1 + 0.5, "the rows are in order and do not overlap: {:?} then {:?}", pair[0], pair[1]);
        }
        for row in order {
            assert!(inside(row, window_box), "{row:?} is inside the window {window_box:?}");
        }
        assert!((window_box.3 - 5.0 * 26.0).abs() < 0.5, "five rows of 26 points: {window_box:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_is_as_tall_at_the_first_step_in_the_middle_and_at_the_last_and_the_window_follows_the_step(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work(20, 0));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        click_named(window, cx, "chat-foot-chip-plan");
        let mut heights = Vec::new();
        for (current, steps, done, more) in [(0, [0, 1, 2], false, true), (8, [7, 8, 9], true, true), (18, [17, 18, 19], true, false), (19, [17, 18, 19], true, false)] {
            terminal.update(cx, |terminal, cx| terminal.hears(&[plan_of(20, current)], cx));
            view.update(cx, |view, cx| view.sync(cx));
            let boxes = drawn_at(window, cx, 860.0);
            assert_eq!(drawn_steps(&boxes, 20), steps, "the window with step {current} at work: {:?}", names_with(&boxes, "plan-"));
            assert_eq!(boxes.contains_key("plan-window-done"), done, "the row of what is done, with step {current} at work");
            assert_eq!(boxes.contains_key("plan-window-more"), more, "the row of what is to come, with step {current} at work");
            heights.push(boxes["plan-strip"].3);
        }
        for height in &heights {
            assert!((height - heights[0]).abs() < 0.5, "the card does not change its height as the plan goes on: {heights:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_plan_of_five_steps_or_fewer_lists_them_all_with_no_row_that_sums_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work(5, 2));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        click_named(window, cx, "chat-foot-chip-plan");
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(drawn_steps(&boxes, 5), [0, 1, 2, 3, 4], "every step of a short plan: {:?}", names_with(&boxes, "plan-"));
        assert!(!boxes.contains_key("plan-window-done") && !boxes.contains_key("plan-window-more"), "and no row of `done` or `more`: {:?}", names_with(&boxes, "plan-"));
    })
    .unwrap();
}
