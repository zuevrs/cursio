//! A Thread of no project goes on in a project through the changes of mind that a person has on the way (`thread_attach.rs`): the page of projects is opened and left, opened again, a project is picked,
//! another is picked before the first program has come up, a program that does not open the session is tried and given up, and the one that does is the Thread. Window tests with the stand-in of
//! `thread_attach_kit_tests`, which answers with the history it has behind it (`StandIn::answers`), so that an answer says by itself whether the earlier talk went along. What is said at the end of each:
//! one Thread took the place of the old one, in the project that was picked last, with what was said before, once, and the first answer that comes after it is there once more where a window is begun
//! again over the same layout. And what a move does to what the Thread may do: no access that the person picked goes along with it, and the one that the agent last said is kept for the project.

use super::*;
use crate::chat::{Choose, Event, Setting};
use crate::testkit::steps::settle;

/// The Thread that is in front of the tab: the session it is in, as its agent said it.
fn session_of_thread(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.workspace.read_with(cx, |ws, cx| ws.thread_standing(scene.tab, cx)).and_then(|standing| standing.session).expect("the agent said its session")
}

/// The line of the menu is chosen: the page of projects opens, as it does where nothing is wrong with the Thread.
fn open_page(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.begin_continue_in_project(scene.tab, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The page is left with no pick.
fn close_page(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_palette(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn page_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    workspace.read_with(cx, |ws, _| ws.palette.is_some())
}

/// A row of the page is chosen, as a click or Return chooses it: the program that the pick begins, once the server has been asked for its pane (`pick` waits the same grace).
fn chosen(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> Option<(PaneId, Entity<Terminal>)> {
    let choice = crate::palette::Choice::ContinueIn { tab: scene.tab, root: root.to_path_buf() };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.run_choice(choice, false, false, window, cx))).expect("the window is open");
    cx.run_until_parked();
    if candidate_of(cx, &scene.workspace, scene.pane).is_some() {
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
    }
    candidate_of(cx, &scene.workspace, scene.pane)
}

fn shown_of(path: &Path) -> String {
    crate::projects::shown(path, crate::procinfo::home().as_deref())
}

/// The panes of the window whose program was asked to start in `folder`.
fn panes_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, folder: &Path) -> Vec<PaneId> {
    workspace.read_with(cx, |ws, cx| {
        let mut found: Vec<PaneId> = ws.panes.iter().filter(|(_, pane)| pane.terminal.read(cx).asked_in.as_deref() == Some(folder)).map(|(id, _)| *id).collect();
        found.sort_unstable();
        found
    })
}

/// The panes that a window has once the Thread `old` is the pane `new`: what it had, with the one in place of the other.
fn with_in_place_of(mut panes: Vec<PaneId>, old: PaneId, new: PaneId) -> Vec<PaneId> {
    panes.retain(|pane| *pane != old);
    panes.push(new);
    panes.sort_unstable();
    panes
}

fn terminal_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<Terminal> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone())
}

