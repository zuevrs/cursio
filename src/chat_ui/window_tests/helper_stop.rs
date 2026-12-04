//! The Stop of a helper that its agent stops by the helper's own session (`Subagent::can_stop`, the unified Cursor Agent). The list of the Thread's helpers draws it for an agent that has no bridge to
//! steer and cancel by (`Event::Steerable`); a press asks for ONE stop (`Input::StopTask`) and shows nothing as stopped, and the row says `Stopping`, with no button, until the agent says the end.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};

fn helper(can_stop: bool, stopping: bool, status: AgentStatus) -> Subagent {
    Subagent {
        id: "sub-1".into(),
        agent: "general-purpose".into(),
        source: "cursor".into(),
        description: "Compute 6 times 7".into(),
        task: "Compute 6 times 7".into(),
        status,
        can_stop,
        stopping,
        ..Subagent::default()
    }
}

fn thread_with(helper: Subagent) -> Vec<Event> {
    vec![Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-1".into()) }, Event::Subagents { items: vec![helper] }]
}

#[gpui_kit::test]
fn a_helper_that_the_agent_can_stop_has_a_stop_and_a_press_asks_for_one_stop_and_shows_nothing_as_stopped(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_with(helper(true, false, AgentStatus::Running)));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let before = terminal.read(cx).chat().expect("a conversation").describe();
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        assert!(boxes.contains_key("chat-subagent-cancel-sub-1"), "the helper has its Stop: {:?}", names_with(&boxes, "chat-subagent"));
        assert!(!boxes.contains_key("chat-subagent-steer-sub-1"), "and no Steer, which this agent has no way for: {:?}", names_with(&boxes, "chat-subagent"));
        click_named(window, cx, "chat-subagent-cancel-sub-1");
        assert_eq!(said_so(), vec![crate::chat::Input::StopTask { id: "sub-1".into() }], "one stop, for that helper, and nothing else");
        assert_eq!(terminal.read(cx).chat().unwrap().describe(), before, "no line says that the helper was stopped: only the agent can say that");
        assert!(!view.read(cx).cancelled_subagents.contains("sub-1"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_helper_that_was_asked_to_stop_has_no_button_to_press_twice(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread_with(helper(true, true, AgentStatus::Running)));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        assert!(boxes.contains_key("chat-subagent-row-sub-1"), "the row is there: {:?}", names_with(&boxes, "chat-subagent"));
        assert!(!boxes.contains_key("chat-subagent-cancel-sub-1"), "a Stop that waits for the agent is not pressed twice: {:?}", names_with(&boxes, "chat-subagent"));
        // A press that was meant for a button of an earlier frame does nothing.
        view.update(cx, |view, cx| view.cancel_subagent("sub-1".into(), "general-purpose".into(), cx));
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_helper_that_the_agent_has_no_way_to_stop_never_had_a_button(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread_with(helper(false, false, AgentStatus::Running)));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-agents", 860.0);
        assert!(!boxes.contains_key("chat-subagent-cancel-sub-1"), "no way to stop it, no button: {:?}", names_with(&boxes, "chat-subagent"));
        view.update(cx, |view, cx| view.cancel_subagent("sub-1".into(), "general-purpose".into(), cx));
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new());
    })
    .unwrap();
}
