//! Going back to a session of dsh, from the row of the panel (`resume_session`) and from the one search (`resume_found`): dsh has a screen only
//! where its `tui` profile is made, and only on this computer as far as the window can tell, so a session that is on another Computer is gone
//! back to as a Thread, whatever this Mac has (`Product::resume_pane` is told whether the window is `local`). The other agents go back as they
//! did. The home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of the person who runs it.

use super::session_archive_tests::panel;
use super::*;
use crate::sessions::Product;
use crate::testkit::vendors::dsh::TestHome;
use crate::workspace::door_tests::tab_of;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::sync::Arc;

pub(super) const ID: &str = "d0000002-bbbb-4ccc-8ddd-000000000002";

/// A session of `product`, in a folder that is there (a window goes back to a session in the folder it was in).
pub(super) fn session_of(product: Product) -> sessions::Past {
    sessions::Past {
        product,
        id: ID.to_string(),
        title: "Fix the loader".to_string(),
        cwd: std::env::temp_dir(),
        at: SystemTime::now(),
        file: None,
        named: false,
        archived: false,
    }
}

/// The command without Cursio's own tools for a Thread (`--tools panes`, which the window adds from the config key `chat_tools`): what is
/// looked at here is which program is started and for which session.
pub(super) fn without_tools(command: &str) -> String {
    let mut words = command.split(' ');
    let mut kept = Vec::new();
    while let Some(word) = words.next() {
        if word == "--tools" {
            words.next();
        } else {
            kept.push(word);
        }
    }
    kept.join(" ")
}

/// What is typed into the tab that a way back opens, by the row of the panel and then by the one search (the same words for both).
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, past: &sessions::Past, as_chat: bool) -> [String; 2] {
    let one = |cx: &mut TestAppContext, go: &dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| -> String {
        handle
            .update(cx, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    let tabs = ws.tabs.len();
                    go(ws, window, cx);
                    assert_eq!(ws.tabs.len(), tabs + 1, "a tab was opened for the session");
                    let pane = ws.tabs[ws.active].focused;
                    let words = without_tools(ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default());
                    // Since fix216 (A596) a session that a pane holds is brought to the front and no second tab is opened for it, and the pane that a
                    // door opens holds it (`pane_resumes`): closing the tab, as a person does, takes that pane away, so each door is tried on a window
                    // where no pane holds the session.
                    ws.close_tab_at(ws.active, window, cx);
                    words
                })
            })
            .expect("the window is open")
    };
    [
        one(cx, &|ws, window, cx| ws.resume_session(past, as_chat, window, cx)),
        one(cx, &|ws, window, cx| ws.resume_found(past, as_chat, false, window, cx)),
    ]
}

/// The window is on another computer (its panes are over there), and has a way to it, as a window that is connected has.
fn is_far(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            ws.machine = Some("devbox".to_string());
            ws.far = Some(Far::over("devbox".to_string(), Duration::from_secs(60), Arc::new(|| Err(std::io::Error::other("no computer in a test")))));
        })
    });
}

#[gpui_kit::test]
fn a_session_of_dsh_is_gone_back_to_in_its_screen_where_it_has_one_and_as_a_thread_where_it_has_none_or_is_far(cx: &mut TestAppContext) {
    let home = TestHome::new("resume");
    let (_guard, handle, view) = panel(cx, 244.0, Vec::new());
    let past = session_of(Product::Dsh);
    let thread = format!("{}\r", Product::Dsh.resume_as_chat(ID).unwrap());
    let screen = format!("{}\r", Product::Dsh.resume(ID).unwrap());
    // Five profiles and none is the screen: the Thread, which asks dsh for the session, by both doors.
    assert_eq!(typed(cx, handle, &view, &past, false), [thread.clone(), thread.clone()]);
    // The profile is made: the screen is what is typed, as the panel and the search always did for an agent that has one.
    home.make_the_screen();
    assert_eq!(typed(cx, handle, &view, &past, false), [screen.clone(), screen.clone()]);
    assert!(screen.contains("--profile tui"), "{screen}");
    // The Thread, when it is the Thread that is asked for.
    assert_eq!(typed(cx, handle, &view, &past, true), [thread.clone(), thread.clone()]);
    // On another computer its `profiles/` cannot be seen from here: the Thread, whatever this Mac has.
    is_far(cx, &view);
    assert_eq!(typed(cx, handle, &view, &past, false), [thread.clone(), thread]);
}

#[gpui_kit::test]
fn a_session_of_another_agent_is_gone_back_to_in_its_screen_here_and_there_whatever_dsh_has(cx: &mut TestAppContext) {
    let _home = TestHome::new("resume-others");
    let (_guard, handle, view) = panel(cx, 244.0, Vec::new());
    let past = session_of(Product::Claude);
    let screen = format!("{}\r", Product::Claude.resume(ID).unwrap());
    assert_eq!(typed(cx, handle, &view, &past, false), [screen.clone(), screen.clone()]);
    is_far(cx, &view);
    assert_eq!(typed(cx, handle, &view, &past, false), [screen.clone(), screen]);
}

/// The tabs of the window, the one in front, and the pane that has the keyboard in it.
fn where_it_is(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize, PaneId) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.tabs.len(), ws.active, ws.tabs[ws.active].focused)
    })
}

