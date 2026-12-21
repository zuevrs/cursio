//! The window's side of the chip that says where the work of a new Thread runs (`isolation.rs`): git looks at the folder of a Thread that is in its room and
//! tells it whether it has a choice, the choice is kept for the pane, and the first message with `New worktree` chosen makes the worktree and the Thread goes
//! on in it, or says why not, or stops at a Cancel. The panes are stand-ins on GPUI's test platform (a closed session, nothing is spawned): what the new pane
//! was told to run is what was typed into its shell, and a worktree is made by the real git in a repository of the test's own.

use super::*;
use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::process::Command;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a Thread of Claude Code is configured to be in these tests: a stand-in, never `npx`, never the real agent.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

/// A folder of its own in the temp folder: the one that holds the places of a test, to be removed at its end.
fn world(name: &str) -> PathBuf {
    // The temp folder of a Mac is a link (`/var` is `/private/var`): the places are told as the system tells them. `std`'s `canonicalize` tells them on Windows in the
    // long spelling (`\\?\C:\...`), which the worktree that the program makes is never in (it says `C:\...`, `os_fs::canonical`), so the folder of the tasks would be no
    // prefix of the folder of the worktree: the program's own way of saying a real path is used.
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("cursio-isolation-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// Git, asked in `dir`, with an identity of its own (a runner has none) and no signing.
fn git(dir: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .args(["-c", "user.name=cursio", "-c", "user.email=cursio@example.invalid", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

/// A repository at `dir` with a commit in it, so that a worktree can be made of it.
fn repo(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).expect("a folder");
    git(dir, &["init", "-q"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
    dir.to_path_buf()
}

/// A window with one tab, `pane`, a Thread of Claude Code that is up in `folder` and has said nothing: the room. Worktrees are made under `worktrees`.
fn scene(cx: &mut TestAppContext, pane: PaneId, folder: &Path, worktrees: &Path) -> Scene {
    scene_of(cx, &[pane], folder, worktrees)
}

/// `scene` for one tab of several panes side by side, each a Thread of its own in `folder`: the first is the one in front.
fn scene_of(cx: &mut TestAppContext, panes: &[PaneId], folder: &Path, worktrees: &Path) -> Scene {
    let (folder, worktrees, panes) = (folder.to_path_buf(), worktrees.to_path_buf(), panes.to_vec());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The scan of the window must not read the folders of the Mac the test runs on: it looks nowhere.
        ws.config.project_roots = vec![std::env::temp_dir().join("cursio-isolation-no-such-folder").display().to_string()];
        ws.projects.recents = projects::Recents::new(&[]);
        ws.config.worktree_dir = Some(worktrees.display().to_string());
        ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        // The agent that a new Thread of a door starts: a program that is on every machine, so that it is found, and one that nothing starts here.
        ws.config.own_acp = vec![crate::config::AcpAgentConfig { name: "Stand In".into(), command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() }];
        ws.config.default_chat_agent = Some("Stand In".into());
        tab_of(&mut ws, &panes, "work", window, cx);
        ws.active = 0;
        for (at, pane) in panes.into_iter().enumerate() {
            let hello = Event::Hello { who: "Claude Code".into(), cwd: folder.display().to_string(), ready: true, session: Some(format!("s{}", at + 1)) };
            ws.panes[&pane].terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Reset, hello], cx);
                terminal.cwd = Some(folder.clone());
                terminal.remember_chat_command(Some(STAND_IN.to_string()));
            });
            // The Thread has its view, as it has once the window has heard the pane say that it holds one.
            ws.chat_changed(pane, window, cx);
        }
        ws
    })
}

