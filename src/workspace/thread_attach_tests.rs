//! A Thread of no project goes on in a project that is there already (`thread_attach.rs`, `Continue in project…`). Window tests with a stand-in for the agent's adapter
//! (`thread_attach_kit_tests`): no program is run. The stand-in reads what the window asked of the pane it made (the folder and the session of its line), tells the window what a
//! real engine tells when it comes up, keeps what each session heard and leaves a marker in the folder it works in for every message it is sent, so that a test says where the work
//! of a message went by a file, and whether the agent had the earlier talk by what its session had heard.

use super::door_tests::quiet_workspace;
use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn, window};
use super::profile_tab::NoProgramsOnPath;
use super::thread_attach::Refusal;
use super::thread_attach_kit_tests::{Asked, StandIn, Way, asked_since_last, words_of};
use super::thread_scratch_tests::{folder_of, home, thread_in, window_with};
use super::*;
use crate::chat;
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// What was talked over in the Thread before it moved: a numbered list of ideas, and the person's choice of one of them.
const IDEAS: &str = "Idea 1: keep it in files. Idea 2: a small database. Idea 3: both, files first.";
const CHOICE: &str = "Go with idea 3";
const NEXT: &str = "Start on it";

/// A window with a Thread of no project that has been talked in, two projects the window knows (each with the same file of the same name and other words in it), and the stand-in
/// that is the Thread's agent.
struct Scene {
    _no_path: NoProgramsOnPath,
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    _work: Scratch,
    pane: PaneId,
    tab: u64,
    /// The folder that was made for the Thread.
    folder: PathBuf,
    /// The project that the Thread is to go on in, and another one beside it.
    project: PathBuf,
    other: PathBuf,
    stand_in: StandIn,
}

fn tab_of_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> u64 {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|tab| tab.root.leaves().contains(&pane)).map(|tab| tab.id).expect("the pane is in a tab"))
}

/// A folder that the disk names (the path that the window will find when it looks at the folder), with `notes/plan.txt` in it.
fn project_named(work: &Scratch, name: &str, words: &str) -> PathBuf {
    let folder = work.path().join(name);
    std::fs::create_dir_all(folder.join("notes")).unwrap();
    std::fs::write(folder.join("notes/plan.txt"), words).unwrap();
    crate::os_fs::canonical(&folder).unwrap_or(folder)
}

fn scene(cx: &mut TestAppContext, name: &str, who: &'static str) -> Scene {
    scene_in(cx, name, who, "app")
}

/// The same, with the project that the Thread is to go on in called `project_name` on the disk.
fn scene_in(cx: &mut TestAppContext, name: &str, who: &'static str, project_name: &str) -> Scene {
    let no_path = NoProgramsOnPath::new();
    let (guard, handle, workspace) = window_with(cx, Some(true));
    let found = if who == "Codex" { ["codex", "npx"] } else { ["claude", "npx"] };
    workspace.update(cx, |ws, _| ws.found = found.iter().map(|program| program.to_string()).collect());
    let work = Scratch::new(name);
    let project = project_named(&work, project_name, "ALPHA plan");
    let other = project_named(&work, "other", "BETA plan");
    workspace.update(cx, |ws, _| {
        ws.projects.recents.touch(&project);
        ws.projects.recents.touch(&other);
    });
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    let folder = folder_of(cx, &workspace, pane).expect("the Thread has a folder of its own");
    let stand_in = StandIn::new(who);
    stand_in.comes_up(cx, &workspace, pane, &Way::Follows).expect("the stand-in came up");
    stand_in.talks(cx, &workspace, pane, IDEAS, "Idea 3 would do both: files first, a database later.");
    stand_in.talks(cx, &workspace, pane, CHOICE, "Decided: idea 3.");
    let tab = tab_of_pane(cx, &workspace, pane);
    Scene { _no_path: no_path, _guard: guard, handle, workspace, _work: work, pane, tab, folder, project, other, stand_in }
}

/// The note that the pane says, and whether it is a trouble.
fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes.get(&pane).and_then(|held| held.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

/// The notes that stand among the rows of the Thread of `pane` (what the Thread says of itself, not what the pane says at its foot).
fn rows_noted(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        workspace.read(cx).panes[&pane]
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.items.iter().filter_map(|item| if let chat::Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect())
            .unwrap_or_default()
    })
}

/// The program that the move of `pane` has begun and waits for: its number and its terminal.
fn candidate_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<(PaneId, Entity<Terminal>)> {
    workspace.read_with(cx, |ws, _| ws.panes.get(&pane).and_then(|held| held.attaching.as_ref()).and_then(|attaching| attaching.candidate.clone()))
}

