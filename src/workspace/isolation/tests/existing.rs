//! The third way of the chip that says where the work of a new Thread runs: a worktree on a branch that is there already (b2988). The window offers the branches of
//! the project that no folder has checked out and the ones that only the remote has, keeps the pick for the pane, and makes the Task on that branch when the first
//! message is sent; archiving the Task takes its folder and keeps the branch. The scene and its helpers are those of `tests.rs`.

use super::*;

#[gpui_kit::test]
fn the_chip_offers_the_branches_that_no_folder_has_and_the_pick_is_kept_for_the_pane(cx: &mut TestAppContext) {
    let dir = world("on-list");
    let app = repo(&dir.join("app"));
    git(&app, &["branch", "feature/room"]);
    git(&app, &["branch", "feature/other"]);
    // A branch that only the remote has: what a fetch leaves.
    git(&app, &["update-ref", "refs/remotes/origin/feature/far", "HEAD"]);
    let head = git(&app, &["symbolic-ref", "--short", "HEAD"]);
    let scene = scene(cx, 81, &app, &dir.join("tasks"));
    ask(cx, &scene, 81, IsolationChoice::Look);
    let said = chip(cx, &scene, 81).expect("a repository with a commit has the choice");
    let names: Vec<&str> = said.branches.iter().map(|on| on.name.as_str()).collect();
    assert!(!names.contains(&head.as_str()), "the branch that the project is on is a folder's already, and git keeps a branch in one folder: {said:?}");
    assert!(names.contains(&"feature/room") && names.contains(&"feature/other"), "{said:?}");
    let far = said.branches.iter().position(|on| on.name == "feature/far").expect("the remote's branch is offered");
    assert!(said.branches[far].remote && said.branches.iter().filter(|on| !on.remote).count() == far, "the branches that are here come first: {said:?}");
    assert!(!said.existing && !said.worktree, "nothing is chosen until it is pressed");

    ask(cx, &scene, 81, IsolationChoice::Existing);
    ask(cx, &scene, 81, IsolationChoice::Branch(1));
    let said = chip(cx, &scene, 81).expect("the choice");
    assert!(said.existing && said.worktree && said.branch == 1, "{said:?}");
    assert_eq!(said.branch_name(), Some(names[1]));
    assert!(said.chip_words().contains(names[1]), "the chip says which branch: {}", said.chip_words());
    ask(cx, &scene, 81, IsolationChoice::Branch(99));
    assert_eq!(chip(cx, &scene, 81).map(|said| said.branch), Some(1), "a branch that is not in the list is no choice");

    // A new worktree is the other way, and the pick waits for the person to come back to it.
    ask(cx, &scene, 81, IsolationChoice::Worktree);
    assert_eq!(chip(cx, &scene, 81).map(|said| (said.worktree, said.existing)), Some((true, false)));
    ask(cx, &scene, 81, IsolationChoice::Existing);
    assert_eq!(chip(cx, &scene, 81).map(|said| (said.existing, said.branch)), Some((true, 1)));
    ask(cx, &scene, 81, IsolationChoice::Folder);
    assert_eq!(chip(cx, &scene, 81).map(|said| (said.worktree, said.existing)), Some((false, false)), "the folder is the way again, and the chip says so");
    assert!(cx.update(|cx| scene.2.read(cx).isolation_report()).contains("thread isolation:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_project_with_no_other_branch_has_no_third_way_and_a_press_that_comes_for_it_is_not_heard(cx: &mut TestAppContext) {
    let dir = world("on-none");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 82, &app, &dir.join("tasks"));
    ask(cx, &scene, 82, IsolationChoice::Look);
    let said = chip(cx, &scene, 82).expect("the choice");
    assert!(said.branches.is_empty(), "the one branch there is has the project's folder: {said:?}");
    ask(cx, &scene, 82, IsolationChoice::Existing);
    assert_eq!(chip(cx, &scene, 82).map(|said| (said.worktree, said.existing)), Some((false, false)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_first_message_makes_the_task_on_the_branch_and_archiving_it_keeps_the_branch(cx: &mut TestAppContext) {
    let dir = world("on-make");
    let app = repo(&dir.join("app"));
    // Level with the project's branch, so that everything on it is in the base: the case where a branch that Cursio made goes with its task.
    git(&app, &["branch", "feature/room"]);
    let tasks = dir.join("tasks");
    let scene = scene(cx, 83, &app, &tasks);
    ask(cx, &scene, 83, IsolationChoice::Look);
    ask(cx, &scene, 83, IsolationChoice::Existing);
    let at = chip(cx, &scene, 83).and_then(|said| said.branches.iter().position(|on| on.name == "feature/room")).expect("the branch is offered");
    ask(cx, &scene, 83, IsolationChoice::Branch(at));
    ask(cx, &scene, 83, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
    let (pane, folder) = front(cx, &scene);
    let folder = folder.expect("the new Thread has a folder");
    assert_ne!(pane, 83, "the Thread is in a pane of its own that replaced the one in the folder");
    assert!(folder.starts_with(&tasks) && folder.join(".git").exists(), "it runs in a worktree made under the folder of the tasks: {}", folder.display());
    assert_eq!(git(&folder, &["symbolic-ref", "--short", "HEAD"]), "feature/room", "on the branch that was there, and no branch of its own");
    assert!(git(&app, &["branch", "--list", "cursio/*"]).is_empty(), "no branch was made for the task");
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert!(ws.tabs[0].name.as_deref().is_some_and(|name| name.contains("room")), "the tab is named after the branch: {:?}", ws.tabs[0].name);
    });
    let done = crate::worktree::archive(&app, &folder, crate::worktree::Mode::Remove).expect("archiving looks at the project");
    assert!(done.removed && !done.branch_deleted, "the folder goes and the branch stays: {done:?}");
    assert!(!git(&app, &["branch", "--list", "feature/room"]).is_empty(), "the person's own branch is still there");
    let _ = std::fs::remove_dir_all(&dir);
}