/// What the Thread in `pane` asks of the window, as the Thread does.
fn ask(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, choice: IsolationChoice) {
    let (_, handle, workspace) = scene;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.isolation_choose(pane, choice, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the window tells the Thread in `pane` that its chip says.
fn chip(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<Isolation> {
    cx.update(|cx| scene.2.read(cx).isolation_for(pane))
}

/// The pane that the tab in front holds now, and the folder that it runs in.
fn front(cx: &mut TestAppContext, scene: &Scene) -> (PaneId, Option<PathBuf>) {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let pane = ws.tabs[ws.active].focused;
        (pane, ws.panes[&pane].terminal.read(cx).cwd.clone())
    })
}

#[gpui_kit::test]
fn a_thread_in_a_repository_with_a_commit_is_told_it_has_a_choice_and_no_other_folder_is(cx: &mut TestAppContext) {
    let dir = world("look");
    let (app, plain, bare) = (repo(&dir.join("app")), dir.join("plain"), dir.join("bare"));
    git(&app, &["branch", "feature/room"]);
    std::fs::create_dir_all(&plain).expect("a folder");
    std::fs::create_dir_all(&bare).expect("a folder");
    git(&bare, &["init", "-q"]);
    let head = git(&app, &["symbolic-ref", "--short", "HEAD"]);
    for (pane, folder, has) in [(61, &app, true), (62, &plain, false), (63, &bare, false)] {
        let scene = scene(cx, pane, folder, &dir.join("tasks"));
        assert_eq!(chip(cx, &scene, pane), None, "{}: nothing is looked at before the Thread asks", folder.display());
        ask(cx, &scene, pane, IsolationChoice::Look);
        match (chip(cx, &scene, pane), has) {
            (Some(said), true) => {
                assert_eq!((said.project.as_str(), said.worktree, said.base, said.making.is_none()), ("app", false, 0, true), "{said:?}");
                assert_eq!(said.bases.first(), Some(&head), "the branch that is checked out is the first to make a worktree from: {said:?}");
                assert!(said.bases.contains(&"feature/room".to_string()), "and the others are offered: {said:?}");
            }
            (None, false) => {}
            (said, _) => panic!("{}: {said:?}", folder.display()),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_on_another_computer_is_never_told_it_has_a_choice(cx: &mut TestAppContext) {
    let dir = world("far");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 64, &app, &dir.join("tasks"));
    ask(cx, &scene, 64, IsolationChoice::Look);
    assert!(chip(cx, &scene, 64).is_some(), "a repository of this Mac has the choice");
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.machine = Some("studio-in-the-attic".to_string())));
    assert_eq!(chip(cx, &scene, 64), None, "a Thread that runs on another computer has none: a worktree is made on this Mac only");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_choices_are_kept_for_the_pane_and_go_with_it_when_the_pane_is_replaced(cx: &mut TestAppContext) {
    let dir = world("choices");
    let app = repo(&dir.join("app"));
    git(&app, &["branch", "feature/room"]);
    let scene = scene(cx, 65, &app, &dir.join("tasks"));
    ask(cx, &scene, 65, IsolationChoice::Look);
    ask(cx, &scene, 65, IsolationChoice::Worktree);
    ask(cx, &scene, 65, IsolationChoice::Base(1));
    let said = chip(cx, &scene, 65).expect("the choice");
    assert_eq!((said.worktree, said.base), (true, 1), "{said:?}");
    ask(cx, &scene, 65, IsolationChoice::Base(9));
    assert_eq!(chip(cx, &scene, 65).map(|said| said.base), Some(1), "a branch that is not in the list is no choice");
    // The agent of an empty Thread is switched: the pane is another and the choice is still the Thread's.
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.isolation_moved(65, 66)));
    assert_eq!(chip(cx, &scene, 65), None);
    assert_eq!(chip(cx, &scene, 66).map(|said| (said.worktree, said.base)), Some((true, 1)));
    // A pane that is gone is let go of.
    cx.update(|cx| scene.2.update(cx, |ws, cx| ws.isolation_forget(66, cx)));
    assert_eq!(chip(cx, &scene, 66), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_first_message_makes_the_worktree_and_the_thread_goes_on_in_it_with_the_message_held_for_the_agent(cx: &mut TestAppContext) {
    let dir = world("make");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 67, &app, &tasks);
    ask(cx, &scene, 67, IsolationChoice::Look);
    ask(cx, &scene, 67, IsolationChoice::Worktree);
    ask(cx, &scene, 67, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
    let (pane, folder) = front(cx, &scene);
    let folder = folder.expect("the new Thread has a folder");
    assert_ne!(pane, 67, "the Thread is in a pane of its own that replaced the one in the folder");
    assert!(folder.starts_with(&tasks) && folder.join(".git").exists(), "it runs in the worktree, which was made under the folder of the tasks: {}", folder.display());
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let terminal = ws.panes[&pane].terminal.read(cx);
        assert!(terminal.initial_command().unwrap_or_default().contains("standin-claude-acp"), "the same agent is started there: {:?}", terminal.initial_command());
        let chat = ws.panes[&pane].chat.as_ref().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), ["fix the build"], "the first message waits for the agent to be up there");
        assert!(ws.tabs[0].name.as_deref().is_some_and(|name| name.contains("fix")), "the tab is named after the task: {:?}", ws.tabs[0].name);
        assert_eq!(ws.isolation_for(pane), None, "the choice is spent: the room is behind the Thread");
        assert!(ws.panes[&pane].project.as_ref().is_some_and(|project| project.copy.is_some()), "the pane knows it is in a worktree");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_words_of_a_first_message_that_went_on_in_a_worktree_are_no_draft_of_the_pane_they_left(cx: &mut TestAppContext) {
    let dir = world("draft");
    let app = repo(&dir.join("app"));
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("isolation-first-message");
    let state = drafts.path().to_path_buf();
    let scene = scene(cx, 72, &app, &dir.join("tasks"));
    ask(cx, &scene, 72, IsolationChoice::Look);
    ask(cx, &scene, 72, IsolationChoice::Worktree);
    // The person typed the message and the Thread saved it as a draft, as it does a moment after a key. The words stay in the field until the worktree is there.
    let (_, handle, workspace) = &scene;
    let chat = cx.update(|cx| workspace.read(cx).panes[&72].chat.clone()).expect("the Thread of the room");
    handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("fix the build", window, cx))).expect("the window is open");
    cx.update(|cx| chat.read(cx).draft_save_now(cx));
    let (by_pane, by_session) = (["chat-pane::72".to_string()], ["chat-session::s1".to_string()]);
    assert!(crate::scrollsave::read_chat_draft_in(&state, &by_pane).is_some_and(|draft| draft.text == "fix the build"), "the words are a draft of the pane");
    assert!(crate::scrollsave::read_chat_draft_in(&state, &by_session).is_some_and(|draft| draft.text == "fix the build"), "and of its session");
    ask(cx, &scene, 72, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
    assert_ne!(front(cx, &scene).0, 72, "the Thread went on in a pane of its own");
    // They went on as the first message of that Thread: a draft that stayed would come back, unsent, in the pane that is given this number in the next window
    // of the same folder of data, and in a Thread that is given this session.
    assert_eq!(crate::scrollsave::read_chat_draft_in(&state, &by_pane), None, "the pane that was left keeps no draft");
    assert_eq!(crate::scrollsave::read_chat_draft_in(&state, &by_session), None, "and its session keeps none");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn dictated_words_that_a_send_word_ended_are_the_first_message_of_the_worktree_and_the_window_can_answer_for_them_while_they_go(cx: &mut TestAppContext) {
    let dir = world("dictated");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 74, &app, &tasks);
    ask(cx, &scene, 74, IsolationChoice::Look);
    ask(cx, &scene, 74, IsolationChoice::Worktree);
    let (_, handle, workspace) = &scene;
    // The keyboard is in the Thread, as it is for a person who has gone to it.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.voice_show(74, window, cx))).expect("the window is open");
    cx.run_until_parked();
    // The key goes down with the keyboard in the Thread; the last words come with a send word on them, and the window hands them over inside its own update of the pane. The first
    // message asks that same window where the work will run (the chip's answer), which it cannot give while it is being updated: the send must wait for the update to end.
    let seat = handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.dictation_begins(1, window, cx)))
        .expect("the window is open")
        .expect("a pane has the keyboard");
    let said = crate::chat_ui::Dictated { words: "fix the build".into(), literal: "fix the build send".into(), send: true };
    let arrived = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.dictation_arrives(&seat, true, &said, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(arrived, crate::workspace::dictation_target::Arrival::Sent);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 74, "the Thread went on in a pane of its own: the first message was sent");
    assert!(folder.is_some_and(|folder| folder.starts_with(&tasks)), "in the worktree that its words asked for");
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), ["fix the build"], "the first message is the words without the send word");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_worktree_that_cannot_be_made_says_why_and_the_thread_stays_where_it_was_with_the_chip_as_it_was(cx: &mut TestAppContext) {
    let dir = world("fail");
    let app = repo(&dir.join("app"));
    // The folder of the tasks is under a file: nothing can be made in it.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, "a file").expect("a file");
    let scene = scene(cx, 68, &app, &blocked.join("tasks"));
    ask(cx, &scene, 68, IsolationChoice::Look);
    ask(cx, &scene, 68, IsolationChoice::Worktree);
    ask(cx, &scene, 68, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
    let (pane, folder) = front(cx, &scene);
    assert_eq!((pane, folder.as_deref()), (68, Some(app.as_path())), "the Thread is in its pane and its folder still");
    let said = chip(cx, &scene, 68).expect("the chip is there");
    // Mended to the new fact: a refusal holds the making at git's step, with Retry and Cancel, where it used to let go of it (`tests/git_stop.rs` has the rest).
    assert!(said.worktree && said.making.as_ref().and_then(|making| making.halt.as_ref()).is_some_and(|halt| halt.git && halt.retry), "New worktree is still what is chosen and the making is held at the refusal: {said:?}");
    let note = cx.update(|cx| scene.2.read(cx).panes[&68].note.as_ref().map(|note| (note.text.clone(), note.bad)));
    assert!(note.as_ref().is_some_and(|(text, bad)| *bad && !text.is_empty()), "the Thread says why, in a line of its own: {note:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn cancel_before_git_began_makes_nothing_and_the_thread_is_back_in_its_field_with_the_chip_as_it_was(cx: &mut TestAppContext) {
    let dir = world("cancel");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 69, &app, &tasks);
    ask(cx, &scene, 69, IsolationChoice::Look);
    ask(cx, &scene, 69, IsolationChoice::Worktree);
    // The press and the Cancel come before the job has run: it is asked to stop first, and nothing is made.
    let (_, handle, workspace) = &scene;
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                kept.borrow_mut().push(words.clone());
            }
        })
    });
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(69, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() }, window, cx);
                let making = ws.isolation_for(69).and_then(|said| said.making).expect("the worktree is being made");
                assert_eq!(making.words, "Making the worktree");
                ws.isolation_choose(69, IsolationChoice::Cancel, window, cx);
                let stopping = ws.isolation_for(69).and_then(|said| said.making).expect("still waiting for the job");
                assert!(stopping.stopping && stopping.words.starts_with("Stopping"), "{stopping:?}");
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let said = chip(cx, &scene, 69).expect("the chip is there");
    assert!(said.worktree && said.making.is_none(), "back in the field with New worktree as it was: {said:?}");
    assert_eq!(front(cx, &scene).0, 69, "the Thread was not moved");
    assert!(!tasks.exists(), "nothing was made");
    assert!(told.borrow().iter().any(|words| words == "Stopped: nothing was made."), "{:?}", told.borrow());
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_line_under_the_field_while_a_worktree_is_made_or_stopped_is_said_in_the_language_of_the_window(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let dir = world("words");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 80, &app, &tasks);
    ask(cx, &scene, 80, IsolationChoice::Look);
    ask(cx, &scene, 80, IsolationChoice::Worktree);
    let (_, handle, workspace) = &scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(80, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() }, window, cx);
                let making = ws.isolation_for(80).and_then(|said| said.making).expect("the worktree is being made");
                assert_eq!(making.words, crate::i18n::text(ISOLATION_MAKING));
                assert_ne!(making.words, ISOLATION_MAKING, "the table has the words of the window for it");
                ws.isolation_choose(80, IsolationChoice::Cancel, window, cx);
                let stopping = ws.isolation_for(80).and_then(|said| said.making).expect("still waiting for the job");
                assert_eq!(stopping.words, crate::i18n::text(STOPPING_GIT));
                assert_ne!(stopping.words, STOPPING_GIT, "the table has the words of the window for it");
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_pane_closed_while_its_worktree_is_made_leaves_no_worktree_that_nobody_was_told_of(cx: &mut TestAppContext) {
    let dir = world("closed");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 70, &app, &tasks);
    ask(cx, &scene, 70, IsolationChoice::Look);
    ask(cx, &scene, 70, IsolationChoice::Worktree);
    let (_, handle, workspace) = &scene;
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                kept.borrow_mut().push(words.clone());
            }
        })
    });
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(70, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() }, window, cx);
                // The pane is closed with the job at work: it is asked to stop, and it goes on alone to its end.
                ws.isolation_forget(70, cx);
                assert!(ws.isolation_for(70).is_none(), "nothing is kept for a pane that is gone");
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    // How far git had come when the Cancel was heard is not the test's to say: either nothing was made, or what was made is told of at the foot of the window.
    let (made, said) = (tasks.exists(), told.borrow().iter().any(|words| words == CANCELLED));
    assert_eq!(made, said, "a worktree that was made is told of, and none is made that is not: made {made}, told {:?}", told.borrow());
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a Task says of itself before it makes anything (`fix377_worktree_is_a_choice`). With `task_worktree` not said (`ask`, what every Task did before the
/// setting) the chip is on and its words say that a copy of the project is made and where; `never` starts the Task in the folder with the chip off and makes
/// nothing; `always` keeps the worktree on and gives the Thread no chip to turn it off. The first Task of a window that has not said it says, in a line of its own,
/// that a copy is made, and the second says nothing, and what was said is what the layout file keeps for the next window.
#[gpui_kit::test]
fn a_task_says_where_it_will_work(cx: &mut TestAppContext) {
    let dir = world("says");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let told = |cx: &mut TestAppContext, scene: &Scene| cx.update(|cx| scene.2.read(cx).state(cx).task_worktree_told);
    {
        let scene = scene(cx, 76, &app, &tasks);
        // Where the copies of this project go when the config says `tasks`: the folder of the project in it, as the chip writes it (`~` for the home folder). Said once the window is
        // there: the window takes a home of its own (a throwaway one, `probe::lock_window`) and writes the chip with that one, so the home that this reads is the same. Read before it,
        // it was the real home, and the temp folder of a Windows is under that one (the folder of a Mac is not): the path began with `~` here, and the chip had the whole path.
        let holder = worktree::shown(&tasks.join("app"), crate::procinfo::home().as_deref());
        assert!(!told(cx, &scene), "a window of a layout that has not said it");
        let (answer, first) = doors::door(cx, &scene, None, None);
        assert_eq!(answer, Ok(()));
        let said = chip(cx, &scene, first).expect("git looked at the folder, and it is a repository");
        assert!(said.worktree && !said.fixed, "nothing said: the chip is on, and it is a chip that can be turned off: {said:?}");
        // Mended to the new fact: the chip says the way and no more, and where the copy goes is told to the menu, which says it as a dim line under its rows (`kept_line`).
        let words = said.chip_words();
        assert!(words.starts_with("New worktree") && !words.contains(&holder), "the chip says the way, and the place is not in it: {words}");
        assert_eq!(said.kept_in.as_deref(), Some(holder.as_str()), "the place is told to the menu");
        assert!(said.note_stands(), "the first Task says in a line of its own that a copy is made: {said:?}");
        // Mended to the new fact (b1474): the window counts the line as said when the Thread has it in a frame (`NoteDrawn`), and no longer at the moment that it decides that the
        // Thread is to say it, so a pane too low for the line is not counted as having said it. The Thread of this scene is not looked at here, and it is told of by hand, as it
        // tells the window itself; `said.rs` has the Thread drawn at the sizes that have the room and at those that have none.
        ask(cx, &scene, first, IsolationChoice::NoteDrawn);
        assert!(told(cx, &scene), "and the window remembers that it was said, for the layout file");
        let (_, second) = doors::door(cx, &scene, None, None);
        let said = chip(cx, &scene, second).expect("the second Task");
        // Mended to the new fact: the place is no part of the chip's words, it is what the menu says under its rows.
        assert!(said.worktree && said.kept_in.as_deref() == Some(holder.as_str()), "the second Task has the chip as the first has it: {said:?}");
        assert!(!said.note_stands(), "and says nothing: the line is said once");
    }
    {
        let scene = scene(cx, 77, &app, &tasks);
        cx.update(|cx| scene.2.update(cx, |ws, _| ws.config.task_worktree = crate::config::TaskWorktree::Never));
        let (answer, pane) = doors::door(cx, &scene, Some("fix the build"), None);
        assert_eq!(answer, Ok(()));
        let said = chip(cx, &scene, pane).expect("git looked at the folder");
        assert!(!said.worktree && !said.fixed, "`never`: the Task starts in the folder, with the chip there to turn a worktree on for it: {said:?}");
        assert_eq!(said.chip_words(), "In this folder");
        assert!(!said.note_stands() && !told(cx, &scene), "no copy is made, so nothing is said and nothing is remembered: {said:?}");
        assert!(!tasks.exists(), "and nothing is made");
    }
    {
        let scene = scene(cx, 78, &app, &tasks);
        cx.update(|cx| scene.2.update(cx, |ws, _| ws.config.task_worktree = crate::config::TaskWorktree::Always));
        let (answer, pane) = doors::door(cx, &scene, None, None);
        assert_eq!(answer, Ok(()));
        let said = chip(cx, &scene, pane).expect("git looked at the folder");
        assert!(said.worktree && said.fixed, "`always`: the worktree is on and the Thread has no chip to turn it off: {said:?}");
        assert!(!said.note_stands() && !told(cx, &scene), "a person who said it once for every Task is told nothing of what they said: {said:?}");
    }
    {
        let scene = scene(cx, 79, &app, &tasks);
        cx.update(|cx| scene.2.update(cx, |ws, _| ws.isolation = State::from_state(true)));
        assert!(told(cx, &scene), "a layout that has said it keeps it");
        let (_, pane) = doors::door(cx, &scene, None, None);
        let said = chip(cx, &scene, pane).expect("git looked at the folder");
        assert!(said.worktree && !said.note_stands(), "a window that begins with the line said does not say it at its first Task: {said:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

mod doors;
mod said;
mod made_command;
mod halt;
mod existing;
mod git_stop;
mod git_resume;
#[cfg(unix)]
mod recover;
#[cfg(unix)]
mod restart_process;
#[cfg(unix)]
mod late_refusal;
#[cfg(unix)]
mod silent_retry;
#[cfg(unix)]
mod moved_retry;
