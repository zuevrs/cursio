//! The folders that a Project keeps beside its own are given to the Thread that a person starts in it, as ids on its line (`project_roots.rs`), and to no other start; a Thread that goes on in its pane keeps them only
//! in its Project and only while the Project keeps them; and its head names what its engine said the agent has. The windows are GPUI's test platform whose session is closed: nothing is spawned.

use super::thread_export_tests::{a_terminal_and_a_thread, hears, show};
use super::*;
use crate::chat::Event;
use crate::testkit::project_folders::Scene;
use crate::project_folders::reach::{By, Entry, State, Told, Why};
use crate::project_folders::{Store, start};
use crate::vendors::session_actions::{Route, Said};
use gpui_kit::TestAppContext;

/// The line that starts a Thread of `agent` as the catalogue writes it.
fn start_line(agent: &str) -> String {
    let command = crate::agents::chat_command_of(agent).unwrap_or_else(|| panic!("{agent} has a chat"));
    format!("\"$CURSIO_BIN\" acp --name \"{agent}\" -- {command}")
}

/// A Project with two folders kept beside it, in the data folder of the test, and the ids of the two.
fn a_project_with_two_folders(tag: &str) -> (Scene, Vec<String>) {
    let scene = Scene::new(tag);
    std::fs::create_dir_all(scene.project.join("src")).unwrap();
    let (web, api) = (scene.folder("shop/web"), scene.folder("shop/api"));
    let store = Store::here();
    let ids = [web, api].iter().map(|place| store.add("", &scene.project, place, None).unwrap_or_else(|fault| panic!("{place:?}: {fault:?}")).id).collect();
    (scene, ids)
}

/// What a window begins a Thread with in `cwd`, the start being asked for by a person or not.
fn begun(cx: &mut TestAppContext, workspace: &Entity<Workspace>, asked: bool, line: &str, cwd: &Path) -> String {
    let (line, cwd) = (line.to_string(), cwd.to_path_buf());
    workspace.update(cx, |ws, _| if asked { ws.beginning_a_thread(|ws| ws.line_for_new_pane(line, Some(&cwd))) } else { ws.line_for_new_pane(line, Some(&cwd)) })
}

fn ids_of_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).project_folders.clone())
}

#[gpui_kit::test]
fn a_thread_that_a_person_starts_in_a_project_is_given_the_ids_of_its_folders_and_no_other_start_is(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _terminal, _thread) = a_terminal_and_a_thread(cx);
    let (scene, ids) = a_project_with_two_folders("roots-start");
    let line = start_line("Claude Code");
    assert!(start::ids_in_line(&begun(cx, &workspace, false, &line, &scene.project)).is_empty(), "a start that nobody asked for in the window (an Automation, a link) is given none");
    assert_eq!(start::ids_in_line(&begun(cx, &workspace, true, &line, &scene.project)), ids, "in the order that the folders were added");
    assert_eq!(start::ids_in_line(&begun(cx, &workspace, true, &line, &scene.project.join("src"))), ids, "a folder inside the Project is in the Project");
    assert!(start::ids_in_line(&begun(cx, &workspace, false, &line, &scene.project)).is_empty(), "the mark is used up by the start that took it");
    // A start that begins no pane with a line leaves no mark behind for the next one.
    workspace.update(cx, |ws, _| ws.beginning_a_thread(|_| ()));
    assert!(start::ids_in_line(&begun(cx, &workspace, false, &line, &scene.project)).is_empty());
    // A line that is no Thread is not given a word that only Cursio's own Threads read.
    assert_eq!(begun(cx, &workspace, true, "ls -la", &scene.project), "ls -la");
    // Where no Project is, and in the window of another Computer, there is nothing to give.
    assert!(start::ids_in_line(&begun(cx, &workspace, true, &line, &std::env::temp_dir())).is_empty());
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    assert!(start::ids_in_line(&begun(cx, &workspace, true, &line, &scene.project)).is_empty(), "the folders are of this Mac and are never given to a Thread that runs on another Computer");
    for id in &ids {
        Store::here().remove(id).unwrap();
    }
}

#[gpui_kit::test]
fn a_line_that_names_ids_already_is_not_given_more_and_a_project_that_keeps_none_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _terminal, _thread) = a_terminal_and_a_thread(cx);
    let (scene, ids) = a_project_with_two_folders("roots-named");
    let named = start::with_ids(&start_line("Claude Code"), &ids[..1]);
    assert_eq!(start::ids_in_line(&begun(cx, &workspace, true, &named, &scene.project)), ids[..1], "a Thread that was asked for one folder is not widened by what the Project keeps now");
    let bare = Scene::new("roots-none");
    let line = start_line("Claude Code");
    assert!(!begun(cx, &workspace, true, &line, &bare.project).contains(start::WORD), "a Project with no folder starts a Thread as it always did");
    for id in &ids {
        Store::here().remove(id).unwrap();
    }
}

