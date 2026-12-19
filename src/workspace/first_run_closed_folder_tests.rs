//! The first run's Thread in a folder that the system keeps closed, or that has not answered (`Workspace::start_first_thread`): the card looked at the folder while the person could still choose
//! another, and the system may have closed it since, or a prompt may be waiting for the person. Nothing opens, the first tab stays, and one line says what is wrong with the folder. The same
//! folder, once it may be read or has answered, opens ONE Thread, with the agent that was chosen, in that folder: a press that was refused leaves nothing behind that opens another later. The
//! folder is called as a person on a Mac calls theirs (a Russian name, and blanks). A window of GPUI's test platform holds a workspace whose panes are stand-ins (nothing is spawned).

#![cfg(unix)]

use super::profile_tab::NoProgramsOnPath;
use super::project_follow::FolderTrouble;
use super::start_in_folder_tests::{Cwd, scene, tabs};
use super::*;
use crate::testkit::stuck_disk::{hold_out, until_back};
use crate::welcome::Agent;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::os::unix::fs::PermissionsExt as _;

/// What the shell found when Claude Code and Codex are both here (their own programs, and `npx` for the adapters that their Threads run through).
const BOTH: &[&str] = &["claude", "codex", "npx"];

/// The folder that the person works in: a Russian name and blanks, in a folder of the test's own that holds nothing else.
fn work_in(name: &str) -> (PathBuf, PathBuf) {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-first-thread-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let work = base.join("Мои проекты").join("Тёмный й проект");
    std::fs::create_dir_all(&work).expect("a folder");
    (base, work)
}

fn first_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, agent: Agent, folder: &Path) {
    let folder = folder.to_path_buf();
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_first_thread(agent, Some(folder), window, cx))).expect("the window is open");
}

/// What the window tells of a folder that is in trouble now: its name and the words that the check of a folder gives of it (the line is what the check says, whatever the words are).
fn said_of(folder: &Path) -> String {
    let words = Workspace::folder_trouble_of(folder).expect("the folder is in trouble");
    format!("{} {words}.", crate::projects::shown(folder, crate::procinfo::home().as_deref()))
}

/// The agent and the folder of the Thread in front, when the tab in front is a Thread.
fn front(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Option<(String, String)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let log = ws.panes.get(&ws.tabs[ws.active].focused)?.terminal.read(cx).chat()?;
        Some((log.who.clone(), log.cwd.clone()))
    })
}

