//! The line over the field of a Thread that offers the next step of git (`g1` to `g3`, `build95_git_where_the_thread_is`), in windows of GPUI's test
//! platform: a Thread in a folder of the test's own (real git, a throwaway repository, and for a push a bare repository of the test's own as
//! its remote; a stand-in `gh` that answers from files, so GitHub is never reached and the real `gh` is never run), and the window's own look
//! at the folder. What is pinned: the line is there after a turn that changed files that are not committed, with ONE text button, and not
//! where the folder is no repository, nothing was changed, the agent works, or the commit was handed on; the button is a door that already
//! exists (the Changes panel's commit, with the Thread's files in the next commit), never a git step of its own; it goes when the files
//! are committed or undone. `Push` is there when nothing waits to be committed and the branch is ahead of what it follows (or has none and
//! a remote that GitHub knows), pushes by the panel's own guards and command, and goes when it is pushed; never for a branch that has fallen
//! behind, a detached head or a folder with no remote.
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
pub(super) fn hear(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, events: &[Event]) {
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
#[cfg(unix)]
pub(super) fn dirty(name: &str) -> PathBuf {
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
#[cfg(unix)]
fn staged(dir: &Path) -> Vec<String> {
    git(dir, &["diff", "--cached", "--name-only"]).lines().map(str::to_string).collect()
}

#[cfg(unix)]
pub(super) fn press_git(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    // The line is the chip of the changes in the row over the field (build125). Where the row has no room for the line (a narrow window) the chip of the
    // changes is behind `+N`: its card is opened first, and the line is in it.
    if drawn(cx, scene.handle, "chat-git-").is_empty() {
        click(cx, scene.handle, "chat-foot-chip-", "chat-foot-chip-more");
        frame(cx, scene);
    }
    click(cx, scene.handle, "chat-git-", name);
    cx.run_until_parked();
}

/// One frame, and a moment of the wall clock: what is asked of git runs in a process of its own, which no frame waits for, so a loop that
/// waits for it gives it real time (a cold `git` takes long to start, the first time on a Mac).
pub(super) fn beat(cx: &mut TestAppContext, scene: &Scene) {
    frame(cx, scene);
    std::thread::sleep(Duration::from_millis(25));
}

/// Frames until the line says `want` for the Thread (git is asked, and what it says comes back between frames).
#[cfg(unix)]
pub(super) fn until_step(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, want: Option<GitStep>) {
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
#[cfg(unix)]
fn subjects(dir: &Path) -> Vec<String> {
    git(dir, &["log", "--format=%s"]).lines().map(str::to_string).collect()
}

// ---- g1: the line and Commit ---------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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

// ---- g2: Push ------------------------------------------------------------------------------------------------------------------------------

/// A repository on `main` that follows a bare repository of the test's own, with its one commit pushed: `(repository, remote)`.
pub(super) fn published(name: &str) -> (PathBuf, PathBuf) {
    let base = temp().join(format!("cursio-git-bar-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let (repo, remote) = (base.join("repo"), base.join("remote.git"));
    fs::create_dir_all(&repo).unwrap();
    git(&base, &["init", "-q", "--bare", "-b", "main", "remote.git"]);
    git(&repo, &["init", "-q", "-b", "main"]);
    who(&repo);
    fs::write(repo.join("a.txt"), "one\n").unwrap();
    fs::write(repo.join("b.txt"), "other\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "Start"]);
    git(&repo, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&repo, &["push", "-q", "-u", "origin", "main"]);
    (repo, remote)
}

/// A commit of `a.txt` in the folder, as the agent would have made it (committed: what the Thread changed is not waiting any more).
pub(super) fn commit_a(repo: &Path, text: &str, subject: &str) {
    fs::write(repo.join("a.txt"), text).unwrap();
    git(repo, &["commit", "-q", "-am", subject]);
}

/// The subjects of the commits of `branch` on the remote, newest first, or none where it has no such branch.
#[cfg(unix)]
pub(super) fn on_remote(remote: &Path, branch: &str) -> Vec<String> {
    let out = std::process::Command::new("git").arg("-C").arg(remote).args(["log", "--format=%s", branch]).output().expect("git runs");
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

/// What the line says now, whole: its step and its words.
#[cfg(unix)]
fn bar_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<(GitStep, String, bool)> {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let said = ws.panes[&pane].chat.as_ref().map(|chat| chat.read(cx).changed_paths(cx)).unwrap_or_default();
        ws.git_view_of(pane, &said).bar.map(|bar| (bar.step, bar.words, bar.busy))
    })
}

/// What the pane says in its note now, with whether it is a trouble.
#[cfg(unix)]
pub(super) fn note_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| scene.workspace.read(cx).panes[&pane].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_that_is_ahead_of_what_it_follows_offers_push_and_a_press_pushes_by_the_panels_own_door(cx: &mut TestAppContext) {
    let (_gh, (repo, remote)) = (StandIn::new("g2-ahead"), published("ahead"));
    commit_a(&repo, "two\n", "Change a");
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));

    until_step(cx, &scene, PANE, Some(GitStep::Push));
    assert_eq!(bar_of(cx, &scene, PANE), Some((GitStep::Push, "1 commit not pushed".to_string(), false)));
    let names = show(cx, &scene, "chat-git-", "chat-git-bar");
    assert!((names["chat-git-push"][3] - 24.0).abs() < 0.6, "the button is 24 points tall: {names:?}");
    assert_eq!(names.keys().filter(|name| name.as_str() != "chat-git-bar").collect::<Vec<_>>(), ["chat-git-push"], "ONE button: {names:?}");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.open), "nothing opens for a push");
    assert_eq!(on_remote(&remote, "main"), ["Start"], "nothing is pushed before the press");

    press_git(cx, &scene, "chat-git-push");
    for _ in 0..80 {
        beat(cx, &scene);
        if on_remote(&remote, "main").len() == 2 {
            break;
        }
    }
    assert_eq!(on_remote(&remote, "main"), ["Change a", "Start"], "the commit is on the remote");
    until_step(cx, &scene, PANE, None);
    settle(cx, &scene);
    assert!(!drawn_line(cx, &scene), "pushed: the line is gone");
    let (note, bad) = note_of(cx, &scene, PANE).expect("the pane says what was done");
    assert_eq!((note.as_str(), bad), ("Pushed main to origin", false), "in the words of the panel's own push");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_of_its_own_with_nothing_to_follow_is_pushed_for_the_first_time_and_follows_the_remote_after_it(cx: &mut TestAppContext) {
    let (_gh, (repo, remote)) = (StandIn::new("g2-first"), published("first"));
    git(&repo, &["checkout", "-q", "-b", "feature"]);
    commit_a(&repo, "two\n", "Change a");
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));

    until_step(cx, &scene, PANE, Some(GitStep::Push));
    assert_eq!(bar_of(cx, &scene, PANE), Some((GitStep::Push, "Not pushed yet".to_string(), false)));
    assert!(on_remote(&remote, "feature").is_empty());

    press_git(cx, &scene, "chat-git-push");
    for _ in 0..80 {
        beat(cx, &scene);
        if on_remote(&remote, "feature").len() == 2 {
            break;
        }
    }
    assert_eq!(on_remote(&remote, "feature"), ["Change a", "Start"]);
    assert_eq!(git(&repo, &["rev-parse", "--abbrev-ref", "feature@{u}"]), "origin/feature", "the first push says what the branch follows, as the panel's does");
    let (note, bad) = note_of(cx, &scene, PANE).expect("the pane says what was done");
    assert_eq!((note.as_str(), bad), ("Pushed feature to origin, and it follows it now", false));
    // Pushed, and GitHub knows no pull request for it: the line goes on to the next step (g3 moved this: it said nothing before it).
    until_step(cx, &scene, PANE, Some(GitStep::CreatePullRequest));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

/// A quiet folder is read again for its commits and for GitHub every two minutes; a commit that the line has just seen made is no reason to
/// wait that long, or the line would not say `Push` for a while after the commit that is the reason for it (found with the script, where the
/// panel's own Commit was pressed and the line stayed without a word for the 20 seconds that the script waited).
#[cfg(unix)]
#[gpui_kit::test]
fn a_commit_that_the_line_sees_made_brings_the_next_read_of_the_commits_forward(cx: &mut TestAppContext) {
    let (_gh, (repo, _remote)) = (StandIn::new("g2-soon"), published("soon"));
    git(&repo, &["checkout", "-q", "-b", "feature"]);
    fs::write(repo.join("a.txt"), "two\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    // How long until the folder is read for its commits again.
    let wait = |cx: &mut TestAppContext| -> Option<Duration> {
        cx.update(|cx| {
            let ws = scene.workspace.read(cx);
            let root = ws.branch_folder_of(PANE)?;
            ws.files.card.ship.folders.get(&root)?.watcher.next_in(std::time::Instant::now())
        })
    };
    for _ in 0..80 {
        beat(cx, &scene);
        if wait(cx).is_some_and(|left| left > Duration::from_secs(60)) {
            break;
        }
    }
    assert!(wait(cx).is_some_and(|left| left > Duration::from_secs(60)), "the folder was read once, and the next read is a quiet folder's: {:?}", wait(cx));

    git(&repo, &["commit", "-q", "-am", "Change a"]);
    hear(cx, &scene, PANE, &[Event::Said { text: "Committed.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    for _ in 0..80 {
        beat(cx, &scene);
        if wait(cx).is_some_and(|left| left <= Duration::from_secs(15)) {
            break;
        }
    }
    assert!(wait(cx).is_some_and(|left| left <= Duration::from_secs(15)), "the branch moved to a commit the line had not seen: the commits are read within 15 s, not 2 min: {:?}", wait(cx));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn nothing_is_offered_to_push_where_files_wait_to_be_committed_or_the_branch_is_up_to_date_or_has_fallen_behind(cx: &mut TestAppContext) {
    let (_gh, (repo, remote)) = (StandIn::new("g2-none"), published("none"));
    // Up to date, and the Thread changed a file that is committed and pushed: nothing is waited for.
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_known(cx, &scene, PANE);
    settle(cx, &scene);
    assert_eq!(step_of(cx, &scene, PANE), None, "up to date: nothing to push");

    // A commit that is not pushed AND a file that is not committed: the commit comes first, and no push beside it.
    commit_a(&repo, "two\n", "Change a");
    fs::write(repo.join("b.txt"), "changed\n").unwrap();
    hear(cx, &scene, PANE, &edited(&repo, &["b.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    settle(cx, &scene);
    assert!(!spots(cx, scene.handle, "chat-git-").contains_key("chat-git-push"), "one button at a time");
    git(&repo, &["checkout", "--", "b.txt"]);
    hear(cx, &scene, PANE, &[Event::Said { text: "Put it back.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    until_step(cx, &scene, PANE, Some(GitStep::Push));

    // The remote moved on (another clone pushed a commit) and this branch has one that the remote does not: behind AND ahead. Git would
    // refuse the push and the panel pulls first, so the line offers none.
    let other = repo.parent().unwrap().join("other");
    git(repo.parent().unwrap(), &["clone", "-q", remote.to_str().unwrap(), "other"]);
    who(&other);
    fs::write(other.join("c.txt"), "from the other clone\n").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "-q", "-m", "Elsewhere"]);
    git(&other, &["push", "-q", "origin", "main"]);
    git(&repo, &["fetch", "-q", "origin"]);
    hear(cx, &scene, PANE, &[Event::Said { text: "Fetched.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    until_step(cx, &scene, PANE, None);
    settle(cx, &scene);
    assert!(!drawn_line(cx, &scene), "behind the remote: no push is offered");
    assert_eq!(on_remote(&remote, "main"), ["Elsewhere", "Start"], "and nothing was pushed");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

// A window test makes ONE window: the lock that serialises them is held until the test ends, so a second `scene` in a test never returns.

#[cfg(unix)]
#[gpui_kit::test]
fn a_detached_head_is_not_offered_a_push(cx: &mut TestAppContext) {
    // The panel's own guard says "HEAD is not on a branch", and the line offers nothing.
    let (_gh, (repo, _remote)) = (StandIn::new("g2-detached"), published("detached-push"));
    commit_a(&repo, "two\n", "Change a");
    git(&repo, &["checkout", "-q", "--detach"]);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_known(cx, &scene, PANE);
    settle(cx, &scene);
    assert_eq!(step_of(cx, &scene, PANE), None, "a detached head has no branch to push");
    assert!(!drawn_line(cx, &scene));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_whose_remote_github_does_not_know_is_offered_no_first_push_but_a_branch_that_follows_something_is_pushed_as_ever(cx: &mut TestAppContext) {
    // gh says that the folder has no remote of its kind: the first push of a branch of its own waits, and a push of a branch that follows
    // something does not need to ask GitHub at all.
    let (gh, (repo, remote)) = (StandIn::new("g2-no-remote"), published("noremote"));
    fs::write(gh.dir.join("view-err"), "no git remotes found").unwrap();
    git(&repo, &["checkout", "-q", "-b", "feature"]);
    commit_a(&repo, "two\n", "Change a");
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_known(cx, &scene, PANE);
    settle(cx, &scene);
    assert_eq!(step_of(cx, &scene, PANE), None, "no remote that GitHub knows: no first push is offered");
    assert!(on_remote(&remote, "feature").is_empty());
    git(&repo, &["push", "-q", "-u", "origin", "feature"]);
    commit_a(&repo, "three\n", "Change a again");
    hear(cx, &scene, PANE, &[Event::Said { text: "More.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    until_step(cx, &scene, PANE, Some(GitStep::Push));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_push_the_remote_refuses_is_said_in_words_and_the_line_stays_to_try_again(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (_gh, (repo, remote)) = (StandIn::new("g2-refused"), published("refused"));
    let hook = remote.join("hooks").join("pre-receive");
    fs::write(&hook, "#!/bin/sh\necho 'no pushes today' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    commit_a(&repo, "two\n", "Change a");
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Push));

    press_git(cx, &scene, "chat-git-push");
    for _ in 0..80 {
        beat(cx, &scene);
        if note_of(cx, &scene, PANE).is_some() {
            break;
        }
    }
    let (note, bad) = note_of(cx, &scene, PANE).expect("the pane says what went wrong");
    assert!(bad && !note.is_empty() && !note.contains("os error"), "a trouble, in words: {note:?}");
    assert_eq!(on_remote(&remote, "main"), ["Start"], "nothing reached the remote");
    until_step(cx, &scene, PANE, Some(GitStep::Push));
    assert!(show(cx, &scene, "chat-git-", "chat-git-bar").contains_key("chat-git-push"), "the button is still there, to try again");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[gpui_kit::test]
fn the_word_of_a_push_under_way_is_the_panels_own(cx: &mut TestAppContext) {
    // The line says `Pushing…` while the push runs, in the word of the button that the panel has for it, and has no button then.
    let words = crate::workspace::ship::Do::Push { first: false }.doing();
    let busy = crate::chat_ui::git_plan(&crate::chat_ui::GitFacts { pushing: true, pushable: true, follows: true, ahead: 1, touched: true, ..Default::default() }).expect("a line");
    assert_eq!(busy.words, words);
    assert!(busy.busy);
    let _ = cx;
}

// ---- g3: Create pull request --------------------------------------------------------------------------------------------------------------

/// A repository whose branch `feature` is pushed (it follows `origin/feature`) with one commit of its own: `(repository, remote)`.
fn pushed_feature(name: &str) -> (PathBuf, PathBuf) {
    let (repo, remote) = published(name);
    git(&repo, &["checkout", "-q", "-b", "feature"]);
    commit_a(&repo, "two\n", "Change a");
    git(&repo, &["push", "-q", "-u", "origin", "feature"]);
    (repo, remote)
}

/// The words in the line of the agent for the Thread of `pane`.
#[cfg(unix)]
pub(super) fn said_in_the_line(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> String {
    cx.update(|cx| scene.workspace.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pushed_branch_with_no_pull_request_offers_the_sheet_and_the_press_opens_it_and_makes_nothing(cx: &mut TestAppContext) {
    let (gh, (repo, _remote)) = (StandIn::new("g3-sheet"), pushed_feature("sheet"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));

    until_step(cx, &scene, PANE, Some(GitStep::CreatePullRequest));
    assert_eq!(bar_of(cx, &scene, PANE), Some((GitStep::CreatePullRequest, "No pull request yet".to_string(), false)));
    let names = show(cx, &scene, "chat-git-", "chat-git-bar");
    assert!((names["chat-git-pr"][3] - 24.0).abs() < 0.6, "the button is 24 points tall: {names:?}");
    assert_eq!(names.keys().filter(|name| name.as_str() != "chat-git-bar").collect::<Vec<_>>(), ["chat-git-pr"], "ONE button: {names:?}");
    // The chain is the place where the Thread works and has no pull request to show where the line offers the sheet, so it stands there: the offer is said once, by the line.
    assert!(drawn(cx, scene.handle, "chat-above-").iter().any(|name| name == "chat-above-branch"), "the chain stands where the line offers the sheet");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.open), "the panel is shut until the button is pressed");

    press_git(cx, &scene, "chat-git-pr");
    for _ in 0..80 {
        beat(cx, &scene);
        if cx.update(|cx| scene.workspace.read(cx).files.card.ship.sheet.is_some()) {
            break;
        }
    }
    let (sheet, open, view) = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        (ws.files.card.ship.sheet.is_some(), ws.files.open, ws.files.card.view)
    });
    assert!(sheet && open && view == card::View::Changes, "the sheet of the panel is open over the panel: {sheet} {open} {view:?}");
    settle(cx, &scene);
    assert!(!gh.calls().iter().any(|call| call.starts_with("pr create")), "nothing is made by the press: {:?}", gh.calls());

    // The sheet put away, nothing was made: the line still offers it.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.ship_close_sheet(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(step_of(cx, &scene, PANE), Some(GitStep::CreatePullRequest));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn where_a_pull_request_exists_the_line_is_gone_and_the_chip_says_how_it_stands(cx: &mut TestAppContext) {
    let (gh, (repo, _remote)) = (StandIn::new("g3-exists"), pushed_feature("exists"));
    gh.view(&view_of(7, "feature", "MERGEABLE", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    // What the chip says of the pull request is the sign that GitHub has answered (the chain itself is drawn before it).
    for _ in 0..80 {
        beat(cx, &scene);
        if cx.update(|cx| scene.workspace.read(cx).branch_chip_of(PANE).is_some()) {
            break;
        }
    }
    assert!(drawn(cx, scene.handle, "chat-above-").iter().any(|name| name == "chat-above-branch"), "the chip says where the pull request stands");
    assert_eq!(step_of(cx, &scene, PANE), None, "a pull request exists: nothing is offered");
    assert!(!drawn_line(cx, &scene));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[gpui_kit::test]
fn where_gh_is_missing_no_pull_request_is_offered_though_the_branch_is_pushed(cx: &mut TestAppContext) {
    let (_no_gh, (repo, _remote)) = (NoGh::new(), pushed_feature("no-gh"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_known(cx, &scene, PANE);
    settle(cx, &scene);
    assert_eq!(step_of(cx, &scene, PANE), None, "gh cannot be asked: no sheet is offered that would only say so");
    assert!(!drawn_line(cx, &scene));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn where_there_is_no_room_for_the_panel_the_press_fills_the_line_of_the_agent_as_the_chip_does_and_sends_nothing(cx: &mut TestAppContext) {
    let (gh, (repo, _remote)) = (StandIn::new("g3-narrow"), pushed_feature("narrow"));
    let scene = scene(cx, (360.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::CreatePullRequest));
    assert_eq!(said_in_the_line(cx, &scene, PANE), "");

    press_git(cx, &scene, "chat-git-pr");
    let said = said_in_the_line(cx, &scene, PANE);
    assert!(said.to_lowercase().contains("pull request"), "the agent is asked, in the line, for the pull request: {said:?}");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.sheet.is_some()), "there is no panel for a sheet to stand over");
    assert!(!gh.calls().iter().any(|call| call.starts_with("pr create")));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_tag_that_is_named_like_the_branch_does_not_stop_the_push_or_the_offer_that_comes_after_it(cx: &mut TestAppContext) {
    // `feature` is a branch AND a tag, on the older commit: a name that git has to be told apart (`refs/heads/`).
    let (_gh, (repo, remote)) = (StandIn::new("g3-tagged"), published("tagged"));
    git(&repo, &["checkout", "-q", "-b", "feature"]);
    git(&repo, &["tag", "feature", "main"]);
    commit_a(&repo, "two\n", "Change a");
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Push));

    press_git(cx, &scene, "chat-git-push");
    for _ in 0..80 {
        beat(cx, &scene);
        if !on_remote(&remote, "refs/heads/feature").is_empty() {
            break;
        }
    }
    assert_eq!(on_remote(&remote, "refs/heads/feature"), ["Change a", "Start"], "the branch went, not the tag");
    until_step(cx, &scene, PANE, Some(GitStep::CreatePullRequest));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

// ---- g4: /stage and /commit ----------------------------------------------------------------------------------------------------------------

/// A typed `/stage` or `/commit` in the Thread of `pane`, as the Thread passes it to its window.
#[cfg(unix)]
fn ask_the_window(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, what: crate::chat_ui::GitAsk) {
    cx.update(|cx| {
        let chat = scene.workspace.read(cx).panes[&pane].chat.clone().expect("a Thread");
        chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::GitAsk(what)));
    });
    cx.run_until_parked();
}

/// The notes of the Thread's own kind, in order, with whether each is a trouble.
#[cfg(unix)]
fn notes_of_the_thread(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Vec<(String, bool)> {
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&pane].terminal.clone();
        terminal
            .read(cx)
            .chat()
            .map(|log| log.items.iter().filter_map(|item| if let crate::chat::Item::Note { text, bad } = item { Some((text.clone(), *bad)) } else { None }).collect())
            .unwrap_or_default()
    })
}

/// Frames until the Thread has `count` notes of its own kind.
#[cfg(unix)]
fn until_notes(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, count: usize) -> Vec<(String, bool)> {
    for _ in 0..80 {
        beat(cx, scene);
        if notes_of_the_thread(cx, scene, pane).len() >= count {
            break;
        }
    }
    notes_of_the_thread(cx, scene, pane)
}

#[cfg(unix)]
#[gpui_kit::test]
fn stage_puts_the_files_of_the_thread_in_the_next_commit_and_the_thread_says_so(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g4-stage"), dirty("slash-stage"));
    fs::write(repo.join("c.txt"), "somebody else's\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));
    assert!(staged(&repo).is_empty());

    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Stage);
    let notes = until_notes(cx, &scene, PANE, 1);
    assert_eq!(notes, [("Staged a.txt".to_string(), false)], "one note of the Thread's own kind");
    assert_eq!(staged(&repo), ["a.txt"], "what the Thread changed, and nothing else");
    assert!(git(&repo, &["status", "--porcelain"]).contains("?? c.txt"), "what was not the Thread's is where it was");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.open), "no panel is opened for it");

    // Again: nothing is left to stage, and it says so.
    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Stage);
    let notes = until_notes(cx, &scene, PANE, 2);
    assert_eq!(notes[1], ("Already staged: 1 file".to_string(), false));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn commit_with_words_commits_the_files_of_the_thread_with_them_for_its_message(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g4-commit"), dirty("slash-commit"));
    fs::write(repo.join("c.txt"), "somebody else's\n").unwrap();
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));

    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Commit("Fix the line".to_string()));
    let notes = until_notes(cx, &scene, PANE, 1);
    assert_eq!(subjects(&repo), ["Fix the line", "Start"]);
    assert_eq!(git(&repo, &["show", "--name-only", "--format=", "HEAD"]), "a.txt", "the commit holds the Thread's file alone");
    assert!(git(&repo, &["status", "--porcelain"]).contains("?? c.txt"));
    let [(note, bad)] = notes.as_slice() else { panic!("one note: {notes:?}") };
    assert!(!bad && note.starts_with("Committed ") && note.ends_with(": Fix the line"), "{note:?}");
    until_step(cx, &scene, PANE, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn commit_with_no_words_takes_the_message_that_the_panels_box_holds_and_else_says_what_to_do_and_changes_nothing(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g4-box"), dirty("slash-box"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));

    // No words and nothing in the box: told what to do, and the files are left as they were.
    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Commit(String::new()));
    let notes = until_notes(cx, &scene, PANE, 1);
    assert_eq!(notes, [("Say what it is for: /commit and a few words".to_string(), true)]);
    assert!(staged(&repo).is_empty() && subjects(&repo) == ["Start"], "nothing was staged or committed");

    // The panel shows the folder, and a message is written in its box (as `Write it for me` writes it): that is the message.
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
    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Commit(String::new()));
    let notes = until_notes(cx, &scene, PANE, 2);
    assert_eq!(subjects(&repo), ["Written for me", "Start"]);
    assert!(notes[1].0.ends_with(": Written for me") && !notes[1].1, "{notes:?}");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_hook_that_says_no_is_told_in_words_and_nothing_is_committed(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (_gh, repo) = (StandIn::new("g4-hook"), dirty("slash-hook"));
    let hooks = repo.join("hooks-here");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(hooks.join("pre-commit"), "#!/bin/sh\necho 'no commits today' >&2\nexit 1\n").unwrap();
    fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755)).unwrap();
    git(&repo, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    hear(cx, &scene, PANE, &edited(&repo, &["a.txt"]));
    until_step(cx, &scene, PANE, Some(GitStep::Commit));

    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Commit("Try it".to_string()));
    let notes = until_notes(cx, &scene, PANE, 1);
    assert_eq!(notes, [("a git hook stopped it: no commits today".to_string(), true)], "the hook's own words, in a red note");
    assert_eq!(subjects(&repo), ["Start"], "nothing was committed");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn when_no_file_the_thread_changed_is_waiting_stage_and_commit_say_so_quietly_and_do_nothing(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("g4-nothing"), dirty("slash-nothing"));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    // The Thread changed `b.txt`, which is committed as it is: a.txt is changed, and is not the Thread's.
    hear(cx, &scene, PANE, &edited(&repo, &["b.txt"]));
    until_known(cx, &scene, PANE);
    ask_the_window(cx, &scene, PANE, crate::chat_ui::GitAsk::Stage);
    let notes = until_notes(cx, &scene, PANE, 1);
    assert_eq!(notes, [("Nothing to stage: no file this Thread changed is waiting".to_string(), false)]);
    assert!(staged(&repo).is_empty());
    let _ = fs::remove_dir_all(&repo);
}
