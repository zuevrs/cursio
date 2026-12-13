//! The background tasks of the agent as rows of the tray (`chat_ui/tray.rs`, `tray_view.rs`): what Claude Code and Codex say they run apart from their turns
//! (`async_task_spawned`) is named under the programs, has the agent's own Stop only where its frame said it takes one, and a press tells which task and nothing else. No
//! agent runs: the window is told by hand what the engine would tell it (`Event::Subagents`), and what it says back is read from `said_so`.

use super::foot_height::drawn_with_card;
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::How;

/// The chip that opens the list of what the agent left running: a task of the agent's own is a row of that list.
const CHIP: &str = "chat-foot-chip-running";

fn task(id: &str, name: &str, kind: &str, can_stop: bool, stopping: bool) -> Subagent {
    Subagent {
        id: id.into(),
        description: name.into(),
        task: name.into(),
        agent: name.into(),
        detached: true,
        task_type: Some(kind.into()),
        can_stop,
        stopping,
        status: AgentStatus::Running,
        ..Subagent::default()
    }
}

/// A turn that began tasks and ended, with them still at work.
fn a_turn_that_began(items: Vec<Subagent>) -> Vec<Event> {
    vec![
        Event::User { text: "build it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It builds in the background.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Subagents { items },
    ]
}

#[gpui_kit::test]
fn a_task_of_the_agent_is_a_row_of_the_tray_and_has_a_stop_only_where_its_frame_said_it_can_be_stopped(cx: &mut TestAppContext) {
    let items = vec![task("bx1", "Run the build", "shell", true, false), task("wf2", "Review the diff", "workflow", false, false)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_began(items));
    handle
        .update(cx, |_, window, cx| {
            // MENDED to the new fact: a task is no helper, and the roster of the agents counts none of it (it said `2 working` for the two tasks); the tasks are rows of the list of what was left
            // running, and the chip that opens it says so.
            assert_eq!(view.read(cx).subagents_standing(cx), (0, 0, false), "a task is no helper: no helper is told");
            assert_eq!(view.read(cx).sub_listing(cx).working(), 0, "the roster of the agents counts no task");
            assert_eq!(view.read(cx).running_count(cx), 2, "the list of what was left running counts the two tasks");
            let _ = drawn_with_card(window, cx, &view, CHIP, 700.0);
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let seen = names_with(&boxes, "chat-tray");
                assert!(boxes.contains_key("chat-tray"), "at {width}: tasks and no program are a list all the same: {seen:?}");
                assert!(boxes.contains_key("chat-tray-task-row-0") && boxes.contains_key("chat-tray-task-row-1"), "at {width}: a row for each task: {seen:?}");
                assert!(boxes.contains_key("chat-tray-task-stop-0"), "at {width}: the task whose frame said canStop has the agent's Stop: {seen:?}");
                assert!(!boxes.contains_key("chat-tray-task-stop-1"), "at {width}: a task whose frame said nothing of a stop has none: {seen:?}");
                assert!(boxes.contains_key("chat-tray-task-state-1"), "at {width}: and says so under its name: {seen:?}");
                assert!(names_with(&boxes, "chat-tray-row-").is_empty(), "at {width}: no program runs, so there is no row of one: {seen:?}");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_stop_of_a_task_tells_which_task_and_nothing_else_and_a_task_that_was_asked_has_nothing_to_press(cx: &mut TestAppContext) {
    let items = vec![task("bx1", "Run the build", "shell", true, false), task("bx2", "Serve the docs", "shell", true, false)];
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_began(items));
    handle
        .update(cx, |_, window, cx| {
            drawn_with_card(window, cx, &view, CHIP, 420.0);
            forget_told();
            click_named(window, cx, "chat-tray-task-stop-1");
            let told = said_so();
            assert!(matches!(told.as_slice(), [chat::Input::StopTask { id }] if id == "bx2"), "the second row's task, by the id the agent gave it: {told:?}");
            forget_told();
            // The agent was asked and has not said the end: the row says so and the press that was drawn for it is for nobody.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Subagents { items: vec![task("bx1", "Run the build", "shell", true, false), task("bx2", "Serve the docs", "shell", true, true)] }], cx)
            });
            let boxes = drawn_at(window, cx, 420.0);
            assert!(boxes.contains_key("chat-tray-task-stop-0") && !boxes.contains_key("chat-tray-task-stop-1"), "{:?}", names_with(&boxes, "chat-tray-task"));
            assert!(boxes.contains_key("chat-tray-task-state-1"), "it says that it was asked: {:?}", names_with(&boxes, "chat-tray-task"));
            view.update(cx, |view, cx| view.tray_stop_task("bx2".into(), window, cx));
            assert!(said_so().is_empty(), "a task that was asked already is not asked twice: {:?}", said_so());
            // A task that ended between the draw and the press, and one that never was, are not touched.
            terminal.update(cx, |terminal, cx| {
                let mut over = task("bx1", "Run the build", "shell", true, false);
                over.status = AgentStatus::Completed;
                terminal.hears(&[Event::Subagents { items: vec![over] }], cx)
            });
            view.update(cx, |view, cx| {
                view.tray_stop_task("bx1".into(), window, cx);
                view.tray_stop_task("nobody".into(), window, cx);
            });
            assert!(said_so().is_empty(), "{:?}", said_so());
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_agents_own_turn_and_a_helper_that_runs_apart_are_no_rows_and_a_task_that_is_over_leaves_the_tray(cx: &mut TestAppContext) {
    let own_turn = task("autonomous-turn-1", "Claude is working", "turn", true, false);
    let helper = Subagent { id: "job".into(), description: "Scout".into(), detached: true, status: AgentStatus::Running, ..Subagent::default() };
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_began(vec![own_turn, helper]));
    handle
        .update(cx, |_, window, cx| {
            assert_eq!(view.read(cx).subagents_standing(cx), (2, 2, false), "the agent's own turn and a helper that runs apart stay in the roster of the agents");
            let boxes = drawn_at(window, cx, 420.0);
            assert!(!boxes.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "the agent's own turn has the Thread's Stop and a helper is the roster's: {:?}", names_with(&boxes, "chat-"));
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Subagents { items: vec![task("bx1", "Run the build", "shell", true, false)] }], cx));
            assert!(drawn_with_card(window, cx, &view, CHIP, 420.0).contains_key("chat-tray-task-row-0"));
            let mut over = task("bx1", "Run the build", "shell", true, false);
            over.status = AgentStatus::Completed;
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Subagents { items: vec![over] }], cx));
            let boxes = drawn_at(window, cx, 420.0);
            assert!(!boxes.keys().any(|name| name.starts_with("chat-tray") || name == CHIP), "what ended is no row, and the chip and the list went with it: {:?}", names_with(&boxes, "chat-"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_list_of_what_runs_and_the_card_of_the_agents_are_one_tray_at_a_time(cx: &mut TestAppContext) {
    let helper = Subagent { id: "job".into(), description: "Scout".into(), status: AgentStatus::Running, ..Subagent::default() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_began(vec![task("bx1", "Run the build", "shell", true, false), helper]));
    handle
        .update(cx, |_, window, cx| {
            let before = drawn_at(window, cx, 700.0);
            assert!(before.contains_key(CHIP) && before.contains_key("chat-foot-chip-agents"), "the task is the chip's and the helper is the other chip's: {:?}", names_with(&before, "chat-"));
            assert!(!before.keys().any(|name| name.starts_with("chat-tray") || name.starts_with("chat-subagents")), "and neither list is open by itself: {:?}", names_with(&before, "chat-"));
            let listed = drawn_with_card(window, cx, &view, CHIP, 700.0);
            assert!(listed.contains_key("chat-tray-task-row-0"), "the task is a row of the list: {:?}", names_with(&listed, "chat-tray"));
            // The card of the other chip takes the place of the list: one tray is open at a time, and the list does not stand under it.
            let open = super::foot_height::frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            assert!(open.contains_key("chat-subagents-roster"), "the card of the agents is up: {:?}", names_with(&open, "chat-"));
            assert!(!open.keys().any(|name| name.starts_with("chat-tray")), "the list does not stand under it: {:?}", names_with(&open, "chat-tray"));
        })
        .unwrap();
}