/// What the person's pick of `target` does at once: the window looks at the folder off its thread and begins the program that goes on there. That program, when one was begun.
fn pick(cx: &mut TestAppContext, scene: &Scene, target: &Path) -> Option<(PaneId, Entity<Terminal>)> {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.continue_in_project(scene.tab, target.to_path_buf(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    // A program that nobody looks at asks the server for its pane after a grace of 250 ms (`Terminal::spawn`), as any pane that is made out of sight does.
    if candidate_of(cx, &scene.workspace, scene.pane).is_some() {
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
    }
    candidate_of(cx, &scene.workspace, scene.pane)
}

/// The window looks at the program that is coming up, as it does every 50 ms while a move is under way, for `rounds` looks.
fn look(cx: &mut TestAppContext, rounds: usize) {
    for _ in 0..rounds {
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
    }
}

fn panes_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    workspace.read_with(cx, |ws, _| {
        let mut panes: Vec<PaneId> = ws.panes.keys().copied().collect();
        panes.sort_unstable();
        panes
    })
}

/// The pane that the tab `tab` has in front.
fn front_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, tab: u64) -> PaneId {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|candidate| candidate.id == tab).map(|found| found.focused).expect("the tab is there"))
}

/// What a move that did not go on leaves: the Thread is the pane it was, in its folder and its session, with what was said in it, said once; the server was asked to end no pane of it; and the
/// program that was begun is ended and is no pane of the window.
fn assert_stays(cx: &mut TestAppContext, scene: &Scene, spoke: &[String], asked: &Asked, begun: Option<PaneId>) {
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "the tab has the same pane in front");
    assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()), "in the same folder");
    assert_eq!(words_of(cx, &scene.workspace, scene.pane), spoke, "with what was said in it, once");
    assert!(asked.replaced.is_empty(), "nothing took the place of the Thread: {asked:?}");
    assert!(!asked.closed.contains(&scene.pane), "the Thread's own program was not ended: {asked:?}");
    if let Some(begun) = begun {
        assert!(asked.closed.contains(&begun), "the program that was begun for the project is ended: {asked:?}");
        assert!(!panes_of(cx, &scene.workspace).contains(&begun), "and it was never a pane of the window");
    }
    assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].attaching.is_none()), "the pane is free for another try");
    assert!(StandIn::marked_in(&scene.project).is_empty(), "nothing was done in the project");
}

#[gpui_kit::test]
fn a_thread_that_is_idle_in_a_folder_of_its_own_with_an_agent_that_was_checked_can_go_on_in_a_project(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-ready", "Codex");
    let standing = scene.workspace.read_with(cx, |ws, cx| ws.thread_standing(scene.tab, cx)).expect("the tab holds a Thread");
    assert!(standing.projectless && standing.said && standing.up && !standing.ended, "{standing:?}");
    let stamp = standing.judge().expect("an idle Thread of no project, whose agent goes on in another folder, can go");
    assert_eq!((stamp.pane, stamp.tab, stamp.folder.clone()), (scene.pane, scene.tab, scene.folder.clone()));
    assert!(stamp.session.starts_with("codex-session-"), "the session the agent said: {}", stamp.session);
}

fn on_account(cx: &mut TestAppContext, terminal: &Entity<Terminal>, name: Option<&str>) {
    use crate::vendors::session_actions::{Route, Said};
    let mut said = Said::starting(1, "codex", Route::Acp);
    said.on_account(name.map(Path::new), true);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[chat::Event::Declared { said }], cx)));
}

#[gpui_kit::test]
fn the_thread_can_follow_the_default_login_without_any_profiles(cx: &mut TestAppContext) {
    let store = Scratch::new("attach-no-profiles");
    let _guard = crate::testkit::accounts::accounts_dir_for_test(store.path());
    let scene = scene(cx, "attach-default", "Codex");
    let old = scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].terminal.clone());
    on_account(cx, &old, None);
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("no managed account");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).unwrap();
    on_account(cx, &terminal, None);
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun);
}

#[gpui_kit::test]
fn the_thread_can_follow_only_the_account_that_owns_its_history(cx: &mut TestAppContext) {
    use crate::sessions::Product;
    let store = Scratch::new("attach-profiles");
    let base = store.path();
    let _guard = crate::testkit::accounts::accounts_dir_for_test(base);
    for name in ["first", "second"] {
        crate::accounts::add_in(base, Product::Codex, name, 100).unwrap();
    }
    crate::accounts::use_profile_in(base, Product::Codex, "first", 100).unwrap();
    let scene = scene(cx, "attach-same-id", "Codex");
    let old = scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].terminal.clone());
    on_account(cx, &old, Some("first"));
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    asked_since_last();

    crate::accounts::use_for_project_in(base, Product::Codex, &scene.project, Some("second")).unwrap();
    assert!(pick(cx, &scene, &scene.project).is_none());
    let asked = asked_since_last();
    assert!(asked.started.is_empty(), "another account must not even get the resume request");
    assert_stays(cx, &scene, &spoke, &asked, None);

    crate::accounts::use_for_project_in(base, Product::Codex, &scene.project, Some("first")).unwrap();
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("same account at launch");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).unwrap();
    on_account(cx, &terminal, Some("second"));
    look(cx, 3);
    assert_stays(cx, &scene, &spoke, &asked_since_last(), Some(begun));

    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("can retry");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).unwrap();
    on_account(cx, &terminal, Some("first"));
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun);
    assert_eq!(words_of(cx, &scene.workspace, begun), spoke);
}

