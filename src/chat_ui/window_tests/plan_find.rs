//! Find in the plan (b3569): while the plan is open in the card over the field, the Thread's find lights the steps of it that say what the find looks for, so that a long plan is searched where it
//! is read, and shutting the bar puts the steps back as they were. The step that is lit is named `plan-step-lit-N` for a script, N from 0. No agent runs: the Thread is told by hand.

use super::*;

/// A plan of `n` steps, the second at work: `Step number 1` to `Step number n`.
fn plan_of(n: usize) -> Event {
    Event::Plan {
        steps: (0..n)
            .map(|at| Step { what: format!("Step number {}", at + 1), status: if at == 1 { StepStatus::Doing } else if at < 1 { StepStatus::Done } else { StepStatus::Pending } })
            .collect(),
    }
}

/// An agent at work on a plan whose card in the Thread is out of sight, so that the plan is a chip over the field (the card of the chip is opened by a press).
fn at_work(n: usize) -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        plan_of(n),
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ]
}

/// The steps of a plan of `of` that are lit, by their number from 0.
fn lit(boxes: &Boxes, of: usize) -> Vec<usize> {
    (0..of).filter(|at| boxes.contains_key(format!("plan-step-lit-{at}").as_str())).collect()
}

#[gpui_kit::test]
fn the_find_lights_the_steps_of_the_open_plan_that_say_what_it_looks_for_and_shutting_the_bar_puts_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work(4));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        click_named(window, cx, "chat-foot-chip-plan");
        // The rows come in from one row lower as the card is first drawn (about 200 ms of the clock): they are read once they have settled.
        crate::widgets::advance_clock(std::time::Duration::from_millis(300));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("plan-steps"), "the open strip lists the steps: {:?}", names_with(&boxes, "plan-"));
        assert_eq!(lit(&boxes, 4), Vec::<usize>::new(), "no find, no step lit: {:?}", names_with(&boxes, "plan-"));
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_type("number 3", window, cx);
            // The bar is told as the field tells it after the update that typed in it is over.
            view.find_changed(cx);
        });
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(lit(&boxes, 4), [2], "the step that says it is lit, and no other: {:?}", names_with(&boxes, "plan-"));
        view.update(cx, |view, cx| view.close_find(window, cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(lit(&boxes, 4), Vec::<usize>::new(), "the bar is shut and the steps are as they were: {:?}", names_with(&boxes, "plan-"));
    })
    .unwrap();
}
