//! The line over the field of a Thread that offers the next step of git (`g1` to `g3`, `build95_git_where_the_thread_is`), in windows of GPUI's test
//! platform: a Thread in a folder of the test's own (real git, a throwaway repository, and for a push a bare repository of the test's own as
//! its remote; a stand-in `gh` that answers from files, so GitHub is never reached and the real `gh` is never run), and the window's own look
//! at the folder. What is pinned: the line is there after a turn that changed files that are not committed, with ONE text button, and not
//! where the folder is no repository, nothing was changed, the agent works, or the commit was handed on; the button is a door that already
//! exists (the Changes panel's commit, with the Thread's files in the next commit), never a git step of its own; it goes when the files
//! are committed or undone.
//!
//! This file is a child of `branch_window_tests` and uses its stand-ins (`scene`, `StandIn`, `until`, `show`).

use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::GitStep;

// ---- what a Thread that changed files has said ------------------------------------------------------------------------------------------

/// A turn of the Thread that edited each of `files` (paths from the folder), and ended.
fn edited(cwd: &Path, files: &[&str]) -> Vec<Event> {
    let mut said = vec![Event::User { text: "change the files".into(), queued: false, files: Vec::new() }];
    for (ix, name) in files.iter().enumerate() {
        let id = format!("edit-{ix}");
        let path = cwd.join(name).to_string_lossy().into_owned();
        said.push(Event::ToolBegan { id: id.clone(), title: format!("Editing {name}"), kind: "edit".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded {
            id,
            title: format!("Edited {name}"),
            ok: true,
            details: vec![Detail::File(path), Detail::Removed("old".into()), Detail::Added("new".into())],
            stopped: false,
        });
    }
    said.push(Event::Said { text: "Done.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

/// The Thread of `pane` is told what it did.
fn hear(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

/// Who commits in this repository, for the commits that the window itself makes (a runner has no identity of its own, and no hooks are wanted).
fn who(dir: &Path) {
    git(dir, &["config", "user.name", "Test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["config", "core.hooksPath", "/dev/null"]);
}

/// A repository on `main` with one commit (`a.txt`, `b.txt`), and `a.txt` changed in the folder, not committed.
fn dirty(name: &str) -> PathBuf {
    let dir = temp().join(format!("cursio-git-bar-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    who(&dir);
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    fs::write(dir.join("b.txt"), "other\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    fs::write(dir.join("a.txt"), "two\n").unwrap();
    dir
}

/// What the line says now: its step, or none.
fn step_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<GitStep> {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let said = ws.panes[&pane].chat.as_ref().map(|chat| chat.read(cx).changed_paths(cx)).unwrap_or_default();
        ws.git_view_of(pane, &said).bar.map(|bar| bar.step)
    })
}

/// Whether git has said how the folder of the Thread stands.
fn known(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> bool {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let said = ws.panes[&pane].chat.as_ref().map(|chat| chat.read(cx).changed_paths(cx)).unwrap_or_default();
        ws.git_view_of(pane, &said).known
    })
}

/// The files that git has in the next commit, as `git diff --cached --name-only` says.
fn staged(dir: &Path) -> Vec<String> {
    git(dir, &["diff", "--cached", "--name-only"]).lines().map(str::to_string).collect()
}

fn press_git(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    click(cx, scene.handle, "chat-git-", name);
    cx.run_until_parked();
}

/// One frame, and a moment of the wall clock: what is asked of git runs in a process of its own, which no frame waits for, so a loop that
/// waits for it gives it real time (a cold `git` takes long to start, the first time on a Mac).
fn beat(cx: &mut TestAppContext, scene: &Scene) {
    frame(cx, scene);
    std::thread::sleep(Duration::from_millis(25));
}

/// Frames until the line says `want` for the Thread (git is asked, and what it says comes back between frames).
fn until_step(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, want: Option<GitStep>) {
    for _ in 0..80 {
        beat(cx, scene);
        if step_of(cx, scene, pane) == want {
            return;
        }
    }
    panic!("the line says {:?} and not {want:?}", step_of(cx, scene, pane));
}

/// Frames until git has said how the folder of the Thread stands.
fn until_known(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    for _ in 0..80 {
        beat(cx, scene);
        if known(cx, scene, pane) {
            return;
        }
    }
    panic!("git never said how the folder stands");
}

/// A few frames more, for what must NOT come.
fn settle(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..8 {
        beat(cx, scene);
    }
}

fn drawn_line(cx: &mut TestAppContext, scene: &Scene) -> bool {
    spots(cx, scene.handle, "chat-git-").contains_key("chat-git-bar")
}

/// The subjects of the commits of the folder, newest first.
fn subjects(dir: &Path) -> Vec<String> {
    git(dir, &["log", "--format=%s"]).lines().map(str::to_string).collect()
}

// ---- g1: the line and Commit ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn after_a_turn_that_changed_files_the_line_offers_commit_and_a_press_puts_the_files_in_the_panels_commit(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g1-press"), dirty("press"));
    // A file that the Thread did not touch is not in its commit.
    fs::write(repo.join("c.txt"), "somebody else's\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));

    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    let names = show(cx, &scene, "chat-git-", "chat-git-bar");
    let (line, button) = (names["chat-git-bar"], names["chat-git-commit"]);
    assert!((button[3] - 24.0).abs() < 0.6, "the button is 24 points tall, a rung of the ladder: {button:?}");
    assert!(button[0] >= line[0] - 0.5 && button[0] + button[2] <= line[0] + line[2] + 0.5, "the button is in the line: {button:?} {line:?}");
    assert_eq!(names.keys().filter(|name| name.as_str() != "chat-git-bar").collect::<Vec<_>>(), ["chat-git-commit"], "ONE button: {names:?}");
    assert!(!drawn(cx, scene.handle, "chat-above-").iter().any(|name| name == "chat-above-commit"), "the old offer to ask the agent to commit is not said a second time");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.open), "the panel is shut until the button is pressed");

    press_git(cx, &scene, "chat-git-commit");
    for _ in 0..80 {
        beat(cx, &scene);
        if staged(&repo) == ["a.txt"] && cx.update(|cx| scene.workspace.read(cx).files.card.ship.bars.holds_nothing()) {
            break;
        }
    }

    assert_eq!(staged(&repo), ["a.txt"], "what the Thread changed is in the next commit, and nothing else");
    let (open, view, scope) = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        (ws.files.open, ws.files.card.view, ws.files.card.changes_scope)
    });
    assert!(open && view == card::View::Changes && scope == card::ReviewScope::Uncommitted, "the panel shows the commit: {open} {view:?} {scope:?}");
    let in_box = cx
        .update_window(scene.handle, |_, window, cx| {
            let ws = scene.workspace.read(cx);
            ws.files.card.ship.message.as_ref().is_some_and(|message| message.read(cx).focus_handle(cx).is_focused(window))
        })
        .expect("the window is open");
    assert!(in_box, "the keyboard is in the commit box");
    assert!(known(cx, &scene, PANE), "git has said how the folder stands");
    assert_eq!(step_of(cx, &scene, PANE), None, "the line does not ask twice for the same files");
    settle(cx, &scene);
    assert!(!drawn_line(cx, &scene), "and it is not drawn");

    // The commit is the panel's own: its box, its button's door.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let message = ws.files.card.ship.message.clone().expect("the commit box");
            message.update(cx, |message, cx| message.set_value("Change a.txt", window, cx));
            ws.ship_commit(window, cx);
        })
    })
    .expect("the window is open");
    for _ in 0..80 {
        beat(cx, &scene);
        if subjects(&repo).len() == 2 {
            break;
        }
    }
    assert_eq!(subjects(&repo), ["Change a.txt", "Start"]);
    assert_eq!(git(&repo, &["show", "--name-only", "--format=", "HEAD"]), "a.txt", "the commit holds the Thread's file alone");
    assert!(git(&repo, &["status", "--porcelain"]).contains("?? c.txt"), "what was not the Thread's is where it was");
    let _ = fs::remove_dir_all(&repo);
}

