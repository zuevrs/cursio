//! What a row of a background task of the agent offers besides the agent's own Stop (`chat_ui/tray_view.rs`): a `Log` where the agent said the file that keeps what the task prints, pressed as a
//! path that a row of a tool says is, and, where the agent has no Stop for the task and its own screen has a word for its tasks, `Open in Terminal`, which takes the pane to that screen and
//! types nothing. A task that the agent can stop has neither the door nor a word of one, and an agent whose card has no such word has no door. No agent runs: the window is told by hand what the
//! engine would tell it (`Event::Subagents`).

use super::foot_height::drawn_with_card;
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::How;
use std::cell::RefCell;
use std::rc::Rc;

fn task(id: &str, name: &str, can_stop: bool, log: Option<&str>) -> Subagent {
    Subagent {
        id: id.into(),
        description: name.into(),
        task: name.into(),
        detached: true,
        task_type: Some("shell".into()),
        can_stop,
        output_file: log.map(str::to_string),
        status: AgentStatus::Running,
        ..Subagent::default()
    }
}

fn a_turn_that_began(who: &str, items: Vec<Subagent>) -> Vec<Event> {
    vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "build it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It builds in the background.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Subagents { items },
    ]
}

/// What the Thread asked the window for: a file to show, or the agent's own screen.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<String>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            // The path is said as a Unix says it (a computer that has `\` for `/` spells the same one with the other mark), so that what is held is the file that the agent named.
            ChatEvent::OpenFile(path) => listening.borrow_mut().push(format!("file {}", crate::testkit::spelled_as_unix(&path.display().to_string()))),
            ChatEvent::OpenTerminal => listening.borrow_mut().push("terminal".to_string()),
            _ => {}
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn a_task_that_has_a_file_for_what_it_prints_has_a_log_that_shows_that_file_and_one_that_has_none_has_no_log(cx: &mut TestAppContext) {
    let items = vec![task("bx1", "Run the build", true, Some("/tmp/claude/tasks/bx1.output")), task("bx2", "Serve the docs", true, None)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_began("Claude", items));
    let asked = asked_of(cx, &view);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-running", 420.0);
            let seen = names_with(&boxes, "chat-tray-task");
            assert!(boxes.contains_key("chat-tray-task-log-0") && !boxes.contains_key("chat-tray-task-log-1"), "only the task with a file has the Log: {seen:?}");
            assert!(boxes.contains_key("chat-tray-task-stop-0") && boxes.contains_key("chat-tray-task-stop-1"), "the Stop of the agent's own is there as it was: {seen:?}");
            click_named(window, cx, "chat-tray-task-log-0");
        })
        .unwrap();
    assert_eq!(*asked.borrow(), ["file /tmp/claude/tasks/bx1.output"], "the press asks the window to show the path that the agent said");
}

#[gpui_kit::test]
fn a_task_that_has_no_stop_has_the_door_to_the_agents_screen_where_its_card_has_a_word_for_tasks_and_only_then(cx: &mut TestAppContext) {
    let items = vec![task("bx1", "Run the build", true, None), task("wf2", "Review the diff", false, None)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_began("Claude", items));
    let asked = asked_of(cx, &view);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-running", 420.0);
            let seen = names_with(&boxes, "chat-tray-task");
            assert!(!boxes.contains_key("chat-tray-task-door-0"), "a task that the agent can stop needs no door: {seen:?}");
            assert!(boxes.contains_key("chat-tray-task-door-1") && boxes.contains_key("chat-tray-task-state-1"), "the one that it cannot has the door and says why under its name: {seen:?}");
            click_named(window, cx, "chat-tray-task-door-1");
        })
        .unwrap();
    assert_eq!(*asked.borrow(), ["terminal"], "the pane goes to the agent's screen, and nothing is asked of the agent");
}

#[gpui_kit::test]
fn an_agent_whose_card_has_no_word_for_its_tasks_has_no_door_though_its_task_has_no_stop(cx: &mut TestAppContext) {
    let items = vec![task("bx1", "Run the build", true, None), task("wf2", "Review the diff", false, None)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_began("pi", items));
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-running", 420.0);
            assert!(boxes.contains_key("chat-tray-task-state-1") && !boxes.contains_key("chat-tray-task-door-1"), "{:?}", names_with(&boxes, "chat-tray-task"));
        })
        .unwrap();
}
