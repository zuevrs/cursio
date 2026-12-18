//! A making that git refused (`isolation/halt.rs`, `Stopped`): nothing was made, so there is no Worktree to go on in, and the Thread holds the first message and its files with two ways, Retry
//! and Cancel. Retry makes the Worktree afresh from the same words, the same name and the same base, once for two presses and never by itself; Cancel lets go with the words still in the
//! field and says nothing of a Worktree that is not there. A refusal leaves no branch behind, so the second try is made under the first name and the first branch, which is what these tests
//! ask of git in repositories of their own (the obstacle is a file where the folder of the Worktrees should be, which is removed between the two tries).

use super::doors::door;
use super::*;
use crate::chat_ui::IsolationHalt;
use std::cell::RefCell;
use std::rc::Rc;

/// The branches of the repository at `app`, one name each.
fn branches(app: &Path) -> Vec<String> {
    git(app, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]).lines().map(str::to_string).collect()
}

/// How many worktrees git lists for `app`, the project itself among them.
fn worktrees(app: &Path) -> usize {
    git(app, &["worktree", "list", "--porcelain"]).lines().filter(|line| line.starts_with("worktree ")).count()
}

/// What the Thread in `pane` is told of its held making, when git stopped it.
fn stopped(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<IsolationHalt> {
    chip(cx, scene, pane)?.making?.halt.filter(|halt| halt.git)
}

/// The first message of a Thread in `pane` that chose `New worktree`.
fn make(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    ask(cx, scene, pane, IsolationChoice::Look);
    ask(cx, scene, pane, IsolationChoice::Worktree);
    ask(cx, scene, pane, IsolationChoice::Make { words: "fix the build".into(), files: vec!["notes.md".into()] });
}

/// A project whose Worktrees cannot be made: a file stands where their folder should be. The place of the file, and of the folder that is made once it is gone.
fn blocked(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let dir = world(name);
    let app = repo(&dir.join("app"));
    let obstacle = dir.join("blocked");
    std::fs::write(&obstacle, "a file").expect("a file");
    let tasks = obstacle.join("tasks");
    (dir, app, obstacle, tasks)
}

/// Two presses of the same choice in one breath, as a double click is.
fn press_twice(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, choice: IsolationChoice) {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(pane, choice.clone(), window, cx);
                ws.isolation_choose(pane, choice, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the window says in its line, as it is told.
fn told(cx: &mut TestAppContext, scene: &Scene) -> Rc<RefCell<Vec<String>>> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(&scene.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

#[gpui_kit::test]
fn a_making_that_git_refused_is_held_with_retry_and_cancel_and_keeps_its_words_and_files_and_leaves_nothing_behind(cx: &mut TestAppContext) {
    let (dir, app, _obstacle, tasks) = blocked("git-stop-held");
    let before = branches(&app);
    let scene = scene(cx, 92, &app, &tasks);
    make(cx, &scene, 92);
    let halt = stopped(cx, &scene, 92).expect("the making is held where git refused");
    assert!(halt.retry && halt.failed && !halt.busy, "Retry is offered and nothing runs: {halt:?}");
    assert!(!halt.output.is_empty() && halt.command.is_empty(), "what git said is told, and no line was run: {halt:?}");
    let said = chip(cx, &scene, 92).expect("the chip is there");
    assert!(said.worktree && said.making.as_ref().is_some_and(|making| !making.stopping), "New worktree is still chosen, and the making waits for a press: {said:?}");
    // The first message and its files are the making's own, as they are while the Worktree is made.
    cx.update(|cx| {
        let held = scene.2.read(cx).isolation.panes[&92].making.as_ref().expect("held");
        assert_eq!((held.said.as_str(), held.files.as_slice()), ("fix the build", ["notes.md".to_string()].as_slice()));
    });
    assert_eq!(front(cx, &scene), (92, Some(app.clone())), "the Thread did not move");
    assert_eq!((branches(&app), worktrees(&app)), (before, 1), "the refusal made no branch and no Worktree");
    // A press that is for a Worktree finds none, and a second Make while it is held does nothing.
    for choice in [IsolationChoice::GoOn, IsolationChoice::Terminal, IsolationChoice::Make { words: "other words".into(), files: Vec::new() }] {
        ask(cx, &scene, 92, choice);
    }
    assert!(stopped(cx, &scene, 92).is_some(), "still held, and nothing else was made");
    cx.update(|cx| assert_eq!(scene.2.read(cx).isolation.panes[&92].making.as_ref().map(|held| held.said.as_str()), Some("fix the build")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn retry_makes_the_worktree_from_the_same_words_under_the_first_name_once_the_obstacle_is_gone(cx: &mut TestAppContext) {
    let (dir, app, obstacle, tasks) = blocked("git-stop-retry");
    let scene = scene(cx, 93, &app, &tasks);
    make(cx, &scene, 93);
    assert!(stopped(cx, &scene, 93).is_some(), "held at the refusal");
    // Nothing is made again by itself: with the obstacle gone and no press, the making stays as it was.
    std::fs::remove_file(&obstacle).expect("the obstacle is gone");
    cx.run_until_parked();
    assert!(stopped(cx, &scene, 93).is_some() && worktrees(&app) == 1, "it waits for the person");
    ask(cx, &scene, 93, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 93, "the Thread went on in a pane of its own: the first message was sent");
    let folder = folder.expect("a folder");
    assert!(folder.starts_with(&tasks), "in a Worktree under the folder that is there now: {}", folder.display());
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("fix-the-build"), "under the name the first try would have had, with no number after it");
    assert_eq!(worktrees(&app), 2, "the project and the one Worktree");
    assert_eq!(branches(&app).len(), 2, "the branch of the project and the branch of the task, with none left by the refusal: {:?}", branches(&app));
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), ["fix the build"], "the first message is the words that were kept");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn two_presses_of_retry_make_one_worktree(cx: &mut TestAppContext) {
    let (dir, app, obstacle, tasks) = blocked("git-stop-twice");
    let scene = scene(cx, 94, &app, &tasks);
    make(cx, &scene, 94);
    std::fs::remove_file(&obstacle).expect("the obstacle is gone");
    press_twice(cx, &scene, 94, IsolationChoice::Retry);
    assert_eq!((worktrees(&app), branches(&app).len()), (2, 2), "one Worktree and its one branch: {:?}", branches(&app));
    assert_ne!(front(cx, &scene).0, 94, "the Thread went on in it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_retry_that_git_refuses_again_stays_held_and_leaves_nothing_behind(cx: &mut TestAppContext) {
    let (dir, app, _obstacle, tasks) = blocked("git-stop-again");
    let before = branches(&app);
    let scene = scene(cx, 95, &app, &tasks);
    make(cx, &scene, 95);
    for _ in 0..2 {
        ask(cx, &scene, 95, IsolationChoice::Retry);
        assert!(stopped(cx, &scene, 95).is_some_and(|halt| halt.retry), "refused again, and held again with Retry");
        assert_eq!((branches(&app), worktrees(&app)), (before.clone(), 1), "each refusal leaves nothing");
    }
    assert_eq!(front(cx, &scene), (95, Some(app.clone())));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn cancel_on_the_refusal_lets_go_with_nothing_said_of_a_worktree_and_a_later_press_finds_nothing(cx: &mut TestAppContext) {
    let (dir, app, _obstacle, tasks) = blocked("git-stop-cancel");
    let before = branches(&app);
    let scene = scene(cx, 96, &app, &tasks);
    make(cx, &scene, 96);
    assert!(stopped(cx, &scene, 96).is_some());
    let said = told(cx, &scene);
    ask(cx, &scene, 96, IsolationChoice::Cancel);
    let chosen = chip(cx, &scene, 96).expect("the chip is there");
    assert!(chosen.worktree && chosen.making.is_none(), "back in the field with New worktree as it was: {chosen:?}");
    assert!(said.borrow().is_empty(), "nothing was made, so nothing is said of a Worktree that is kept: {:?}", said.borrow());
    for choice in [IsolationChoice::Retry, IsolationChoice::GoOn, IsolationChoice::Terminal, IsolationChoice::Cancel] {
        ask(cx, &scene, 96, choice);
    }
    assert!(chip(cx, &scene, 96).is_some_and(|chosen| chosen.making.is_none()), "a press after the let-go finds nothing to do");
    assert_eq!((branches(&app), worktrees(&app), front(cx, &scene)), (before, 1, (96, Some(app.clone()))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_task_on_a_branch_that_only_the_remote_has_is_held_at_the_refusal_and_retry_makes_it_following_the_remote(cx: &mut TestAppContext) {
    let (dir, app, obstacle, tasks) = blocked("git-stop-remote");
    // A branch that only the remote has, as a fetch leaves it: the project knows no branch of that name of its own.
    let origin = dir.join("origin.git").to_string_lossy().to_string();
    git(&app, &["remote", "add", "origin", &origin]);
    git(&app, &["update-ref", "refs/remotes/origin/feature/far", "HEAD"]);
    let before = branches(&app);
    let scene = scene(cx, 98, &app, &tasks);
    ask(cx, &scene, 98, IsolationChoice::Look);
    ask(cx, &scene, 98, IsolationChoice::Existing);
    let at = chip(cx, &scene, 98).and_then(|said| said.branches.iter().position(|on| on.name == "feature/far" && on.remote)).expect("the remote's branch is offered");
    ask(cx, &scene, 98, IsolationChoice::Branch(at));
    ask(cx, &scene, 98, IsolationChoice::Make { words: "fix the build".into(), files: vec!["notes.md".into()] });
    assert!(stopped(cx, &scene, 98).is_some_and(|halt| halt.retry), "held at the refusal, with Retry");
    assert_eq!((branches(&app), worktrees(&app)), (before, 1), "the refusal made no branch of the remote's name and no Worktree");
    std::fs::remove_file(&obstacle).expect("the obstacle is gone");
    ask(cx, &scene, 98, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 98, "the Thread went on in a Worktree");
    let folder = folder.expect("a folder");
    assert_eq!(git(&folder, &["symbolic-ref", "--short", "HEAD"]), "feature/far", "on the remote's branch");
    assert_eq!(git(&app, &["config", "branch.feature/far.remote"]), "origin", "and following the remote, which is what the first try asked");
    assert_eq!(worktrees(&app), 2, "the project and the one Worktree");
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), ["fix the build"], "the first message is the words that were kept");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_name_that_was_handed_over_stays_the_name_through_the_refusal_and_the_retry(cx: &mut TestAppContext) {
    let (dir, app, obstacle, tasks) = blocked("git-stop-named");
    let scene = scene(cx, 97, &app, &tasks);
    let (answer, pane) = door(cx, &scene, Some("fix the build"), Some("fix-build"));
    assert_eq!(answer, Ok(()));
    ask(cx, &scene, pane, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
    assert!(stopped(cx, &scene, pane).is_some(), "held at the refusal");
    std::fs::remove_file(&obstacle).expect("the obstacle is gone");
    ask(cx, &scene, pane, IsolationChoice::Retry);
    let (now, folder) = front(cx, &scene);
    assert_ne!(now, pane, "the Thread went on in the Worktree");
    assert_eq!(folder.as_deref().and_then(|folder| folder.file_name()).and_then(|name| name.to_str()), Some("fix-build"), "the name that was given, with no number after it");
    assert!(branches(&app).iter().any(|name| name.ends_with("fix-build")) && branches(&app).len() == 2, "{:?}", branches(&app));
    let _ = std::fs::remove_dir_all(&dir);
}
