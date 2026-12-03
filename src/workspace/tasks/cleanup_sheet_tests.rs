//! The sheet `Clean up branches`, in windows of GPUI's test platform, over a project of the test's own with real git: a bare origin, a branch
//! that is merged, two whose upstream is gone (one of them with a commit that main does not have, which is what a squash merge looks like
//! to git), a branch that a Worktree has, and the default branch that the folder is on. What is pinned is what the sheet lists and ticks,
//! that the branches that must never go are named and stay, that a branch that git does not see as merged is asked about a second time before
//! it is deleted and one that is merged is not, that one press of Undo brings the whole batch back at its tips, and the keys and the buttons.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::notice::Action;
use crate::workspace::popover_kit::{click, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::fs;
use std::process::Command;

// ---- a project with branches -------------------------------------------------------------------------------------------------------------

/// A folder of the test's own, taken away when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        // (`os_fs::canonical`: the path of a Windows from `canonicalize` begins with `\\?\`, which git reads as the name of a host when it is the place of a remote.)
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("cursio-cleanup-sheet-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs git for a test's own setup, as nobody in particular and with no hooks of whoever runs the tests; what it printed.
fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// Whether the branch `name` is in the project.
fn has(project: &Path, name: &str) -> bool {
    Command::new("git").current_dir(project).args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{name}")]).output().unwrap().status.success()
}

fn tip(project: &Path, name: &str) -> String {
    git(project, &["rev-parse", &format!("refs/heads/{name}")])
}

/// A project on `main` with a bare origin and these branches: `merged-done` (at the tip of main), `gone-merged` (at the tip of main, pushed
/// and then deleted at the origin), `gone-feature` (a commit that main does not have, pushed and then deleted at the origin), and
/// `task-branch`, which a linked worktree has. Gives the folder everything is in and the project.
fn project(name: &str) -> (Folder, PathBuf) {
    let base = Folder::new(name);
    let (origin, project, task) = (base.path().join("origin.git"), base.path().join("project"), base.path().join("task"));
    git(base.path(), &["init", "-q", "--bare", "origin.git"]);
    git(base.path(), &["init", "-q", "-b", "main", "project"]);
    git(&project, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&project, &["remote", "add", "origin", &origin.display().to_string()]);
    git(&project, &["push", "-q", "-u", "origin", "main"]);
    git(&project, &["branch", "merged-done"]);
    git(&project, &["switch", "-q", "-c", "gone-feature"]);
    git(&project, &["commit", "-q", "--allow-empty", "-m", "work that main does not have"]);
    git(&project, &["push", "-q", "-u", "origin", "gone-feature"]);
    git(&project, &["switch", "-q", "-c", "gone-merged", "main"]);
    git(&project, &["push", "-q", "-u", "origin", "gone-merged"]);
    git(&project, &["switch", "-q", "main"]);
    git(&project, &["push", "-q", "origin", "--delete", "gone-feature", "gone-merged"]);
    git(&project, &["fetch", "-q", "--prune"]);
    git(&project, &["worktree", "add", "-q", "-b", "task-branch", &task.display().to_string()]);
    (base, project)
}

// ---- a window ---------------------------------------------------------------------------------------------------------------------------

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

/// A window with one tab and the project in `folder` shown.
fn scene(cx: &mut TestAppContext, folder: &Path, size: (f32, f32)) -> Scene {
    let folder = folder.to_path_buf();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.tree = Some(files::Tree::far(folder));
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    Scene { _guard: guard, handle, workspace }
}

/// One frame of the window, a little time after the last one, and what was asked away from the window comes back.
fn frame(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        crate::widgets::advance_clock(Duration::from_millis(300));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| scene.workspace.read(cx).task_report(cx))
}

/// Frames until what the sheet says has `words` in it (git is asked and deletes away from the window), and what it said.
fn until(cx: &mut TestAppContext, scene: &Scene, words: &str) -> String {
    let mut shown = String::new();
    for _ in 0..40 * crate::testkit::slack() {
        frame(cx, scene);
        shown = report(cx, scene);
        if shown.contains(words) {
            return shown;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("the sheet never said {words:?}: {shown}");
}

/// Frames until the sheet is put away.
fn until_gone(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..40 * crate::testkit::slack() {
        frame(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).task.is_none()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("the sheet stayed: {}", report(cx, scene));
}

/// Opens the sheet as the palette's `Clean up branches` does, and waits for what git says.
fn open(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.open_cleanup_branches(window, cx))).expect("the window is open");
    until(cx, scene, "button:")
}

/// A click on a control of the sheet by its name.
fn press(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    click(cx, scene.handle, "task-cleanup-", &format!("task-cleanup-{name}"));
    frame(cx, scene);
}

/// A key through the sheet's own handler.
fn key(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let event = gpui_kit::KeyDownEvent { keystroke: crate::testkit::keys::parse(name).expect("a key"), is_held: false, prefer_character_input: false };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.task_key(&event, window, cx))).expect("the window is open");
    frame(cx, scene);
}

