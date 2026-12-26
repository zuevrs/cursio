//! Where handed-over work happens: work that only reads may work where the project is; work that changes files works in a Worktree of its own that the existing helper machinery makes, or is not
//! handed over, and what it wrote is never taken away.

use super::guard::GuardedStarter;
use super::handoffs::{Handoffs, Offer};
use super::record::State;
use super::refusal::Refused;
use super::rig::{ACCOUNT, Reply, Rig, Wants, commit_repo, names_in, offered, say_yes, thread_of, trees_of};
use crate::assistant_tasks::phase::Phase;
use crate::assistant_tasks::ports::{Failed, StartRequest, Starter};
use crate::assistant_tasks::record::Access;
use std::path::Path;

fn edit_offer(rig: &Rig, door: &Handoffs<'_>, press: &str) -> Offer {
    Wants::edit(rig, press).offer(rig, door).expect("work that changes files is offered where a Worktree can be made")
}

fn yes(rig: &Rig, door: &Handoffs<'_>, offer: &Offer) {
    say_yes(rig, door, offer).unwrap();
}

#[test]
fn work_that_changes_files_is_not_offered_where_no_worktree_can_be_made_and_reading_still_is() {
    let rig = Rig::new("no-repository");
    let door = rig.door("run-a");
    let before = names_in(&rig.world.root);
    let refused = Wants::edit(&rig, "press-1").offer(&rig, &door).unwrap_err();
    assert!(matches!(refused, Refused::Isolation { read_only: true, .. }), "{refused}");
    assert!(rig.world.tasks.read().all().is_empty() && rig.world.grants.read().grants().is_empty(), "nothing was written down for it");
    assert_eq!(names_in(&rig.world.root), before);

    let reads = Wants::read(&rig, "press-2").offer(&rig, &door).unwrap();
    assert_eq!(reads.preview.as_ref().unwrap().access(), Access::Read);
}

#[test]
fn a_repository_with_nothing_committed_is_no_place_for_work_that_changes_files_either() {
    let rig = Rig::new("no-commit");
    let Some(git) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let mut command = std::process::Command::new(git);
    command.current_dir(&rig.world.root).args(["init", "-q", "-b", "main"]);
    crate::testkit::git::hermetic(&mut command);
    assert!(command.output().unwrap().status.success());
    let refused = Wants::edit(&rig, "press-1").offer(&rig, &rig.door("run-a")).unwrap_err();
    assert!(matches!(refused, Refused::Isolation { read_only: true, .. }), "{refused}");
}

#[test]
fn work_that_changes_files_starts_in_a_worktree_of_its_own_and_never_in_the_project_folder() {
    let rig = Rig::new("worktree");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    let door = rig.door("run-a");
    let offer = edit_offer(&rig, &door, "press-1");
    assert_eq!(offer.preview.as_ref().unwrap().access(), Access::Edit);
    let read = offered(&rig, &door, "press-0");
    assert_ne!(read.preview.as_ref().unwrap().isolation(), offer.preview.as_ref().unwrap().isolation(), "the preview says where the work is done, and that differs for work that changes files");
    yes(&rig, &door, &offer);
    let before = names_in(&rig.world.root);
    thread_of(door.start(&offer.operation, &rig.here()));

    let seen = rig.agents.seen();
    assert_eq!(seen[0].access, Access::Edit);
    assert_ne!(seen[0].folder, rig.world.root, "it is not started in the working folder");
    assert!(!seen[0].folder.starts_with(&rig.world.root));
    assert!(seen[0].folder.join("README.md").is_file(), "the Worktree has what was committed");
    let place = rig.world.tasks.read().get(&offer.operation).and_then(|task| task.place.clone()).expect("the Worktree is written in the task");
    assert_eq!(Path::new(&place.cwd), seen[0].folder);
    assert_eq!(names_in(&rig.world.root), before, "nothing was added to the project's own folder");
    assert_eq!(trees_of(&rig.world.root), 2);
}

#[test]
fn nothing_the_project_keeps_out_of_git_is_carried_into_a_worktree_of_handed_over_work() {
    let rig = Rig::new("no-carry");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    std::fs::write(rig.world.root.join(".env"), "KEPT_OUT_OF_GIT=1\n").unwrap();
    std::fs::write(rig.world.root.join(".npmrc"), "kept-out-of-git=1\n").unwrap();
    let door = rig.door("run-a");
    let offer = edit_offer(&rig, &door, "press-1");
    yes(&rig, &door, &offer);
    thread_of(door.start(&offer.operation, &rig.here()));
    let folder = rig.agents.seen()[0].folder.clone();
    assert!(folder.join("README.md").is_file());
    assert!(!folder.join(".env").exists() && !folder.join(".npmrc").exists(), "the brief is the only material that was previewed");
}

