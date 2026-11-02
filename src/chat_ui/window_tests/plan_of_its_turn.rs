//! What belongs to a turn stays with it (b630, `fix171`). The card of a plan, the drawer of to-dos that is docked under the prompt that sticks to
//! the top of the list, and the strip over the field are each of one turn; they must never say two turns at once. The drawer is the agent's list as
//! one turn told it, so it is under the prompt of that turn and under none of the turns that came before it, whichever prompt is pinned at the
//! place where the list was scrolled to; and the card of a plan is open for the plan that is at work and shut for one whose turn is over.

use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};

fn task(content: &str, status: TodoStatus) -> Todo {
    Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None }
}

fn long_answer(turn: usize) -> Event {
    Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(16)), fresh: true }
}

fn frames(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// Six turns with long answers; the agent tells its list of to-dos in the last one, which goes on.
fn a_list_told_in_the_last_of_six_turns() -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..5 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
        said.push(long_answer(turn));
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said.push(Event::User { text: "Prompt number 5: please do the thing".into(), queued: false, files: Vec::new() });
    said.push(Event::Started);
    said.push(Event::Todos { phases: vec![Phase { name: "Phase 1".into(), tasks: vec![task("One", TodoStatus::Completed), task("Two", TodoStatus::InProgress)] }] });
    said.push(long_answer(5));
    said.push(Event::Working { doing: Some("Editing".into()), secs: 4 });
    said
}

#[gpui_kit::test]
fn the_drawer_of_todos_is_under_the_prompt_of_the_turn_that_told_it_and_under_no_older_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_list_told_in_the_last_of_six_turns());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        // At the end the answer that is read is the last turn's, whose prompt sticks, and the list is under it.
        let boxes = frames(window, cx);
        let (card, drawer) = (boxes.get("chat-sticky-prompt").copied(), boxes.get("chat-todos-drawer").copied());
        assert!(card.is_some() && drawer.is_some(), "the prompt of the turn that is at work sticks and its list is docked under it: {:?}", names_with(&boxes, "chat-"));
        // Scrolled up into the answer of the third turn: its prompt sticks, and the list of the last turn does not hang under it.
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                // Rows: three for each of the turns before the last (a prompt, an answer and its footer), so the answer of the third turn is the eighth.
                list.scroll_to_item(7, cx);
            });
        });
        let boxes = frames(window, cx);
        assert!(boxes.contains_key("chat-sticky-prompt"), "the prompt of an older turn is pinned over its answer: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-todos-drawer"), "the list that the last turn told is not that turn's to show: {:?}", names_with(&boxes, "chat-todo"));
        // At the very top the first prompt is in sight where it stands, nothing sticks, and the list is still not drawn over a turn that did not tell it.
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                list.scroll_to_item(0, cx);
            });
        });
        let boxes = frames(window, cx);
        assert!(!boxes.contains_key("chat-sticky-prompt"), "nothing sticks at the top: {:?}", names_with(&boxes, "chat-sticky"));
        assert!(!boxes.contains_key("chat-todos-drawer"), "and the list of the last turn is not over the first one: {:?}", names_with(&boxes, "chat-todo"));
    })
    .unwrap();
}

/// A plan of three steps as an agent tells it, with the marks that it has when the turn that told it was cut short.
fn halfway() -> Event {
    Event::Plan {
        steps: [("Read it", StepStatus::Done), ("Change it", StepStatus::Doing), ("Test it", StepStatus::Pending)]
            .into_iter()
            .map(|(what, status)| Step { what: what.into(), status })
            .collect(),
    }
}

/// What the first turn of a Thread told: a plan of which the agent got halfway, and a stop. Rows: the message (0), the plan (1), the words (2),
/// the footer (3).
fn a_turn_that_was_stopped_halfway() -> Vec<Event> {
    vec![
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Started,
        halfway(),
        Event::Said { text: "It stopped halfway.".into(), fresh: true },
        Event::Done { how: How::Stopped, words: "stopped".into(), secs: 3 },
        Event::User { text: "second".into(), queued: false, files: Vec::new() },
        Event::Started,
    ]
}

#[gpui_kit::test]
fn a_plan_card_whose_turn_is_over_is_shut_though_it_is_the_last_plan_of_the_thread(cx: &mut TestAppContext) {
    let mut said = a_turn_that_was_stopped_halfway();
    said.push(Event::Said { text: "A plain answer, with no plan.".into(), fresh: true });
    said.push(Event::Working { doing: Some("Editing".into()), secs: 2 });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames(window, cx);
        assert!(boxes.contains_key("chat-plan-1"), "the plan has its card: {:?}", names_with(&boxes, "chat-plan"));
        assert!(!boxes.contains_key("chat-plan-steps-1"), "the turn that told it is over, so its steps are not open under the second message: {:?}", names_with(&boxes, "chat-plan"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_plan_that_is_at_work_is_open_and_the_one_of_the_turn_before_is_shut(cx: &mut TestAppContext) {
    let mut said = a_turn_that_was_stopped_halfway();
    // Rows: the second message (4), its plan (5).
    said.push(halfway());
    said.push(Event::Working { doing: Some("Editing".into()), secs: 2 });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames(window, cx);
        assert!(boxes.contains_key("chat-plan-1") && boxes.contains_key("chat-plan-5"), "both plans have a card: {:?}", names_with(&boxes, "chat-plan"));
        assert!(!boxes.contains_key("chat-plan-steps-1"), "the plan of the turn that was stopped is shut: {:?}", names_with(&boxes, "chat-plan"));
        assert!(boxes.contains_key("chat-plan-steps-5"), "the plan that is at work shows its steps: {:?}", names_with(&boxes, "chat-plan"));
    })
    .unwrap();
}

#[test]
fn a_step_is_drawn_as_at_work_only_in_the_plan_that_is_at_work() {
    use crate::chat_ui::rows::step_is_at_work;
    assert!(step_is_at_work(StepStatus::Doing, true), "the step that the agent is at, in the plan of the turn that goes on");
    assert!(!step_is_at_work(StepStatus::Doing, false), "a step that was at work when its turn ended is not at work now");
    assert!(!step_is_at_work(StepStatus::Pending, true) && !step_is_at_work(StepStatus::Done, true), "no other step is at work");
}