/// The second question was put just now (its quiet moment begins), or a good while ago (it is over): a test does not wait for the clock.
fn quiet(cx: &mut TestAppContext, scene: &Scene, just_now: bool) {
    cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.cleanup_asked(just_now)));
}

/// The line at the foot of the window and its button, when it has one.
fn line(cx: &mut TestAppContext, scene: &Scene) -> Option<(String, Option<Action>)> {
    cx.update(|cx| scene.workspace.read(cx).notices.shown().map(|notice| (notice.text.clone(), notice.action.clone())))
}

// ---- the tests ---------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sheet_lists_what_git_offers_ticks_the_ones_whose_upstream_is_gone_and_names_what_it_leaves_alone(cx: &mut TestAppContext) {
    let (base, project) = project("list");
    let scene = scene(cx, &project, (1000.0, 700.0));
    let shown = open(cx, &scene);
    assert!(shown.contains("task cleanup: project, list, 2 ticked"), "{shown}");
    assert!(shown.contains("title: Clean up branches"), "{shown}");
    assert!(shown.contains("Branches of project that are merged into main, or that lost their upstream on the remote."), "{shown}");
    assert!(shown.contains("Upstream gone\n") && shown.contains("[x] gone-feature") && shown.contains("[x] gone-merged"), "the gone ones are ticked: {shown}");
    assert!(shown.contains("Merged into main\n      [ ] merged-done\n"), "a branch that is only merged is not ticked: {shown}");
    assert!(shown.contains("left alone: ") && shown.contains("main (the default branch)") && shown.contains("task-branch (checked out in "), "{shown}");
    assert!(shown.contains("button: Delete 2 branches\n"), "{shown}");
    // Looking is not deleting.
    assert!(["main", "merged-done", "gone-feature", "gone-merged", "task-branch"].iter().all(|name| has(&project, name)));
    drop(base);
}

#[gpui_kit::test]
fn a_branch_that_git_does_not_see_as_merged_is_asked_about_a_second_time_and_one_undo_brings_the_whole_batch_back(cx: &mut TestAppContext) {
    let (base, project) = project("second");
    let (feature, merged) = (tip(&project, "gone-feature"), tip(&project, "gone-merged"));
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);

    press(cx, &scene, "confirm");
    let asked = until(cx, &scene, "second question");
    assert!(asked.contains("title: Delete branches that are not merged?"), "{asked}");
    assert!(asked.contains("1 of the 2 branches you ticked is not in main as git sees it: gone-feature."), "{asked}");
    assert!(asked.contains("button: Delete 2 branches anyway"), "{asked}");
    assert!(has(&project, "gone-feature") && has(&project, "gone-merged"), "the question is asked before anything is deleted");

    // Escape goes back to the list, and the ticks are as they were.
    key(cx, &scene, "escape");
    let back = report(cx, &scene);
    assert!(back.contains("task cleanup: project, list, 2 ticked"), "{back}");
    press(cx, &scene, "confirm");
    until(cx, &scene, "second question");
    // The question has been read: its quiet moment is over, so that this press is the answer (a press right behind the one that asked it is not: `quiet_tests`).
    quiet(cx, &scene, false);
    press(cx, &scene, "confirm");
    until_gone(cx, &scene);

    assert!(!has(&project, "gone-feature") && !has(&project, "gone-merged"), "the two that were ticked are deleted");
    assert!(has(&project, "main") && has(&project, "merged-done") && has(&project, "task-branch"), "the rest stay: the default, the merged one that was not ticked, the worktree's");
    let (words, action) = line(cx, &scene).expect("one line says what went");
    assert_eq!(words, "Deleted 2 branches");
    let Some(Action::UndoBranches { machine, root, batch }) = action else { panic!("the line has the Undo of the batch") };
    assert_eq!((machine, root), (None, project.clone()));

    // One Undo, and both are back at the tips they had.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.undo_branch_cleanup(None, project.clone(), batch, cx)));
    for _ in 0..40 * crate::testkit::slack() {
        frame(cx, &scene);
        if line(cx, &scene).is_some_and(|(words, _)| words.starts_with("Brought back")) {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(line(cx, &scene).map(|(words, _)| words), Some("Brought back 2 branches".to_string()));
    assert_eq!((tip(&project, "gone-feature"), tip(&project, "gone-merged")), (feature, merged));
    drop(base);
}

#[gpui_kit::test]
fn a_branch_that_is_merged_is_deleted_at_once_with_no_second_question_and_by_the_keys(cx: &mut TestAppContext) {
    let (base, project) = project("keys");
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);
    // The keys are on the first row. Space puts its tick away, down and space the second's, and down, down and space ticks the merged one.
    key(cx, &scene, "space");
    key(cx, &scene, "down");
    key(cx, &scene, "space");
    let unticked = report(cx, &scene);
    assert!(unticked.contains("0 ticked") && unticked.contains("button: Delete (held)"), "{unticked}");
    // Nothing ticked: Enter does nothing.
    key(cx, &scene, "enter");
    assert!(report(cx, &scene).contains("task cleanup: project, list, 0 ticked"));
    assert!(["gone-feature", "gone-merged", "merged-done"].iter().all(|name| has(&project, name)));
    key(cx, &scene, "down");
    key(cx, &scene, "space");
    let shown = report(cx, &scene);
    assert!(shown.contains("1 ticked") && shown.contains("[x] merged-done") && shown.contains("button: Delete 1 branch\n"), "{shown}");

    key(cx, &scene, "enter");
    until_gone(cx, &scene);

    assert!(!has(&project, "merged-done"), "the merged branch is deleted");
    assert!(has(&project, "gone-feature") && has(&project, "gone-merged"), "what was not ticked stays");
    assert_eq!(line(cx, &scene).map(|(words, _)| words), Some("Deleted 1 branch".to_string()), "git deleted it with -d and asked nothing more");
    drop(base);
}

