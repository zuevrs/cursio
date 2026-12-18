//! The tools in the list that the `+` opens (they were the list of a Tools chip, which named the same server twice, `cursio mcp` and `cursio`, said nothing of what it gives, did nothing when a
//! row was pressed, and made the card two rows high): one row for a server whatever name its calls carry, Cursio's own first, a Thread that was started without tools still has its row, and the
//! last row asks the window for the page where the level is set. The rows are read by the names that they are drawn under (the same names that a script presses, after it has pressed
//! `chat-attach`). These tests pin no look: no size, no colour, no word. No agent runs: the Thread is told by hand.

use super::mentions_and_drafts::{click_on, drawn_boxes};
use super::*;
use crate::config::ChatTools;

/// The agent begins a call of a tool of `server`, in the words that agents give such a call (`mcp__server__tool`).
fn call(id: &str, server: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("mcp__{server}__a_tool"), kind: "other".into(), parent: None, agent: None, args: None }
}

/// An agent that is up in `/w` and has begun one call for each of `servers`, in this order.
fn calls_of(servers: &[&str]) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    said.extend(servers.iter().enumerate().map(|(at, server)| call(&format!("t{at}"), server)));
    said
}

#[gpui_kit::test]
fn cursios_own_server_is_one_row_however_the_calls_name_it_and_the_others_follow_in_the_order_of_their_calls(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) =
        super::with_test_chat_tools(ChatTools::Panes, ChatTools::Panes, || chat_window(cx, true, calls_of(&["github", "cursio", "exa", "cursio"])));
    handle
        .update(cx, |_, window, cx| {
            click_on(window, cx, "chat-attach");
            let boxes = drawn_boxes(window, cx);
            let (own, github, exa) = (boxes["chat-footer-tools-cursio"], boxes["chat-footer-tools-github"], boxes["chat-footer-tools-exa"]);
            assert!(own.1 < github.1 && github.1 < exa.1, "Cursio first, then the others as they were first called: {own:?} {github:?} {exa:?}");
            assert!(!boxes.contains_key("chat-footer-tools-cursio-mcp"), "the name that the Thread was started with is no second row");
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_thread_started_without_tools_still_has_the_row_of_cursios_server_and_the_way_to_change_it(cx: &mut TestAppContext) {
    // The Tools page gives Panes and this Thread was started with none: the list says so, and it is never empty.
    let (_guard, handle, _terminal, _view) = super::with_test_chat_tools(ChatTools::None, ChatTools::Panes, || chat_window(cx, true, calls_of(&[])));
    handle
        .update(cx, |_, window, cx| {
            click_on(window, cx, "chat-attach");
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-footer-tools-cursio"), "Cursio's own server is a row even where it is off: {:?}", boxes.keys().filter(|name| name.contains("tools")).collect::<Vec<_>>());
            assert!(boxes.contains_key("chat-footer-tools-settings"), "and the way to the page is the last row");
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_last_row_asks_the_window_for_the_page_of_the_tools(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) =
        super::with_test_chat_tools(ChatTools::Panes, ChatTools::Panes, || chat_window(cx, true, calls_of(&["github"])));
    let asked = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let counted = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::ToolsSettings) {
                counted.set(counted.get() + 1);
            }
        })
    });
    handle
        .update(cx, |_, window, cx| {
            click_on(window, cx, "chat-attach");
            let _ = drawn_boxes(window, cx);
            click_on(window, cx, "chat-footer-tools-settings");
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(asked.get(), 1, "one press, one ask");
}
