//! The one search goes back to a session as the card's row does (`session_route`): as the Thread where the agent has one, in the agent's own
//! screen with the other key, and a session that a pane is in comes to the front and is not opened a second time. Return on a session of the
//! search used to open the agent's own screen, and a second Return opened a second copy of a session that was open already.

use super::session_archive_tests::panel;
use super::session_resume_tests::{session_of, without_tools, ID};
use super::*;
use crate::palette::Choice;
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What Return (`other` false) or ⌥↵ (`other` true) does on the row of `past` in the one search, and what was typed into the tab that opened for
/// it. The tab is closed again, so that no pane holds the session for the next try.
fn through_the_search(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, past: &sessions::Past, other: bool) -> String {
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                let tabs = ws.tabs.len();
                ws.run_choice(Choice::Session(past.clone()), false, other, window, cx);
                assert_eq!(ws.tabs.len(), tabs + 1, "a tab was opened for the session");
                let pane = ws.tabs[ws.active].focused;
                let words = without_tools(ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default());
                ws.close_tab_at(ws.active, window, cx);
                words
            })
        })
        .expect("the window is open")
}

#[gpui_kit::test]
fn return_on_a_session_of_the_search_opens_the_thread_and_the_other_key_the_agents_own_screen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, Vec::new());
    let past = session_of(Product::Claude);
    let thread = format!("{}\r", Product::Claude.resume_as_chat(ID).expect("Claude Code goes back as a Thread"));
    let screen = format!("{}\r", Product::Claude.resume(ID).expect("Claude Code has a screen of its own"));
    assert_ne!(thread, screen, "the two ways differ, or this test says nothing");
    assert_eq!(through_the_search(cx, handle, &view, &past, false), thread);
    assert_eq!(through_the_search(cx, handle, &view, &past, true), screen);
}

#[gpui_kit::test]
fn a_session_that_a_pane_is_in_is_brought_to_the_front_by_the_search_and_not_opened_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, Vec::new());
    let past = session_of(Product::Claude);
    let go = |cx: &mut TestAppContext| {
        handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.run_choice(Choice::Session(past.clone()), false, false, window, cx))).expect("the window is open");
    };
    let shape = |cx: &mut TestAppContext| handle.update(cx, |_, _, cx| view.update(cx, |ws, _| (ws.tabs.len(), ws.active))).expect("the window is open");

    let (tabs, _) = shape(cx);
    go(cx);
    assert_eq!(shape(cx), (tabs + 1, tabs), "the first Return opens a tab for the session and goes to it");

    // The person goes back to the first tab and asks for the session again: the tab that has it comes to the front, and there is no second one.
    handle.update(cx, |_, _, cx| view.update(cx, |ws, _| ws.active = 0)).expect("the window is open");
    go(cx);
    assert_eq!(shape(cx), (tabs + 1, tabs), "the second Return brings that tab to the front and opens no other");
}