#[gpui_kit::test]
fn a_project_picked_while_another_opens_is_the_one_the_thread_goes_on_in_and_the_late_program_of_the_first_takes_no_part(cx: &mut TestAppContext) {
    let scene = scene(cx, "replay-switch", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    let before = panes_of(cx, &scene.workspace);
    asked_since_last();
    open_page(cx, &scene);
    let (first, first_terminal) = chosen(cx, &scene, &scene.project).expect("a program was begun for the first pick");
    look(cx, 2);
    // The page opens while a move is under way, and the project that is picked then is the one that counts: a person who picked the wrong one has no other way to say so.
    open_page(cx, &scene);
    assert!(page_is_open(cx, &scene.workspace), "the page of projects opens while the first program comes up");
    let (second, second_terminal) = chosen(cx, &scene, &scene.other).expect("a program was begun for the pick that came last");
    assert_ne!(first, second, "a program of its own");
    let asked = asked_since_last();
    assert_eq!(asked.started, vec![first, second], "one program for each pick: {asked:?}");
    assert!(asked.closed.contains(&first) && !asked.closed.contains(&second), "the first program is ended and the second is waited for: {asked:?}");
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((tr_f!("Opening this Thread in {project}\u{2026}", project = shown_of(&scene.other)), false)), "the pane says which project is opening now");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].note.as_ref().is_some_and(|note| note.plain && !note.error)), "words that only tell: no tick, which would say that it was done");

    // The first program was ended, and its word comes late, as one that was begun in the first project: it takes no part in the move that is under way.
    scene.stand_in.comes_up_in(cx, &first_terminal, first, &Way::Follows);
    look(cx, 3);
    let asked = asked_since_last();
    assert!(asked.replaced.is_empty(), "a program of a pick that was given up moves nothing: {asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "the old Thread is the Thread until the program of the last pick has proved itself");
    assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()));

    // The program of the pick that came last comes up: the one Thread that takes the place of the old one is in that project.
    scene.stand_in.comes_up_in(cx, &second_terminal, second, &Way::Follows).expect("up in the second project");
    look(cx, 3);
    let asked = asked_since_last();
    assert_eq!(asked.replaced, vec![(scene.pane, Some(second))], "one Thread took the place of the old one: {asked:?}");
    assert!(!asked.closed.contains(&second), "and its program was not ended: {asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), second);
    assert_eq!(folder_of(cx, &scene.workspace, second), Some(scene.other.clone()), "in the project that was picked last");
    assert_eq!(words_of(cx, &scene.workspace, second), spoke, "with what was said before, once");
    assert_eq!(panes_of(cx, &scene.workspace), with_in_place_of(before, scene.pane, second), "and no pane of the first pick is left over");
    assert!(StandIn::marked_in(&scene.project).is_empty() && StandIn::marked_in(&scene.other).is_empty(), "nothing was sent by itself to either project");

    // The Thread is in a project now: a pick of the first one is told so and begins nothing.
    assert!(chosen(cx, &scene, &scene.project).is_none(), "no program is begun for a Thread that is in a project");
    assert_eq!(asked_since_last(), Asked::default());
    assert_eq!(note_of(cx, &scene.workspace, second), Some((Refusal::HasProject.words("Codex", &shown_of(&scene.project)), true)));
    assert_eq!(folder_of(cx, &scene.workspace, second), Some(scene.other.clone()), "the Thread stays in the project that it is in");
}

