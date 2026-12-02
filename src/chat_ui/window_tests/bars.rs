//! What stands over the field and what its buttons do: the card with the goal and the plan in it (a chip of the row opens it), the list of to-dos that is drawn once,
//! and the roster of subagents, whose Steer and Cancel are there only for an agent that takes them and send one thing when they are used.

use super::*;
use crate::acp::plan::{AgentStatus, Glance, Phase, Subagent, Todo, TodoStatus};

fn subagent(id: &str, agent: &str, status: AgentStatus) -> Subagent {
    Subagent {
        id: id.into(),
        index: 0,
        agent: agent.into(),
        source: "bundled".into(),
        description: "Read the parser".into(),
        status,
        task: "look".into(),
        assignment: String::new(),
        session_file: None,
        parent_call: None,
        detached: false,
        glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None, ..Default::default() }),
        ..Subagent::default()
    }
}

/// An agent with one subagent at work. `over_rpc` is omp's own bridge, which is what takes the steering and the cancelling of a subagent;
/// any other agent has the subagent as something it said and no way for the window to reach it.
fn with_a_subagent(over_rpc: bool) -> Vec<Event> {
    let who = if over_rpc { "omp" } else { "Codex" };
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-1".into()) }];
    if over_rpc {
        said.push(Event::Steerable { can: true });
    }
    said.push(Event::Subagents { items: vec![subagent("sub-1", "explore", AgentStatus::Running)] });
    said
}

/// What the conversation holds of the window's own notes and of the agent's words, one line each (what the `Say` of a steer would have left).
fn lines(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    terminal.read(cx).chat().expect("a conversation").describe()
}

fn the_goal(status: &str) -> Event {
    Event::Goal {
        goal: Some(crate::chat::Goal {
            id: "g-1".into(),
            objective: "Make the build green".into(),
            status: status.into(),
            tokens_used: Some(12_400),
            token_budget: Some(50_000),
            time_used_seconds: Some(80),
            time_budget_seconds: None,
            actions: None,
        }),
    }
}

fn a_plan(statuses: [StepStatus; 3]) -> Event {
    Event::Plan {
        steps: ["Look at the code", "Change it", "Run the tests"].into_iter().zip(statuses).map(|(what, status)| Step { what: what.into(), status }).collect(),
    }
}

fn long_answer() -> Event {
    Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true }
}

/// The plan's three steps as omp keeps them in two named phases: more than the steps say.
fn omp_phases() -> Event {
    let task = |content: &str, status: TodoStatus, blocker: Option<&str>| Todo { content: content.into(), status, blocker: blocker.map(str::to_string), notes: Vec::new(), details: None };
    Event::Todos {
        phases: vec![
            Phase { name: "Phase 1: Setup".into(), tasks: vec![task("Look at the code", TodoStatus::Completed, None), task("Change it", TodoStatus::InProgress, None)] },
            Phase { name: "Phase 2: Check".into(), tasks: vec![task("Run the tests", TodoStatus::Blocked, Some("the build is locked"))] },
        ],
    }
}

/// The same three steps as a flat list, which is what Claude, Codex, Cursor and Pi keep: the plan's steps said again.
fn flat_todos(statuses: [TodoStatus; 3]) -> Event {
    let task = |content: &str, status: TodoStatus| Todo { content: content.into(), status, blocker: None, notes: Vec::new(), details: None };
    Event::Todos {
        phases: vec![Phase {
            name: "Todos".into(),
            tasks: ["Look at the code", "Change it", "Run the tests"].into_iter().zip(statuses).map(|(content, status)| task(content, status)).collect(),
        }],
    }
}

/// An agent at work on a plan whose card is out of sight, so that the plan is over the field (the same state `at_work_with_everything_over_the_card`
/// is in), with `more` said after the plan.
fn at_work_on_a_plan(more: Vec<Event>) -> Vec<Event> {
    let mut said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        a_plan([StepStatus::Done, StepStatus::Doing, StepStatus::Pending]),
    ];
    said.extend(more);
    said.extend([long_answer(), Event::Working { doing: Some("Editing".into()), secs: 2 }]);
    said
}

