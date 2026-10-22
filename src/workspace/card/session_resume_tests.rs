//! Going back to a session of dsh, from the row of the panel (`resume_session`) and from the one search (`resume_found`): dsh has a screen only
//! where its `tui` profile is made, and only on this computer as far as the window can tell, so a session that is on another Computer is gone
//! back to as a Thread, whatever this Mac has (`Product::resume_pane` is told whether the window is `local`). The other agents go back as they
//! did. The home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of the person who runs it.

use super::session_archive_tests::panel;
use super::*;
use crate::sessions::Product;
use crate::vendors::dsh::TestHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::sync::Arc;

const ID: &str = "d0000002-bbbb-4ccc-8ddd-000000000002";

/// A session of `product`, in a folder that is there (a window goes back to a session in the folder it was in).
fn session_of(product: Product) -> sessions::Past {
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
fn without_tools(command: &str) -> String {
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
                    without_tools(ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default())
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