#[gpui_kit::test]
fn a_page_that_is_left_a_pick_that_is_given_up_and_a_try_that_fails_leave_one_thread_in_the_project_that_was_picked_last_and_the_first_answer_is_there_once_when_the_window_is_begun_again(cx: &mut TestAppContext) {
    let scene = scene(cx, "replay-chain", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    assert_eq!(spoke.len(), 4, "two messages and two answers: {spoke:?}");
    let session = session_of_thread(cx, &scene);
    let before = panes_of(cx, &scene.workspace);
    let shown = shown_of(&scene.other);

    // The page is opened and left: nothing was begun, and nothing of the Thread changed.
    asked_since_last();
    open_page(cx, &scene);
    assert!(page_is_open(cx, &scene.workspace), "the page of projects is open");
    close_page(cx, &scene);
    assert!(!page_is_open(cx, &scene.workspace), "and it is left");
    assert_eq!(asked_since_last(), Asked::default(), "a page that is left begins nothing");
    assert!(candidate_of(cx, &scene.workspace, scene.pane).is_none());

    // It is opened again and a project is picked; before its program is up another is picked. The first program is ended.
    open_page(cx, &scene);
    let (first, first_terminal) = chosen(cx, &scene, &scene.project).expect("a program was begun for the first pick");
    open_page(cx, &scene);
    let (second, second_terminal) = chosen(cx, &scene, &scene.other).expect("a program was begun for the pick that came last");
    let asked = asked_since_last();
    assert_eq!(asked.started, vec![first, second], "{asked:?}");
    assert!(asked.closed.contains(&first), "the program of the pick that was given up is ended: {asked:?}");
    scene.stand_in.comes_up_in(cx, &first_terminal, first, &Way::Follows);

    // The program of the pick that came last cannot open the session: it begins another one. The Thread stays where it was, with what was said in it, and says why.
    scene.stand_in.comes_up_in(cx, &second_terminal, second, &Way::BeginsAnew).expect("it came up, in a session of its own");
    look(cx, 4);
    let asked = asked_since_last();
    assert_stays(cx, &scene, &spoke, &asked, Some(second));
    assert!(asked.replaced.is_empty() && !panes_of(cx, &scene.workspace).contains(&first), "nothing took the place of the Thread, and no program of a pick is a pane: {asked:?}");
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::OtherSession.words("Codex", &shown), true)), "the pane says why, in words");

    // The same pick is tried again, and this time the agent opens the session: the Thread goes on.
    open_page(cx, &scene);
    let (third, third_terminal) = chosen(cx, &scene, &scene.other).expect("a program was begun for the new try");
    assert!(![first, second].contains(&third), "a program of its own");
    let launch = scene.stand_in.launch_in(cx, &third_terminal, third);
    assert_eq!((launch.folder.clone(), launch.resumes.clone()), (Some(scene.other.clone()), Some(session.clone())), "it is begun in the project that was picked, for the session of the Thread: {}", launch.line);
    scene.stand_in.comes_up_in(cx, &third_terminal, third, &Way::Follows).expect("up in the project");
    look(cx, 3);
    let asked = asked_since_last();
    assert_eq!(asked.replaced, vec![(scene.pane, Some(third))], "one Thread took the place of the old one: {asked:?}");
    assert_eq!(panes_of(cx, &scene.workspace), with_in_place_of(before, scene.pane, third), "the window has one Thread where it had one, and no program of a failed try is left");
    assert_eq!(folder_of(cx, &scene.workspace, third), Some(scene.other.clone()), "it works in the project that was picked last, and in none else");
    let rows = words_of(cx, &scene.workspace, third);
    assert_eq!(rows, spoke, "with what was said before, answers included, once and in order");
    assert_eq!(rows.iter().filter(|row| row.as_str() == "agent: Decided: idea 3.").count(), 1, "the answer that came before the move is in the Thread once: {rows:?}");
    assert_eq!(rows_noted(cx, &scene.workspace, third).iter().filter(|note| note.contains("Now working in")).count(), 1, "and one row says where the Thread works now");
    assert!(StandIn::marked_in(&scene.project).is_empty() && StandIn::marked_in(&scene.other).is_empty() && StandIn::marked_in(&scene.folder).is_empty(), "nothing was sent by itself");

    // The first message after the move reaches the agent in the project with the whole talk behind it, and its answer says so.
    let reached = scene.stand_in.answers(cx, &scene.workspace, third, NEXT).expect("the stand-in is up");
    assert_eq!((reached.folder.clone(), reached.session.clone()), (scene.other.clone(), session.clone()), "in the project, in the session of the Thread");
    let answer = StandIn::echo(&reached);
    assert!(answer.contains("2 before") && answer.contains(IDEAS), "the answer carries the history that the agent had: {answer}");
    let mut told = spoke.clone();
    told.extend([format!("you: {NEXT}"), format!("agent: {answer}")]);
    assert_eq!(words_of(cx, &scene.workspace, third), told, "the answer stands under the message, once");
    assert_eq!(StandIn::marked_in(&scene.other).len(), 1, "the project holds the one line of that message");
    assert!(StandIn::marked_in(&scene.project).is_empty() && StandIn::marked_in(&scene.folder).is_empty(), "and neither the project that was given up nor the first folder holds any");
    assert_eq!(std::fs::read_to_string(scene.other.join("notes/plan.txt")).unwrap(), "BETA plan", "the project's own file is as it was");

    // The window is begun again over the layout that this one writes: the Thread is in the project at its session, and what is told again is the talk and the first answer, once each.
    cx.run_until_parked();
    let mut state = layout_of(cx, &scene.workspace);
    state["server_id"] = serde_json::json!(4_000_000_072_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    let Scene { _no_path, _guard, workspace: _, project, other, folder, stand_in, .. } = scene;
    // The window that is restored takes the window lock of its own: the first window's is given back before.
    drop(_guard);
    let (_guard2, _handle2, restored_window) = restored_with(cx, state, &["codex", "npx"]);
    cx.run_until_parked();
    let panes = panes_in(cx, &restored_window, &other);
    assert_eq!(panes.len(), 1, "one pane of the restored window was started in the project that was picked last: {panes:?}");
    assert!(panes_in(cx, &restored_window, &project).is_empty() && panes_in(cx, &restored_window, &folder).is_empty(), "and none in the project that was given up or in the first folder");
    let pane = panes[0];
    let launch = stand_in.launch_of(cx, &restored_window, pane);
    assert_eq!((launch.folder.clone(), launch.resumes.clone()), (Some(other.clone()), Some(session.clone())), "it asks for the session of the Thread in the project: {}", launch.line);
    stand_in.comes_up(cx, &restored_window, pane, &Way::Follows).expect("the stand-in came up in the restored pane");
    look(cx, 3);
    assert_eq!(words_of(cx, &restored_window, pane), told, "the talk, the answer that came before the move and the first answer after it are told again, once each");
    assert_eq!(StandIn::marked_in(&other).len(), 1, "the restart sent no message of its own: the project holds the one line of the message that was sent");
}

/// An option of an agent with the values that it takes, and the one it is at.
fn setting(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    let choices = values.iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect();
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices, note: String::new() }
}