#[gpui_kit::test]
fn a_tab_that_a_person_opens_keeps_the_ids_in_its_pane_and_a_thread_that_goes_on_keeps_them_only_in_its_project(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, _thread) = a_terminal_and_a_thread(cx);
    let (scene, ids) = a_project_with_two_folders("roots-pane");
    let line = start_line("Claude Code");
    let open = |cx: &mut TestAppContext, asked: bool| -> PaneId {
        let (line, cwd) = (line.clone(), scene.project.clone());
        handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    if asked {
                        ws.beginning_a_thread(|ws| ws.open_tab(Some(cwd), Some(line), window, cx));
                    } else {
                        ws.open_tab(Some(cwd), Some(line), window, cx);
                    }
                    ws.tabs[ws.active].focused
                })
            })
            .expect("the window is open")
    };
    let asked = open(cx, true);
    let unasked = open(cx, false);
    assert_eq!(ids_of_pane(cx, &workspace, asked), ids, "the pane that was begun for a person has the ids its line names");
    assert!(ids_of_pane(cx, &workspace, unasked).is_empty());
    let goes_on = |cx: &mut TestAppContext, pane: PaneId, command: &str, cwd: &Path| -> Vec<String> {
        let kept = cx.update(|cx| workspace.read(cx).keep_project_folders(pane, command, Some(cwd), cx));
        start::ids_in_line(&kept)
    };
    let codex = start_line("Codex");
    assert_eq!(goes_on(cx, asked, &codex, &scene.project), ids, "another agent in the same pane and the same Project: the Thread is neither widened nor narrowed");
    assert!(goes_on(cx, unasked, &start::with_ids(&codex, &ids), &scene.project).is_empty(), "a Thread that had none is given none, whatever the line it is begun again with names");
    assert!(goes_on(cx, asked, &codex, &std::env::temp_dir()).is_empty(), "the Thread goes on in another folder: that is not the Project that the folders belong to");
    let worktree = scene.top.join("shop").join("app-worktrees").join("task");
    assert!(goes_on(cx, asked, &codex, &worktree).is_empty(), "nor in the Worktree of a Task");
    Store::here().remove(&ids[1]).unwrap();
    assert_eq!(goes_on(cx, asked, &codex, &scene.project), ids[..1], "a folder that the Project let go of is not carried to the next agent");
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    assert!(goes_on(cx, asked, &codex, &scene.project).is_empty(), "and none is carried to another Computer");
    Store::here().remove(&ids[0]).unwrap();
}

#[gpui_kit::test]
fn the_head_names_the_folders_that_the_engine_said_the_agent_has_and_not_the_ones_that_were_only_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let told = Told {
        by: By::Request,
        entries: vec![
            Entry { id: "fld-web".into(), place: "/w/web".into(), state: State::Given, why: None },
            Entry { id: "fld-api".into(), place: "/w/api".into(), state: State::Held, why: Some(Why::Missing) },
        ],
    };
    let mut said = Said::starting(1, "claude", Route::Acp);
    said.folders_told = Some(told);
    hears(cx, &workspace, thread, vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w/app".into(), ready: true, session: Some("s-roots".into()) }, Event::Declared { said }]);
    let (also, words) = cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&thread].terminal.read(cx);
        (terminal.also_in(), terminal.project_folder_words())
    });
    assert_eq!(also, [PathBuf::from("/w/web")], "what the agent has, and not what it was held back from");
    assert!(words.iter().any(|sentence| sentence.contains("web")), "{words:?}");
    assert!(words.iter().any(|sentence| sentence.contains("api") && sentence.contains("not found")), "the folder that was held back is said with its reason: {words:?}");
}

#[gpui_kit::test]
fn a_thread_that_asked_for_folders_and_has_not_been_told_says_they_are_not_confirmed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    assert!(cx.update(|cx| workspace.read(cx).panes[&thread].terminal.read(cx).project_folder_words()).is_empty(), "a Thread that asked for none says nothing of them");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.panes[&thread].terminal.update(cx, |terminal, _| terminal.project_folders = vec!["fld-web".to_string()])));
    let words = cx.update(|cx| workspace.read(cx).panes[&thread].terminal.read(cx).project_folder_words());
    assert_eq!(words, [crate::project_folders::words::not_told_yet()], "asked for is not given: nothing is claimed until the engine says so");
    assert!(cx.update(|cx| workspace.read(cx).panes[&thread].terminal.read(cx).also_in()).is_empty());
}
