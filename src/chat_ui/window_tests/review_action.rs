//! `Review with…` under the last answer of a turn (item 1 of `build235_review_with_another_agent`): the button stands where a turn changed a file or said
//! code and the window gave the Thread a way to list the agents, and it opens the list with the Thread's own agent last.

use super::composer_and_bar::frames_of;
use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::reviewer::Candidate;

fn two_turns() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit src/app.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e1".into(), title: "Edit src/app.rs".into(), ok: true, details: vec![Detail::File("src/app.rs".into()), Detail::Removed("a".into()), Detail::Added("b".into())], stopped: false },
        Event::Said { text: "Fixed the build.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "what is a lifetime".into(), queued: false, files: Vec::new() },
        Event::Said { text: "How long a borrow lives.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

pub(super) fn agents() -> crate::chat_ui::reviewer::Source {
    std::rc::Rc::new(|_: &App| {
        vec![
            Candidate { id: "claude-code".into(), name: "Claude Code".into(), same: true, refused: None, line: None },
            Candidate { id: "codex".into(), name: "Codex".into(), same: false, refused: None, line: None },
        ]
    })
}

pub(super) fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let found = frames_of(window, cx);
        let (x, y, w, h) = found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()));
        let position = gpui_kit::point(px(x + w / 2.0), px(y + h / 2.0));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn review_with_stands_under_the_answer_of_a_turn_that_changed_a_file_and_under_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_turns());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Where the window gave the Thread no way to list the agents, no turn offers the review.
        let all = frames_of(window, cx);
        assert!(!all.keys().any(|name| name.starts_with("msg-review-")), "no way was given, so no button: {:?}", all.keys().collect::<Vec<_>>());
        view.update(cx, |view, _| view.set_review_source(agents()));
        let all = frames_of(window, cx);
        // The rows: 0 his message, 1 the edit, 2 the answer, 3 the footer, 4 his message, 5 the answer, 6 the footer.
        assert!(all.contains_key("msg-review-2"), "the turn that changed a file offers it: {:?}", all.keys().collect::<Vec<_>>());
        assert!(!all.contains_key("msg-review-5"), "the turn that only answered in words does not");
        assert!(!all.keys().any(|name| name.starts_with("msg-review-") && name != "msg-review-2"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_button_opens_the_list_with_the_agents_that_are_ready_and_the_threads_own_agent_last(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_turns());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, _| view.set_review_source(agents()));
        window.render_frame(cx);
    })
    .unwrap();
    press_named(cx, handle, "msg-review-2");
    cx.update_window(handle, |_, window, cx| {
        let all = frames_of(window, cx);
        let codex = all.get("chat-review-agent-codex").copied().unwrap_or_else(|| panic!("the list is open: {:?}", all.keys().collect::<Vec<_>>()));
        let own = all.get("chat-review-agent-claude-code").copied().expect("the Thread's own agent is a row too");
        assert!(codex.1 < own.1, "the Thread's own agent is the last row: {codex:?} then {own:?}");
        assert!(all.contains_key("chat-review-menu"), "the list says what it is for");
    })
    .unwrap();
}