// ---- Steer and Cancel -------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_roster_of_an_agent_that_cannot_steer_says_how_its_subagents_are_and_has_no_button_that_would_do_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_a_subagent(false));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let before = lines(&terminal, cx);
        // The roster is the card of the chip `Agents 1` (build125): a press on the chip opens it.
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        assert!(boxes.contains_key("chat-subagent-row-sub-1"), "the roster says how the subagent is: {:?}", names_with(&boxes, "chat-subagent"));
        assert!(
            !boxes.contains_key("chat-subagent-steer-sub-1") && !boxes.contains_key("chat-subagent-cancel-sub-1"),
            "no Steer and no Cancel for an agent that cannot take them: {:?}",
            names_with(&boxes, "chat-subagent")
        );
        // A click that was meant for a button of an earlier frame does nothing either: nothing is sent, the field is not touched, and
        // no line says that a subagent was stopped.
        view.update(cx, |view, cx| {
            view.cancel_subagent("sub-1".into(), "explore".into(), cx);
            view.steer_subagent("sub-1".into(), "explore".into(), window, cx);
        });
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "nothing was sent to the agent");
        assert_eq!(view.read(cx).draft(cx), "", "the field was not filled");
        assert_eq!(lines(&terminal, cx), before, "and the conversation has no line that says that something was done");
    })
    .unwrap();
}

#[gpui_kit::test]
fn steer_with_nothing_written_fills_the_field_with_its_start_and_sends_nothing_and_with_words_sends_the_steering_once_and_no_say(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_a_subagent(true));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let before = lines(&terminal, cx);
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        assert!(boxes.contains_key("chat-subagent-steer-sub-1") && boxes.contains_key("chat-subagent-cancel-sub-1"), "an agent that takes them has both: {:?}", names_with(&boxes, "chat-subagent"));
        // Nothing is written: the field gets the start of the words, with the caret at its end, and nothing goes anywhere.
        click_named(window, cx, "chat-subagent-steer-sub-1");
        let start = "Steer explore#sub-1: ";
        assert_eq!(view.read(cx).draft(cx), start);
        assert_eq!(view.read(cx).composer.read(cx).cursor(), start.len(), "the caret is after the start, where the words are to be written");
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "no steering was sent, and no `Say` stood in for it");
        assert_eq!(lines(&terminal, cx), before, "and the conversation has no note of a steering that did not happen");
        // A second click on it, with still nothing written, is the same: the start is there once.
        click_named(window, cx, "chat-subagent-steer-sub-1");
        assert_eq!(view.read(cx).draft(cx), start);
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new());
        // Words are written after the start: the click sends them to that subagent, once, without the start, and the field is empty again.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("Steer explore#sub-1: use tabs", window, cx)));
        click_named(window, cx, "chat-subagent-steer-sub-1");
        assert_eq!(
            said_so(),
            vec![crate::chat::Input::SteerSubagent { id: "sub-1".into(), message: "use tabs".into() }],
            "one steering, and nothing said to the agent beside it"
        );
        assert_eq!(view.read(cx).draft(cx), "", "what was written was sent, and left the field");
        assert_eq!(lines(&terminal, cx), before, "the steering is the subagent's, it is not a line of the conversation");
        // Words that were written with no start at all are sent as they are.
        forget_told();
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("check the lockfile too", window, cx)));
        click_named(window, cx, "chat-subagent-steer-sub-1");
        assert_eq!(said_so(), vec![crate::chat::Input::SteerSubagent { id: "sub-1".into(), message: "check the lockfile too".into() }]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn cancel_sends_one_cancel_and_the_note_that_the_subagent_was_stopped_is_there_once_the_cancel_went(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_a_subagent(true));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        click_named(window, cx, "chat-subagent-cancel-sub-1");
        assert_eq!(said_so(), vec![crate::chat::Input::CancelSubagent { id: "sub-1".into() }], "one cancel, and nothing else");
        let notes: Vec<String> = lines(&terminal, cx).into_iter().filter(|line| line.contains("Stopped subagent explore#sub-1")).collect();
        assert_eq!(notes.len(), 1, "the note that says so is there once: {notes:?}");
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-subagent-cancel-sub-1"), "the row shows the subagent as stopped, with no Cancel: {:?}", names_with(&boxes, "chat-subagent"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_cancel_that_did_not_go_says_that_the_link_is_down_and_not_that_the_subagent_was_stopped(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, with_a_subagent(true));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        click_named(window, cx, "chat-subagent-cancel-sub-1");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the conversation says that it did not go");
        assert!(!lines(&terminal, cx).iter().any(|line| line.contains("Stopped subagent")), "and not that the subagent stopped");
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-subagent-cancel-sub-1"), "the subagent still runs, and its Cancel is still there: {:?}", names_with(&boxes, "chat-subagent"));
        assert!(!view.read(cx).cancelled_subagents.contains("sub-1"));
    })
    .unwrap();
}

