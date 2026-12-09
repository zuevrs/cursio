//! A Thread that nobody spoke in has no session to go back to (`fix_thread_start_burst`, his A906a: five new Threads of one agent ended as the card `This Thread did not
//! open: Resource not found`). Most agents write a session's file with the first message, so the id that an idle Thread says it is in is one that the agent has not filed,
//! and a tab that is closed and brought back (`reopen_closed_tab`) went back to it with `--resume`, which the agent answers with `Resource not found` (a restart already
//! begins such a Thread anew: `carry_on::WhatToDo::Blank`). The tab that comes back is a new Thread of the same agent, and one that was spoken to still goes back to its
//! session. The panes are stand-ins: nothing is started, and the agent is a program that is not run.

use super::first_thread_tests::{Scene, first_terminal, opened};
use super::*;
use crate::chat::Event as Said;
use crate::config::{AgentConfig, ClosedTab, NewTabOpens};
use crate::palette::Command;
use gpui_kit::TestAppContext;

const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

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
    scene
}

/// Closes the first tab (a second one is opened first, so that the window keeps a tab) and brings it back: what the closed tab kept, the line that starts the pane that came
/// back, and the session that pane was told.
fn closed_and_reopened(scene: &Scene, cx: &mut TestAppContext) -> (ClosedTab, String, Option<String>) {
    let kept = cx
        .update_window(scene.1, |_, window, cx| {
            scene.2.update(cx, |ws, cx| {
                // Mended to the NEW fact (`closed_tab_keep_secs`): a closed tab whose programs the server keeps comes back with the same programs and starts nothing (`closed_tab_kept_tests`);
                // these pins are of the tab that has no program alive to take back, which is what the key at 0 makes.
                ws.config.closed_tab_keep_secs = 0;
                ws.open_tab(None, None, window, cx);
                ws.request_close_tab(0, window, cx);
                let kept = ws.closed.first().expect("the tab was kept").clone();
                ws.reopen_closed_tab(0, window, cx);
                kept
            })
        })
        .expect("the window");
    cx.run_until_parked();
    let (line, told) = cx.update(|cx| {
        let ws = scene.2.read(cx);
        // Mended to the new fact (`ClosedTab::at`): the tab comes back where it stood, the first of the two, and not at the end of the row.
        let tab = ws.tabs.first().expect("the tab is back");
        let terminal = ws.panes[&tab.focused].terminal.read(cx);
        (terminal.initial_command().map(str::to_string).unwrap_or_default(), terminal.session().map(str::to_string))
    });
    (kept, line, told)
}

#[gpui_kit::test]
fn a_thread_nobody_spoke_in_comes_back_as_a_new_thread_and_is_never_sent_to_a_session_that_was_not_filed(cx: &mut TestAppContext) {
    let scene = thread(cx, "sess-never-filed", false);
    let (kept, line, told) = closed_and_reopened(&scene, cx);
    assert!(kept.silent, "the closed tab keeps that nobody spoke in the Thread: {kept:?}");
    assert!(line.contains(" acp ") && line.contains("Claude Code"), "the tab that comes back is a Thread of the same agent: {line}");
    for flag in ["--resume", "--fork"] {
        assert!(!line.contains(flag), "it asks the agent for no session it never filed ({flag}): {line}");
    }
    assert!(!line.contains("sess-never-filed"), "the id of the session that was never filed is nowhere on the line: {line}");
    assert_eq!(told, None, "and the pane is told no session: it has none to go back to");
}

#[gpui_kit::test]
fn a_thread_that_was_spoken_in_still_comes_back_to_its_session(cx: &mut TestAppContext) {
    let scene = thread(cx, "sess-spoken", true);
    let (kept, line, told) = closed_and_reopened(&scene, cx);
    assert!(!kept.silent, "a Thread with a message in it is not kept as silent: {kept:?}");
    assert!(line.contains("--resume sess-spoken"), "it goes back to its session, as before: {line}");
    assert_eq!(told.as_deref(), Some("sess-spoken"), "and the pane knows the session it was started in");
}

#[gpui_kit::test]
fn five_new_threads_of_one_agent_in_one_folder_each_begin_a_session_of_their_own(cx: &mut TestAppContext) {
    // His look: five new Threads of one agent, one after the other, all five open and none says `Resource not found`. The first one is up with a session that it has not
    // filed (nothing is said in it), and each new tab is made while the one before it has just said its own: no new tab is handed an id.
    let (_guard, handle, ws) = thread(cx, "sess-first", false);
    let mut lines = Vec::new();
    for n in 0..5 {
        handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewTab, window, cx))).expect("the window is open");
        cx.run_until_parked();
        let terminal = cx.update(|cx| {
            let ws = ws.read(cx);
            ws.panes[&ws.front_pane_for_test().expect("a pane in front")].terminal.clone()
        });
        lines.push(cx.update(|cx| terminal.read(cx).initial_command().map(str::to_string).unwrap_or_default()));
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&hello(&format!("sess-new-{n}")), cx)));
    }
    for (n, line) in lines.iter().enumerate() {
        assert!(line.contains(" acp "), "new tab {n} is a Thread: {line}");
        for flag in ["--resume", "--fork", "--warm-take", "--prompt-file"] {
            assert!(!line.contains(flag), "new tab {n} is handed no session and no holder it did not ask for ({flag}): {line}");
        }
        assert!(!line.contains("sess-"), "new tab {n} says no id of an earlier Thread: {line}");
    }
    assert!(lines.windows(2).all(|pair| pair[0] == pair[1]), "all five are the same fresh start: {lines:?}");
}

#[test]
fn a_closed_thread_that_nobody_spoke_in_is_listed_as_a_new_thread_and_the_others_as_they_were() {
    let silent = ClosedTab { title: "Claude Code".into(), agent: Some("claude".into()), session: Some("5f2c".into()), chat: true, silent: true, ..ClosedTab::default() };
    assert_eq!(crate::tabs::closed_line(&silent, None).1, "a new Thread");
    let spoken = ClosedTab { silent: false, ..silent.clone() };
    assert_eq!(crate::tabs::closed_line(&spoken, None).1, "goes back to its session");
    let screen = ClosedTab { chat: false, silent: false, ..silent };
    assert_eq!(crate::tabs::closed_line(&screen, None).1, "goes back to its session", "the agent's own screen goes back to its session as before");
}

#[test]
fn a_record_of_a_closed_tab_that_a_build_before_wrote_is_read_as_spoken_and_is_written_as_it_was() {
    let old = r#"{"title":"build","chat":true,"agent":"claude","session":"5f2c"}"#;
    let tab: ClosedTab = serde_json::from_str(old).expect("an old record is read");
    assert!(!tab.silent, "no word is the same as a Thread that was spoken to, which goes back to its session as it always did");
    assert!(!serde_json::to_string(&tab).expect("written").contains("silent"), "and it is written as it was: no empty key");
    let quiet = ClosedTab { silent: true, ..tab };
    let written = serde_json::to_string(&quiet).expect("written");
    assert!(written.contains("\"silent\":true"), "{written}");
    assert_eq!(serde_json::from_str::<ClosedTab>(&written).expect("read again"), quiet);
}
