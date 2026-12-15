//! A Task whose agent works in a window of its own is not taken away from under it. The panes of that agent are no panes of the window that asks, so taking the Task away would neither stop
//! the agent nor close its pane, and it would go on writing into a folder that is gone. The question says what is in the way, and nothing goes on until the agent is stopped there.

use super::*;
use crate::workspace::agent_window::Carried;
use crate::workspace::agent_window_tests::{a_first_window, open_for, pane_info};
use gpui_kit::TestAppContext;

const SAID: &str = "An agent is working in it in a window of its own. Stop it there first.";

/// A pane that holds the Thread of an agent at work in `/tmp`, to be carried into a window of its own.
fn a_working_pane_to_carry(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Carried {
    let events = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
        crate::chat::Event::Started,
    ];
    cx.update(|cx| {
        let (session, palette) = (workspace.read(cx).session.clone(), workspace.read(cx).theme.term);
        let info = pane_info(id);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, palette, cx));
        session.unregister(id);
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        Carried::of(id, terminal)
    })
}

/// The question for a Task in `/tmp` that is clean and merged, so that the only thing in its way is the agent.
fn ask_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    workspace.update(cx, |ws, cx| {
        let here = worktree::Here { root: PathBuf::from("/tmp"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
        let state = worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), merged: true, ..Default::default() };
        let ask = ArchiveTask { here, standing: Some(Ok((state, None))), working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
        ws.task = Some(Dialog::Archive(Box::new(ask)));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_question_says_to_stop_the_agent_in_its_own_window_first_and_does_not_go_on(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    ask_in(cx, &first);
    let before = cx.update(|cx| first.read(cx).task_report(cx));
    assert!(!before.contains(SAID), "no agent works anywhere yet: {before}");

    let carried = a_working_pane_to_carry(cx, &first, 7);
    let (_agent_handle, _agent) = open_for(cx, handle, &first, carried);
    ask_in(cx, &first);
    let after = cx.update(|cx| first.read(cx).task_report(cx));
    assert!(after.contains(SAID), "the agent that works in its own window is what is in the way: {after}");

    // The button and the key do nothing: the question stays as it was, and no removal has begun.
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.archive_task_now(false, window, cx);
                ws.archive_task_now(true, window, cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    let held = first.read_with(cx, |ws, _| matches!(&ws.task, Some(Dialog::Archive(ask)) if !ask.working && ask.work.is_none()));
    assert!(held, "the removal did not begin while the agent works in its own window");
}