#[gpui_kit::test]
fn the_thread_goes_on_in_the_project_with_all_that_was_said_once_and_the_next_message_is_the_agents_work_there(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-goes-on", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    assert_eq!(spoke.len(), 4, "two messages and two answers: {spoke:?}");
    let before = scene.workspace.read_with(cx, |ws, cx| ws.thread_standing(scene.tab, cx)).unwrap().session.expect("the agent said its session");
    asked_since_last();

    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun for the project");
    let launch = scene.stand_in.launch_in(cx, &terminal, begun);
    assert_eq!(launch.folder, Some(scene.project.clone()), "it is begun in the folder that was chosen");
    assert_eq!(launch.resumes.as_deref(), Some(before.as_str()), "and asked for the session of the Thread");
    assert!(!launch.line.contains("--add-dir") && !launch.line.contains("--held"), "it gets no folder or hold that the old line had: {}", launch.line);
    // Until it has proved itself the Thread is the old pane: nothing took its place, nothing was told to the agent, and it is the pane in front.
    let asked = asked_since_last();
    assert_eq!(asked.started, vec![begun], "one program was begun: {asked:?}");
    assert!(asked.replaced.is_empty() && asked.closed.is_empty(), "{asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane);
    assert!(!panes_of(cx, &scene.workspace).contains(&begun), "the new program is no pane of the window yet");
    look(cx, 3);
    assert_eq!(asked_since_last(), Asked::default(), "while it is not up nothing is decided");

    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("the stand-in came up in the project");
    look(cx, 3);
    let asked = asked_since_last();
    assert_eq!(asked.replaced, vec![(scene.pane, Some(begun))], "the new program took the place of the old one: {asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "in the same tab, in front");
    assert!(!panes_of(cx, &scene.workspace).contains(&scene.pane), "and the old pane is gone from the window");
    assert_eq!(folder_of(cx, &scene.workspace, begun), Some(scene.project.clone()), "the Thread works in the project now");
    assert_eq!(words_of(cx, &scene.workspace, begun), spoke, "with what was said before, once and in order");
    assert!(StandIn::marked_in(&scene.project).is_empty() && StandIn::marked_in(&scene.folder).is_empty(), "nothing was sent by itself: no file has a line from the agent");

    let reached = scene.stand_in.receives(begun, NEXT).expect("the stand-in is up");
    assert_eq!((reached.folder.clone(), reached.session.clone()), (scene.project.clone(), before.clone()), "the next message is the agent's work in the project, in the same session");
    assert!(reached.heard.iter().any(|said| said == IDEAS) && reached.heard.iter().any(|said| said == CHOICE), "with the earlier decision: {:?}", reached.heard);
    assert_eq!(StandIn::marked_in(&scene.project).len(), 1, "the marker is in the project");
    assert!(StandIn::marked_in(&scene.folder).is_empty(), "and none is in the folder that was made for the Thread");
    assert_eq!(std::fs::read_to_string(scene.project.join("notes/plan.txt")).unwrap(), "ALPHA plan", "the project's own files are as they were");
    assert!(StandIn::marked_in(&scene.other).is_empty(), "the other project was not touched");
    let (said, bad) = note_of(cx, &scene.workspace, begun).unwrap_or_default();
    assert!(!bad, "no trouble was said: {said}");
    let noted = rows_noted(cx, &scene.workspace, begun);
    let shown = crate::projects::shown(&scene.project, crate::procinfo::home().as_deref());
    let earlier = crate::thread_scratch::display_name(&scene.folder).expect("the folder of the Thread is one that was made for it");
    assert_eq!(noted.len(), 1, "one row says what happened: {noted:?}");
    assert!(noted[0].contains(&shown) && noted[0].contains(&earlier), "it names the project and the folder where the earlier files stay: {noted:?}");
}

#[gpui_kit::test]
fn what_was_in_the_field_goes_on_with_the_thread_and_is_not_sent(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-draft", "Codex");
    cx.run_until_parked();
    let chat = scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].chat.clone()).expect("the Thread shows its conversation");
    cx.update_window(scene.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("and then the tests", window, cx))).expect("the window is open");
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread moved");
    cx.run_until_parked();
    let draft = scene.workspace.read_with(cx, |ws, cx| ws.panes[&begun].chat.as_ref().map(|chat| chat.read(cx).draft(cx)));
    assert_eq!(draft.as_deref(), Some("and then the tests"), "the person's words are in the field of the Thread that went on");
    assert!(StandIn::marked_in(&scene.project).is_empty(), "and nothing of them was sent");
}

