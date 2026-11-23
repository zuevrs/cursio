//! `Archive session` and `Unarchive session` of the palette, and the key of the first (b3700, Cursor's `archiveActiveAgent` and `unarchiveActiveAgent`): the session of the pane that has
//! the keyboard goes into the fold at the foot of the Sessions list as the row's own Archive does (the same mark, and the same line with its Undo), and comes out of it. The pane is not
//! closed, and `Archive task`, which removes a Worktree, is another thing and is not touched.

use super::session_archive_tests::{key, mark_of, panel, past, settle};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::{Entity, TestAppContext};

/// A pane whose agent said which session it is.
fn give_session(cx: &mut TestAppContext, view: &Entity<Workspace>, id: &str) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[ws.active].focused;
            let status = crate::wire::PaneStatus {
                state: crate::wire::AgentState::Working,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            };
            let pane = ws.panes.get_mut(&pane).expect("a pane of the window");
            pane.terminal.update(cx, |terminal, _| {
                terminal.status = Some(status);
                terminal.resumes(id.to_string());
            });
            cx.notify();
        })
    });
}

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

fn run(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.archive_open_session(command == Command::ArchiveSession, cx)));
    cx.run_until_parked();
}

/// What the window tells the person in a line at the foot (`WorkspaceEvent::Tell`), from now on.
fn told_from_now_on(cx: &mut TestAppContext, view: &Entity<Workspace>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

#[gpui_kit::test]
fn archive_is_offered_for_a_pane_that_has_a_session_and_unarchive_only_for_one_that_is_archived(cx: &mut TestAppContext) {
    let list = vec![past("open-arch-1", "Fix the loader", 30)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    assert!(!offered(cx, &view, Command::ArchiveSession) && !offered(cx, &view, Command::UnarchiveSession), "a pane with no session has none to put away");
    give_session(cx, &view, "open-arch-1");
    assert_eq!(cx.update(|cx| view.read(cx).focused_session_key(cx)), Some(key(&list[0])));
    assert!(offered(cx, &view, Command::ArchiveSession), "the pane has a session now");
    assert!(!offered(cx, &view, Command::UnarchiveSession), "and it is not archived");
    run(cx, &view, Command::ArchiveSession);
    assert!(!offered(cx, &view, Command::ArchiveSession), "an archived session is not offered to be archived again");
    assert!(offered(cx, &view, Command::UnarchiveSession), "and it can be taken out of the fold");
}

#[gpui_kit::test]
fn the_command_puts_the_session_of_the_pane_in_front_in_the_fold_as_the_row_does_and_unarchive_takes_it_out(cx: &mut TestAppContext) {
    let list = vec![past("open-arch-2", "Fix the loader", 30), past("open-arch-3", "Write the changelog", 90)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    let told = told_from_now_on(cx, &view);
    give_session(cx, &view, "open-arch-2");
    run(cx, &view, Command::ArchiveSession);
    let mark = mark_of(cx, &view, &list[0]);
    assert!(mark.as_ref().is_some_and(|mark| mark.hidden && mark.hidden_at > 0), "the session of the pane is archived: {mark:?}");
    assert_eq!(mark_of(cx, &view, &list[1]), None, "and no other session is touched");
    assert_eq!(told.borrow().len(), 1, "one line says it, the row's own: {:?}", told.borrow());
    assert!(cx.update(|cx| view.read(cx).notices.shown().is_some()), "and it has the Undo of the row's line");
    run(cx, &view, Command::UnarchiveSession);
    let mark = mark_of(cx, &view, &list[0]);
    assert!(mark.as_ref().is_none_or(|mark| !mark.hidden), "the session is out of the fold: {mark:?}");
    assert_eq!(told.borrow().len(), 1, "taking it out says nothing more: the row coming back is the answer");
}

#[gpui_kit::test]
fn a_pane_with_no_session_says_so_and_changes_nothing(cx: &mut TestAppContext) {
    let list = vec![past("open-arch-4", "Fix the loader", 30)];
    let (_guard, _handle, view) = panel(cx, 244.0, list.clone());
    let told = told_from_now_on(cx, &view);
    run(cx, &view, Command::ArchiveSession);
    run(cx, &view, Command::UnarchiveSession);
    let said = told.borrow().clone();
    assert!(said.len() == 2 && said.iter().all(|words| !words.is_empty()) && said[0] != said[1], "each command says that the pane has no session, in its own words: {said:?}");
    assert_eq!(mark_of(cx, &view, &list[0]), None);
}
