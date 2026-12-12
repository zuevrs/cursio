//! The folders that the readers of the running sessions look in (`folders_by`) are asked of the disk on threads of their own, each project by itself: one on a mount that does not answer is looked for by its
//! own folder alone, and the others are not kept waiting.

use super::running_group::folders_by;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A project in a folder of its own, so that no other test asks the same place of the disk.
fn project(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(name).join("project")
}

/// What the disk says of a project that has one copy: the project and the copy that stands beside it.
fn with_copy(root: &Path) -> Vec<PathBuf> {
    vec![root.to_path_buf(), copy_of(root)]
}

fn copy_of(root: &Path) -> PathBuf {
    root.with_file_name("project-copy")
}

#[test]
fn every_project_is_asked_and_the_folders_are_put_together_in_order_and_without_doubles() {
    let (one, two) = (project("running-one"), project("running-two"));
    let (folders, whole) = folders_by(&[one.clone(), two.clone(), one.clone()], with_copy);
    let mut wanted = vec![one.clone(), copy_of(&one), two.clone(), copy_of(&two)];
    wanted.sort();
    assert!(whole, "every project answered");
    assert_eq!(folders, wanted);
}

#[test]
fn a_project_on_a_folder_that_does_not_answer_is_told_by_itself_and_holds_no_other() {
    let (stuck, other) = (project("running-stuck"), project("running-other"));
    let place = place_of("roots", stuck.parent().unwrap());
    let release = hold_out(&place);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let (folders, whole) = folders_by(&[stuck.clone(), other.clone()], move |root| {
        counted.fetch_add(1, Ordering::SeqCst);
        with_copy(root)
    });
    assert!(!whole, "the answer is not whole, and so it is asked again at the next look");
    assert!(folders.contains(&stuck) && !folders.contains(&copy_of(&stuck)), "the project that did not answer is told by its own folder alone");
    assert!(folders.contains(&other) && folders.contains(&copy_of(&other)), "the other project is asked as it always was");
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the folder that is out is not asked a second time");
    release.send(()).unwrap();
    until_back(&place);
    let (folders, whole) = folders_by(std::slice::from_ref(&stuck), with_copy);
    assert!(whole && folders.contains(&copy_of(&stuck)), "the project is asked again once its folder has come back");
}