#[gpui_kit::test]
fn what_the_agent_wrote_before_stays_where_it_was_written_and_its_folder_is_not_taken_away(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-files-stay", "Codex");
    scene.stand_in.receives(scene.pane, "Write the idea down").expect("up");
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();
    let marked = StandIn::marked_in(&scene.folder);
    assert_eq!(marked.len(), 1);
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun);
    assert_eq!(std::fs::read_to_string(scene.folder.join("idea.md")).unwrap(), "idea 3", "the file is where it was written, as it was");
    assert_eq!(StandIn::marked_in(&scene.folder), marked, "and so is the agent's marker");
    assert!(StandIn::marked_in(&scene.project).is_empty(), "nothing was copied or moved to the project");
    assert!(!scene.project.join("idea.md").exists());
    // Closing the Thread afterwards does not take the folder of its first part away: a folder with anything in it stays, and this one is the agent's.
    let ix = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.id == scene.tab).unwrap());
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(scene.folder.join("idea.md").is_file(), "the files of the Thread stay when its tab is closed");
}

#[gpui_kit::test]
fn the_old_thread_is_the_thread_until_the_new_program_has_proved_itself(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-old-stays", "Codex");
    let (begun, _terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    // While the program is coming up the old Thread still works where it was: a message reaches the agent in the folder of the Thread.
    let reached = scene.stand_in.receives(scene.pane, NEXT).expect("up");
    assert_eq!(reached.folder, scene.folder, "the old Thread is still in its own folder");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane);
    assert!(!panes_of(cx, &scene.workspace).contains(&begun));
}

#[gpui_kit::test]
fn a_program_that_ends_does_not_open_the_session_or_the_wrong_one_or_shows_nothing_and_the_thread_stays(cx: &mut TestAppContext) {
    let cases: [(&str, Way, Refusal); 4] = [
        ("attach-ends", Way::Ends, Refusal::NotOpened),
        ("attach-anew", Way::BeginsAnew, Refusal::OtherSession),
        ("attach-silent", Way::Silent, Refusal::NotShown),
        ("attach-ignores", Way::Ignores(PathBuf::from("/somewhere/else")), Refusal::OtherFolder),
    ];
    for (name, way, why) in cases {
        let scene = scene(cx, name, "Codex");
        let spoke = words_of(cx, &scene.workspace, scene.pane);
        asked_since_last();
        let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
        scene.stand_in.comes_up_in(cx, &terminal, begun, &way);
        look(cx, 4);
        let asked = asked_since_last();
        assert_stays(cx, &scene, &spoke, &asked, Some(begun));
        let shown = crate::projects::shown(&scene.project, crate::procinfo::home().as_deref());
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((why.words("Codex", &shown), true)), "{name}: the pane says why, in words");
        // The Thread is as usable as before: its next message is the agent's work in its own folder.
        let reached = scene.stand_in.receives(scene.pane, NEXT).expect("the old stand-in is up");
        assert_eq!(reached.folder, scene.folder, "{name}");
    }
}

#[gpui_kit::test]
fn a_program_that_does_not_come_up_in_time_is_given_up_and_the_thread_stays(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-too-slow", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    asked_since_last();
    let (begun, _terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    look(cx, 2);
    assert!(asked_since_last().closed.is_empty(), "it is waited for");
    crate::widgets::advance_clock(Duration::from_secs(91));
    look(cx, 2);
    let asked = asked_since_last();
    assert_stays(cx, &scene, &spoke, &asked, Some(begun));
    let shown = crate::projects::shown(&scene.project, crate::procinfo::home().as_deref());
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::TooSlow.words("Codex", &shown), true)));
}

#[gpui_kit::test]
fn a_broken_link_to_the_new_program_is_given_up_and_the_thread_stays(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-link", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    asked_since_last();
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lost = true));
    look(cx, 2);
    let asked = asked_since_last();
    assert_stays(cx, &scene, &spoke, &asked, Some(begun));
    assert_eq!(note_of(cx, &scene.workspace, scene.pane).map(|(text, _)| text), Some(Refusal::LostLink.words("Codex", "")));
}

// Mended to the new fact (it said that a second pick while the first goes on is refused with a line that names no project): a pick of the SAME project again is no second move and says what is going on,
// and a pick of ANOTHER project takes the place of the first, whose program is ended, so that the person's last word is the project the Thread goes on in.
#[gpui_kit::test]
fn a_pick_of_the_same_project_again_is_no_second_move_and_a_pick_of_another_takes_the_place_of_the_first(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-twice", "Codex");
    let home = crate::procinfo::home();
    let opening = |project: &Path| tr_f!("Opening this Thread in {project}\u{2026}", project = crate::projects::shown(project, home.as_deref()));
    asked_since_last();
    let (begun, _terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    assert_eq!(asked_since_last().started, vec![begun]);
    let again = pick(cx, &scene, &scene.project).expect("the first program is still the one that is waited for");
    assert_eq!(again.0, begun, "it is the same program");
    assert_eq!(asked_since_last(), Asked::default(), "no second program was begun, and the first was not ended");
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((opening(&scene.project), false)), "the pane says which project is opening");
    // The other project, picked last, is the move that goes on.
    let (second, terminal) = pick(cx, &scene, &scene.other).expect("a program was begun for the project that was picked last");
    assert_ne!(second, begun, "a program of its own");
    let asked = asked_since_last();
    assert_eq!(asked.started, vec![second], "one program was begun for it: {asked:?}");
    assert!(asked.closed.contains(&begun), "the program of the first pick was ended: {asked:?}");
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((opening(&scene.other), false)), "and the pane says the project that is opening now");
    scene.stand_in.comes_up_in(cx, &terminal, second, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(folder_of(cx, &scene.workspace, second), Some(scene.other.clone()), "the Thread went on in the project that was picked last");
    assert_eq!(StandIn::marked_in(&scene.project).len() + StandIn::marked_in(&scene.other).len(), 0, "and nothing was sent by itself to either");
}

