//! The rows of a Thread that opens are the session as its agent tells it now (`build212_switch_carries_the_picks`, item 5): a turn made in the agent's own screen is in the Thread
//! that opens after it, a turn made in a Thread is in the one that opens after the screen, and the window keeps no copy of the rows of the Thread before to show in their place.
//! A switch makes a new Thread on the old session, which is empty until its agent tells the session (`Event::Reset`, then the rows). The agent is a stand-in: what it would tell
//! is told to the pane by the test, as `fork_carry` and `switch_picks_tests` do it. No agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_picks_tests::comes_up;
use super::switch_unwritten_tests::{folder, homes_in, let_card_in, scene, screen_is_up, session_of, stand_in, stand_in_wrote, with};
use super::*;
use crate::chat::{Event, Item};
use crate::sessions::{self, Product};
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PANE: PaneId = 774;

fn user(text: &str) -> Event {
    Event::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.to_string(), fresh: true }
}

/// The rows of the Thread in `pane`, one word each: who said it, and what (`other` for a row of any other kind).
fn rows_of(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    with(cx, handle, workspace, |ws, _, cx| {
        let log = ws.panes[&pane].terminal.read(cx).chat();
        log.map(|log| {
            log.items
                .iter()
                .map(|item| match item {
                    Item::User { text, .. } => format!("user: {text}"),
                    Item::Said(text) => format!("said: {text}"),
                    _ => "other".to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
    })
}

/// What the agent of the Thread that opens says of the session when it is up: it begins the conversation, is ready at the session, and tells the rows.
fn the_session(session: &str, root: &std::path::Path, rows: Vec<Event>) -> Vec<Event> {
    let mut told = vec![Event::Reset, Event::Hello { who: Product::Claude.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) }];
    told.extend(rows);
    told
}

#[gpui_kit::test]
fn a_thread_that_comes_back_from_the_screen_has_no_rows_of_the_one_before_and_then_the_session_as_it_stands(cx: &mut TestAppContext) {
    let dir = folder("rows-there-and-back");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    // The Thread has a turn in it (the one it lived).
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&[user("first, in the Thread"), said("answer to the first")], cx)));
    assert_eq!(rows_of(cx, handle, &workspace, PANE), ["user: first, in the Thread", "said: answer to the first"]);
    // Show Terminal: the screen comes up. The person works there (nothing of that is the window's to see).
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, opening, Product::Claude.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        ws.panes.get_mut(&opening).expect("the pane").switching = None;
    });
    // Show Thread: a new Thread takes the screen's place. It has no rows until its agent tells the session: nothing of the Thread before is kept to be shown instead.
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(opening, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE, "a new Thread, not the old one");
    assert_eq!(rows_of(cx, handle, &workspace, thread), Vec::<String>::new(), "no copy of the rows of the Thread before");
    // The agent tells the session as it stands: the turn of the Thread and the one made on the screen.
    let told = the_session(&session, &root, vec![user("first, in the Thread"), said("answer to the first"), user("second, on the screen"), said("answer to the second")]);
    comes_up(cx, &workspace, handle, thread, &told);
    assert_eq!(
        rows_of(cx, handle, &workspace, thread),
        ["user: first, in the Thread", "said: answer to the first", "user: second, on the screen", "said: answer to the second"],
        "what the agent tells, and no more"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_that_opens_on_a_screens_session_shows_the_turns_made_there_and_nothing_else(cx: &mut TestAppContext) {
    // A pane that began as a screen has no rows of its own at all: the Thread that takes its place shows what its agent tells of the session, in the order it was lived.
    let dir = folder("rows-from-screen");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 2);
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = {
        let (root, session) = (root.clone(), session.clone());
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: Product::Claude.name().to_string(), command: stand_in(Product::Claude) });
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            screen_is_up(&ws, PANE, Product::Claude.key(), &root, cx);
            ws.panes[&PANE].terminal.update(cx, |terminal, _| {
                terminal.resumes(session);
            });
            ws
        })
    };
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE);
    assert_eq!(rows_of(cx, handle, &workspace, thread), Vec::<String>::new(), "empty until the agent tells the session");
    let told = the_session(&session, &root, vec![user("question 1"), said("answer 1"), user("question 2"), said("answer 2")]);
    comes_up(cx, &workspace, handle, thread, &told);
    assert_eq!(rows_of(cx, handle, &workspace, thread), ["user: question 1", "said: answer 1", "user: question 2", "said: answer 2"]);
    let _ = std::fs::remove_dir_all(&dir);
}
