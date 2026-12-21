//! A making that git stopped on, and an answer that is told after the Thread that asked for it was closed (`isolation/halt.rs`, `isolation_failed`): the person has gone to another repository and closed
//! its Thread while git worked there, the job of that making had kept the record of what git stopped on just before, and the window is told only now, when no pane holds that making any more.
//! What is asked is that no window after this one is offered that record, that what git left is kept, and that the making which a window found again after a restart, in the repository of that
//! window, is not touched by it: nothing runs, is made or is removed for it, its Retry goes on once in the Worktree that was left (no second Worktree and no second branch), and the next window finds
//! nothing to go on in. Nothing is run here but git: no hook of any project, no shell and no step (the Worktrees are made by plain git, the records are kept as the job keeps them, and the answer is
//! told to the window as the job tells it).

use super::git_resume::{branches, stopped, worktrees};
use super::halt::held;
use super::recover::{begin_again, records, soon};
use super::*;
use crate::worktree::halt::held::{Held, Kind, Message};
use std::time::Duration;

/// The first message of the Thread whose making is held in the window of the test.
const WORDS: &str = "fix the build";

/// A repository with the Worktree that git made whole and left when a hook of the project failed, as the record that the job keeps says it.
struct Left {
    repo: PathBuf,
    tasks: PathBuf,
    folder: PathBuf,
    admin: PathBuf,
    held: Held,
    project: crate::worktree::Project,
}

/// The repository `name` in `dir`, and a Worktree of it that plain git makes on the branch of the task `fix-the-build` (no hook is run, none is there), with the record of a making that git stopped
/// on for the Thread that held `words`, kept in git's folder for that Worktree as the job keeps it.
fn left_by_git(dir: &Path, name: &str, words: &str) -> Left {
    let repo = repo(&dir.join(name));
    let tasks = dir.join(format!("{name}-tasks"));
    let project = crate::worktree::look(&repo).expect("git looks at the repository");
    let options = crate::worktree::Options { dir: Some(tasks.clone()), ..Default::default() };
    let plan = crate::worktree::plan(&project, "fix-the-build", None, &options).expect("a plan for the task");
    let folder = plan.path.display().to_string();
    git(&repo, &["worktree", "add", "-q", "-b", &plan.branch, &folder, &plan.base_commit]);
    let made = crate::worktree::Made {
        path: plan.path.clone(),
        branch: plan.branch.clone(),
        carried: crate::worktree::Carried::default(),
        setup: crate::worktree::Setup::Nothing,
        own: crate::worktree::Setup::Nothing,
        notes: Vec::new(),
    };
    let seal = crate::worktree::halt::seal(&plan, &made, "").expect("the folder is a Worktree on a commit");
    let message = Message { said: words.to_string(), raw: words.to_string(), files: Vec::new() };
    let held = Held { kind: Kind::Git, problem: "the post-checkout hook exited with code 1".to_string(), steps: Vec::new(), ..Held::after_steps(&plan, &made, &seal.head, &message, Duration::from_secs(1)) };
    held.store(&seal.admin).expect("the record is kept in git's folder for the Worktree");
    Left { repo, tasks, folder: plan.path, admin: seal.admin, held, project }
}

#[gpui_kit::test]
fn a_refusal_told_late_from_another_repository_after_its_thread_was_closed_drops_only_its_own_record_and_a_found_making_goes_on_once(cx: &mut TestAppContext) {
    let dir = world("late-refusal");
    let here = left_by_git(&dir, "app", WORDS);
    let there = left_by_git(&dir, "other", "fix the other build");
    assert_eq!((records(&here.repo), records(&there.repo)), (1, 1), "each repository keeps the record of the making that git stopped on");
    let before = branches(&here.repo);

    // The program is begun again, and the Thread of the repository of this window holds the words of its first message: the making is held for it, as it was left.
    let first = scene(cx, 111, &here.repo, &here.tasks);
    let second = begin_again(cx, first, &here.repo, &here.tasks, 112, "", WORDS);
    let halt = stopped(cx, &second, 112).expect("the making that git stopped on is held again, for the Thread that holds its words");
    assert!(halt.retry && halt.failed && halt.refused.is_none() && !halt.busy, "{halt:?}");

    // The Thread of the other repository was closed, and no pane holds its making. The window is told now that git stopped there again, as the job of that making tells it, with the Worktree
    // and the record that it had just kept.
    let late = there.held.leftover(&there.admin, &there.project);
    cx.update(|cx| {
        second.2.update(cx, |ws, cx| ws.isolation_failed(9001, "the post-checkout hook exited with code 1".to_string(), Some(late), Some(there.admin.clone()), None, cx));
    });
    cx.run_until_parked();
    assert!(soon(|| records(&there.repo) == 0), "nobody holds that making, so no window after this one is offered it");
    assert!(there.folder.is_dir() && worktrees(&there.repo) == 2, "what git left there is kept, and nothing is removed");

    // The making of this window is as it was: held with its Retry, and nothing was run, made or removed for it.
    let halt = stopped(cx, &second, 112).expect("still held");
    assert!(halt.retry && halt.failed && halt.refused.is_none() && !halt.busy, "{halt:?}");
    assert_eq!((records(&here.repo), worktrees(&here.repo), branches(&here.repo), front(cx, &second).0), (1, 2, before.clone(), 112), "the answer of the other repository changed nothing here");

    // Retry is the person's press: it goes on once, in the Worktree that was left, and makes no second one.
    ask(cx, &second, 112, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &second);
    assert_ne!(pane, 112, "the Thread went on in a pane of its own");
    assert_eq!(folder.as_deref(), Some(here.folder.as_path()), "in the Worktree that git left");
    assert_eq!((worktrees(&here.repo), branches(&here.repo)), (2, before), "no second Worktree and no second branch");
    assert!(soon(|| records(&here.repo) == 0), "nobody holds the making now, and its record is gone");

    // The program is begun again once more: no repository has a making to go on in.
    let third = begin_again(cx, second, &here.repo, &here.tasks, 113, "", WORDS);
    assert!(held(cx, &third, 113).is_none(), "nothing is held for the words any more");
    assert_eq!((records(&here.repo), records(&there.repo), worktrees(&here.repo), worktrees(&there.repo)), (0, 0, 2, 2), "and no Worktree was made or taken away");
    let _ = std::fs::remove_dir_all(&dir);
}
