//! The card of the plan over the field (a chip of the row opens it; before build125 it was the strip that capped what docked to the card), in the one
//! anatomy of the cards (`design::card`): a card has no line inside it, so it is its rows and nothing else. The line between the goal and the plan, and
//! the divider at the end of an open plan or of a goal alone, are gone; how far the plan has come stays, because it is a measure. Each is read in a Dark
//! look and in a Light one, with the exact boxes of the probe (`drawn_of`): a line of one point is smaller than the whole points of the dump.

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
                actions: None,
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

/// The card over the field with this goal and this plan, in both looks: its rows and nothing else. Shut it is a chip and nothing of the card is drawn.
fn is_its_rows(cx: &mut TestAppContext, goal: bool, plan: bool) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work(goal, plan));
    for appearance in [Appearance::Dark, Appearance::Light] {
        for open in [false, true] {
            let when = format!("with goal {goal}, plan {plan}, open {open}, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    if view.strip_open() != open {
                        view.toggle_strip(cx);
                    }
                });
                let boxes = drawn_at(window, cx, 760.0);
                if !open {
                    assert!(boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("plan-strip"), "shut, it is a chip and nothing more {when}: {:?}", names_with(&boxes, "plan-"));
                    return;
                }
                for divider in ["plan-divider", "chat-goal-divider"] {
                    assert!(!boxes.contains_key(divider), "the card has no {divider} {when}: {:?}", names_with(&boxes, "plan-"));
                }
                as_wide_as_the_card(&boxes, "plan-strip", &when);
                let strip = exact("plan-strip");
                // The card is the rows that it has and the measure of the plan, and not a point more: the rows are set one over the other with no
                // line between them. With a plan the steps and the way to the plan come under them.
                let mut rows = 0.0;
                if goal {
                    rows += exact("chat-goal-line").3;
                }
                if plan {
                    rows += exact("plan-toggle").3 + METER;
                    rows += exact("plan-steps").3;
                    assert!(strip.3 > rows, "the way to the plan is under the steps {when}: {strip:?} for {rows}");
                } else {
                    // MENDED to the new fact (build315): the card is the one card of the Thread, which keeps its room (`ROOM`, 4 points) above its first row and under its last.
                    let room = 2.0 * crate::chat_ui::thread_card::ROOM;
                    assert!((strip.3 - rows - room).abs() < 0.05, "the card is {} high and its rows are {rows} and its room all round {room} {when}", strip.3);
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
fn a_plan_alone_is_its_head_and_its_measure_and_its_steps_with_no_line_at_its_end(cx: &mut TestAppContext) {
    is_its_rows(cx, false, true);
}

#[gpui_kit::test]
fn the_card_of_the_plan_stands_over_the_row_a_gap_above_it_and_what_waits_is_a_chip_of_the_row_and_no_strip_that_docks_to_it(cx: &mut TestAppContext) {
    let mut said = at_work(true, true);
    said.push(Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update_window(handle, |_, window, cx| {
            let when = format!("{appearance:?}");
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-plan", 760.0);
            let (strip, row) = (exact("plan-strip"), exact("chat-foot-row"));
            assert!(!boxes.contains_key("chat-queued-strip"), "the queued lines are not a strip under the card {when}: {:?}", names_with(&boxes, "chat-queued"));
            assert!(boxes.contains_key("chat-foot-chip-queue"), "they are a chip of the row {when}: {:?}", names_with(&boxes, "chat-foot"));
            // Mended to the new fact (pack_composer_popups_like_cursor_1127): the tray stands over the row with a gap, and the size of the gap (S1 here) is a number of the look that is not held.
            assert!(row.1 - (strip.1 + strip.3) > 0.5, "the card stands over the row, a gap above it {when}: {strip:?} over {row:?}");
        })
        .unwrap();
    }
}