#[gpui_kit::test]
fn where_a_message_is_written_in_the_commit_box_already_the_press_commits_it(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g1-written"), dirty("written"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    // The panel is shown on the folder, and the message is written in the box (as `Write it for me` writes it).
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            ws.files.card.changes_scope = card::ReviewScope::Uncommitted;
            ws.card_open(card::View::Changes, window, cx);
        })
    })
    .expect("the window is open");
    for _ in 0..12 {
        beat(cx, &scene);
    }
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let message = ws.files.card.ship.message.clone().expect("the commit box");
            message.update(cx, |message, cx| message.set_value("Written for me", window, cx));
        })
    })
    .expect("the window is open");

    press_git(cx, &scene, "chat-git-commit");
    for _ in 0..80 {
        beat(cx, &scene);
        if subjects(&repo).len() == 2 {
            break;
        }
    }

    assert_eq!(subjects(&repo), ["Written for me", "Start"], "the message that was there is what is committed");
    assert!(staged(&repo).is_empty(), "nothing is left in the next commit");
    until_step(cx, &scene, PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[gpui_kit::test]
fn the_line_goes_when_the_files_are_committed_by_hand_or_undone(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g1-gone"), dirty("gone"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    assert!(show(cx, &scene, "chat-git-", "chat-git-bar").contains_key("chat-git-commit"));

    // Undone: the file is as it was committed, and the Thread says a line more, which is what makes the window look again.
    git(&repo, &["checkout", "--", "a.txt"]);
    hear(cx, &scene, PANE, &[Event::Said { text: "I put it back.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    until_step(cx, &scene, PANE, None);
    settle(cx, &scene);
    assert!(!drawn_line(cx, &scene), "no line where nothing waits");

    // Changed again, by another turn: the line comes back; committed by hand, it goes.
    fs::write(repo.join("a.txt"), "three\n").unwrap();
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    git(&repo, &["commit", "-q", "-am", "By hand"]);
    hear(cx, &scene, PANE, &[Event::Said { text: "Committed.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    until_step(cx, &scene, PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[gpui_kit::test]
fn the_line_stays_away_in_a_folder_that_is_no_repository_where_the_thread_changed_nothing_and_while_the_agent_works(cx: &mut TestAppContext) {
    // No repository: nothing is asked, nothing is said, and the old offer is still the one over the field.
    let (_gh, plain) = (StandIn::new("g1-away"), temp().join(format!("cursio-git-bar-plain-{}", std::process::id())));
    let _ = fs::remove_dir_all(&plain);
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join("a.txt"), "two\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &plain, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&plain, &["a.txt"]));
    settle(cx, &scene);
    assert!(!known(cx, &scene, PANE), "git has nothing to say of a folder that is no repository");
    assert_eq!(step_of(cx, &scene, PANE), None);
    assert!(!drawn_line(cx, &scene));
    let _ = fs::remove_dir_all(&plain);
}

#[gpui_kit::test]
fn a_turn_that_changed_nothing_that_is_uncommitted_has_no_line_and_a_turn_that_is_running_has_none_either(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g1-quiet"), dirty("quiet"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    // The Thread changed `b.txt`, which is committed as it is: git has files that are not committed, none of them the Thread's.
    hear(cx, &scene, PANE, &edited(&repo, &["b.txt"]));
    until_known(cx, &scene, PANE);
    assert_eq!(step_of(cx, &scene, PANE), None);
    settle(cx, &scene);
    assert!(!drawn_line(cx, &scene));

    // Now it did change `a.txt`: the line comes. And a new turn is begun: while it runs there is no line.
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    assert!(show(cx, &scene, "chat-git-", "chat-git-bar").contains_key("chat-git-commit"));
    hear(cx, &scene, PANE, &[Event::User { text: "and more".into(), queued: false, files: Vec::new() }, Event::Started]);
    settle(cx, &scene);
    assert!(!drawn_line(cx, &scene), "nothing is drawn while the agent works");
    let _ = fs::remove_dir_all(&repo);
}

#[gpui_kit::test]
fn on_a_detached_head_and_in_a_repository_with_no_commit_the_files_of_the_thread_are_still_offered(cx: &mut TestAppContext) {
    // Not a branch: git commits on a detached head all the same, and the line is only about the files.
    let (_gh, repo) = (StandIn::new("g1-detached"), dirty("detached"));
    git(&repo, &["checkout", "-q", "--detach"]);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    let _ = fs::remove_dir_all(&repo);
}

#[gpui_kit::test]
fn a_repository_with_no_commit_yet_offers_the_files_of_the_thread(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g1-unborn"), temp().join(format!("cursio-git-bar-unborn-{}", std::process::id())));
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    who(&repo);
    fs::write(repo.join("a.txt"), "first\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));

    press_git(cx, &scene, "chat-git-commit");
    for _ in 0..80 {
        beat(cx, &scene);
        if staged(&repo) == ["a.txt"] {
            break;
        }
    }
    assert_eq!(staged(&repo), ["a.txt"], "the first commit of a repository is made the same way");
    let _ = fs::remove_dir_all(&repo);
}