#[gpui_kit::test]
fn a_thread_that_does_something_while_the_program_comes_up_is_not_moved(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-busy", "Codex");
    asked_since_last();
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    // The person sends a message in the old Thread and the agent starts on it, while the other program comes up.
    scene.stand_in.begins_turn(cx, &scene.workspace, scene.pane, "One more thing");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    let asked = asked_since_last();
    assert!(asked.replaced.is_empty(), "no move over a turn that is going on: {asked:?}");
    assert!(asked.closed.contains(&begun), "the program that was begun is ended: {asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane);
    assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()));
    assert_eq!(note_of(cx, &scene.workspace, scene.pane).map(|(text, _)| text), Some(Refusal::AtWork.words("Codex", "")));
}

#[gpui_kit::test]
fn a_folder_that_is_gone_is_no_folder_is_the_threads_own_or_belongs_to_another_thread_is_refused_before_anything_is_begun(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-targets", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    let file = scene.project.join("notes/plan.txt");
    let gone = scene.project.join("never-made");
    let other_scratch = {
        let second = thread_in(cx, scene.handle, &scene.workspace, Some(home()));
        folder_of(cx, &scene.workspace, second).expect("another Thread of no project has a folder")
    };
    asked_since_last();
    let cases: [(PathBuf, Refusal); 4] = [
        (gone, Refusal::TargetGone),
        (file, Refusal::NotAFolder),
        (scene.folder.clone(), Refusal::SameFolder),
        (other_scratch, Refusal::ScratchTarget),
    ];
    for (target, why) in cases {
        assert!(pick(cx, &scene, &target).is_none(), "{target:?}: no program was begun");
        assert_eq!(asked_since_last(), Asked::default(), "{target:?}: the server was asked for nothing");
        let shown = crate::projects::shown(&target, crate::procinfo::home().as_deref());
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((why.words("Codex", &shown), true)), "{target:?}");
        assert_eq!(words_of(cx, &scene.workspace, scene.pane), spoke);
        assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].attaching.is_none()), "{target:?}: the pane is free for another try");
    }
}

#[gpui_kit::test]
fn tabs_that_have_nothing_to_do_with_the_move_are_left_as_they_are(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-others", "Codex");
    let bystander = thread_in(cx, scene.handle, &scene.workspace, Some(home()));
    let bystander_folder = folder_of(cx, &scene.workspace, bystander).expect("a folder of its own");
    let stand_in = StandIn::new("Codex");
    stand_in.comes_up(cx, &scene.workspace, bystander, &Way::Follows).expect("up");
    stand_in.talks(cx, &scene.workspace, bystander, "A different matter", "Noted.");
    let kept = words_of(cx, &scene.workspace, bystander);
    asked_since_last();
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    let asked = asked_since_last();
    assert_eq!(asked.replaced, vec![(scene.pane, Some(begun))]);
    assert!(!asked.closed.contains(&bystander) && !asked.started.contains(&bystander), "{asked:?}");
    assert_eq!(folder_of(cx, &scene.workspace, bystander), Some(bystander_folder), "the other Thread is where it was");
    assert_eq!(words_of(cx, &scene.workspace, bystander), kept);
    assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&bystander].attaching.is_none()));
}

#[gpui_kit::test]
fn a_message_that_waits_for_the_agent_or_a_turn_that_is_going_on_is_refused_at_the_pick_before_anything_is_begun(cx: &mut TestAppContext) {
    {
        let scene = scene(cx, "attach-waiting", "Codex");
        let shown = crate::projects::shown(&scene.project, crate::procinfo::home().as_deref());
        scene.stand_in.queues(cx, &scene.workspace, scene.pane, "and this too");
        asked_since_last();
        assert!(pick(cx, &scene, &scene.project).is_none(), "no program was begun");
        assert_eq!(asked_since_last(), Asked::default(), "the server was asked for nothing");
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::Waiting.words("Codex", &shown), true)));
    }
    let scene = scene(cx, "attach-at-work", "Codex");
    let shown = crate::projects::shown(&scene.project, crate::procinfo::home().as_deref());
    scene.stand_in.begins_turn(cx, &scene.workspace, scene.pane, "One more thing");
    asked_since_last();
    assert!(pick(cx, &scene, &scene.project).is_none(), "no program was begun");
    assert_eq!(asked_since_last(), Asked::default());
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::AtWork.words("Codex", &shown), true)));
    assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].attaching.is_none()), "the pane is free for another try");
}

