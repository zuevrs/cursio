//! A window whose session server was killed under it keeps what its panes held. The panes hear that they are lost (`Terminal::lost`) and stay on the screen; the layout that the
//! window writes after that (when it is closed, or when anything about it changes) is the one the next start brings the Threads back from, and a record that was left out of it
//! was a Thread that came back as a plain shell, with the session its agent still holds gone from it.
//!
//! Nothing here starts an agent: the Thread is told what a Thread tells, and the loss is the flag that the pane sets when its server says nothing more.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;

fn hello(session: &str) -> Event {
    Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some(session.to_string()) }
}

fn asked(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

#[gpui_kit::test]
fn a_thread_whose_server_was_lost_is_saved_with_its_session_as_a_thread_that_is_up_is(cx: &mut TestAppContext) {
    let _store = no_accounts("lost-kept");
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            tab_of(ws, &[1], "thread", window, cx);
            let events = [Event::Reset, hello("lost-kept-1"), asked("fix the build"), Event::Started];
            ws.panes[&1].terminal.clone().update(cx, |terminal, cx| terminal.hears(&events, cx));
        })
    })
    .expect("the window is open");
    let up = cx.update(|cx| ws.read(cx).saved_agent_for(1, cx)).expect("a Thread that is up is saved");
    assert_eq!(up.session.as_deref(), Some("lost-kept-1"));

    // The server is killed: the pane hears that it is lost, and the Thread stays as it was in the window.
    cx.update(|cx| ws.read(cx).panes[&1].terminal.clone().update(cx, |terminal, _| terminal.lost = true));
    let lost = cx.update(|cx| ws.read(cx).saved_agent_for(1, cx)).expect("a Thread that lost its server is saved as the Thread it was");
    assert_eq!(lost.session.as_deref(), Some("lost-kept-1"), "the session is what a start brings the Thread back from");
    assert!(lost.chat && lost.spoken, "{lost:?}");
    assert!(lost.in_turn, "a turn that the loss cut is offered again as a turn that was cut: {lost:?}");

    // And so is the layout that the window writes: the Thread of tab 0 is in it with its session.
    let layout = cx.update(|cx| ws.read(cx).state(cx));
    let saved = layout.tabs[0].agents.get(&1).expect("the layout has the Thread of the pane");
    assert_eq!(saved.session.as_deref(), Some("lost-kept-1"));
}

#[gpui_kit::test]
fn a_message_to_a_lost_server_is_told_what_brings_the_thread_back_and_one_to_a_link_that_is_picked_up_again_is_told_to_try_again(cx: &mut TestAppContext) {
    let _store = no_accounts("lost-say");
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            tab_of(ws, &[1], "thread", window, cx);
            let events = [Event::Reset, hello("lost-say-1"), Event::Started];
            ws.panes[&1].terminal.clone().update(cx, |terminal, cx| terminal.hears(&events, cx));
        })
    })
    .expect("the window is open");
    let down = |cx: &mut TestAppContext, reconnecting: bool, lost: bool| {
        cx.update(|cx| {
            ws.read(cx).panes[&1].terminal.clone().update(cx, |terminal, _| {
                terminal.reconnecting = reconnecting;
                terminal.lost = lost;
            })
        })
    };
    let say = |cx: &mut TestAppContext| cx.update(|cx| ws.update(cx, |ws, cx| ws.say_to_agent(1, "go on", &Default::default(), cx)));

    down(cx, true, false);
    let waiting = say(cx).expect_err("a link that is down takes no message");
    assert_eq!(waiting, tr!("Reconnecting: try again when it is back"), "a link that is picked up again comes back by itself");

    down(cx, false, true);
    let lost = say(cx).expect_err("a server that is gone takes no message");
    assert_eq!(lost, tr!(crate::chat_states::LOST_WAY_BACK), "a server that is gone does not come back: what brings the Thread back is said");
    assert_ne!(lost, waiting);
}
