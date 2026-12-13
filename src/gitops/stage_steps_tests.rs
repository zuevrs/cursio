//! A stage that goes in steps (`workspace/ship_steps.rs`) is one `stage` of each step's paths: after a step the files of the steps so far are staged and no others, and a stage of
//! everything after a stop ends with what one stage of everything gives. A throwaway repository, as the tests of `gitops` use; nothing here reaches a network.

use super::tests::Place;
use super::{stage, stage_all};
use std::path::{Path, PathBuf};

const FILES: usize = 1_300;
const STEP: usize = 500;

/// The names of the new files: in several folders, and with a space in the name of each folder.
fn names() -> Vec<String> {
    (0..FILES).map(|number| format!("part {}/file-{number:04}.txt", number % 5)).collect()
}

/// A repository with one commit and every file of `names` written in it and not staged.
fn with_new_files(place: &Place, name: &str) -> PathBuf {
    let repo = place.repo(name);
    place.write(&repo, "base.txt", "base\n");
    place.save(&repo, "base");
    for file in names() {
        place.write(&repo, &file, "new\n");
    }
    repo
}

/// The files that the index holds: what is staged and what was committed.
fn indexed(place: &Place, repo: &Path) -> Vec<String> {
    place.git(repo, &["ls-files"]).lines().map(str::to_string).collect()
}

#[test]
fn after_each_step_the_files_of_the_steps_so_far_are_staged_and_no_others() {
    let Some(place) = Place::new("steps_each") else { return };
    let repo = with_new_files(&place, "r");
    let names = names();
    let mut done = 0;
    for step in names.chunks(STEP) {
        stage(&repo, step).unwrap();
        done += step.len();
        assert_eq!(indexed(&place, &repo).len(), done + 1, "the committed file and the {done} that the steps staged");
    }
    assert_eq!(done, FILES);
}

#[test]
fn a_stop_after_a_step_keeps_what_it_staged_and_a_stage_of_everything_after_it_ends_as_one_stage_does() {
    let Some(place) = Place::new("steps_stop") else { return };
    let stopped = with_new_files(&place, "stopped");
    let names = names();
    stage(&stopped, &names[..STEP]).unwrap();
    let held = indexed(&place, &stopped);
    assert_eq!(held.len(), STEP + 1, "the first step is staged whole and nothing else is");
    assert!(names[..STEP].iter().all(|name| held.contains(name)), "and it is the first step's files");
    stage_all(&stopped).unwrap();
    let whole = with_new_files(&place, "whole");
    stage_all(&whole).unwrap();
    assert_eq!(indexed(&place, &stopped), indexed(&place, &whole), "the same index as a stage of everything in one call");
    assert_eq!(indexed(&place, &stopped).len(), FILES + 1);
}