#[gpui_kit::test]
fn a_window_of_another_computer_and_an_agent_that_files_its_sessions_by_folder_are_told_why_and_nothing_opens(cx: &mut TestAppContext) {
    {
        let scene = scene(cx, "attach-claude", "Claude Code");
        asked_since_last();
        let shown = crate::projects::shown(&scene.project, crate::procinfo::home().as_deref());
        cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.begin_continue_in_project(scene.tab, window, cx))).expect("the window is open");
        assert!(scene.workspace.read_with(cx, |ws, _| ws.palette.is_none()), "no page of projects is offered for an agent that cannot go on there");
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::FiledByFolder.words("Claude Code", ""), true)), "the pane says so before anything is changed");
        assert!(pick(cx, &scene, &scene.project).is_none(), "and a pick that came by another way begins nothing");
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::FiledByFolder.words("Claude Code", &shown), true)));
        assert_eq!(asked_since_last(), Asked::default(), "the server was asked for nothing");
        assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()), "the Thread is where it was");
    }
    let scene = scene(cx, "attach-elsewhere", "Codex");
    scene.workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.begin_continue_in_project(scene.tab, window, cx))).expect("the window is open");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.palette.is_none()), "no page opens for a Thread of another computer");
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::OtherComputer.words("Codex", ""), true)));
}

#[gpui_kit::test]
fn a_project_with_spaces_and_letters_beyond_ascii_in_its_name_is_gone_on_in(cx: &mut TestAppContext) {
    let scene = scene_in(cx, "attach-unicode", "Codex", "Мой проект \u{2014} app é 日本");
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    let launch = scene.stand_in.launch_in(cx, &terminal, begun);
    assert_eq!(launch.folder, Some(scene.project.clone()), "it is begun in the folder as the disk names it");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on");
    let reached = scene.stand_in.receives(begun, NEXT).expect("up");
    assert_eq!(reached.folder, scene.project);
    assert_eq!(StandIn::marked_in(&scene.project).len(), 1, "the marker is in that folder");
    let noted = rows_noted(cx, &scene.workspace, begun);
    assert!(noted.iter().any(|said| said.contains("Мой проект")), "the Thread says in a row which project it works in now, as it is called: {noted:?}");
}

#[gpui_kit::test]
fn a_project_that_has_a_tab_already_gets_no_new_tab_and_the_tab_of_the_thread_stays_its_own(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-open-project", "Codex");
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.open_tab(Some(scene.project.clone()), None, window, cx))).expect("the window is open");
    let tab_there = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().enumerate().find(|(ix, tab)| tab.id != scene.tab && ws.tab_root_at(*ix).as_ref() == Some(&scene.project)).map(|(_, tab)| (tab.id, tab.focused)));
    let (tab_there, pane_there) = tab_there.expect("the project has a tab of its own");
    let tabs = scene.workspace.read_with(cx, |ws, _| ws.tabs.len());
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(scene.workspace.read_with(cx, |ws, _| ws.tabs.len()), tabs, "no tab was opened or closed");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on in its own tab");
    assert_eq!(front_of(cx, &scene.workspace, tab_there), pane_there, "the tab that the project had is as it was");
    assert_eq!(folder_of(cx, &scene.workspace, begun), Some(scene.project.clone()));
}

#[gpui_kit::test]
fn the_line_of_the_menu_opens_the_page_of_projects_and_a_pick_of_its_rows_goes_on_in_that_project(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-menu", "Codex");
    let ix = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.id == scene.tab).unwrap());
    right_press(cx, scene.handle, &format!("side-tab-{ix}"));
    let lines = drawn(cx, scene.handle, "tab-menu-");
    // Grouping has no line while no other project is open (`nowhere_to_move`): the two that stay say what they are for, each in a line of its own.
    for line in ["tab-menu-continue-in-project", "tab-menu-turn-into-project"] {
        assert!(lines.iter().any(|name| name == line), "{line} is a line of its own: {lines:?}");
    }
    click(cx, scene.handle, "tab-menu-", "tab-menu-continue-in-project");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.palette.is_some()), "the page of projects is open");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "opening the page changed nothing");
    let choice = crate::palette::Choice::ContinueIn { tab: scene.tab, root: scene.project.clone() };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.run_choice(choice, false, false, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let (begun, terminal) = candidate_of(cx, &scene.workspace, scene.pane).expect("a program was begun for the project that was picked");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(folder_of(cx, &scene.workspace, begun), Some(scene.project.clone()));
}

/// The layout of the window as it is written to `state.json`, as json.
fn layout_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> serde_json::Value {
    cx.update(|cx| serde_json::to_value(workspace.read(cx).state(cx)).expect("the layout is written as json"))
}

