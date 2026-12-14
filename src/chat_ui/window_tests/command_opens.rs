//! The row of a command at work that has printed something opens to its box, whether its agent said what the command is for or not: the box holds the command and what it printed so far, and follows
//! the end of it. A command whose agent said nothing has its own words as its row, and used to be the one row of them that did not open while it ran.

use super::*;
use crate::chat::{Detail, Event};

/// A command at work that printed `lines` lines, with the words of its agent where `purpose` has them.
fn at_work(purpose: Option<&str>, lines: usize) -> Vec<Event> {
    let mut said = vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started];
    said.push(Event::ToolBegan { id: "w".into(), title: "cargo build --release".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    said.extend(purpose.map(|words| Event::Assigned { id: "w".into(), text: words.into() }));
    said.push(Event::Output { id: "w".into(), lines: (1..=lines).map(|at| Detail::Output(format!("   Compiling crate-{at} v0.{at}.0"))).collect() });
    said
}

/// A press on the row that a script knows by `name`, and the window drawn again once the move that it makes is over.
fn pressed(window: &mut Window, cx: &mut App, name: &str) -> Boxes {
    click_on(window, cx, name);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn a_command_at_work_that_has_printed_opens_to_what_it_printed_whether_or_not_its_agent_said_what_it_is_for(cx: &mut TestAppContext) {
    for (case, purpose) in [("the agent said what it is for", Some("Build the release binary")), ("the agent said nothing", None)] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work(purpose, 12));
        cx.update_window(handle, |_, window, cx| {
            let shut = drawn_at(window, cx, 860.0);
            assert!(shut.contains_key("chat-tail-1") && !shut.contains_key("chat-shell-card-1"), "{case}: shut, it shows its last lines under its row: {:?}", names_with(&shut, "chat-"));
            let open = pressed(window, cx, "chat-tool-1");
            assert!(open.contains_key("chat-shell-card-1") && open.contains_key("chat-tool-out-1"), "{case}: a press opens it to its box: {:?}", names_with(&open, "chat-"));
            assert!(!open.contains_key("chat-tail-1"), "{case}: and it is not shown twice: {:?}", names_with(&open, "chat-"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_command_at_work_that_has_printed_nothing_has_nothing_to_open_when_its_agent_said_nothing_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work(None, 0));
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        assert!(shut.contains_key("chat-tool-1") && !shut.contains_key("chat-tail-1"), "{:?}", names_with(&shut, "chat-"));
        let after = pressed(window, cx, "chat-tool-1");
        assert!(!after.contains_key("chat-shell-card-1") && !after.contains_key("chat-tool-out-1"), "there is no box to open to: {:?}", names_with(&after, "chat-"));
    })
    .unwrap();
}
