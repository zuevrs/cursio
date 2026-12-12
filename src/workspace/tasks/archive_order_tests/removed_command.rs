//! The command that the person gave for a Worktree that goes (`worktree_removed_command`), in the two ways the window takes one away: Archive task (the plain button of its question) and
//! Remove worktree (the line of a Worktree that was kept). `worktree::archive_with` runs it, in the folder, once every check that could keep the task has passed
//! (`worktree::own_command_tests`); what is read here is that the window gives it what the config says and tells in its line what a command that did not end well came to. The task goes all
//! the same. The scene and its helpers are those of `archive_order_tests.rs`; the command writes the word `ran` to a file, which every shell that a computer starts a setup with says in one way
//! when there is a space before the `>` (`echo ran>file` is `echo` given the word `ran>file` to PowerShell, which writes nothing: `worktree::own_command_tests`).

use super::*;

/// The command of the config of the window for a Worktree that goes: the file `ran.txt` two folders up from the task, which is the folder of the test (`project_with_task` puts the
/// project in `<folder>/project` and the task in `<folder>/project-worktrees/fix`), so that it is written where the folder of the task is not taken away with the task.
fn writes_up() -> String {
    format!("echo ran > {}", if cfg!(windows) { r"..\..\ran.txt" } else { "../../ran.txt" })
}

fn config_says(cx: &mut TestAppContext, window: &Opened, command: &str) {
    cx.update(|cx| window.workspace.update(cx, |ws, _| ws.config.worktree_removed_command = Some(command.to_string())));
}

#[gpui_kit::test]
fn archive_task_runs_the_command_of_the_config_in_the_folder_before_it_goes_and_says_nothing_more_when_it_ends_well(cx: &mut TestAppContext) {
    let base = Scratch::new("archive-removed-command");
    let (project, task) = project_with_task(base.create());
    let window = opened(cx, &project, &task);
    config_says(cx, &window, &writes_up());
    ask(cx, &window);
    press(cx, &window);
    assert!(!base.path().join("ran.txt").exists(), "the command is run by the removal, which the executor has not run when the press comes back");
    cx.run_until_parked();
    assert!(!task.exists() && base.path().join("ran.txt").is_file(), "the command ran in the folder of the task, which is gone now");
    assert_eq!(window.told.borrow().last().map(String::as_str), Some("fix was archived, and its branch cursio/fix with it: it was merged."), "a command that ends well adds nothing to the line");
}

#[gpui_kit::test]
fn a_command_that_does_not_end_well_is_told_in_the_line_of_the_archive_and_the_task_is_archived_all_the_same(cx: &mut TestAppContext) {
    let base = Scratch::new("archive-removed-command-fails");
    let (project, task) = project_with_task(base.create());
    let window = opened(cx, &project, &task);
    config_says(cx, &window, "exit 3");
    ask(cx, &window);
    press(cx, &window);
    cx.run_until_parked();
    assert!(!task.exists(), "a command that is broken does not keep the task");
    let told = window.told.borrow().last().cloned().unwrap_or_default();
    assert!(
        told.starts_with("fix was archived, and its branch cursio/fix with it: it was merged. Your command before the Worktree was removed failed (exit 3: ") && told.contains("Its output is in "),
        "{told}"
    );
}

#[gpui_kit::test]
fn a_task_that_git_is_told_to_keep_is_not_asked_of_the_command(cx: &mut TestAppContext) {
    let base = Scratch::new("archive-removed-command-kept");
    let (project, task) = project_with_task(base.create());
    git(&project, &["worktree", "lock", &task.display().to_string()]);
    let window = opened(cx, &project, &task);
    config_says(cx, &window, &writes_up());
    ask(cx, &window);
    press(cx, &window);
    cx.run_until_parked();
    assert!(task.exists() && !base.path().join("ran.txt").exists(), "a task that stays is not torn down by the command that runs before one goes");
}

#[gpui_kit::test]
fn remove_worktree_runs_the_command_too_and_a_command_that_does_not_end_well_is_told_after_the_removal(cx: &mut TestAppContext) {
    let base = Scratch::new("remove-removed-command");
    let (project, task) = project_with_task(base.create());
    let again = base.path().join("project-worktrees").join("again");
    git(&project, &["worktree", "add", "-q", "-b", "cursio/again", &again.display().to_string()]);
    let window = opened(cx, &project, &task);
    config_says(cx, &window, &writes_up());
    let remove = |cx: &mut TestAppContext, path: &Path| {
        let path = path.to_path_buf();
        window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| ws.remove_kept_worktree(path, cx))).expect("the window is open");
        cx.run_until_parked();
        window.workspace.read_with(cx, |ws, _| ws.notice_text_for_test())
    };
    let said = remove(cx, &task);
    assert!(!task.exists() && base.path().join("ran.txt").is_file(), "the command ran in the worktree that was kept, before it was taken away");
    assert_eq!(said.as_deref(), Some("Worktree removed"), "a command that ends well adds nothing to the line");
    // A command that fails: the worktree is taken away, and the line says so after it says so.
    config_says(cx, &window, "exit 3");
    let said = remove(cx, &again).unwrap_or_default();
    assert!(!again.exists(), "a command that is broken does not keep the worktree");
    assert!(said.starts_with("Worktree removed. Your command before the Worktree was removed failed (exit 3: ") && said.contains("Its output is in "), "{said}");
}