/// A path as it stands in the text of a layout: json writes each backslash of a path of Windows twice, so the words of the path are not found in it as they are.
fn in_layout(path: &Path) -> String {
    let quoted = serde_json::to_string(path.to_str().expect("a path that is text")).expect("a text is written as json");
    quoted[1..quoted.len() - 1].to_string()
}

/// A window that restores `state` as one does that a new server's layout is restored into (`Workspace::restore`): its panes are stand-ins and nothing is spawned.
fn restored(cx: &mut TestAppContext, state: State) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    restored_with(cx, state, &[])
}

/// The same, on a computer that has the programs `found` (as the window has heard of them): an agent that is among them is begun again where it was, and one that is not stands as the card of an
/// agent that is not there.
fn restored_with(cx: &mut TestAppContext, state: State, found: &[&str]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let found: Vec<String> = found.iter().map(|program| program.to_string()).collect();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.found = found.into_iter().collect();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

/// The Thread has gone on in the project: the pane that took the place of the old one, and the session it is in.
fn gone_on(cx: &mut TestAppContext, scene: &Scene) -> (PaneId, String) {
    let session = scene.workspace.read_with(cx, |ws, cx| ws.thread_standing(scene.tab, cx)).unwrap().session.expect("the agent said its session");
    let (begun, terminal) = pick(cx, scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on");
    (begun, session)
}

#[gpui_kit::test]
fn the_layout_that_is_saved_after_the_move_names_the_project_and_the_session_and_not_the_first_folder(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-saved", "Codex");
    let (begun, session) = gone_on(cx, &scene);
    cx.run_until_parked();
    let state = layout_of(cx, &scene.workspace);
    let tab = state["tabs"].as_array().expect("tabs").iter().find(|tab| tab["agents"].get(begun.to_string()).is_some()).expect("the layout has the tab of the Thread").clone();
    let agent = &tab["agents"][begun.to_string()];
    assert_eq!(agent["session"], session.as_str(), "the same session: {agent}");
    assert_eq!(agent["chat"], true, "a Thread: {agent}");
    let text = tab.to_string();
    assert!(text.contains(&in_layout(&scene.project)), "the project is the folder of the tab: {text}");
    assert!(!text.contains(&in_layout(&scene.folder)), "and the first folder is named nowhere in it: {text}");
}

#[gpui_kit::test]
fn a_window_that_restores_the_layout_starts_the_thread_in_the_project_and_leaves_the_first_folder_alone(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-restore", "Codex");
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();
    let (_begun, _session) = gone_on(cx, &scene);
    cx.run_until_parked();
    let mut state = layout_of(cx, &scene.workspace);
    state["server_id"] = serde_json::json!(4_000_000_041_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    let Scene { _no_path, _guard, workspace: _, project, folder, .. } = scene;
    // The window that is restored takes the window lock of its own: the first window's is given back before.
    drop(_guard);
    let (_guard2, _handle2, restored_window) = restored(cx, state);
    cx.run_until_parked();
    let asked: Vec<Option<PathBuf>> = restored_window.read_with(cx, |ws, cx| ws.panes.values().map(|pane| pane.terminal.read(cx).asked_in.clone()).collect());
    assert!(asked.contains(&Some(project.clone())), "a pane of the restored window was started in the project: {asked:?}");
    assert!(!asked.contains(&Some(folder.clone())), "none of them in the first folder: {asked:?}");
    assert!(folder.join("idea.md").is_file(), "the first folder and what the agent wrote in it were not touched");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_after_the_move_comes_back_in_the_project_and_the_first_folder_stays(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-reopen", "Codex");
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();
    let (_begun, session) = gone_on(cx, &scene);
    let ix = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.id == scene.tab).unwrap());
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(scene.folder.join("idea.md").is_file(), "closing the tab takes nothing from the folder of the Thread's first part");
    // What is kept of the closed tab is where the Thread works now and the session it is in: a tab that is made again from this record (the program is gone) goes back there.
    let kept = scene.workspace.read_with(cx, |ws, _| ws.closed.first().cloned()).expect("the closed tab is kept");
    assert_eq!(kept.cwd.as_deref(), scene.project.to_str(), "the record names the project and not the first folder: {kept:?}");
    assert_eq!(kept.session.as_deref(), Some(session.as_str()), "and the session: {kept:?}");
    assert!(kept.chat && !kept.chat_command.unwrap_or_default().contains("--resume"), "of a Thread, whose own line asks for no session");
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.reopen_closed_tab(0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let back = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|tab| tab.id + 1 == ws.next_tab).map(|tab| tab.focused)).expect("a tab came back");
    assert_eq!(folder_of(cx, &scene.workspace, back), Some(scene.project.clone()), "it is in the project and not in the first folder");
    // The pane that came back is the program that was kept alive, which is in its session where it stood and has no line to begin with, or one that was begun again from the record, whose line
    // asks for that session: it is never one that asks for no session or another.
    let launch = scene.stand_in.launch_of(cx, &scene.workspace, back);
    assert!(launch.line.is_empty() || launch.resumes.as_deref() == Some(session.as_str()), "a pane that is begun again goes back to the session: {}", launch.line);
    assert!(scene.folder.join("idea.md").is_file());
}

#[gpui_kit::test]
fn the_thread_that_went_on_is_in_the_project_for_the_form_switch_too(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-switch", "Codex");
    let (begun, _session) = gone_on(cx, &scene);
    let cwd = scene.workspace.read_with(cx, |ws, cx| ws.panes[&begun].terminal.read(cx).cwd.clone());
    assert_eq!(cwd, Some(scene.project.clone()), "what the switch to the agent's own screen starts in is the project: the folder that the pane was made with");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_while_the_program_comes_up_leaves_no_program_and_no_pane_behind(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-tab-closed", "Codex");
    asked_since_last();
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    let ix = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.id == scene.tab).unwrap());
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    let asked = asked_since_last();
    assert!(asked.closed.contains(&begun), "the program that was begun is ended with the tab: {asked:?}");
    assert!(asked.replaced.is_empty(), "and took the place of nothing: {asked:?}");
    assert!(!panes_of(cx, &scene.workspace).contains(&begun), "it is never a pane of the window");
    assert!(StandIn::marked_in(&scene.project).is_empty(), "and nothing was done in the project");
}

