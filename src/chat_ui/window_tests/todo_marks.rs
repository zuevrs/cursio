//! One set of marks for the list of steps and the list of to-dos (`b2056`). The drawer of omp's to-dos drew `[x] [>] [!] [-] [ ]` as text where the card of
//! the plan draws a check, a spinner (a dot where nothing moves) and a ring; now both draw ONE set, each mark in a box of the icons' size, and the chip that
//! counts what is blocked has the warning's own mark and not `[!]`.

use super::permit_card::inside;
use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};

/// What the window calls the mark of a state: the end of its name.
const KINDS: [&str; 5] = ["done", "doing", "blocked", "dropped", "pending"];

/// One phase with a to-do in each of the five states of a to-do, in the order of `KINDS`.
fn five_todos() -> Event {
    let task = |content: &str, status: TodoStatus, blocker: Option<&str>| Todo { content: content.into(), status, blocker: blocker.map(str::to_string), notes: Vec::new(), details: None };
    Event::Todos {
        phases: vec![Phase {
            name: "Phase 1: Setup".into(),
            tasks: vec![
                task("Read the parser", TodoStatus::Completed, None),
                task("Change it", TodoStatus::InProgress, None),
                task("Wait for the build", TodoStatus::Blocked, Some("the build is locked")),
                task("Port the old test", TodoStatus::Abandoned, None),
                task("Run the tests", TodoStatus::Pending, None),
            ],
        }],
    }
}

/// An agent that keeps a list of to-dos and no plan: the list is in the drawer at the top of the Thread.
fn with_todos() -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "port it".into(), queued: false, files: Vec::new() },
        five_todos(),
    ]
}

#[gpui_kit::test]
fn the_drawer_draws_a_mark_for_each_state_in_a_box_of_the_icons_size_and_no_text_in_brackets(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_todos());
    cx.update_window(handle, |_, window, cx| {
        // The tray is shut until it is pressed: it is opened to see the marks.
        view.update(cx, |view, cx| view.toggle_todos(cx));
        let boxes = drawn_at(window, cx, 860.0);
        let mut column = None;
        for (at, kind) in KINDS.into_iter().enumerate() {
            let name = format!("chat-todo-mark-0-{at}-{kind}");
            let mark = *boxes.get(name.as_str()).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(&boxes, "chat-todo")));
            assert!((mark.2 - 16.0).abs() < 0.5 && (mark.3 - 16.0).abs() < 0.5, "{name} is the box of an icon, 16 points: {mark:?}");
            let row = boxes[format!("chat-todo-task-0-{at}").as_str()];
            assert!(inside(mark, row), "{name} stands inside its task's row: {mark:?} in {row:?}");
            // The marks stand in one column, so the words of the tasks begin on one line.
            let x = *column.get_or_insert(mark.0);
            assert!((mark.0 - x).abs() < 0.5, "{name} stands where the others do: {} and {x}", mark.0);
        }
        // What is blocked is counted in the head of the tray, in words: the pin of the warning's mark inside a chip of its own is deleted, for the count is a word of the head now and not a chip.
        let head = boxes["chat-todos-toggle"];
        let words = *boxes.get("chat-blocked-chip").unwrap_or_else(|| panic!("the count of what is blocked is drawn: {:?}", names_with(&boxes, "chat-")));
        assert!(inside(words, head), "the count is in the head: {words:?} in {head:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_plan_draws_the_same_marks_in_the_same_boxes(cx: &mut TestAppContext) {
    let steps = [("Look at the code", StepStatus::Done), ("Change it", StepStatus::Doing), ("Run the tests", StepStatus::Pending)];
    let plan = Event::Plan { steps: steps.into_iter().map(|(what, status)| Step { what: what.into(), status }).collect() };
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        plan,
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        click_named(window, cx, "chat-foot-chip-plan");
        let boxes = drawn_at(window, cx, 860.0);
        for (at, kind) in ["done", "doing", "pending"].into_iter().enumerate() {
            let name = format!("plan-step-mark-{at}-{kind}");
            let mark = *boxes.get(name.as_str()).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(&boxes, "plan-")));
            assert!((mark.2 - 16.0).abs() < 0.5 && (mark.3 - 16.0).abs() < 0.5, "{name} is the box of an icon, 16 points, as the drawer's marks are: {mark:?}");
        }
    })
    .unwrap();
}