#[gpui_kit::test]
fn a_folder_that_the_system_keeps_closed_opens_no_thread_and_says_so_and_the_same_folder_opens_one_when_it_may_be_read(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (base, work) = work_in("closed");
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&work).is_ok() {
        // Whoever may read everything is no test of a refusal.
        let _ = std::fs::remove_dir_all(&base);
        return;
    }
    let ((_guard, handle, workspace), told) = scene(cx, &base, Some("zsh"), Cwd::Home, 0);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.found = BOTH.iter().map(|program| program.to_string()).collect()));
    // The press is refused, as often as it is made: one line each time, no Thread, and the Terminal that stood under the card is still there.
    let words = said_of(&work);
    for press in 1..=2 {
        first_thread(cx, handle, &workspace, Agent::Codex, &work);
        assert_eq!(tabs(&workspace, cx), 1, "press {press}: nothing opened, so nothing goes");
        assert!(front(&workspace, cx).is_none(), "press {press}: no Thread");
        let said = told.borrow().clone();
        assert_eq!(said.len(), press, "{said:?}");
        assert_eq!(said[press - 1], words, "{said:?}");
    }
    cx.run_until_parked();
    assert_eq!((tabs(&workspace, cx), front(&workspace, cx).is_none()), (1, true), "nothing opens of itself later");
    // The person lets the folder be read: the same press opens the Thread of the agent that was chosen, in that folder, and it is the only tab.
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o755)).unwrap();
    first_thread(cx, handle, &workspace, Agent::Codex, &work);
    cx.run_until_parked();
    assert_eq!(tabs(&workspace, cx), 1, "one Thread, which took the place of the Terminal that nobody used");
    let (who, cwd) = front(&workspace, cx).expect("the tab in front is a Thread");
    assert_eq!(crate::vendors::by_name(&who), Some(Agent::Codex.id()), "{who:?}");
    assert_eq!(cwd, work.to_string_lossy(), "in the folder that was chosen");
    assert_eq!(told.borrow().len(), 2, "and nothing more was said");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn a_folder_that_has_not_answered_opens_no_thread_and_is_said_not_to_answer_and_the_same_folder_opens_one_when_it_has(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (base, work) = work_in("silent");
    let ((_guard, handle, workspace), told) = scene(cx, &base, Some("zsh"), Cwd::Home, 0);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.found = BOTH.iter().map(|program| program.to_string()).collect()));
    // A prompt of the system waits for the person: what is asked of the folder does not come back.
    let release = hold_out(&work);
    let words = said_of(&work);
    for press in 1..=2 {
        first_thread(cx, handle, &workspace, Agent::Codex, &work);
        assert_eq!(tabs(&workspace, cx), 1, "press {press}: nothing opened");
        assert!(front(&workspace, cx).is_none(), "press {press}: no Thread");
    }
    let said = told.borrow().clone();
    assert_eq!(said, [words.clone(), words], "one line for each press");
    // The person answers the prompt, and the folder answers: one Thread, once, in the folder that was chosen.
    release.send(()).unwrap();
    until_back(&work);
    first_thread(cx, handle, &workspace, Agent::Codex, &work);
    cx.run_until_parked();
    assert_eq!(tabs(&workspace, cx), 1);
    let (who, cwd) = front(&workspace, cx).expect("the tab in front is a Thread");
    assert_eq!(crate::vendors::by_name(&who), Some(Agent::Codex.id()), "{who:?}");
    assert_eq!(cwd, work.to_string_lossy());
    assert_eq!(told.borrow().len(), 2, "and nothing more was said");
    let _ = std::fs::remove_dir_all(&base);
}

/// What the first run's page and this window must tell apart: a folder that is gone, is no folder, or cannot be read for a reason that no allowing changes goes off the page; one that the system keeps
/// closed, or that has not answered, is the person's own folder that may yet be let in, and it stays.
#[test]
fn only_a_folder_that_the_system_keeps_closed_or_that_has_not_answered_is_one_that_may_be_let_in() {
    let (base, work) = work_in("kinds");
    let ask = |path: &Path| Workspace::folder_trouble_kind_of(path);
    assert_eq!(ask(&work), None, "a folder that can be read is no trouble");
    assert_eq!(ask(&work.join("Нет такой папки")), Some(FolderTrouble::Gone));
    let note = work.join("Заметка.txt");
    std::fs::write(&note, "x").unwrap();
    assert_eq!(ask(&note), Some(FolderTrouble::NotAFolder));
    assert_eq!(ask(&note.join("внутри")), Some(FolderTrouble::Unreadable), "a path that runs through a file is not one that a person's allowing brings back");
    let shut = work.join("Закрытая папка");
    std::fs::create_dir(&shut).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&shut).is_err() {
        assert_eq!(ask(&shut), Some(FolderTrouble::Closed), "a folder that is there and is not let be read");
    }
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(ask(&shut), None, "and it is no trouble once it may be read");
    let release = hold_out(&work);
    assert_eq!(ask(&work), Some(FolderTrouble::Silent), "a question that does not come back is a folder that has not answered");
    release.send(()).unwrap();
    until_back(&work);
    assert_eq!(ask(&work), None, "and the folder that has answered is none");
    let all = [FolderTrouble::Gone, FolderTrouble::NotAFolder, FolderTrouble::Unreadable, FolderTrouble::Closed, FolderTrouble::Silent];
    assert_eq!(all.map(FolderTrouble::may_pass), [false, false, false, true, true], "only the last two stay where the person put them");
    let _ = std::fs::remove_dir_all(&base);
}