/// The panel's window with a second tab, `held`, whose pane 2 is in the session `ID` (its agent's screen was started to go back to it, as a row of
/// the panel does), and the first tab in front.
fn a_window_whose_second_tab_holds_the_session(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = panel(cx, 244.0, Vec::new());
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                tab_of(ws, &[2], "held", window, cx);
                ws.panes[&2].terminal.update(cx, |terminal, _| terminal.resumes(ID.to_string()));
                ws.active = 0;
            })
        })
        .expect("the window is open");
    assert_eq!(where_it_is(cx, &view), (2, 0, 1), "the first tab is in front, with the pane that is in no session");
    (guard, handle, view)
}

/// A session that a pane of this window is in is not gone back to a second time (fix216, A596): two panes in one session make each other wait, as the
/// one search says (`open_found_words`). Every way back from the panel ends in `resume_session` or `resume_asked`, and both bring that pane to the front
/// and open no tab; a session that no pane is in still opens one, and so does the one whose pane has ended.
#[gpui_kit::test]
fn a_session_that_a_pane_is_in_is_brought_to_the_front_and_not_opened_a_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = a_window_whose_second_tab_holds_the_session(cx);
    let past = session_of(Product::Claude);
    let said = crate::asked::Said { agent: "Cursor Agent".to_string(), id: ID.to_string(), cwd: std::env::temp_dir().to_string_lossy().into_owned(), title: None, at: None };
    let go = |cx: &mut TestAppContext, how: &dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| {
        handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| how(ws, window, cx))).expect("the window is open");
    };
    let in_front = |cx: &mut TestAppContext, tab: usize| {
        go(cx, &|ws, window, cx| {
            ws.active = tab;
            ws.focus_current(window, cx);
        });
    };

    // The row's own way, as the screen and as the Thread, and the way of an agent that keeps no file of its own: the held pane, and no new tab.
    in_front(cx, 0);
    go(cx, &|ws, window, cx| ws.resume_session(&past, false, window, cx));
    assert_eq!(where_it_is(cx, &view), (2, 1, 2), "the screen: the pane that holds the session is in front, and no tab was added");
    in_front(cx, 0);
    go(cx, &|ws, window, cx| ws.resume_session(&past, true, window, cx));
    assert_eq!(where_it_is(cx, &view), (2, 1, 2), "the Thread: the same pane, and no tab was added");
    in_front(cx, 0);
    go(cx, &|ws, window, cx| ws.resume_asked(&said, window, cx));
    assert_eq!(where_it_is(cx, &view), (2, 1, 2), "an agent's own list: the same pane, and no tab was added");

    // A session that nothing holds is gone back to as it was: a tab of its own, in front.
    in_front(cx, 0);
    let mut other = session_of(Product::Claude);
    other.id = "d0000003-bbbb-4ccc-8ddd-000000000003".to_string();
    go(cx, &|ws, window, cx| ws.resume_session(&other, false, window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 3, "another session opens a tab");

    // The program of the holder has ended: nothing is in the session now, and its row opens it again.
    cx.update(|cx| view.read(cx).panes[&2].terminal.clone().update(cx, |terminal, _| terminal.exited = Some(0)));
    in_front(cx, 0);
    go(cx, &|ws, window, cx| ws.resume_session(&past, false, window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 4, "a pane that has ended holds nothing: the session opens in a tab of its own");
}

/// A session that the panel took back is at work in the pane it was opened in, and is an earlier session again once the Thread in that pane has gone
/// on with another agent (build257, found by the random walks of the Sessions card): the new agent's session is another one, and the first stays in
/// the list of the folder. `replace_pane` moved the hold to the new pane for every reason, so the session was neither a Running row nor an earlier one,
/// and nothing in the window could reach it until the window was opened again. The other form of the same agent is the same session and keeps the hold.
#[gpui_kit::test]
fn a_session_gone_back_to_is_an_earlier_one_again_when_its_thread_goes_on_with_another_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, Vec::new());
    let past = session_of(Product::Claude);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.resume_session(&past, true, window, cx);
                let pane = ws.tabs[ws.active].focused;
                assert!(ws.sessions_at_work(cx).contains(&ID), "the session is at work in the pane that it was gone back to in");

                // The same agent in its other form is the same session: the hold goes with the pane.
                let there = ws.replace_pane(pane, "true\r".to_string(), None, None, window, cx).expect("the pane is replaced");
                assert_eq!(ws.files.card.resumed, vec![(ID.to_string(), there)], "the hold follows the pane that took the place of the old one");

                // Another agent in the same pane is another session: the one gone back to is left behind, and the panel may list it.
                let on = ws.replace_chat_in_pane(there, "true", None, "Codex".to_string(), &[], String::new(), None, None, window, cx).expect("the Thread goes on");
                assert_ne!(on, there, "the Thread is in a pane of its own now");
                assert!(ws.files.card.resumed.is_empty(), "no pane is in the session any more: {:?}", ws.files.card.resumed);
                assert!(ws.sessions_at_work(cx).is_empty(), "the session is not at work in the pane of another agent");
            })
        })
        .expect("the window is open");
}