#[test]
fn what_a_task_wrote_stays_when_it_is_stopped_or_its_yes_is_taken_back() {
    let rig = Rig::new("keeps");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    let door = rig.door("run-a");
    let offer = edit_offer(&rig, &door, "press-1");
    yes(&rig, &door, &offer);
    thread_of(door.start(&offer.operation, &rig.here()));
    let folder = rig.agents.seen()[0].folder.clone();
    std::fs::write(folder.join("notes.txt"), "work that nobody has looked at\n").unwrap();

    door.stop(&offer.operation).unwrap();
    assert!(!door.revoke(&offer.grant).unwrap().withdrawn);
    assert!(folder.join("notes.txt").is_file(), "what a task wrote is for review, and nothing takes it away");
    assert_eq!(trees_of(&rig.world.root), 2);
}

#[test]
fn a_worktree_that_a_refused_start_made_stays_when_the_task_is_taken_back() {
    let rig = Rig::new("kept-after-refusal");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    rig.agents.script([Reply::Nothing("the agent is not installed")]);
    let door = rig.door("run-a");
    let offer = edit_offer(&rig, &door, "press-1");
    yes(&rig, &door, &offer);
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    let place = rig.world.tasks.read().get(&offer.operation).and_then(|task| task.place.clone()).expect("the Worktree was made before the start");
    std::fs::write(Path::new(&place.cwd).join("notes.txt"), "kept\n").unwrap();

    assert!(door.revoke(&offer.grant).unwrap().withdrawn);
    assert_eq!(rig.world.tasks.read().get(&offer.operation).unwrap().phase, Phase::Ended);
    assert!(Path::new(&place.cwd).join("notes.txt").is_file());
    assert_eq!(trees_of(&rig.world.root), 2);
}

fn request<'a>(offer: &'a Offer, folder: &'a Path, access: Access) -> StartRequest<'a> {
    StartRequest { id: &offer.operation, key: "key-1", host: "", account: ACCOUNT, agent: "codex", model: Some("gpt-test"), folder, access, name: "Check the parser", first_message: "not even looked at" }
}

#[test]
fn a_start_in_the_project_folder_of_work_that_changes_files_is_refused_by_the_guard_itself() {
    let rig = Rig::new("guard-edit");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    let door = rig.door("run-a");
    let offer = edit_offer(&rig, &door, "press-1");
    yes(&rig, &door, &offer);
    let claim = rig.world.tasks.change(|book, now| book.claim_for_guard_test(&offer.operation, "run-a", now)).unwrap();
    let guarded = GuardedStarter { inner: &rig.agents, tasks: &rig.world.tasks, people: &rig.world.people, grants: &rig.world.grants, confinement: &rig.held, run: "run-a" };
    let refused = guarded.start(&StartRequest { key: &claim.key, ..request(&offer, &rig.world.root, Access::Edit) });
    assert!(matches!(refused, Err(Failed::Nothing(_))), "{refused:?}");
    assert_eq!(rig.agents.threads(), 0);
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Given, "the yes was not used by a start that was refused");
}

#[test]
fn a_start_in_another_folder_than_the_one_that_was_shown_is_refused_by_the_guard_itself() {
    let rig = Rig::new("guard-folder");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    yes(&rig, &door, &offer);
    let claim = rig.world.tasks.change(|book, now| book.claim_for_guard_test(&offer.operation, "run-a", now)).unwrap();
    let guarded = GuardedStarter { inner: &rig.agents, tasks: &rig.world.tasks, people: &rig.world.people, grants: &rig.world.grants, confinement: &rig.held, run: "run-a" };
    let inside = rig.world.root.join("src");
    for folder in [rig.world.top.as_path(), inside.as_path()] {
        let refused = guarded.start(&StartRequest { key: &claim.key, ..request(&offer, folder, Access::Read) });
        assert!(matches!(refused, Err(Failed::Nothing(_))), "{folder:?}: {refused:?}");
    }
    let refused = guarded.start(&StartRequest { key: &claim.key, ..request(&offer, &rig.world.root, Access::Edit) });
    assert!(matches!(refused, Err(Failed::Nothing(_))), "more than was shown: {refused:?}");
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn a_complete_message_without_a_dispatch_claim_cannot_spend_the_grant() {
    let rig = Rig::new("missing-claim");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    yes(&rig, &door, &offer);
    let guarded = GuardedStarter { inner: &rig.agents, tasks: &rig.world.tasks, people: &rig.world.people, grants: &rig.world.grants, confinement: &rig.held, run: "run-a" };
    let preview = offer.preview.as_ref().unwrap();
    let message = crate::handoff::first_prompt("Reviewer", &rig.world.root.to_string_lossy(), crate::handoff::Where::Inline(preview.brief()));
    let key = offer.operation.key(1);
    let start = StartRequest { key: &key, first_message: &message, ..request(&offer, &rig.world.root, Access::Read) };
    assert!(matches!(guarded.start(&start), Err(Failed::Nothing(_))));
    assert!(rig.agents.seen().is_empty());
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Given);
    door.start(&offer.operation, &rig.here()).unwrap();
    assert_eq!(rig.agents.seen().len(), 1);
}