// ---- the plan strip and the list of to-dos ----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_click_on_the_plan_strip_opens_or_shuts_the_strip_and_leaves_the_drawer_of_to_dos_as_the_person_had_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_on_a_plan(vec![omp_phases()]));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-foot-chip-plan"), "the plan is a chip over the field: {:?}", names_with(&boxes, "chat-foot"));
        assert!(!boxes.contains_key("plan-toggle"), "and its card is shut: {:?}", names_with(&boxes, "plan-"));
        // The person shut the drawer; a click on the chip is not a click on it.
        view.update(cx, |view, cx| view.toggle_todos(cx));
        assert!(!view.read(cx).todos_open);
        assert!(!view.read(cx).strip_open());
        click_named(window, cx, "chat-foot-chip-plan");
        assert!(view.read(cx).strip_open(), "the card opened");
        assert!(!view.read(cx).todos_open, "and the drawer of to-dos stayed as it was");
        // The head of the plan in its card shuts the card (and, since his A1116, it is the one thing that does: the chip of a plan is not drawn while its card is up, as its words are the head's).
        click_named(window, cx, "plan-toggle");
        assert!(!view.read(cx).strip_open(), "the card shut");
        assert!(!view.read(cx).todos_open, "and the drawer was left as it was again");
        // And the other way: a drawer that is open stays open when the card is opened and shut.
        view.update(cx, |view, cx| view.toggle_todos(cx));
        click_named(window, cx, "chat-foot-chip-plan");
        assert!(view.read(cx).todos_open && view.read(cx).strip_open());
        // Mended to the new fact (his A1116): the card that is up is shut by a press on the head of the plan, as its chip is not drawn while the card is up.
        click_named(window, cx, "plan-toggle");
        assert!(view.read(cx).todos_open && !view.read(cx).strip_open());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_list_of_to_dos_that_is_the_plans_steps_said_again_is_not_drawn_in_a_drawer_beside_the_plan(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_on_a_plan(vec![flat_todos([TodoStatus::Completed, TodoStatus::InProgress, TodoStatus::Pending])]));
    cx.update_window(handle, |_, window, cx| {
        // The plan is over the field, and the drawer would say it a second time: it is not there.
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-foot-chip-plan"), "the plan is over the field: {:?}", names_with(&boxes, "chat-foot"));
        assert!(!boxes.contains_key("chat-todos-drawer"), "the same steps are not in a drawer too: {:?}", names_with(&boxes, "chat-todo"));
        // Opened, the strip lists the steps once, and has no rows of phases.
        view.update(cx, |view, cx| view.toggle_strip(cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("plan-steps"), "the open strip lists the steps: {:?}", names_with(&boxes, "plan-"));
        assert!(names_with(&boxes, "chat-todo").is_empty(), "and nothing of the list is drawn a second time: {:?}", names_with(&boxes, "chat-todo"));
        // The plan is done and the agent still writes: the plan is no longer over the field, and the list is still the plan's: the card in
        // the conversation says it, and the drawer does not step in to say it again.
        let done = [a_plan([StepStatus::Done, StepStatus::Done, StepStatus::Done]), flat_todos([TodoStatus::Completed, TodoStatus::Completed, TodoStatus::Completed])];
        terminal.update(cx, |terminal, cx| terminal.hears(&done, cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("plan-toggle"), "a plan that is done is gone from over the field: {:?}", names_with(&boxes, "plan-"));
        assert!(!boxes.contains_key("chat-todos-drawer"), "and its list is not drawn in a drawer in its place: {:?}", names_with(&boxes, "chat-todo"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_phases_of_omp_are_in_the_open_strip_and_not_in_a_drawer_beside_it_and_the_drawer_is_where_no_plan_is_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_on_a_plan(vec![omp_phases()]));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("chat-todos-drawer"), "one chip and no drawer: {:?}", names_with(&boxes, "chat-foot"));
        assert!(names_with(&boxes, "chat-todo").is_empty(), "shut, it lists nothing: {:?}", names_with(&boxes, "chat-todo"));
        // Opened, it lists what the drawer listed: a head for each phase and a row for each task.
        click_named(window, cx, "chat-foot-chip-plan");
        let boxes = drawn_at(window, cx, 860.0);
        for name in ["plan-steps", "chat-todo-phase-0", "chat-todo-phase-1", "chat-todo-task-0-0", "chat-todo-task-0-1", "chat-todo-task-1-0"] {
            assert!(boxes.contains_key(name), "{name} is in the open strip: {:?}", names_with(&boxes, "chat-todo"));
        }
        assert!(!boxes.contains_key("chat-todos-drawer"), "and there is still no drawer");
        let (strip, phase, last) = (boxes["plan-strip"], boxes["chat-todo-phase-0"], boxes["chat-todo-task-1-0"]);
        assert!(phase.1 >= strip.1 && last.1 + last.3 <= strip.1 + strip.3 + 0.5, "the phases are inside the strip: {strip:?} holds {phase:?} to {last:?}");
        // The plan is done: the strip is gone, and the list, which the plan cannot say, is in the drawer at the top of the thread.
        terminal.update(cx, |terminal, cx| terminal.hears(&[a_plan([StepStatus::Done, StepStatus::Done, StepStatus::Done])], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("plan-toggle"), "no plan is at work: {:?}", names_with(&boxes, "plan-"));
        assert!(boxes.contains_key("chat-todos-drawer") && boxes.contains_key("chat-todo-phase-0"), "the drawer has the phases: {:?}", names_with(&boxes, "chat-todo"));
    })
    .unwrap();
}

// ---- the goal, the first line of the strip ----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_goal_is_the_first_line_of_the_card_of_the_plan_and_the_card_with_no_plan_and_goes_with_the_goal(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        the_goal("active"),
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    for width in [420.0f32, 760.0] {
        cx.update_window(handle, |_, window, cx| {
            let when = format!("at {width} points");
            // No plan: the goal is a chip of the row (build125), and while its card is shut nothing of it is over the field.
            view.update(cx, |view, cx| view.foot_close(cx));
            let boxes = drawn_at(window, cx, width);
            assert!(boxes.contains_key("chat-foot-chip-plan"), "the goal is a chip {when}: {:?}", names_with(&boxes, "chat-foot"));
            assert!(!boxes.contains_key("plan-strip") && !boxes.contains_key("chat-goal-line"), "and its card is shut {when}: {:?}", names_with(&boxes, "plan-"));
            // Its card is the goal's line alone, as wide as the card of the field, over the row of chips, and it takes no room of the row.
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-plan", width);
            as_wide_as_the_card(&boxes, "plan-strip", &when);
            // MENDED to the new fact (build315): the line is a row of the one card, so it stands in the card's room (`thread_card::ROOM`) at the left and at the right, as every row of a card does.
            let (field, goal) = (boxes["chat-field"], boxes["chat-goal-line"]);
            let room = crate::chat_ui::thread_card::ROOM;
            assert!((goal.0 - field.0 - room).abs() < 0.5 && (goal.2 - (field.2 - 2.0 * room)).abs() < 0.5, "the goal's line is a row of the card, in its room {when}: {goal:?} in {field:?}");
            assert!(!boxes.contains_key("plan-toggle"), "there is no plan {when}: {:?}", names_with(&boxes, "plan-"));
            let (strip, line, row) = (boxes["plan-strip"], boxes["chat-goal-line"], boxes["chat-foot-row"]);
            assert!(line.1 >= strip.1 - 0.5 && line.1 + line.3 <= strip.1 + strip.3 + 0.5, "the goal's line is inside the card {when}: {line:?} in {strip:?}");
            assert!(strip.1 + strip.3 <= row.1 + 0.5, "the card is over the row {when}: {strip:?} over {row:?}");
            assert!(boxes.contains_key("chat-foot-chip-queue"), "the message that waits is a chip beside the goal's, not a strip under it {when}: {:?}", names_with(&boxes, "chat-"));
            for name in ["chat-goal-pause", "chat-goal-clear"] {
                assert!(boxes.contains_key(name), "{name} is on the line {when}: {:?}", names_with(&boxes, "chat-goal"));
            }
            assert!(!boxes.contains_key("chat-goal-resume"), "a goal at work is not resumed {when}");
        })
        .unwrap();
    }
    // A plan comes: the chip says how far it has come, and the goal stays the first line, over the plan's, in the one card.
    let plan = [a_plan([StepStatus::Done, StepStatus::Doing, StepStatus::Pending]), long_answer()];
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&plan, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    for width in [420.0f32, 760.0] {
        cx.update_window(handle, |_, window, cx| {
            let when = format!("at {width} points");
            view.update(cx, |view, cx| view.foot_close(cx));
            let boxes = drawn_at(window, cx, width);
            assert!(boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("plan-strip"), "the plan is a chip, and its card is shut {when}: {:?}", names_with(&boxes, "plan-"));
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-plan", width);
            let (strip, line, head) = (boxes["plan-strip"], boxes["chat-goal-line"], boxes["plan-toggle"]);
            as_wide_as_the_card(&boxes, "plan-strip", &when);
            assert!(line.1 + line.3 <= head.1 + 0.5, "the goal is over the plan's head {when}: {line:?} {head:?}");
            assert!(line.1 >= strip.1 - 0.5, "and it is the first line of the card {when}: {line:?} in {strip:?}");
            assert!(boxes.contains_key("plan-steps"), "the steps are there, the card is open {when}");
            assert!(boxes.contains_key("chat-goal-pause") && boxes.contains_key("chat-goal-clear"), "the goal has its buttons {when}");
        })
        .unwrap();
    }
    // The plan is done: the chip stays for the goal, and its card has the line alone. The goal is cleared: the chip goes, and its card with it.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[a_plan([StepStatus::Done, StepStatus::Done, StepStatus::Done])], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-plan", 760.0);
        assert!(boxes.contains_key("plan-strip") && boxes.contains_key("chat-goal-line"), "the goal outlasts the plan: {:?}", names_with(&boxes, "plan-"));
        assert!(!boxes.contains_key("plan-toggle"), "the plan is gone from the card: {:?}", names_with(&boxes, "plan-"));
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Goal { goal: None }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = drawn_at(window, cx, 760.0);
        assert!(
            !boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("plan-strip") && !boxes.contains_key("chat-goal-line"),
            "with no goal and no plan nothing of them is over the field: {:?}",
            names_with(&boxes, "plan-")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn pause_resume_and_clear_on_the_line_of_the_goal_send_one_command_each_and_a_goal_that_is_done_can_only_be_cleared(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        the_goal("active"),
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let goal = |op: &str| crate::chat::Input::Goal { op: op.into(), objective: None };
    let hear = |window: &mut Window, cx: &mut App, status: &str| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[the_goal(status)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        drawn_at(window, cx, 760.0)
    };
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-plan", 760.0);
        click_named(window, cx, "chat-goal-pause");
        assert_eq!(said_so(), vec![goal("pause")]);
        // The agent says it paused: the line offers Resume where it offered Pause.
        let boxes = hear(window, cx, "paused");
        assert!(boxes.contains_key("chat-goal-resume") && boxes.contains_key("chat-goal-clear") && !boxes.contains_key("chat-goal-pause"), "{:?}", names_with(&boxes, "chat-goal"));
        forget_told();
        click_named(window, cx, "chat-goal-resume");
        assert_eq!(said_so(), vec![goal("resume")]);
        // The goal is done: nothing to pause or resume, and the line can be cleared.
        let boxes = hear(window, cx, "completed");
        assert!(boxes.contains_key("chat-goal-clear") && !boxes.contains_key("chat-goal-pause") && !boxes.contains_key("chat-goal-resume"), "{:?}", names_with(&boxes, "chat-goal"));
        forget_told();
        click_named(window, cx, "chat-goal-clear");
        assert_eq!(said_so(), vec![goal("drop")]);
    })
    .unwrap();
}
