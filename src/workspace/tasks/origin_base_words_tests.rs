//! What a person reads when a Task began at the remote's branch and not at the local one (b445, SEEN): the Archive Task question says what the
//! Task was counted against, `origin/main`, in the sentence that it always had. Nothing else of the question changes. A window of GPUI's test
//! platform holds the question, built by hand, and the dump that a script reads says what is drawn.

use super::*;
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

/// How a task that began at `origin/main` stands: the base is the name that `worktree::plan` kept for it.
fn state(changed: usize, alone: usize, ahead: usize, merged: bool) -> worktree::State {
    worktree::State { branch: Some("cursio/fix".to_string()), base: "origin/main".to_string(), changed, ahead, alone, merged, ..Default::default() }
}

/// What the dump of a window says of the question for the task `fix`, once git has said how it stands.
fn asked(cx: &mut TestAppContext, state: worktree::State) -> String {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
                let ask = ArchiveTask { here, standing: Some(Ok((state, None))), working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
                ws.task = Some(Dialog::Archive(Box::new(ask)));
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| workspace.read(cx).task_report(cx))
}

#[gpui_kit::test]
fn the_question_names_the_remotes_branch_when_the_task_began_there(cx: &mut TestAppContext) {
    // Nothing of it is outside the branch it began at: the branch goes too, and the line says which branch that is.
    let merged = asked(cx, state(0, 0, 0, true));
    assert!(merged.contains("All of it is in origin/main: the branch goes too."), "{merged}");
    // Work that is not in it yet is told as it is for any base: nothing is lost, the branch keeps its commits.
    let kept = asked(cx, state(0, 0, 3, false));
    assert!(kept.contains("Nothing is lost: cursio/fix keeps its commits."), "{kept}");
    assert!(!kept.contains("origin/main"), "the sentence of a task that is not merged does not name the base: {kept}");
}
