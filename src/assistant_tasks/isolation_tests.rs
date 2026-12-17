//! Where a task works: a task that only reads works where the project is, and a task that changes files works in a Worktree of its own that the existing helper machinery makes, or is not started.
//! Whatever a task made is never taken away by the task.

use super::dispatch::Dispatched;
use super::fakes::{Reply, Rig, commit_repo};
use super::fixtures::{Case, case};
use super::phase::{Outcome, Phase};
use super::record::Access;
use super::refusal::Refused;
use std::path::Path;

fn edits(rig: &Rig, press: &str) -> Case {
    Case { access: Access::Edit, ..case(&rig.world, press) }
}

/// The names of what is in a folder, so that a test can say nothing was added to it.
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// How many working trees the repository at `root` has, the main one included.
fn trees_of(root: &Path) -> usize {
    let git = crate::disk::git().expect("git is here where a repository was made");
    let mut command = std::process::Command::new(git);
    command.current_dir(root).args(["worktree", "list", "--porcelain"]);
    crate::testkit::git::hermetic(&mut command);
    let out = command.output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().filter(|line| line.starts_with("worktree ")).count()
}

#[test]
fn a_task_that_only_reads_works_in_the_project_and_makes_no_worktree() {
    let rig = Rig::new("reads");
    let id = rig.waiting("press-1");
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap();
    assert_eq!(rig.agents.seen()[0].folder, crate::os_fs::canonical(&rig.world.root).unwrap());
    assert!(rig.op(&id).place.is_none());
}

#[test]
fn a_task_that_changes_files_works_in_a_worktree_of_its_own() {
    let rig = Rig::new("worktree");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    let id = rig.waiting_as(&edits(&rig, "press-1"));
    let before = names_in(&rig.world.root);
    assert!(matches!(rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap(), Dispatched::Started { .. }));

    let seen = rig.agents.seen();
    assert_eq!(seen[0].access, Access::Edit);
    let project = crate::os_fs::canonical(&rig.world.root).unwrap();
    assert_ne!(seen[0].folder, project, "it is not started in the working folder");
    assert!(!seen[0].folder.starts_with(&project));
    assert!(seen[0].folder.join("README.md").is_file(), "the Worktree has what was committed");
    let task = rig.op(&id);
    let place = task.place.as_ref().expect("the Worktree is written in the task");
    assert_eq!(Path::new(&place.cwd), seen[0].folder);
    assert!(place.branch.starts_with("cursio/"), "{}", place.branch);
    assert_eq!(names_in(&rig.world.root), before, "nothing was added to the project's own folder");
    assert_eq!(trees_of(&rig.world.root), 2);
}

#[test]
fn a_task_that_changes_files_is_not_started_where_no_worktree_can_be_made() {
    let rig = Rig::new("no-repository");
    let id = rig.waiting_as(&edits(&rig, "press-1"));
    let before = names_in(&rig.world.root);
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Isolation(_)), "{refused}");
    assert!(refused.to_string().contains("not started in the working folder"));
    assert!(rig.agents.seen().is_empty(), "no start in the working folder in its place");
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Waiting);
    assert!(task.start.is_none() && task.place.is_none() && task.note.is_some());
    assert_eq!(names_in(&rig.world.root), before);
    assert!(rig.authority.spent().is_empty());
}

#[test]
fn a_repository_with_nothing_committed_gets_no_worktree_either() {
    let rig = Rig::new("no-commit");
    let Some(git) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let mut command = std::process::Command::new(git);
    command.current_dir(&rig.world.root).args(["init", "-q", "-b", "main"]);
    crate::testkit::git::hermetic(&mut command);
    assert!(command.output().unwrap().status.success());
    let id = rig.waiting_as(&edits(&rig, "press-1"));
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(&refused, Refused::Isolation(words) if words.contains("commit")), "{refused}");
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn a_second_try_works_in_the_worktree_that_the_first_made_and_never_in_a_second_one() {
    let rig = Rig::new("retry");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    rig.agents.script([Reply::Nothing("the agent is not installed")]);
    let id = rig.waiting_as(&edits(&rig, "press-1"));
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    let made = rig.op(&id).place.expect("the Worktree was made before the start, and is written in the task");
    assert_eq!(trees_of(&rig.world.root), 2);

    assert!(matches!(rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap(), Dispatched::Started { .. }));
    let seen = rig.agents.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1].folder, Path::new(&made.cwd));
    assert_eq!(trees_of(&rig.world.root), 2, "one Worktree for one task");
}

#[test]
fn a_worktree_that_a_task_made_stays_when_the_task_is_taken_back() {
    let rig = Rig::new("kept");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    rig.agents.script([Reply::Nothing("the agent is not installed")]);
    let id = rig.waiting_as(&edits(&rig, "press-1"));
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    let made = rig.op(&id).place.expect("made");
    std::fs::write(Path::new(&made.cwd).join("notes.txt"), "work that nobody has looked at\n").unwrap();

    rig.world.tasks.change(|book, now| book.withdraw(&id, now)).unwrap();
    let task = rig.op(&id);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
    assert!(Path::new(&made.cwd).join("notes.txt").is_file(), "nothing that a task made is removed with it");
    assert_eq!(trees_of(&rig.world.root), 2);
}

#[test]
fn a_task_whose_worktree_was_taken_away_by_a_person_is_not_given_another() {
    let rig = Rig::new("worktree-gone");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    rig.agents.script([Reply::Nothing("the agent is not installed")]);
    let id = rig.waiting_as(&edits(&rig, "press-1"));
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    let made = rig.op(&id).place.expect("made");
    std::fs::remove_dir_all(&made.cwd).unwrap();
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(&refused, Refused::Isolation(words) if words.contains("not there any more")), "{refused}");
    assert_eq!(rig.agents.seen().len(), 1);
}