#[gpui_kit::test]
fn an_access_that_the_person_picked_does_not_go_along_with_the_move_and_a_model_that_they_picked_does(cx: &mut TestAppContext) {
    let scene = scene(cx, "replay-access", "Codex");
    // What the agent offers, and what the person has picked in the Thread: its widest access, and the larger model.
    let modes = ["read-only", "auto", "full-access"];
    let models = ["small", "large"];
    let picked = vec![setting("mode", "mode", "full-access", &modes), setting("model", "model", "large", &models)];
    let old = terminal_of(cx, &scene.workspace, scene.pane);
    cx.update(|cx| old.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: picked }], cx)));
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    // The agent that comes up in the project says the access and the model that it has by itself.
    let own = vec![setting("mode", "mode", "read-only", &modes), setting("model", "model", "small", &models)];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: own }], cx)));
    super::super::fork_carry::asked_in_test();
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on");
    for _ in 0..3 {
        settle(cx, scene.handle);
    }
    let asked = super::super::fork_carry::asked_in_test();
    assert!(asked.iter().all(|(pane, ..)| *pane == begun), "only the Thread that went on was asked for anything: {asked:?}");
    let asked: Vec<(String, String)> = asked.into_iter().map(|(_, id, value)| (id, value)).collect();
    assert_eq!(asked, vec![("model".to_string(), "large".to_string())], "the model that was picked is asked for in the project, and no access is: the project's agent has its own, which holds what would widen");
    let access = cx.update(|cx| terminal_of_pane(&scene, begun, cx).read(cx).chat().and_then(|log| log.settings.iter().find(|setting| setting.id == "mode").map(|setting| setting.current.clone())));
    assert_eq!(access.as_deref(), Some("read-only"), "the access of the Thread is the one that the agent in the project said");
}

fn terminal_of_pane(scene: &Scene, pane: PaneId, cx: &gpui_kit::App) -> Entity<Terminal> {
    scene.workspace.read(cx).panes[&pane].terminal.clone()
}

/// What the agent last said the access of a session was in `folder`, as its engine keeps it in the state folder (`acp::kept_access` reads it back): written by hand, for no agent runs in a window
/// test. The name of the file is the engine's (`scope_file`: the place of the folder and the session), so a test that finds nothing under it says that this has to follow.
fn keeps_access(folder: &Path, session: &str, agent: &str, value: &str) {
    let key = format!("scope-session:{}:{session}", crate::os_fs::place_text(folder));
    let file = crate::config::data_dir().join("scopes").join(format!("{:016x}.scope.json", crate::scrollsave::checksum(key.as_bytes())));
    std::fs::create_dir_all(file.parent().expect("a folder of records")).expect("the folder of records is made");
    std::fs::write(file, serde_json::json!({ "agent": agent, "value": value, "name": value, "words": "" }).to_string()).expect("the record is written");
}

#[gpui_kit::test]
fn the_access_that_the_agent_last_said_is_kept_for_the_project_before_its_program_is_begun_and_a_move_that_is_given_up_changes_none_of_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "replay-kept", "Codex");
    let session = session_of_thread(cx, &scene);
    let kept = |folder: &Path| crate::acp::kept_access(folder, &session, "Codex", "");
    // A Thread whose agent said nothing of its access carries nothing: the project has no record, and a program there is judged by none.
    assert_eq!(kept(&scene.other), None);
    let (given_up, terminal) = pick(cx, &scene, &scene.other).expect("a program was begun");
    assert_eq!(kept(&scene.other), None, "nothing was kept for the project where the Thread kept nothing");
    scene.stand_in.comes_up_in(cx, &terminal, given_up, &Way::Ends);
    look(cx, 4);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "the move was given up");

    // The access that the agent said is kept for the session under the project before the program is begun there, and what was kept where the Thread is stays.
    keeps_access(&scene.folder, &session, "Codex", "read-only");
    assert_eq!(kept(&scene.other), None, "nothing is kept under the project yet");
    let (begun, terminal) = pick(cx, &scene, &scene.other).expect("a program was begun");
    assert_eq!(kept(&scene.other).as_deref(), Some("read-only"), "the program that is begun in the project finds what the Thread had, as one that opens a session again does");
    assert_eq!(kept(&scene.folder).as_deref(), Some("read-only"), "and what is kept where the Thread is, is as it was");
    assert_eq!(kept(&scene.project), None, "no other project has it");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(folder_of(cx, &scene.workspace, begun), Some(scene.other.clone()));
    assert_eq!(kept(&scene.other).as_deref(), Some("read-only"), "it is still what the Thread had, when the Thread went on");
}
