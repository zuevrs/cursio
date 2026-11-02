//! The strip over the field, the cap of what docks to the card, in the one anatomy of the cards (`design::card`): a card has no line inside
//! it, so the strip is its rows and nothing else. The line between the goal and the plan, and the divider at the end of an open plan or of a
//! goal alone, are gone; how far the plan has come stays, because it is a measure. Each is read in a Dark look and in a Light one, with the
//! exact boxes of the probe (`drawn_of`): a line of one point is smaller than the whole points of the dump.

use super::*;

/// The box that was drawn under `name`, exact: x, y, width and height.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h)).unwrap_or_else(|| panic!("{name} is drawn"))
}

/// An agent that is at work with a goal, a plan that is over the field because its card has scrolled out of sight, or both.
fn at_work(goal: bool, plan: bool) -> Vec<Event> {
    let mut said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
    ];
    if goal {
        said.push(Event::Goal {
            goal: Some(crate::chat::Goal {
                id: "g-1".into(),
                objective: "Make the build green".into(),
                status: "active".into(),
                tokens_used: Some(12_400),
                token_budget: Some(50_000),
                time_used_seconds: Some(80),
                time_budget_seconds: None,
            }),
        });
    }
    if plan {
        said.push(Event::Plan {
            steps: [("Look at the code", StepStatus::Done), ("Change it", StepStatus::Doing), ("Run the tests", StepStatus::Pending)]
                .into_iter()
                .map(|(what, status)| Step { what: what.into(), status })
                .collect(),
        });
    }
    said.push(Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true });
    said.push(Event::Working { doing: Some("Editing".into()), secs: 2 });
    said
}

/// How far the plan has come is a line of this many points under the plan's head (`plan_lines`).
const METER: f32 = 2.0;

/// The strip over the field with this goal and this plan, shut and open, in both looks: its rows and nothing else.
fn is_its_rows(cx: &mut TestAppContext, goal: bool, plan: bool) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work(goal, plan));
    for appearance in [Appearance::Dark, Appearance::Light] {
        for open in [false, true] {
            if !plan && open {
                continue;
            }
            let when = format!("with goal {goal}, plan {plan}, open {open}, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    if view.strip_open() != open {
                        view.toggle_strip(cx);
                    }
                });
                let boxes = drawn_at(window, cx, 760.0);
                for divider in ["plan-divider", "chat-goal-divider"] {
                    assert!(!boxes.contains_key(divider), "the strip has no {divider} {when}: {:?}", names_with(&boxes, "plan-"));
                }
                as_wide_as_the_card(&boxes, "plan-strip", &when);
                let strip = exact("plan-strip");
                // Shut, the strip is the rows that it has and the measure of the plan, and not a point more: the rows are set one over the
                // other with no line between them. Open, the steps and the way to the plan come under them.
                let mut rows = 0.0;
                if goal {
                    rows += exact("chat-goal-line").3;
                }
                if plan {
                    rows += exact("plan-toggle").3 + METER;
                }
                if open {
                    rows += exact("plan-steps").3;
                    assert!(strip.3 > rows, "the way to the plan is under the steps {when}: {strip:?} for {rows}");
                } else {
                    assert!((strip.3 - rows).abs() < 0.05, "the strip is {} high and its rows are {rows} {when}", strip.3);
                }
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn a_goal_alone_is_its_one_row_with_no_line_under_it(cx: &mut TestAppContext) {
    is_its_rows(cx, true, false);
}

#[gpui_kit::test]
fn a_goal_over_a_plan_are_two_rows_with_no_line_between_them_and_none_at_the_end(cx: &mut TestAppContext) {
    is_its_rows(cx, true, true);
}

#[gpui_kit::test]
fn a_plan_alone_is_its_head_and_its_measure_and_when_open_its_steps_with_no_line_at_its_end(cx: &mut TestAppContext) {
    is_its_rows(cx, false, true);
}

#[gpui_kit::test]
fn what_is_under_the_strip_begins_where_it_ends_with_no_line_between_them(cx: &mut TestAppContext) {
    let mut said = at_work(true, true);
    said.push(Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    for appearance in [Appearance::Dark, Appearance::Light] {
        for open in [false, true] {
            let when = format!("open {open}, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    if view.strip_open() != open {
                        view.toggle_strip(cx);
                    }
                });
                drawn_at(window, cx, 760.0);
                let (strip, queued) = (exact("plan-strip"), exact("chat-queued-strip"));
                assert!((queued.1 - (strip.1 + strip.3)).abs() < 0.05, "the queued lines dock flush under the strip {when}: {strip:?} over {queued:?}");
            })
            .unwrap();
        }
    }
}