#[gpui_kit::test]
fn a_tab_that_goes_while_the_folder_is_looked_at_begins_no_program(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-look-late", "Codex");
    asked_since_last();
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.continue_in_project(scene.tab, scene.project.clone(), window, cx))).expect("the window is open");
    let ix = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.id == scene.tab).unwrap());
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    look(cx, 2);
    let asked = asked_since_last();
    assert!(asked.started.is_empty(), "the answer of the look came to a pane that was gone: nothing was begun: {asked:?}");
    assert!(StandIn::marked_in(&scene.project).is_empty());
}

#[gpui_kit::test]
fn what_was_in_the_field_is_still_there_when_the_move_does_not_go_on_and_nothing_of_it_was_sent(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-draft-stays", "Codex");
    cx.run_until_parked();
    let chat = scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].chat.clone()).expect("the Thread shows its conversation");
    cx.update_window(scene.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("and then the tests", window, cx))).expect("the window is open");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Ends);
    look(cx, 4);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "the Thread stayed");
    let draft = scene.workspace.read_with(cx, |ws, cx| ws.panes[&scene.pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)));
    assert_eq!(draft.as_deref(), Some("and then the tests"), "the person's words are in the field of the Thread that stayed");
    assert_eq!(words_of(cx, &scene.workspace, scene.pane), spoke, "nothing was added to what was said");
    assert!(StandIn::marked_in(&scene.project).is_empty() && StandIn::marked_in(&scene.folder).is_empty(), "and nothing was sent");
}

#[gpui_kit::test]
fn nothing_is_looked_at_before_a_move_begins_or_after_it_is_over_and_a_look_is_a_beat_of_fifty_milliseconds(cx: &mut TestAppContext) {
    use super::thread_attach::LOOKS;
    let looks = || LOOKS.with(|looks| looks.get());
    let scene = scene(cx, "attach-looks", "Codex");
    let start = looks();
    look(cx, 20);
    assert_eq!(looks(), start, "a Thread that is only talked in is never looked at by this");
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    let begun_at = looks();
    look(cx, 20);
    let waiting = looks() - begun_at;
    assert!((15..=40).contains(&waiting), "while it comes up a look is made at the beat of 50 ms and not in a tight loop (twenty beats of 60 ms here): {waiting}");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on");
    let over = looks();
    look(cx, 40);
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    assert_eq!(looks(), over, "once the move is over nothing looks at anything any more");
}

#[gpui_kit::test]
fn a_grouping_that_the_tab_was_given_for_another_project_does_not_hold_it_where_it_went_and_the_same_projects_does(cx: &mut TestAppContext) {
    for (name, keeps) in [("attach-group-other", false), ("attach-group-same", true)] {
        let scene = scene(cx, name, "Codex");
        let group = if keeps { scene.project.clone() } else { scene.other.clone() };
        scene.workspace.update(cx, |ws, _| {
            let ix = ws.tabs.iter().position(|tab| tab.id == scene.tab).unwrap();
            ws.tabs[ix].kept_with = Some(group.clone());
        });
        let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
        scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
        look(cx, 3);
        assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "{name}: the Thread went on");
        let kept = scene.workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|tab| tab.id == scene.tab).and_then(|tab| tab.kept_with.clone()));
        assert_eq!(kept, keeps.then(|| scene.project.clone()), "{name}");
    }
}

// The proofs that the move is a real one for the program (its folder, its past, its next message) and what the move refuses on the way.
#[path = "thread_attach_proof_tests.rs"]
mod proof;

// The move through the changes of mind that a person has on the way (a page that is left, a pick that is given up for another, a try that fails and is tried again), and what the move does to the access.
#[path = "thread_attach_replay_tests.rs"]
mod replay;
