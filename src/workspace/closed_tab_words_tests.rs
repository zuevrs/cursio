//! The words typed into a Thread and not sent are in its field when the tab that was closed is brought back (`reopen_closed_tab`, b5957): the Thread that was spoken in goes back to its
//! session, and one that nobody spoke in comes back as a new Thread (`closed_tab_silent_tests`), and neither lets go of what the person had written. The panes are stand-ins: nothing is
//! started, and the draft folder is the test's own.

use super::first_thread_tests::{Scene, first_terminal, opened};
use super::*;
use crate::chat::Event as Said;
use crate::config::{AgentConfig, NewTabOpens};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";
const WORDS: &str = "half of a message that was not sent";

fn hello(session: &str) -> Vec<Said> {
    vec![Said::Reset, Said::Hello { who: "Claude Code".to_string(), cwd: String::new(), ready: true, session: Some(session.to_string()) }]
}

/// A window whose first tab is a Thread with Claude Code that has come up in `session`, and has a message of the person's in it when `spoken_in`.
fn thread(cx: &mut TestAppContext, session: &str, spoken_in: bool) -> Scene {
    let scene = opened(cx, Some(NewTabOpens::Thread), &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE)]);
    cx.update(|cx| {
        scene.2.update(cx, |ws, _| {
            ws.config.agents.push(AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        });
    });
    let terminal = first_terminal(&scene.2, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&hello(session), cx);
            if spoken_in {
                terminal.hears(&[Said::User { text: "hello".to_string(), queued: false, files: Vec::new() }], cx);
            }
        });
    });
    cx.run_until_parked();
    scene
}

/// The words that the Thread in the first tab has in its field.
fn field_of_first(scene: &Scene, cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let chat = ws.panes[&ws.tabs[0].focused].chat.clone().expect("the first tab shows a Thread");
        chat.read(cx).draft(cx)
    })
}

/// The person types `words` into the Thread of the first tab, and closes the tab and brings it back (a second tab is opened first, so that the window keeps one). The pane that
/// came back says hello, in `session` where the tab was spoken in and in a new one where it comes back as a new Thread. What its field says after that.
fn typed_closed_and_reopened(scene: &Scene, cx: &mut TestAppContext, words: &str, came_back_in: &str) -> String {
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            let chat = ws.panes[&ws.tabs[0].focused].chat.clone().expect("the first tab shows a Thread");
            chat.update(cx, |view, cx| view.type_text(words, window, cx));
        });
    })
    .expect("the window");
    cx.run_until_parked();
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            // The tab that has no program alive to take back (`closed_tab_keep_secs`), as in `closed_tab_silent_tests`.
            ws.config.closed_tab_keep_secs = 0;
            ws.open_tab(None, None, window, cx);
            ws.request_close_tab(0, window, cx);
            ws.reopen_closed_tab(0, window, cx);
        })
    })
    .expect("the window");
    cx.run_until_parked();
    let terminal = first_terminal(&scene.2, cx);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&hello(came_back_in), cx)));
    cx.run_until_parked();
    cx.update_window(scene.1, |_, window, cx| window.render_frame(cx)).expect("the window");
    field_of_first(scene, cx)
}

#[gpui_kit::test]
fn the_words_typed_into_a_thread_that_was_spoken_in_are_in_its_field_when_its_tab_is_brought_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("closed-tab-words-spoken");
    let scene = thread(cx, "sess-words-spoken", true);
    let field = typed_closed_and_reopened(&scene, cx, WORDS, "sess-words-spoken");
    assert_eq!(field, WORDS, "the Thread went back to its session and the words that were not sent are in its field");
}

#[gpui_kit::test]
fn the_words_typed_into_a_thread_nobody_spoke_in_are_in_its_field_when_its_tab_is_brought_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("closed-tab-words-silent");
    let scene = thread(cx, "sess-words-silent", false);
    let field = typed_closed_and_reopened(&scene, cx, WORDS, "sess-words-fresh");
    assert_eq!(field, WORDS, "the Thread came back as a new one and the words that were not sent are in its field");
}

/// A window whose first tab is a Thread with Claude Code that has come up and has told no session yet.
fn thread_with_no_session(cx: &mut TestAppContext) -> Scene {
    let scene = opened(cx, Some(NewTabOpens::Thread), &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE)]);
    let terminal = first_terminal(&scene.2, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Said::Reset, Said::Hello { who: "Claude Code".to_string(), cwd: String::new(), ready: true, session: None }], cx);
        });
    });
    cx.run_until_parked();
    scene
}

#[gpui_kit::test]
fn the_words_typed_into_a_thread_with_no_session_are_in_its_field_when_its_tab_is_brought_back_with_its_program(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("closed-tab-words-no-session");
    let scene = thread_with_no_session(cx);
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            let chat = ws.panes[&ws.tabs[0].focused].chat.clone().expect("the first tab shows a Thread");
            chat.update(cx, |view, cx| view.type_text(WORDS, window, cx));
        });
    })
    .expect("the window");
    cx.run_until_parked();
    // The tab is closed with its program kept alive, as a tab is by default, and brought back: the same pane, which the number of is let go of by the close.
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            ws.open_tab(None, None, window, cx);
            ws.request_close_tab(0, window, cx);
        })
    })
    .expect("the window");
    cx.run_until_parked();
    assert!(cx.update(|cx| scene.2.read(cx).closed[0].kept.as_ref().is_some_and(|kept| !kept.words.is_empty())), "the record of the closed tab carries the words");
    cx.update_window(scene.1, |_, window, cx| scene.2.update(cx, |ws, cx| ws.reopen_closed_tab(0, window, cx))).expect("the window");
    cx.run_until_parked();
    let terminal = first_terminal(&scene.2, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Said::Reset, Said::Hello { who: "Claude Code".to_string(), cwd: String::new(), ready: true, session: None }], cx);
        })
    });
    cx.run_until_parked();
    cx.update_window(scene.1, |_, window, cx| window.render_frame(cx)).expect("the window");
    assert_eq!(field_of_first(&scene, cx), WORDS, "the Thread has no session to find them by, so they came back with the record of the tab");
}