#[gpui_kit::test]
fn a_press_on_a_row_ticks_it_and_escape_and_cancel_put_the_sheet_away_with_nothing_deleted(cx: &mut TestAppContext) {
    let (base, project) = project("rows");
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);
    press(cx, &scene, "row-2");
    assert!(report(cx, &scene).contains("3 ticked") && report(cx, &scene).contains("[x] merged-done"));
    press(cx, &scene, "row-2");
    assert!(report(cx, &scene).contains("2 ticked"));
    press(cx, &scene, "cancel");
    assert!(cx.update(|cx| scene.workspace.read(cx).task.is_none()), "Cancel puts the sheet away");
    open(cx, &scene);
    key(cx, &scene, "escape");
    assert!(cx.update(|cx| scene.workspace.read(cx).task.is_none()), "Escape too");
    assert!(["main", "merged-done", "gone-feature", "gone-merged", "task-branch"].iter().all(|name| has(&project, name)), "nothing was deleted");
    assert!(line(cx, &scene).is_none(), "and nothing is said");
    drop(base);
}

#[gpui_kit::test]
fn the_default_branch_the_current_one_and_a_worktrees_are_never_in_a_clean_up_whatever_is_ticked(cx: &mut TestAppContext) {
    let (base, project) = project("never");
    // The folder is on a branch of its own that is merged into main, and a Worktree has `task-branch`, which is merged too.
    git(&project, &["switch", "-q", "-c", "here-now"]);
    let scene = scene(cx, &project, (1000.0, 700.0));
    let shown = open(cx, &scene);
    assert!(shown.contains("here-now (this folder is on it)") && shown.contains("main (the default branch)") && shown.contains("task-branch (checked out in "), "{shown}");
    for kept in ["main", "here-now", "task-branch"] {
        assert!(!shown.contains(&format!("[x] {kept}")) && !shown.contains(&format!("[ ] {kept}")), "{kept} is not on the list: {shown}");
    }
    // Everything on the list is ticked and deleted.
    press(cx, &scene, "row-2");
    press(cx, &scene, "confirm");
    until(cx, &scene, "second question");
    // The question has been read: its quiet moment is over, so that this press is the answer.
    quiet(cx, &scene, false);
    press(cx, &scene, "confirm");
    until_gone(cx, &scene);
    for kept in ["main", "here-now", "task-branch"] {
        assert!(has(&project, kept), "{kept} stays");
    }
    assert!(!has(&project, "merged-done") && !has(&project, "gone-feature") && !has(&project, "gone-merged"));
    drop(base);
}

#[gpui_kit::test]
fn a_folder_that_is_not_a_repository_says_so_and_the_palette_command_opens_the_same_sheet(cx: &mut TestAppContext) {
    let folder = Folder::new("not-git");
    let scene = scene(cx, folder.path(), (1000.0, 700.0));
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.run_command(crate::palette::Command::CleanUpBranches, window, cx))
    })
    .expect("the window is open");
    let shown = until(cx, &scene, "The branches could not be read");
    assert!(shown.contains("button: Delete (held)"), "{shown}");
    key(cx, &scene, "enter");
    assert!(report(cx, &scene).contains("task cleanup"), "Enter does nothing where there is nothing to delete");
    key(cx, &scene, "escape");
    assert!(cx.update(|cx| scene.workspace.read(cx).task.is_none()));
}

#[gpui_kit::test]
fn the_sheet_fits_a_narrow_window_and_a_project_with_many_branches_scrolls_inside_it(cx: &mut TestAppContext) {
    let (base, project) = project("narrow");
    for number in 0..40 {
        git(&project, &["branch", &format!("old-{number:02}")]);
    }
    let scene = scene(cx, &project, (410.0, 500.0));
    let shown = open(cx, &scene);
    assert!(shown.contains("old-00") && shown.contains("old-39"), "every branch is on the list, however many: {shown}");
    let (_, y) = crate::probe::centre("task-cleanup-card").expect("the card is drawn");
    assert!(y < 500.0, "the card's middle is inside the window: {y}");
    // The foot stays where it can be pressed: the list scrolls and not the card.
    let confirm = crate::probe::centre("task-cleanup-confirm").expect("the button is drawn");
    assert!(confirm.1 < 500.0, "the button is inside the window: {confirm:?}");
    drop(base);
}

mod quiet_tests;
mod held_tests;
